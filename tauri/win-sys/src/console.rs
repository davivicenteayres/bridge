use std::io;
use std::sync::{Mutex, PoisonError};

use windows_sys::Win32::Foundation::{HANDLE, HWND};
use windows_sys::Win32::System::Console::{
    AttachConsole, FreeConsole, GetConsoleWindow, GetStdHandle, STD_ERROR_HANDLE, STD_HANDLE,
    STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, SetStdHandle,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GW_OWNER, GetWindow, IsIconic, IsWindow, SW_RESTORE, SetForegroundWindow, ShowWindow,
};

static ONE_CONSOLE_AT_A_TIME: Mutex<()> = Mutex::new(());

const STANDARD: [STD_HANDLE; 3] = [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE];

struct StandardHandles([HANDLE; 3]);

impl StandardHandles {
    fn keep() -> Self {
        Self(STANDARD.map(|which| {
            // SAFETY: GetStdHandle takes a constant and only reads this process's handle table.
            unsafe { GetStdHandle(which) }
        }))
    }

    fn restore(&self) {
        for (which, handle) in STANDARD.into_iter().zip(self.0) {
            // SAFETY: `handle` is what GetStdHandle gave for this same slot before the console changed, so the slot gets its old value back.
            unsafe { SetStdHandle(which, handle) };
        }
    }
}

pub fn console_window_of(process_id: u32) -> io::Result<Option<isize>> {
    if process_id == 0 || process_id == u32::MAX {
        return Err(io::Error::from(io::ErrorKind::InvalidInput));
    }
    let _alone = ONE_CONSOLE_AT_A_TIME
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let kept = StandardHandles::keep();
    // SAFETY: GetConsoleWindow takes no arguments.
    let before = unsafe { GetConsoleWindow() };
    // SAFETY: FreeConsole takes no arguments; leaving our own console, if any, lets AttachConsole join the other one.
    let freed = unsafe { FreeConsole() };
    let free_error = io::Error::last_os_error();
    // SAFETY: GetConsoleWindow takes no arguments.
    let after = unsafe { GetConsoleWindow() };
    // SAFETY: AttachConsole takes a process id by value and fails cleanly if the process is gone, has no console or is out of reach.
    let attached = unsafe { AttachConsole(process_id) };
    if attached == 0 {
        let error = io::Error::last_os_error();
        kept.restore();
        return Err(io::Error::other(format!(
            "DIAG attach={error:?} before={before:?} freed={freed} free_error={free_error:?} after={after:?}"
        )));
    }
    // SAFETY: GetConsoleWindow takes no arguments and returns the window of the console this process just attached to, or null.
    let console = unsafe { GetConsoleWindow() };
    let window = if console.is_null() {
        None
    } else {
        // SAFETY: `console` came from GetConsoleWindow, and GetWindow only reads which window owns it.
        let owner = unsafe { GetWindow(console, GW_OWNER) };
        let shown = if owner.is_null() { console } else { owner };
        Some(shown as isize)
    };
    // SAFETY: FreeConsole takes no arguments; it leaves the console this function attached to.
    unsafe { FreeConsole() };
    kept.restore();
    Ok(window)
}

pub fn bring_to_front(window: isize) -> io::Result<bool> {
    let window = window as HWND;
    // SAFETY: IsWindow accepts any value and only says whether it names a live window.
    if unsafe { IsWindow(window) } == 0 {
        return Err(io::Error::from(io::ErrorKind::NotFound));
    }
    // SAFETY: `window` names a live window (checked above), and IsIconic only reads its state.
    if unsafe { IsIconic(window) } != 0 {
        // SAFETY: `window` names a live window; SW_RESTORE puts a minimized window back where it was.
        unsafe { ShowWindow(window, SW_RESTORE) };
    }
    // SAFETY: `window` names a live window; Windows decides whether this process may move the focus and says so in the result.
    Ok(unsafe { SetForegroundWindow(window) } != 0)
}
