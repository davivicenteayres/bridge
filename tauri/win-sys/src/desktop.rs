use std::io;
use std::mem::size_of;
use std::ptr;

use windows_sys::Win32::Foundation::{
    CloseHandle, FILETIME, HANDLE, HWND, INVALID_HANDLE_VALUE, LPARAM,
};
use windows_sys::Win32::System::Console::{AttachConsole, FreeConsole, GetConsoleWindow};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GetClassNameW, GetWindow, GetWindowThreadProcessId, IsIconic, IsWindow,
    IsWindowVisible, SW_RESTORE, SetForegroundWindow, ShowWindow,
};
use windows_sys::core::BOOL;

const CLASS_ROOM: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopProcess {
    pub id: u32,
    pub parent: u32,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopWindow {
    pub handle: isize,
    pub process_id: u32,
    pub class: String,
    pub visible: bool,
    pub owner: isize,
}

struct Owned(HANDLE);

impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: `self.0` is a handle this module opened and nothing else closes, so it is closed once.
        unsafe { CloseHandle(self.0) };
    }
}

fn text_of(wide: &[u16]) -> String {
    let end = wide
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(wide.len());
    String::from_utf16_lossy(wide.get(..end).unwrap_or_default())
}

pub fn processes() -> io::Result<Vec<DesktopProcess>> {
    // SAFETY: CreateToolhelp32Snapshot takes two plain values and returns a new handle or INVALID_HANDLE_VALUE.
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot == INVALID_HANDLE_VALUE || snapshot.is_null() {
        return Err(io::Error::last_os_error());
    }
    let snapshot = Owned(snapshot);
    let mut entry = PROCESSENTRY32W {
        dwSize: u32::try_from(size_of::<PROCESSENTRY32W>()).map_err(io::Error::other)?,
        ..PROCESSENTRY32W::default()
    };
    let mut found = Vec::new();
    // SAFETY: `snapshot` is a live process snapshot and `entry` is a PROCESSENTRY32W on this frame with dwSize set, as the call asks.
    let mut more = unsafe { Process32FirstW(snapshot.0, &mut entry) };
    while more != 0 {
        found.push(DesktopProcess {
            id: entry.th32ProcessID,
            parent: entry.th32ParentProcessID,
            name: text_of(&entry.szExeFile),
        });
        // SAFETY: the same snapshot and the same entry, with dwSize still set.
        more = unsafe { Process32NextW(snapshot.0, &mut entry) };
    }
    Ok(found)
}

pub fn process_started(process_id: u32) -> Option<u64> {
    if process_id == 0 {
        return None;
    }
    // SAFETY: OpenProcess takes plain values and returns null when the process is gone or out of reach.
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process_id) };
    if process.is_null() {
        return None;
    }
    let process = Owned(process);
    let mut created = FILETIME::default();
    let mut exited = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    // SAFETY: `process` is open with PROCESS_QUERY_LIMITED_INFORMATION, which GetProcessTimes needs, and the four FILETIMEs live on this frame.
    let read =
        unsafe { GetProcessTimes(process.0, &mut created, &mut exited, &mut kernel, &mut user) };
    (read != 0)
        .then(|| (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime))
}

extern "system" fn keep(window: HWND, found: LPARAM) -> BOOL {
    // SAFETY: `found` is the address of the Vec that top_windows lends to EnumWindows, alive and untouched by anything else until EnumWindows returns.
    let found = unsafe { &mut *(found as *mut Vec<HWND>) };
    found.push(window);
    1
}

fn describe(window: HWND) -> DesktopWindow {
    let mut process_id = 0_u32;
    // SAFETY: GetWindowThreadProcessId accepts any window value and writes the id into a u32 on this frame.
    unsafe { GetWindowThreadProcessId(window, &mut process_id) };
    let mut class = [0_u16; CLASS_ROOM];
    // SAFETY: the buffer holds CLASS_ROOM units and the call is told so, so it never writes past it.
    let length = unsafe { GetClassNameW(window, class.as_mut_ptr(), CLASS_ROOM as i32) };
    let length = usize::try_from(length).unwrap_or_default();
    // SAFETY: IsWindowVisible accepts any value and only reads the window's state.
    let visible = unsafe { IsWindowVisible(window) } != 0;
    // SAFETY: GetWindow accepts any value and only reads which window owns this one.
    let owner = unsafe { GetWindow(window, GW_OWNER) };
    DesktopWindow {
        handle: window as isize,
        process_id,
        class: text_of(class.get(..length).unwrap_or_default()),
        visible,
        owner: owner as isize,
    }
}

pub fn top_windows() -> io::Result<Vec<DesktopWindow>> {
    let mut handles: Vec<HWND> = Vec::new();
    let lent = ptr::addr_of_mut!(handles) as LPARAM;
    // SAFETY: `keep` only pushes into the Vec behind `lent`, which lives until after this call, and EnumWindows calls it on this thread before returning.
    let listed = unsafe { EnumWindows(Some(keep), lent) };
    if listed == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(handles.into_iter().map(describe).collect())
}

pub fn console_window_of(process_id: u32) -> Option<isize> {
    // SAFETY: FreeConsole takes nothing and only lets go of this process's own console, if it has one.
    unsafe { FreeConsole() };
    // SAFETY: AttachConsole takes a plain value and fails when the process is gone or has no console.
    if unsafe { AttachConsole(process_id) } == 0 {
        return None;
    }
    // SAFETY: GetConsoleWindow takes nothing and returns the window of the console this process is attached to, or null.
    let window = unsafe { GetConsoleWindow() };
    // SAFETY: as above, it only lets go of the console attached here.
    unsafe { FreeConsole() };
    (!window.is_null()).then_some(window as isize)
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
