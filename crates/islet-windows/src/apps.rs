//! Listing windows the way the taskbar does, finding out which app each
//! one belongs to, switching to, minimizing and closing them, and ending
//! their apps.
//!
//! Everything here asks the system about other apps' windows through
//! documented calls (`EnumWindows`, window styles, DWM's cloaked state,
//! the shell's property store and app folder) and acts on them with the
//! same requests their own title bar buttons send. Only ending an app, which
//! the user confirms, acts on its process, as Task Manager does. Nothing is
//! loaded into another process.
//!
//! Store apps run inside an `ApplicationFrameWindow` owned by a shared host
//! process, so their identity is read from the hosted `CoreWindow`'s
//! process, or from the AppUserModelID the frame carries.

use std::collections::{HashMap, HashSet};
use std::ffi::c_void;

use islet_core::apps::{self, AppKey, WindowAction, WindowId, WindowSnapshot, WindowTraits};
use islet_core::icon::IconPixels;
use islet_core::pins::Pin;
use islet_core::system::RecentFile;
use windows::Win32::Foundation::{
    CloseHandle, ERROR_INSUFFICIENT_BUFFER, ERROR_INVALID_PARAMETER, ERROR_SUCCESS, FILETIME,
    HANDLE, HWND, LPARAM, SIZE, WAIT_OBJECT_0, WPARAM,
};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits,
    GetObjectW, HBITMAP, HGDIOBJ, ReleaseDC,
};
use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};
use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows::Win32::System::Com::StructuredStorage::{PropVariantClear, PropVariantToStringAlloc};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::System::Threading::{
    GetCurrentProcessId, GetProcessTimes, IsProcessCritical, OpenProcess, PROCESS_ACCESS_RIGHTS,
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
    QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject,
};
use windows::Win32::UI::Shell::Common::IObjectArray;
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::Shell::{
    ADLT_RECENT, ApplicationDocumentLists, FOLDERID_AppsFolder, IApplicationDocumentLists,
    IShellItem, IShellItemImageFactory, KF_FLAG_DEFAULT, SEE_MASK_FLAG_NO_UI,
    SHCreateItemFromParsingName, SHCreateItemInKnownFolder, SHELLEXECUTEINFOW, SIGDN_FILESYSPATH,
    SIGDN_NORMALDISPLAY, SIIGBF_ICONONLY, ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    ASFW_ANY, AllowSetForegroundWindow, EnumChildWindows, EnumWindows, GW_OWNER, GWL_EXSTYLE,
    GetClassNameW, GetForegroundWindow, GetShellWindow, GetWindow, GetWindowLongW,
    GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindow,
    IsWindowVisible, PostMessageW, SC_CLOSE, SC_MINIMIZE, SW_RESTORE, SW_SHOWNORMAL,
    SetForegroundWindow, ShowWindowAsync, SwitchToThisWindow, WM_SYSCOMMAND, WS_EX_APPWINDOW,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
};
use windows::core::{BOOL, HSTRING, Interface as _, PCWSTR, PWSTR, w};

/// Longest window title kept, in UTF-16 units. Titles past this are cut.
const MAX_TITLE: usize = 512;

/// Window class of the frame that hosts a store app.
const FRAME_CLASS: &str = "ApplicationFrameWindow";

/// Window class of a store app's own window inside its frame.
const CORE_WINDOW_CLASS: &str = "Windows.UI.Core.CoreWindow";

/// Where an app's name and icon come from.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AppSource {
    /// The app's AppUserModelID, for store apps and apps that set one.
    pub aumid: Option<String>,
    /// The path of the app's executable, when it could be read.
    pub path: Option<String>,
}

#[derive(Debug, Clone)]
struct Identity {
    key: AppKey,
    source: AppSource,
    /// The app's process, if it is known and may be ended.
    process: Option<ProcessId>,
}

/// One run of a process. Windows uses the numbers of ended processes
/// again, so the time it started tells it from a later one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct ProcessId {
    pid: u32,
    started: u64,
}

/// Errors from ending an app.
#[derive(Debug, thiserror::Error)]
pub enum EndError {
    #[error("the app is not running, or must keep running")]
    NotEndable,
    #[error("windows did not let the app be ended")]
    Refused(#[source] windows::core::Error),
}

/// Errors from acting on a window.
#[derive(Debug, thiserror::Error)]
pub enum WindowActionError {
    #[error("the window no longer exists")]
    Gone,
    #[error("windows did not bring the window to the front")]
    NotActivated,
    #[error("the window did not accept the request")]
    Refused(#[source] windows::core::Error),
}

/// Lists the windows the taskbar would show.
///
/// It remembers what it learned about each window and app, so a refresh
/// only asks the system about windows it has not seen before.
#[derive(Debug)]
pub struct WindowLister {
    own_process: u32,
    identities: HashMap<isize, Identity>,
    names: HashMap<AppKey, String>,
    sources: HashMap<AppKey, AppSource>,
}

impl Default for WindowLister {
    fn default() -> Self {
        Self::new()
    }
}

impl WindowLister {
    #[must_use]
    pub fn new() -> Self {
        Self {
            // SAFETY: plain query without arguments.
            own_process: unsafe { GetCurrentProcessId() },
            identities: HashMap::new(),
            names: HashMap::new(),
            sources: HashMap::new(),
        }
    }

    /// Lists the windows the taskbar would show, in the system's z-order.
    ///
    /// Must be called on a thread with COM initialized, since app names
    /// are read through the shell.
    pub fn list(&mut self) -> Vec<WindowSnapshot> {
        // SAFETY: plain query without arguments.
        let shell = unsafe { GetShellWindow() };
        let mut snapshot = Vec::new();
        for hwnd in top_level_windows() {
            if let Some(window) = self.inspect(hwnd, shell) {
                snapshot.push(window);
            }
        }

        let seen: HashSet<isize> = snapshot.iter().map(|w| w.id.0 as isize).collect();
        self.identities.retain(|hwnd, _| seen.contains(hwnd));
        let running: HashSet<_> = snapshot.iter().map(|w| &w.app).collect();
        self.names.retain(|key, _| running.contains(key));
        self.sources.retain(|key, _| running.contains(key));
        snapshot
    }

    /// The app's display name, for an app still listed.
    #[must_use]
    pub fn name(&self, app: &AppKey) -> Option<&str> {
        self.names.get(app).map(String::as_str)
    }

    /// Where the app's name and icon come from, for an app still listed.
    #[must_use]
    pub fn source(&self, app: &AppKey) -> Option<&AppSource> {
        self.sources.get(app)
    }

    /// Ends the processes the listed `windows` belong to, at once and
    /// without asking them, so their unsaved work is lost.
    ///
    /// # Errors
    ///
    /// Returns an error, and ends none of them, if any is unknown or part
    /// of the shell. Also returns one if Windows needs any of them or
    /// refused to end it, such as one that runs as administrator; the
    /// others are ended all the same.
    pub fn end(&self, windows: &[WindowId]) -> Result<(), EndError> {
        let processes: HashSet<ProcessId> = windows
            .iter()
            .map(|window| self.identities.get(&(window.0 as isize))?.process)
            .collect::<Option<_>>()
            .ok_or(EndError::NotEndable)?;
        processes
            .into_iter()
            .map(end_process)
            .fold(Ok(()), Result::and)
    }

    fn inspect(&mut self, hwnd: HWND, shell: HWND) -> Option<WindowSnapshot> {
        let (pid, class) = listed(hwnd, shell, self.own_process)?;
        let identity = self.identify(hwnd, pid, &class)?;
        let process = identity.process.map(|process| process.pid);
        let app_name = self
            .names
            .entry(identity.key.clone())
            .or_insert_with(|| app_name(&identity.source))
            .clone();
        self.sources
            .entry(identity.key.clone())
            .or_insert_with(|| identity.source.clone());

        Some(WindowSnapshot {
            id: window_id(hwnd),
            app: identity.key,
            app_name,
            title: window_title(hwnd),
            // SAFETY: a plain query; a destroyed window is not minimized.
            minimized: unsafe { IsIconic(hwnd) }.as_bool(),
            process,
        })
    }

    fn identify(&mut self, hwnd: HWND, pid: u32, class: &str) -> Option<Identity> {
        if let Some(identity) = self.identities.get(&(hwnd.0 as isize)) {
            return Some(identity.clone());
        }
        let frame = class == FRAME_CLASS;
        let app_pid = if frame {
            hosted_app_process(hwnd, pid)
        } else {
            Some(pid)
        };
        let process = app_pid.and_then(Process::open);
        let aumid = window_aumid(hwnd).or_else(|| process.as_ref().and_then(Process::aumid));
        let path = process.as_ref().and_then(Process::image_path);
        if frame && aumid.is_none() {
            // A frame whose app is not attached yet would show up as the
            // frame host. Leave it out until the app is there.
            return None;
        }

        let key = aumid
            .as_deref()
            .and_then(AppKey::from_aumid)
            .or_else(|| path.as_deref().and_then(AppKey::from_path))?;
        let process = app_pid
            .zip(process.as_ref().and_then(Process::started))
            .filter(|_| path.as_deref().is_some_and(apps::may_end))
            .map(|(pid, started)| ProcessId { pid, started });
        let identity = Identity {
            key,
            source: AppSource { aumid, path },
            process,
        };
        if app_pid.is_some() {
            // A store app attaches to its frame a moment after the frame
            // shows, so until then its process is looked for again.
            self.identities.insert(hwnd.0 as isize, identity.clone());
        }
        Some(identity)
    }
}

/// Every top-level window, in the system's z-order.
fn top_level_windows() -> Vec<HWND> {
    let mut handles: Vec<HWND> = Vec::new();
    // SAFETY: `collect` only pushes to the vector behind `lparam`, which
    // outlives the call.
    let listed = unsafe { EnumWindows(Some(collect), LPARAM(&raw mut handles as isize)) };
    if let Err(err) = listed {
        tracing::warn!(error = %err, "failed to list windows");
    }
    handles
}

/// The process and class of `hwnd` if the taskbar would list it and it is
/// not a window of `own_process`.
fn listed(hwnd: HWND, shell: HWND, own_process: u32) -> Option<(u32, String)> {
    // SAFETY: `hwnd` came from `EnumWindows`; every call below fails
    // harmlessly if the window has been destroyed since.
    if !unsafe { IsWindowVisible(hwnd) }.as_bool() {
        return None;
    }
    let mut pid = 0;
    // SAFETY: as above; `pid` outlives the call.
    unsafe { GetWindowThreadProcessId(hwnd, Some(&raw mut pid)) };
    if pid == 0 || pid == own_process {
        return None;
    }

    let class = class_name(hwnd);
    let ex_style = ex_style(hwnd);
    let traits = WindowTraits {
        visible: true,
        cloaked: is_cloaked(hwnd),
        // SAFETY: as above.
        owned: unsafe { GetWindow(hwnd, GW_OWNER) }.is_ok_and(|owner| !owner.is_invalid()),
        tool_window: ex_style & WS_EX_TOOLWINDOW.0 != 0,
        app_window: ex_style & WS_EX_APPWINDOW.0 != 0,
        no_activate: ex_style & WS_EX_NOACTIVATE.0 != 0,
        shell: hwnd == shell || apps::is_shell_class(&class),
    };
    traits.is_listed().then_some((pid, class))
}

/// Ends `process` if it still runs.
fn end_process(process: ProcessId) -> Result<(), EndError> {
    let access = PROCESS_TERMINATE | PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION;
    let handle = match Process::open_with(process.pid, access) {
        Ok(handle) => handle,
        // No process has this number any more.
        Err(err) if err.code() == ERROR_INVALID_PARAMETER.to_hresult() => return Ok(()),
        Err(err) => return Err(EndError::Refused(err)),
    };
    // From here on the open handle keeps the number from being used again.
    if handle.started() != Some(process.started) {
        return Ok(());
    }
    if handle.is_critical() {
        return Err(EndError::NotEndable);
    }
    // SAFETY: the handle is open with the right to end the process.
    unsafe { TerminateProcess(handle.0, 1) }.or_else(|err| {
        // A process that ended by itself meanwhile refuses too.
        // SAFETY: the handle is open with the right to wait, and this
        // returns at once.
        if unsafe { WaitForSingleObject(handle.0, 0) } == WAIT_OBJECT_0 {
            Ok(())
        } else {
            Err(EndError::Refused(err))
        }
    })
}

/// The window's extended style bits, or none of them if it is gone.
fn ex_style(hwnd: HWND) -> u32 {
    // The bits are what they are; reinterpret them as unsigned.
    // SAFETY: a plain query that returns 0 for a window that is gone.
    unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) }.cast_unsigned()
}

/// The window in front, if any.
#[must_use]
pub fn foreground_window() -> Option<WindowId> {
    // SAFETY: plain query without arguments.
    let hwnd = unsafe { GetForegroundWindow() };
    (!hwnd.is_invalid()).then(|| window_id(hwnd))
}

/// Carries out `action` on `window`.
///
/// Bringing a window to the front only works right after the user clicked
/// the island, since Windows lets the app that received the last input
/// change the foreground window. Minimize and close are posted like the
/// window's own title bar buttons, so the app handles them as usual (it
/// may ask to save, or refuse).
///
/// # Errors
///
/// Returns an error if the window is gone, or Windows or the app refused.
pub fn perform(window: WindowId, action: WindowAction) -> Result<(), WindowActionError> {
    let hwnd = to_hwnd(window);
    // SAFETY: `IsWindow` accepts any value and only reports whether it is
    // a window right now.
    if !unsafe { IsWindow(Some(hwnd)) }.as_bool() {
        return Err(WindowActionError::Gone);
    }
    match action {
        WindowAction::Activate => activate(hwnd),
        WindowAction::Minimize => system_command(hwnd, SC_MINIMIZE),
        WindowAction::Close => system_command(hwnd, SC_CLOSE),
    }
}

/// Gives the front, which Islet has, back to `window`. If that window was
/// closed or hid in the meantime, such as into the tray, the next window
/// gets it, or the desktop if there is none, as when Windows itself loses
/// the window in front. Otherwise the keys would go to a window nobody can
/// see.
///
/// # Errors
///
/// Returns an error if Windows refused.
pub fn give_front_back(window: WindowId) -> Result<(), WindowActionError> {
    let hwnd = to_hwnd(window);
    if can_be_seen(hwnd) {
        return activate(hwnd);
    }
    // SAFETY: plain queries without arguments.
    let (shell, own_process) = unsafe { (GetShellWindow(), GetCurrentProcessId()) };
    let windows: Vec<HWND> = top_level_windows()
        .into_iter()
        .filter(|&hwnd| can_have_front(hwnd, shell, own_process))
        .collect();
    // Windows kept on top, such as a small video, come first whatever was
    // used last, so they only get the keys if there is nothing else.
    let next = windows
        .iter()
        .find(|&&hwnd| ex_style(hwnd) & WS_EX_TOPMOST.0 == 0)
        .or(windows.first());
    activate(next.copied().unwrap_or(shell))
}

/// Whether the keys can go to `hwnd` once the window in front is lost: the
/// taskbar would list it, it is not minimized, and it takes the keyboard.
/// The taskbar also lists windows that do not, if they ask it to.
fn can_have_front(hwnd: HWND, shell: HWND, own_process: u32) -> bool {
    // SAFETY: a plain query; a destroyed window is not minimized.
    !unsafe { IsIconic(hwnd) }.as_bool()
        && ex_style(hwnd) & WS_EX_NOACTIVATE.0 == 0
        && listed(hwnd, shell, own_process).is_some()
}

/// Whether `hwnd` is still a window, and one that is shown. A minimized
/// window counts, since it can be restored.
fn can_be_seen(hwnd: HWND) -> bool {
    // SAFETY: a plain query that accepts any value, and is false for a
    // window that is gone.
    unsafe { IsWindowVisible(hwnd) }.as_bool() && !is_cloaked(hwnd)
}

fn activate(hwnd: HWND) -> Result<(), WindowActionError> {
    // SAFETY: `hwnd` is a window (checked by the caller); these calls fail
    // harmlessly if it was destroyed since. `ShowWindowAsync` never waits
    // for a hung app.
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindowAsync(hwnd, SW_RESTORE);
        }
        if SetForegroundWindow(hwnd).as_bool() {
            return Ok(());
        }
        // The input that allows a switch can land in the web view's own
        // process rather than Islet's. Fall back to the documented call
        // Alt+Tab uses, which switches like a user's choice would.
        SwitchToThisWindow(hwnd, true);
        if GetForegroundWindow() == hwnd {
            Ok(())
        } else {
            Err(WindowActionError::NotActivated)
        }
    }
}

fn system_command(hwnd: HWND, command: u32) -> Result<(), WindowActionError> {
    // SAFETY: posting a standard system command; the target handles it on
    // its own thread, and a stale handle makes the call fail.
    unsafe {
        PostMessageW(
            Some(hwnd),
            WM_SYSCOMMAND,
            WPARAM(command as usize),
            LPARAM(0),
        )
    }
    .map_err(WindowActionError::Refused)
}

/// Errors from starting an app.
#[derive(Debug, thiserror::Error)]
pub enum LaunchError {
    #[error("the app has nothing to start it from")]
    NoTarget,
    #[error("windows could not start the app")]
    Failed(#[source] windows::core::Error),
}

impl From<&Pin> for AppSource {
    fn from(pin: &Pin) -> Self {
        Self {
            aumid: pin.aumid.clone(),
            path: pin.path.clone(),
        }
    }
}

/// Starts the app, the way Start or a taskbar pin would: through its entry
/// in the shell's Apps folder when it has one, which is the only way to
/// start a store app, or else its executable, in its own folder.
///
/// Must be called on a thread with COM initialized. Like `activate`, the
/// new window only comes to the front if this runs right after the user's
/// click.
///
/// # Errors
///
/// Returns an error if the app has neither an Apps folder entry nor a
/// path, or the shell could not start it.
pub fn launch(source: &AppSource) -> Result<(), LaunchError> {
    if let Some(aumid) = source.aumid.as_deref()
        && apps_folder_item(aumid).is_some()
    {
        return shell_open(&format!("shell:AppsFolder\\{aumid}"), None);
    }
    let path = source.path.as_deref().ok_or(LaunchError::NoTarget)?;
    let folder = std::path::Path::new(path)
        .parent()
        .map(|dir| dir.to_string_lossy().into_owned());
    shell_open(path, folder.as_deref())
}

/// Opens a file, program or address, as a double click would.
///
/// Must be called on a thread with COM initialized.
pub(crate) fn shell_open(target: &str, folder: Option<&str>) -> Result<(), LaunchError> {
    let target = HSTRING::from(target);
    let folder = folder.map(HSTRING::from);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: u32::try_from(size_of::<SHELLEXECUTEINFOW>()).unwrap_or_default(),
        // No error dialogs: the island never takes focus, so failures are
        // logged instead.
        fMask: SEE_MASK_FLAG_NO_UI,
        lpVerb: w!("open"),
        lpFile: PCWSTR(target.as_ptr()),
        lpDirectory: folder
            .as_ref()
            .map_or(PCWSTR::null(), |folder| PCWSTR(folder.as_ptr())),
        nShow: SW_SHOWNORMAL.0,
        ..SHELLEXECUTEINFOW::default()
    };
    // SAFETY: `info` is sized as declared, and the strings it points to
    // live until the call returns.
    unsafe {
        // The click that allows a switch can land in the web view's own
        // process. Let the new app's first window come to the front
        // anyway, as long as Islet itself may.
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        ShellExecuteExW(&raw mut info)
    }
    .map_err(LaunchError::Failed)
}

/// Opens a file with the app the user has for it.
///
/// Must be called on a thread with COM initialized, right after the
/// user's click.
///
/// # Errors
///
/// Returns an error if the shell could not open it.
pub fn open_file(path: &str) -> Result<(), LaunchError> {
    shell_open(path, None)
}

/// The most files [`recent_files`] lists.
const MAX_RECENT: u32 = 6;

/// The files the user opened lately in the app called `aumid`, as its
/// jump list on the taskbar shows them. Files that are gone are left out.
///
/// Must be called on a thread with COM initialized.
#[must_use]
pub fn recent_files(aumid: &str) -> Vec<RecentFile> {
    let read = || -> windows::core::Result<Vec<RecentFile>> {
        // SAFETY: plain COM calls on live objects, with a string that
        // outlives the call. The path handed out is freed here.
        unsafe {
            let lists: IApplicationDocumentLists =
                CoCreateInstance(&ApplicationDocumentLists, None, CLSCTX_INPROC_SERVER)?;
            lists.SetAppID(&HSTRING::from(aumid))?;
            let items: IObjectArray = lists.GetList(ADLT_RECENT, MAX_RECENT)?;
            let mut files = Vec::new();
            for index in 0..items.GetCount()? {
                let Ok(item) = items.GetAt::<IShellItem>(index) else {
                    continue;
                };
                let Ok(path) = item.GetDisplayName(SIGDN_FILESYSPATH) else {
                    continue;
                };
                let text = path.to_string();
                CoTaskMemFree(Some(path.0.cast_const().cast()));
                if let (Ok(path), Some(name)) = (text, display_name(&item))
                    && std::path::Path::new(&path).exists()
                {
                    files.push(RecentFile { name, path });
                }
            }
            Ok(files)
        }
    };
    read().unwrap_or_else(|err| {
        tracing::debug!(error = %err, aumid, "no recent files");
        Vec::new()
    })
}

/// The app's icon at `size` pixels, or `None` if the shell has none.
///
/// Must be called on a thread with COM initialized.
#[must_use]
pub fn app_icon(source: &AppSource, size: u32) -> Option<IconPixels> {
    let from_aumid = source.aumid.as_deref().and_then(apps_folder_item);
    let from_path = || source.path.as_deref().and_then(file_item);
    from_aumid
        .and_then(|item| item_icon(&item, size))
        .or_else(|| from_path().and_then(|item| item_icon(&item, size)))
}

fn item_icon(item: &IShellItem, size: u32) -> Option<IconPixels> {
    let factory: IShellItemImageFactory = item.cast().ok()?;
    let edge = i32::try_from(size).ok()?;
    // SAFETY: `factory` is a live shell object; the bitmap it returns is
    // ours to delete.
    let bitmap = unsafe { factory.GetImage(SIZE { cx: edge, cy: edge }, SIIGBF_ICONONLY) }.ok()?;
    let pixels = bitmap_pixels(bitmap);
    // SAFETY: the bitmap is not selected into any device context.
    unsafe {
        let _ = DeleteObject(HGDIOBJ(bitmap.0));
    }
    pixels.filter(|icon| !icon.is_blank())
}

fn bitmap_pixels(bitmap: HBITMAP) -> Option<IconPixels> {
    let mut info = BITMAP::default();
    let size = i32::try_from(size_of::<BITMAP>()).ok()?;
    // SAFETY: `info` is a `BITMAP` of the size passed.
    let read = unsafe { GetObjectW(HGDIOBJ(bitmap.0), size, Some((&raw mut info).cast())) };
    if read == 0 {
        return None;
    }
    let width = u32::try_from(info.bmWidth).ok()?;
    let height = info.bmHeight.unsigned_abs();
    let mut bgra = vec![0u8; usize::try_from(width * height * 4).ok()?];

    let mut header = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: u32::try_from(size_of::<BITMAPINFOHEADER>()).ok()?,
            biWidth: info.bmWidth,
            // Negative for rows from the top down.
            biHeight: -i32::try_from(height).ok()?,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..BITMAPINFOHEADER::default()
        },
        ..BITMAPINFO::default()
    };
    // SAFETY: the screen DC is released below; `bgra` holds exactly
    // `height` rows of 32-bit pixels as `header` describes.
    let lines = unsafe {
        let dc = GetDC(None);
        let lines = GetDIBits(
            dc,
            bitmap,
            0,
            height,
            Some(bgra.as_mut_ptr().cast()),
            &raw mut header,
            DIB_RGB_COLORS,
        );
        ReleaseDC(None, dc);
        lines
    };
    if u32::try_from(lines).ok()? != height {
        return None;
    }
    IconPixels::from_bgra(width, height, &bgra)
}

/// The app's display name, such as "Notepad".
fn app_name(source: &AppSource) -> String {
    if let Some(aumid) = &source.aumid
        && let Some(name) = apps_folder_item(aumid).and_then(|item| display_name(&item))
        && !name.eq_ignore_ascii_case(aumid)
    {
        return name;
    }
    if let Some(path) = &source.path {
        if let Some(name) = file_description(path) {
            return name;
        }
        if let Some(stem) = std::path::Path::new(path).file_stem() {
            return stem.to_string_lossy().into_owned();
        }
    }
    source.aumid.clone().unwrap_or_default()
}

/// The app's entry in the shell's Apps folder, where Start lists it.
fn apps_folder_item(aumid: &str) -> Option<IShellItem> {
    // SAFETY: the folder id is a valid static GUID and the name a valid
    // wide string for the duration of the call.
    unsafe {
        SHCreateItemInKnownFolder(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, &HSTRING::from(aumid))
    }
    .ok()
}

fn file_item(path: &str) -> Option<IShellItem> {
    // SAFETY: the path is a valid wide string for the duration of the call.
    unsafe { SHCreateItemFromParsingName(&HSTRING::from(path), None) }.ok()
}

/// The item's name as the shell shows it, or `None` if it is blank.
pub(crate) fn display_name(item: &IShellItem) -> Option<String> {
    // SAFETY: the returned string is ours to free with `CoTaskMemFree`.
    unsafe {
        let name = item.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?;
        let text = name.to_string().ok();
        CoTaskMemFree(Some(name.0.cast_const().cast()));
        text.filter(|text| !text.trim().is_empty())
    }
}

/// The "File description" from the executable's version resource, which
/// is the name Task Manager shows.
fn file_description(path: &str) -> Option<String> {
    let path = HSTRING::from(path);
    // SAFETY: `path` is a valid wide string; `data` is sized as the first
    // call reports and outlives every pointer `VerQueryValueW` returns
    // into it.
    unsafe {
        let size = GetFileVersionInfoSizeW(&path, None);
        if size == 0 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        GetFileVersionInfoW(&path, None, size, data.as_mut_ptr().cast()).ok()?;

        let mut languages = vec![(0x0409_u16, 0x04B0_u16), (0x0409, 0x04E4)];
        let mut ptr: *mut c_void = std::ptr::null_mut();
        let mut len = 0u32;
        if VerQueryValueW(
            data.as_ptr().cast(),
            &HSTRING::from("\\VarFileInfo\\Translation"),
            &raw mut ptr,
            &raw mut len,
        )
        .as_bool()
            && len >= 4
        {
            let pairs = std::slice::from_raw_parts(ptr.cast::<u16>(), (len / 2) as usize);
            let found = pairs
                .as_chunks::<2>()
                .0
                .iter()
                .map(|&[language, codepage]| (language, codepage));
            languages.splice(0..0, found);
        }

        for (language, codepage) in languages {
            let query = format!("\\StringFileInfo\\{language:04x}{codepage:04x}\\FileDescription");
            let mut ptr: *mut c_void = std::ptr::null_mut();
            let mut len = 0u32;
            if VerQueryValueW(
                data.as_ptr().cast(),
                &HSTRING::from(query),
                &raw mut ptr,
                &raw mut len,
            )
            .as_bool()
                && len > 0
            {
                let text = PCWSTR(ptr.cast()).to_string().ok()?;
                let text = text.trim();
                if !text.is_empty() {
                    return Some(text.to_owned());
                }
            }
        }
        None
    }
}

/// An open process handle.
struct Process(HANDLE);

impl Process {
    /// Opens the process with only the rights to ask about it, which work
    /// for most processes, including elevated ones.
    fn open(pid: u32) -> Option<Self> {
        Self::open_with(pid, PROCESS_QUERY_LIMITED_INFORMATION).ok()
    }

    fn open_with(pid: u32, access: PROCESS_ACCESS_RIGHTS) -> windows::core::Result<Self> {
        // SAFETY: a plain call; the handle is closed when dropped.
        unsafe { OpenProcess(access, false, pid) }.map(Self)
    }

    /// When the process started, in the system's own units.
    fn started(&self) -> Option<u64> {
        let mut started = FILETIME::default();
        let (mut exited, mut kernel, mut user) = Default::default();
        // SAFETY: every value outlives the call.
        unsafe {
            GetProcessTimes(
                self.0,
                &raw mut started,
                &raw mut exited,
                &raw mut kernel,
                &raw mut user,
            )
        }
        .ok()?;
        Some(u64::from(started.dwHighDateTime) << 32 | u64::from(started.dwLowDateTime))
    }

    /// Whether Windows itself stops if this process ends, or that cannot
    /// be told.
    fn is_critical(&self) -> bool {
        let mut critical = BOOL::default();
        // SAFETY: `critical` outlives the call.
        unsafe { IsProcessCritical(self.0, &raw mut critical) }.is_err() || critical.as_bool()
    }

    /// The AppUserModelID of a packaged app, or `None` for other apps.
    fn aumid(&self) -> Option<String> {
        let mut len = 0u32;
        // SAFETY: the first call only reports the length needed; the
        // second fills a buffer of exactly that length.
        unsafe {
            if GetApplicationUserModelId(self.0, &raw mut len, None) != ERROR_INSUFFICIENT_BUFFER {
                return None;
            }
            let mut buffer = vec![0u16; len as usize];
            if GetApplicationUserModelId(self.0, &raw mut len, Some(PWSTR(buffer.as_mut_ptr())))
                != ERROR_SUCCESS
            {
                return None;
            }
            from_wide(&buffer)
        }
    }

    fn image_path(&self) -> Option<String> {
        let mut buffer = vec![0u16; 1024];
        let mut len = u32::try_from(buffer.len()).ok()?;
        // SAFETY: `len` holds the buffer's length and receives the length
        // written.
        unsafe {
            QueryFullProcessImageNameW(
                self.0,
                PROCESS_NAME_WIN32,
                PWSTR(buffer.as_mut_ptr()),
                &raw mut len,
            )
        }
        .ok()?;
        from_wide(&buffer[..len as usize])
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        // SAFETY: the handle came from `OpenProcess` and is closed once.
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// The AppUserModelID set on the window itself, which store app frames
/// and some desktop apps carry.
fn window_aumid(hwnd: HWND) -> Option<String> {
    // SAFETY: the property store is a live shell object; the value is
    // cleared and the string freed before returning.
    unsafe {
        let store: IPropertyStore = SHGetPropertyStoreForWindow(hwnd).ok()?;
        let mut value = store.GetValue(&PKEY_AppUserModel_ID).ok()?;
        let text = PropVariantToStringAlloc(&raw const value);
        let _ = PropVariantClear(&raw mut value);
        let text = text.ok()?;
        let aumid = text.to_string().ok();
        CoTaskMemFree(Some(text.0.cast_const().cast()));
        aumid.filter(|aumid| !aumid.trim().is_empty())
    }
}

struct HostSearch {
    frame_process: u32,
    found: Option<u32>,
}

/// The process of the store app inside `frame`, if it is attached.
fn hosted_app_process(frame: HWND, frame_process: u32) -> Option<u32> {
    let mut search = HostSearch {
        frame_process,
        found: None,
    };
    // SAFETY: `find_core_window` only writes to `search`, which outlives
    // the call.
    unsafe {
        let _ = EnumChildWindows(
            Some(frame),
            Some(find_core_window),
            LPARAM(&raw mut search as isize),
        );
    }
    search.found
}

unsafe extern "system" fn find_core_window(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: `lparam` points to the `HostSearch` in `hosted_app_process`.
    let search = unsafe { &mut *(lparam.0 as *mut HostSearch) };
    if class_name(hwnd) == CORE_WINDOW_CLASS {
        let mut pid = 0;
        // SAFETY: `hwnd` came from the system; `pid` outlives the call.
        unsafe { GetWindowThreadProcessId(hwnd, Some(&raw mut pid)) };
        if pid != 0 && pid != search.frame_process {
            search.found = Some(pid);
            return false.into();
        }
    }
    true.into()
}

unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: `lparam` points to the vector in `WindowLister::list`.
    let handles = unsafe { &mut *(lparam.0 as *mut Vec<HWND>) };
    handles.push(hwnd);
    true.into()
}

fn is_cloaked(hwnd: HWND) -> bool {
    let mut cloaked = 0u32;
    // SAFETY: `cloaked` is a `u32` of the size passed.
    unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            (&raw mut cloaked).cast(),
            u32::try_from(size_of::<u32>()).unwrap_or(4),
        )
    }
    .is_ok_and(|()| cloaked != 0)
}

fn class_name(hwnd: HWND) -> String {
    let mut buffer = [0u16; 128];
    // SAFETY: a stale handle makes the call fail and return 0.
    let len = unsafe { GetClassNameW(hwnd, &mut buffer) };
    String::from_utf16_lossy(&buffer[..usize::try_from(len).unwrap_or(0)])
}

fn window_title(hwnd: HWND) -> String {
    // For windows of other processes these read the title the system keeps,
    // without sending a message, so a hung app cannot block them.
    // SAFETY: a stale handle makes the calls fail and return 0.
    let len = unsafe { GetWindowTextLengthW(hwnd) };
    let len = usize::try_from(len).unwrap_or(0).min(MAX_TITLE);
    if len == 0 {
        return String::new();
    }
    let mut buffer = vec![0u16; len + 1];
    // SAFETY: as above.
    let copied = unsafe { GetWindowTextW(hwnd, &mut buffer) };
    String::from_utf16_lossy(&buffer[..usize::try_from(copied).unwrap_or(0)])
}

fn from_wide(buffer: &[u16]) -> Option<String> {
    let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    let text = String::from_utf16_lossy(&buffer[..end]);
    (!text.trim().is_empty()).then_some(text)
}

/// The id of a window. Handles only use their low 32 bits, sign-extended.
fn window_id(hwnd: HWND) -> WindowId {
    WindowId(hwnd.0 as isize as i64)
}

pub(crate) fn to_hwnd(window: WindowId) -> HWND {
    HWND(window.0 as isize as *mut c_void)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, SW_HIDE, SW_SHOWNOACTIVATE, SetWindowLongW, ShowWindow,
        WINDOW_EX_STYLE, WS_POPUP,
    };

    /// No process has this id, so windows of the tests count too.
    const NO_PROCESS: u32 = 0;

    /// An empty window of this thread, not shown yet.
    fn window(style: WINDOW_EX_STYLE) -> HWND {
        // SAFETY: a window with a system class and no parent or data.
        unsafe {
            CreateWindowExW(
                style,
                w!("STATIC"),
                w!("Front"),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                None,
                None,
            )
        }
        .unwrap()
    }

    /// A process of our own that waits until it is ended.
    fn waiting() -> std::process::Child {
        std::process::Command::new("ping.exe")
            .args(["-n", "60", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .expect("ping starts")
    }

    fn id_of(child: &std::process::Child) -> ProcessId {
        let pid = child.id();
        let started = Process::open(pid).and_then(|p| p.started());
        ProcessId {
            pid,
            started: started.expect("start time"),
        }
    }

    #[test]
    fn ends_a_process_once() {
        let mut child = waiting();
        let process = id_of(&child);
        end_process(process).expect("ended");
        assert_eq!(child.wait().expect("exit").code(), Some(1));
        end_process(process).expect("already gone");
    }

    #[test]
    fn leaves_a_later_process_with_the_same_number_alone() {
        let mut child = waiting();
        let process = id_of(&child);
        let earlier = ProcessId {
            started: process.started - 1,
            ..process
        };
        end_process(earlier).expect("the earlier one is gone");
        assert!(child.try_wait().expect("status").is_none(), "still running");
        child.kill().expect("killed");
        child.wait().expect("exit");
    }

    #[test]
    fn ends_nothing_if_one_window_must_keep_its_process() {
        let mut child = waiting();
        let mut lister = WindowLister::new();
        for (hwnd, process) in [(1, Some(id_of(&child))), (2, None)] {
            let identity = Identity {
                key: AppKey::from_path(r"C:\a.exe").expect("key"),
                source: AppSource::default(),
                process,
            };
            lister.identities.insert(hwnd, identity);
        }
        let both = [WindowId(1), WindowId(2)];
        assert!(matches!(lister.end(&both), Err(EndError::NotEndable)));
        assert!(child.try_wait().expect("status").is_none(), "still running");
        lister.end(&both[..1]).expect("ended");
        child.wait().expect("exit");
    }

    #[test]
    fn a_hidden_or_closed_window_does_not_get_the_front_back() {
        let hwnd = window(WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW);
        assert!(!can_be_seen(hwnd), "not shown yet");
        // SAFETY: the window belongs to this thread, here and below.
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        assert!(can_be_seen(hwnd));
        // SAFETY: as above.
        let _ = unsafe { ShowWindow(hwnd, SW_HIDE) };
        assert!(!can_be_seen(hwnd), "hidden");
        // SAFETY: as above.
        unsafe { DestroyWindow(hwnd) }.unwrap();
        assert!(!can_be_seen(hwnd), "closed");
    }

    #[test]
    fn a_listed_window_that_takes_no_keys_does_not_get_the_front() {
        // Such as the island of another Islet.
        let hwnd = window(WS_EX_NOACTIVATE | WS_EX_APPWINDOW);
        // SAFETY: the window belongs to this thread, here and below.
        let _ = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        assert!(listed(hwnd, HWND::default(), NO_PROCESS).is_some());
        assert!(!can_have_front(hwnd, HWND::default(), NO_PROCESS));
        // SAFETY: as above.
        unsafe { SetWindowLongW(hwnd, GWL_EXSTYLE, WS_EX_APPWINDOW.0.cast_signed()) };
        assert!(can_have_front(hwnd, HWND::default(), NO_PROCESS));
        // SAFETY: as above.
        unsafe { DestroyWindow(hwnd) }.unwrap();
        assert!(!can_have_front(hwnd, HWND::default(), NO_PROCESS));
    }
}
