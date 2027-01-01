//! The tray's icons, received the way the taskbar receives them.
//!
//! To put an icon in the notification area, an app calls
//! `Shell_NotifyIcon`, which finds the taskbar by its window class and
//! sends it a `WM_COPYDATA` message. This makes an invisible window of the
//! same class and keeps it in front of the taskbar's, so those messages
//! come here first. Each one is passed on to the taskbar, which goes on
//! working as before, and its answer is passed back. When the window goes
//! away, even in a crash, apps talk to the taskbar directly again.
//!
//! Nothing is loaded into or hooked in other processes: apps send these
//! messages by themselves. The calls are all documented; the layout of the
//! message is not, but every version of Windows since Vista uses it, since
//! apps built long ago still send it.
//!
//! Icons that were there before are announced again by their apps when
//! they hear the `TaskbarCreated` broadcast, the documented way to ask.

use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use islet_core::icon::{IconPixels, MAX_ICON_SIZE};
use islet_core::tray_icons::{PlaceQuery, TrayClick, TrayIcon, TrayIcons, TrayMessage, pack};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, GdiFlush, GetObjectW, HBITMAP, HGDIOBJ, SelectObject,
};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{GetCurrentProcessId, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::{INPUT, INPUT_MOUSE, SendInput};
use windows::Win32::UI::Shell::{APPBARDATA, IsUserAnAdmin, SHAppBarMessage};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, ChangeWindowMessageFilterEx, CreateWindowExW, DI_FLAGS, DI_MASK,
    DI_NORMAL, DefWindowProcW, DestroyWindow, DispatchMessageW, DrawIconEx, FindWindowExW,
    FindWindowW, GetCursorPos, GetIconInfo, GetMessageW, GetPropW, GetShellWindow, GetWindowRect,
    GetWindowThreadProcessId, HICON, HWND_BROADCAST, HWND_TOPMOST, ICONINFO, InSendMessage,
    IsWindow, KillTimer, MSG, MSGFLT_ALLOW, PostMessageW, PostThreadMessageW, RegisterClassW,
    RegisterWindowMessageW, RemovePropW, SMTO_ABORTIFHUNG, SWP_NOACTIVATE, SWP_NOOWNERZORDER,
    SendMessageTimeoutW, SendNotifyMessageW, SetPropW, SetTimer, SetWindowPos, WM_CLOSE,
    WM_COMMAND, WM_COPYDATA, WM_QUIT, WM_TIMER, WM_USER, WNDCLASSW, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{PCWSTR, w};

/// The taskbar's window class, which apps look for.
const CLASS: PCWSTR = w!("Shell_TrayWnd");

/// Where the taskbar keeps the window that apps tell about progress on
/// their taskbar buttons. It is copied, so that keeps working too.
const TASK_BAND: PCWSTR = w!("TaskbandHWND");

/// `dwData` of a message about an icon.
const COPY_ICON: usize = 1;

/// `dwData` of a question about where an icon is.
const COPY_PLACE: usize = 3;

/// How long the taskbar may take to answer before its answer is not
/// waited for any more. The app that sent the message waits as well.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(2);

/// How long dropping the host waits for its window to go. Longer than
/// [`ANSWER_TIMEOUT`], so a message still being passed on can finish.
const STOP_TIMEOUT: Duration = Duration::from_secs(3);

/// How often the window's place in front is checked.
const CHECK_MS: u32 = 1000;

/// How long to wait for more changes before telling the UI.
const SETTLE_MS: u32 = 120;

const CHECK_TIMER: usize = 1;
const SETTLE_TIMER: usize = 2;

/// Half the edge of the spot around the pointer that stands in for an
/// icon's place, in pixels.
const SPOT: i32 = 12;

/// Errors from receiving or clicking tray icons.
#[derive(Debug, thiserror::Error)]
pub enum TrayError {
    #[error("failed to start the tray thread")]
    Thread(#[source] std::io::Error),
    #[error("failed to create the tray window")]
    Window(#[source] windows::core::Error),
    #[error("the tray thread stopped")]
    Stopped,
    #[error("the icon is gone or does not take clicks")]
    Gone,
    #[error("the app did not take the click")]
    Click(#[source] windows::core::Error),
}

/// What the window and the clicks share.
#[derive(Debug, Default)]
struct Shared {
    icons: Mutex<TrayIcons>,
    /// The icon clicked last, and where the pointer was.
    clicked: Mutex<Option<(u64, i32, i32)>>,
}

impl Shared {
    fn icons(&self) -> MutexGuard<'_, TrayIcons> {
        self.icons.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn clicked(&self) -> MutexGuard<'_, Option<(u64, i32, i32)>> {
        self.clicked.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Receives the tray's icons. Dropping it removes the window, and apps
/// talk to the taskbar directly again.
///
/// The drop waits until the window is gone. Until then `FindWindow`, and
/// with it `SHAppBarMessage`, still finds this window first, but its thread
/// no longer answers, so the taskbar would seem to answer `0`.
#[derive(Debug)]
pub struct TrayHost {
    shared: Arc<Shared>,
    thread: u32,
    /// Disconnects once the thread has removed the window and ended.
    stopped: Receiver<()>,
}

impl TrayHost {
    /// Starts receiving. `on_change` runs on a thread of its own with the
    /// icons to show whenever they change.
    ///
    /// # Errors
    ///
    /// Returns an error if the thread or its window cannot be set up.
    pub fn start(on_change: impl Fn(Vec<TrayIcon>) + Send + 'static) -> Result<Self, TrayError> {
        let shared = Arc::new(Shared::default());
        let (ready_tx, ready_rx) = mpsc::channel();
        let (stopped_tx, stopped) = mpsc::channel::<()>();
        let worker = Arc::clone(&shared);
        thread::Builder::new()
            .name("islet-tray".to_owned())
            .spawn(move || {
                run(&ready_tx, worker, Box::new(on_change));
                // `run` destroyed the window before it returned.
                drop(stopped_tx);
            })
            .map_err(TrayError::Thread)?;
        let thread = ready_rx.recv().map_err(|_| TrayError::Stopped)??;
        Ok(Self {
            shared,
            thread,
            stopped,
        })
    }

    /// Tells the app of icon `id` that the user clicked it. The pointer
    /// is expected to be on the icon, since apps open their menus at it.
    ///
    /// Call it right after the user's click: only then may the app's own
    /// window come to the front.
    ///
    /// # Errors
    ///
    /// Returns an error if the icon is gone or the app cannot be told.
    pub fn click(&self, id: u64, click: TrayClick) -> Result<(), TrayError> {
        let mut at = POINT::default();
        // SAFETY: `at` outlives the call. If it fails, the corner of the
        // screen stands in.
        let _ = unsafe { GetCursorPos(&raw mut at) };
        let messages = self
            .shared
            .icons()
            .click(id, click, at.x, at.y)
            .ok_or(TrayError::Gone)?;
        // SAFETY: a plain query without arguments.
        if !may_send(messages.message, unsafe { IsUserAnAdmin() }.as_bool()) {
            tracing::warn!("a tray icon asked for a message apps may not choose");
            return Err(TrayError::Gone);
        }
        *self.shared.clicked() = Some((id, at.x, at.y));

        let window = to_hwnd(messages.window);
        let_to_front(window);
        for (wparam, lparam) in messages.params {
            // SAFETY: posting plain numbers to another app's window. If it
            // is gone, the call fails.
            unsafe {
                PostMessageW(
                    Some(window),
                    messages.message,
                    WPARAM(wparam as usize),
                    LPARAM(lparam as isize),
                )
            }
            .map_err(TrayError::Click)?;
        }
        Ok(())
    }
}

impl Drop for TrayHost {
    fn drop(&mut self) {
        // SAFETY: ends the message loop of the host's own thread.
        let posted =
            unsafe { PostThreadMessageW(self.thread, WM_QUIT, WPARAM(0), LPARAM(0)) }.is_ok();
        if !posted {
            // The thread is already gone, and its window with it.
            return;
        }
        // Whoever looks for the taskbar next must find the real one.
        if let Err(RecvTimeoutError::Timeout) = self.stopped.recv_timeout(STOP_TIMEOUT) {
            tracing::warn!("the tray window is slow to go");
        }
    }
}

/// Whether a click may send `message`, which the icon's app chose, to the
/// window it chose.
///
/// Any app may name any window. Windows keeps apps from sending messages
/// to windows with higher rights, but not Islet when it runs as
/// administrator itself. An app could then have a click press a button in
/// such a window, so only messages that apps make up themselves are sent,
/// which is what an icon is meant to ask for.
fn may_send(message: u32, elevated: bool) -> bool {
    !elevated || message >= WM_USER
}

/// Lets the app of `window` bring its menu or window to the front.
fn let_to_front(window: HWND) {
    let mut process = 0;
    // SAFETY: plain calls; `process` outlives the first one. Only the
    // process that got the last input may pass on the right to come to the
    // front, and the click itself went to the web view's process, so an
    // empty input of Islet's own comes first. It moves and presses nothing.
    unsafe {
        GetWindowThreadProcessId(window, Some(&raw mut process));
        let nothing = INPUT {
            r#type: INPUT_MOUSE,
            ..INPUT::default()
        };
        SendInput(&[nothing], i32::try_from(size_of::<INPUT>()).unwrap_or(0));
        if let Err(err) = AllowSetForegroundWindow(process) {
            tracing::debug!(error = %err, "the app may not come to the front");
        }
    }
}

struct Host {
    shared: Arc<Shared>,
    on_change: Box<dyn Fn(Vec<TrayIcon>)>,
}

thread_local! {
    static HOST: RefCell<Option<Host>> = const { RefCell::new(None) };
    /// The broadcast that says the taskbar was created.
    static CREATED: Cell<u32> = const { Cell::new(0) };
    /// Whether the settle timer runs. It is not started again before it
    /// fires: an app that animates its icon would put it off forever.
    static SETTLING: Cell<bool> = const { Cell::new(false) };
}

fn run(
    ready: &Sender<Result<u32, TrayError>>,
    shared: Arc<Shared>,
    on_change: Box<dyn Fn(Vec<TrayIcon>)>,
) {
    let window = match create_window() {
        Ok(window) => window,
        Err(err) => {
            let _ = ready.send(Err(TrayError::Window(err)));
            return;
        }
    };
    HOST.set(Some(Host { shared, on_change }));
    place_host(window);
    // SAFETY: plain calls on this thread's own window. The broadcast asks
    // every app for its icons, as after the taskbar restarted; it does not
    // wait for them.
    unsafe {
        let _ = ready.send(Ok(GetCurrentThreadId()));
        let created = RegisterWindowMessageW(w!("TaskbarCreated"));
        CREATED.set(created);
        SetTimer(Some(window), CHECK_TIMER, CHECK_MS, None);
        if created != 0
            && let Err(err) = SendNotifyMessageW(HWND_BROADCAST, created, WPARAM(0), LPARAM(0))
        {
            tracing::warn!(error = %err, "apps were not asked for their tray icons");
        }
    }

    let mut msg = MSG::default();
    loop {
        // SAFETY: a standard message loop; `msg` outlives each call.
        let result = unsafe { GetMessageW(&raw mut msg, None, 0, 0) };
        if result.0 <= 0 {
            break;
        }
        // SAFETY: dispatching the message just retrieved.
        unsafe { DispatchMessageW(&raw const msg) };
    }

    HOST.set(None);
    // SAFETY: the window belongs to this thread, and the property is only
    // removed, never freed, since it is not ours.
    unsafe {
        let _ = RemovePropW(window, TASK_BAND);
        let _ = DestroyWindow(window);
    }
}

fn create_window() -> windows::core::Result<HWND> {
    // SAFETY: standard window setup on this thread. Registering the class
    // again, after an earlier host, fails harmlessly.
    unsafe {
        let module = GetModuleHandleW(None)?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: module.into(),
            lpszClassName: CLASS,
            ..WNDCLASSW::default()
        };
        RegisterClassW(&raw const class);
        let window = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            CLASS,
            None,
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(module.into()),
            None,
        )?;
        if IsUserAnAdmin().as_bool() {
            // Run as administrator, Islet would not hear from apps that
            // are not, and their icons would go missing.
            let _ = ChangeWindowMessageFilterEx(window, WM_COPYDATA, MSGFLT_ALLOW, None);
        }
        Ok(window)
    }
}

/// Windows' own taskbar, or `None` while it is not running.
pub(crate) fn taskbar() -> Option<HWND> {
    // SAFETY: plain queries. Explorer also owns the shell window.
    let shell = unsafe { process_of(GetShellWindow()) };
    let own = unsafe { GetCurrentProcessId() };
    tray_window(|process| {
        if shell == 0 {
            process != own
        } else {
            process == shell
        }
    })
}

pub(crate) fn process_of(window: HWND) -> u32 {
    let mut process = 0;
    // SAFETY: a stale window leaves the process id at zero.
    unsafe { GetWindowThreadProcessId(window, Some(&raw mut process)) };
    process
}

/// Other programs may have a window of this class as well.
fn tray_window(matches: impl Fn(u32) -> bool) -> Option<HWND> {
    let mut last = None;
    // SAFETY: enumerating top-level windows with a static class name.
    while let Ok(window) = unsafe { FindWindowExW(None, last, CLASS, None) } {
        if matches(process_of(window)) {
            return Some(window);
        }
        last = Some(window);
    }
    None
}

/// The timer and TaskbarCreated must keep the host behind Explorer until
/// the last call returns, including calls nested in shell notifications.
static APPBAR_CALLS: AtomicUsize = AtomicUsize::new(0);

/// Explorer ignores position changes forwarded by the same process that
/// made them. Let SHAppBarMessage find Explorer directly for our appbar.
pub(crate) fn appbar_message(message: u32, data: &mut APPBARDATA) -> usize {
    APPBAR_CALLS.fetch_add(1, Ordering::SeqCst);
    place_own_host();
    // SAFETY: callers supply initialized appbar data for the duration of
    // the call. The shell may update its rectangle.
    let result = unsafe { SHAppBarMessage(message, data) };
    if APPBAR_CALLS.fetch_sub(1, Ordering::SeqCst) == 1 {
        place_own_host();
    }
    result
}

fn place_own_host() {
    // SAFETY: a plain query without arguments.
    let own = unsafe { GetCurrentProcessId() };
    if let Some(window) = tray_window(|process| process == own) {
        place_host(window);
    }
}

/// Mirror the taskbar and normally stay in front, where apps find us.
fn place_host(window: HWND) {
    // SAFETY: only the process's own tray window is repositioned. The
    // property is a borrowed window handle, which is never freed.
    unsafe {
        let mut rect = RECT::default();
        let mut after = HWND_TOPMOST;
        if let Some(taskbar) = taskbar() {
            let _ = GetWindowRect(taskbar, &raw mut rect);
            let band = GetPropW(taskbar, TASK_BAND);
            if !band.is_invalid() {
                let _ = SetPropW(window, TASK_BAND, Some(band));
            }
            if APPBAR_CALLS.load(Ordering::SeqCst) != 0 {
                after = taskbar;
            }
        }
        if let Err(err) = SetWindowPos(
            window,
            Some(after),
            rect.left,
            rect.top,
            rect.right - rect.left,
            rect.bottom - rect.top,
            SWP_NOACTIVATE | SWP_NOOWNERZORDER,
        ) {
            tracing::debug!(error = %err, "failed to position the tray window");
        }
    }
}

unsafe extern "system" fn window_proc(
    window: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_COPYDATA => {
            // SAFETY: for this message Windows passes a structure that is
            // valid until it is answered.
            let data = unsafe { (lparam.0 as *const COPYDATASTRUCT).as_ref() };
            if let Some(answer) = data.and_then(|data| copy_data(window, wparam, lparam, data)) {
                return answer;
            }
            pass_on(msg, wparam, lparam).unwrap_or_default()
        }
        WM_TIMER if wparam.0 == CHECK_TIMER => {
            check(window);
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == SETTLE_TIMER => {
            // SAFETY: stopping the window's own timer.
            let _ = unsafe { KillTimer(Some(window), SETTLE_TIMER) };
            SETTLING.set(false);
            tell();
            LRESULT(0)
        }
        // Not ours to close: other programs mean the taskbar.
        WM_CLOSE => LRESULT(0),
        _ if msg == CREATED.get() => {
            // The taskbar restarted, and its new window is in front.
            place_host(window);
            LRESULT(0)
        }
        _ if msg == WM_COMMAND || msg >= WM_USER => {
            // Meant for the taskbar.
            pass_on(msg, wparam, lparam).unwrap_or_default()
        }
        // SAFETY: forwarding the message the system just gave us.
        _ => unsafe { DefWindowProcW(window, msg, wparam, lparam) },
    }
}

/// Passes a message on to the taskbar and returns its answer, or `None`
/// if there is none.
fn pass_on(msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
    let taskbar = taskbar()?;
    // SAFETY: sends on what was just received, which stays valid until it
    // is answered. `answer` outlives the call.
    unsafe {
        if !InSendMessage().as_bool() && msg != WM_COPYDATA {
            // The sender does not wait for an answer, so neither do we.
            let _ = PostMessageW(Some(taskbar), msg, wparam, lparam);
            return None;
        }
        let mut answer = 0usize;
        let sent = SendMessageTimeoutW(
            taskbar,
            msg,
            wparam,
            lparam,
            SMTO_ABORTIFHUNG,
            u32::try_from(ANSWER_TIMEOUT.as_millis()).unwrap_or(u32::MAX),
            Some(&raw mut answer),
        );
        (sent.0 != 0).then(|| LRESULT(answer.cast_signed()))
    }
}

/// Handles a message about an icon. `None` for anything else, which only
/// concerns the taskbar.
fn copy_data(
    window: HWND,
    wparam: WPARAM,
    lparam: LPARAM,
    data: &COPYDATASTRUCT,
) -> Option<LRESULT> {
    if data.lpData.is_null() || (data.dwData != COPY_ICON && data.dwData != COPY_PLACE) {
        return None;
    }
    // SAFETY: Windows copied this many bytes for the message, and keeps
    // them until it is answered.
    let bytes =
        unsafe { std::slice::from_raw_parts(data.lpData.cast::<u8>(), data.cbData as usize) };
    let shared = HOST.with_borrow(|host| host.as_ref().map(|host| Arc::clone(&host.shared)))?;

    if data.dwData == COPY_PLACE {
        let query = PlaceQuery::parse(bytes)?;
        // An app asks for its icon's place to open something next to it.
        // The icon the user just clicked is where the pointer was.
        let (id, x, y) = (*shared.clicked())?;
        if shared.icons().find(&query) != Some(id) {
            return None;
        }
        let shift = if query.far { SPOT } else { -SPOT };
        return Some(LRESULT(pack(x + shift, y + shift) as isize));
    }

    let message = TrayMessage::parse(bytes)?;
    let focus = message.action == islet_core::tray_icons::TrayAction::SetFocus;
    // The taskbar hears everything, so its own tray stays right for when
    // Islet is gone. Only the focus is kept from it: taking that would
    // make it slide in.
    let known = !focus && pass_on(WM_COPYDATA, wparam, lparam).is_some_and(|answer| answer.0 != 0);
    if is_own(message.window) {
        // Islet's own icon is for the native tray.
        return Some(LRESULT(isize::from(known)));
    }
    let image = message
        .icon
        .filter(|&icon| icon != 0)
        .and_then(|icon| draw(to_icon(icon)))
        .map(|pixels| pixels.data_url());
    let outcome = shared.icons().apply(&message, image, known);
    if outcome.changed && !SETTLING.get() {
        // SAFETY: a timer of this thread's own window.
        let started = unsafe { SetTimer(Some(window), SETTLE_TIMER, SETTLE_MS, None) };
        SETTLING.set(started != 0);
    }
    Some(LRESULT(isize::from(outcome.accepted || known)))
}

/// Makes sure apps still find the host's window first, and drops the icons
/// of apps that are gone.
fn check(window: HWND) {
    // SAFETY: a plain query with a static class name.
    let first = unsafe { FindWindowW(CLASS, None) };
    if first.is_ok_and(|first| first != window) {
        place_host(window);
    }
    let shared = HOST.with_borrow(|host| host.as_ref().map(|host| Arc::clone(&host.shared)));
    if let Some(shared) = shared {
        // SAFETY: a plain query; any number may be asked about.
        let changed = shared
            .icons()
            .prune(|window| unsafe { IsWindow(Some(to_hwnd(window))) }.as_bool());
        if changed {
            tell();
        }
    }
}

/// Tells the UI which icons to show now.
fn tell() {
    HOST.with_borrow(|host| {
        if let Some(host) = host {
            let icons = host.shared.icons().shown();
            (host.on_change)(icons);
        }
    });
}

fn is_own(window: u32) -> bool {
    // SAFETY: a plain query without arguments.
    process_of(to_hwnd(window)) == unsafe { GetCurrentProcessId() }
}

/// Draws an icon of another app. Icon handles work in every process. An
/// empty icon, as an app shows to blink, is drawn as one, so it keeps its
/// place among the others.
fn draw(icon: HICON) -> Option<IconPixels> {
    let size = icon_size(icon)?;
    let mut bgra = draw_layer(icon, size, DI_NORMAL)?;
    if bgra.as_chunks::<4>().0.iter().all(|px| px[3] == 0) {
        // An old icon without transparency of its own: its mask says
        // which pixels are part of it.
        let mask = draw_layer(icon, size, DI_MASK)?;
        for (px, mask) in bgra
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(mask.as_chunks::<4>().0)
        {
            px[3] = if mask[0] == 0 { 255 } else { 0 };
            if px[3] == 0 {
                *px = [0; 4];
            }
        }
    }
    let edge = u32::try_from(size).ok()?;
    IconPixels::from_bgra(edge, edge, &bgra)
}

/// The edge of an icon, in pixels.
fn icon_size(icon: HICON) -> Option<i32> {
    let mut info = ICONINFO::default();
    let mut bitmap = BITMAP::default();
    // SAFETY: `info` and `bitmap` outlive the calls, and the two bitmaps
    // handed out are deleted here.
    unsafe {
        GetIconInfo(icon, &raw mut info).ok()?;
        let source = if info.hbmColor.is_invalid() {
            info.hbmMask
        } else {
            info.hbmColor
        };
        let read = GetObjectW(
            HGDIOBJ(source.0),
            i32::try_from(size_of::<BITMAP>()).ok()?,
            Some((&raw mut bitmap).cast()),
        );
        for bitmap in [info.hbmColor, info.hbmMask] {
            if !bitmap.is_invalid() {
                let _ = DeleteObject(HGDIOBJ(bitmap.0));
            }
        }
        if read == 0 {
            return None;
        }
    }
    let largest = i32::try_from(MAX_ICON_SIZE).ok()?;
    Some(bitmap.bmWidth.clamp(16, largest.min(64)))
}

/// Draws the icon's picture or its mask, as rows of BGRA from the top.
fn draw_layer(icon: HICON, size: i32, flags: DI_FLAGS) -> Option<Vec<u8>> {
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: u32::try_from(size_of::<BITMAPINFOHEADER>()).ok()?,
            biWidth: size,
            // Negative for rows from the top down.
            biHeight: -size,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..BITMAPINFOHEADER::default()
        },
        ..BITMAPINFO::default()
    };
    let len = usize::try_from(size * size * 4).ok()?;
    // SAFETY: the bitmap holds `len` bytes, which are read after GDI is
    // done with them and before it is deleted. Everything made here is
    // released here.
    unsafe {
        let dc = CreateCompatibleDC(None);
        let mut bits = std::ptr::null_mut();
        let bitmap: windows::core::Result<HBITMAP> = CreateDIBSection(
            Some(dc),
            &raw const info,
            DIB_RGB_COLORS,
            &raw mut bits,
            None,
            0,
        );
        let pixels = bitmap.ok().and_then(|bitmap| {
            let old = SelectObject(dc, HGDIOBJ(bitmap.0));
            let drawn = DrawIconEx(dc, 0, 0, icon, size, size, 0, None, flags);
            let _ = GdiFlush();
            let pixels = (drawn.is_ok() && !bits.is_null())
                .then(|| std::slice::from_raw_parts(bits.cast::<u8>(), len).to_vec());
            SelectObject(dc, old);
            let _ = DeleteObject(HGDIOBJ(bitmap.0));
            pixels
        });
        let _ = DeleteDC(dc);
        pixels
    }
}

/// Handles use only their low 32 bits, sign-extended.
fn to_hwnd(window: u32) -> HWND {
    HWND(window.cast_signed() as isize as *mut _)
}

fn to_icon(icon: u32) -> HICON {
    HICON(icon.cast_signed() as isize as *mut _)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateIcon, DestroyIcon, IDI_APPLICATION, LoadIconW,
    };

    #[test]
    fn sends_only_messages_of_apps_own_as_administrator() {
        assert!(!may_send(WM_COMMAND, true));
        assert!(!may_send(WM_CLOSE, true));
        assert!(may_send(WM_USER, true));
        assert!(may_send(0xC123, true), "a registered message");
        // Without higher rights, Windows itself stops what it has to.
        assert!(may_send(WM_COMMAND, false));
    }

    #[test]
    #[ignore = "temporarily changes the desktop work area, run with Islet closed"]
    fn docks_and_releases_with_the_tray_in_front() {
        use windows::Win32::Graphics::Gdi::{
            GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint,
        };
        use windows::Win32::UI::Shell::{ABM_NEW, ABM_REMOVE};

        use crate::fullscreen::{appbar_data, to_rect};
        use crate::region::OwnWindow;

        let primary = || {
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..MONITORINFO::default()
            };
            // SAFETY: the primary monitor is queried into a sized buffer.
            unsafe {
                let monitor = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
                assert!(GetMonitorInfoW(monitor, &raw mut info).as_bool());
            }
            info
        };
        let before = primary();
        // SAFETY: this thread owns both hidden windows and removes the
        // appbar before checking the result, even on a failed reservation.
        unsafe {
            let hwnd = CreateWindowExW(
                Default::default(),
                w!("STATIC"),
                None,
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                None,
                None,
            )
            .expect("island");
            let mut data = appbar_data(hwnd);
            data.uCallbackMessage = WM_USER + 1;
            assert_ne!(appbar_message(ABM_NEW, &mut data), 0);
            let host = create_window().expect("tray");
            place_host(host);
            assert_eq!(FindWindowW(CLASS, None), Ok(host));
            let island = OwnWindow(hwnd);
            let reserve = |edge| {
                let strip = islet_core::dock::strip(to_rect(before.rcMonitor), 1.0, 64.0, edge);
                let place = island.dock_place(strip, edge);
                (island.reserve(place, edge), primary().rcWork, place)
            };
            let (reserved, docked, _) = reserve(islet_core::layout::Edge::Top);
            let bottom = islet_core::layout::Edge::Bottom;
            let (moved, below, strip) = reserve(bottom);
            crate::dock::give_back(island.id(), strip, bottom);
            let released = primary().rcWork;
            let first = FindWindowW(CLASS, None);
            DestroyWindow(host).expect("destroy tray");
            appbar_message(ABM_REMOVE, &mut data);
            DestroyWindow(hwnd).expect("destroy island");
            assert!(reserved);
            assert_eq!(docked.top, before.rcWork.top + 64);
            assert!(moved);
            assert_eq!(below.top, before.rcWork.top);
            assert_eq!(below.bottom, before.rcWork.bottom - 64);
            assert_eq!(released, before.rcWork);
            assert_eq!(first, Ok(host));
        }
    }

    #[test]
    fn draws_icons() {
        // SAFETY: loading an icon every Windows has.
        let icon = unsafe { LoadIconW(None, IDI_APPLICATION) }.expect("icon");
        let pixels = draw(icon).expect("pixels");
        assert_eq!(pixels.width(), pixels.height());
        assert!(draw(HICON::default()).is_none());
    }

    #[test]
    fn draws_an_empty_icon_as_nothing() {
        // What an app that blinks its icon shows in between: the mask
        // leaves out every pixel.
        let mask = [0xFF_u8; 16 * 16 / 8];
        let colours = [0_u8; 16 * 16 * 4];
        // SAFETY: the bits are for 16 by 16 pixels, at 1 and 32 bits each,
        // and the icon is destroyed once it is drawn.
        let pixels = unsafe {
            let icon = CreateIcon(None, 16, 16, 1, 32, mask.as_ptr(), colours.as_ptr());
            let icon = icon.expect("icon");
            let pixels = draw(icon);
            DestroyIcon(icon).expect("destroyed");
            pixels
        };
        // It keeps its place in the tray, so it is drawn, just not black.
        assert!(pixels.expect("pixels").is_blank());
    }

    #[test]
    fn keeps_handles_as_they_are() {
        assert_eq!(to_hwnd(0x0001_0203).0 as isize, 0x0001_0203);
        assert_eq!(to_hwnd(u32::MAX).0 as isize, -1);
    }
}
