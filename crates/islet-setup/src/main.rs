#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod msi;
mod preferences;

use std::path::PathBuf;
use std::process::Command;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::{Duration, Instant};

use anyhow::Result;
use serde::Deserialize;
use serde_json::{Value, json};
use tao::{
    dpi::{LogicalSize, PhysicalPosition},
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    platform::{
        run_return::EventLoopExtRunReturn,
        windows::{IconExtWindows, WindowBuilderExtWindows},
    },
    window::{Icon, WindowBuilder},
};
use windows::Win32::UI::WindowsAndMessaging::{IDYES, MB_ICONERROR, MB_YESNO, MessageBoxW};
use windows::core::{HSTRING, w};
use wry::http::{HeaderValue, Response, header::CONTENT_TYPE};
use wry::{WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows};

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum Request {
    Ready,
    Drag,
    Close,
    Install {
        path: String,
        hide: bool,
        startup: bool,
    },
    Cancel,
    Launch,
}

enum Message {
    Request(Request),
    Progress(u8),
    Finished(Result<msi::Outcome>, bool, bool),
}

fn main() {
    // Without it, setup works all the same, as it did before Windows had it.
    let _ = islet_windows::dll::search_system_only();
    if let Err(error) = run() {
        let prompt = HSTRING::from(format!(
            "Could not open Islet Setup.\n{error}\n\nOpen the Windows Installer wizard instead?"
        ));
        // SAFETY: the strings are valid for both synchronous message boxes.
        unsafe {
            if MessageBoxW(None, &prompt, w!("Islet Setup"), MB_YESNO) == IDYES
                && let Err(err) = msi::wizard()
            {
                MessageBoxW(
                    None,
                    &HSTRING::from(err.to_string()),
                    w!("Islet Setup"),
                    MB_ICONERROR,
                );
            }
        }
    }
}

fn send(view: &WebView, message: Value) {
    let _ = view.evaluate_script(&format!("receive({message})"));
}

fn finish(view: &WebView, outcome: msi::Outcome, hide: bool, startup: bool) -> Option<PathBuf> {
    let exe = preferences::installed_exe();
    let mut note = preferences::apply(exe.as_deref(), hide, startup);
    let launch = if outcome == msi::Outcome::Restart {
        note.push_str(" Restart Windows before opening Islet.");
        None
    } else {
        exe
    };
    send(
        view,
        json!({
            "type": "done", "note": note.trim(), "launch": launch.is_some()
        }),
    );
    launch
}

fn run() -> Result<()> {
    let mut events = EventLoopBuilder::<Message>::with_user_event().build();
    let screen = events.primary_monitor();
    let size = screen
        .as_ref()
        .map(|m| m.size().to_logical::<f64>(m.scale_factor()))
        .unwrap_or(LogicalSize::new(1024., 768.));
    let window = WindowBuilder::new()
        .with_title("Islet Setup")
        .with_window_icon(Icon::from_resource(32512, None).ok())
        .with_inner_size(LogicalSize::new(
            628_f64.min(size.width),
            624_f64.min(size.height - 56.),
        ))
        .with_visible(false)
        .with_undecorated_shadow(false)
        .with_background_color((0, 0, 0, 0))
        .with_transparent(true)
        .with_decorations(false)
        .with_resizable(false)
        .build(&events)?;
    if let Some(monitor) = screen {
        let origin = monitor.position();
        let size = monitor.size();
        let frame = window.outer_size();
        window.set_outer_position(PhysicalPosition::new(
            origin.x + (size.width as i32 - frame.width as i32) / 2,
            origin.y + (size.height as i32 - frame.height as i32) / 2,
        ));
    }

    let proxy = events.create_proxy();
    let input = proxy.clone();
    let html = include_str!("../ui/index.html")
        .replace("/* style.css */", include_str!("../ui/style.css"))
        .replace(
            "<!-- landscape.svg -->",
            include_str!("../ui/landscape.svg"),
        )
        .replace("/* setup.js */", include_str!("../ui/setup.js"));
    let data = PathBuf::from(
        std::env::var_os("LOCALAPPDATA").unwrap_or_else(|| std::env::temp_dir().into()),
    )
    .join("Islet")
    .join("Setup");
    let mut context = WebContext::new(Some(data));
    let view = WebViewBuilder::new_with_web_context(&mut context)
        .with_transparent(true)
        .with_incognito(true)
        .with_devtools(false)
        .with_browser_accelerator_keys(false)
        // WebView2 presents the custom scheme as http://islet.localhost.
        // Serve only embedded bytes and reject navigation away from setup.
        .with_navigation_handler(|url| url == "http://islet.localhost/")
        .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
        .with_drag_drop_handler(|_| true)
        .with_custom_protocol("islet".into(), move |_, _| {
            let mut response = Response::new(std::borrow::Cow::Owned(html.as_bytes().to_vec()));
            response.headers_mut().insert(
                CONTENT_TYPE,
                HeaderValue::from_static("text/html; charset=utf-8"),
            );
            response
        })
        .with_url("islet://localhost/")
        .with_ipc_handler(move |request| {
            if request.uri().host() == Some("islet.localhost")
                && let Ok(request) = serde_json::from_str(request.body())
            {
                let _ = input.send_event(Message::Request(request));
            }
        })
        .build(&window)?;

    // Only the worker enters Windows Installer. Keep this event loop available
    // for the cancel confirmation, and never exit while a transaction is live.
    let mut running: Option<Arc<AtomicBool>> = None;
    let mut installed = false;
    let mut launch: Option<PathBuf> = None;
    // A failed navigation must not leave an invisible process running.
    // Return to the MSI fallback if the page never signals readiness.
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut ready = false;
    events.run_return(|event, _, control| {
        *control = if ready {
            ControlFlow::Wait
        } else if Instant::now() >= deadline {
            ControlFlow::Exit
        } else {
            ControlFlow::WaitUntil(deadline)
        };
        let message = match event {
            Event::UserEvent(message) => message,
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => Message::Request(Request::Close),
            _ => return,
        };
        match message {
            Message::Request(Request::Ready) => {
                ready = true;
                send(&view, preferences::initial());
                window.set_visible(true);
                window.set_focus();
            }
            Message::Request(Request::Drag) => {
                let _ = window.drag_window();
            }
            Message::Request(Request::Close) if running.is_none() => *control = ControlFlow::Exit,
            Message::Request(Request::Close) => {
                let _ = view.evaluate_script("requestClose()");
            }
            Message::Request(Request::Cancel) => {
                if let Some(cancel) = &running {
                    cancel.store(true, Ordering::Relaxed);
                }
            }
            Message::Request(Request::Install {
                path,
                hide,
                startup,
            }) => {
                if running.is_some() || installed {
                    return;
                }
                let cancel = Arc::new(AtomicBool::new(false));
                running = Some(cancel.clone());
                let worker = proxy.clone();
                if let Err(err) = std::thread::Builder::new().spawn(move || {
                    let result = msi::install(&path, &cancel, |percent| {
                        let _ = worker.send_event(Message::Progress(percent));
                    });
                    let _ = worker.send_event(Message::Finished(result, hide, startup));
                }) {
                    running = None;
                    send(&view, json!({"type":"error","reason":err.to_string()}));
                }
            }
            Message::Progress(percent) => send(&view, json!({"type":"progress","percent":percent})),
            Message::Finished(result, hide, startup) => {
                running = None;
                match result {
                    Err(err) => send(&view, json!({"type":"error","reason":err.to_string()})),
                    Ok(msi::Outcome::Cancelled) => send(&view, json!({"type":"cancelled"})),
                    Ok(outcome) => {
                        installed = true;
                        launch = finish(&view, outcome, hide, startup);
                    }
                }
            }
            Message::Request(Request::Launch) => {
                if let Some(exe) = &launch {
                    if Command::new(exe).spawn().is_ok() {
                        *control = ControlFlow::Exit;
                    } else {
                        send(
                            &view,
                            json!({
                                "type": "done",
                                "launch": false,
                                "note": "Could not start Islet. Open it from the Start menu."
                            }),
                        );
                    }
                }
            }
        }
    });
    anyhow::ensure!(ready, "The setup page did not load.");
    Ok(())
}
