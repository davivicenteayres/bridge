#![cfg(windows)]

use std::io;
use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use bridge_win_sys::{bring_to_front, console_window_of};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    IsIconic, IsWindowVisible, SW_MINIMIZE, ShowWindow,
};

const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
const DETACHED_PROCESS: u32 = 0x0000_0008;
const ERROR_INVALID_HANDLE: i32 = 6;

struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn start(flags: u32) -> io::Result<Running> {
    Command::new("cmd.exe")
        .args(["/d", "/k", "echo Bridge"])
        .creation_flags(flags)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(Running)
}

fn window_of(process_id: u32) -> io::Result<Option<isize>> {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let found = console_window_of(process_id);
        if matches!(found, Ok(Some(_))) || Instant::now() > deadline {
            return found;
        }
        sleep(Duration::from_millis(100));
    }
}

#[test]
fn a_console_with_a_window_gives_its_window_and_the_window_comes_back_from_the_taskbar()
-> io::Result<()> {
    let cmd = start(CREATE_NEW_CONSOLE)?;
    let window = window_of(cmd.0.id())?
        .ok_or_else(|| io::Error::other("o cmd com janela devia dar a janela"))?;
    let handle = window as windows_sys::Win32::Foundation::HWND;
    // SAFETY: IsWindowVisible accepts any value and only reads the window's state.
    assert_ne!(unsafe { IsWindowVisible(handle) }, 0);
    // SAFETY: `handle` names the cmd's live console window; SW_MINIMIZE only sends it to the taskbar.
    unsafe { ShowWindow(handle, SW_MINIMIZE) };
    // SAFETY: IsIconic accepts any value and only reads the window's state.
    assert_ne!(unsafe { IsIconic(handle) }, 0);
    assert!(bring_to_front(window).is_ok());
    // SAFETY: IsIconic accepts any value and only reads the window's state.
    assert_eq!(unsafe { IsIconic(handle) }, 0);
    Ok(())
}

#[test]
fn the_same_console_gives_the_same_window_every_time() -> io::Result<()> {
    let cmd = start(CREATE_NEW_CONSOLE)?;
    let first = window_of(cmd.0.id())?;
    assert!(first.is_some());
    assert_eq!(console_window_of(cmd.0.id())?, first);
    Ok(())
}

#[test]
fn a_process_without_a_console_is_refused() -> io::Result<()> {
    let cmd = start(DETACHED_PROCESS)?;
    sleep(Duration::from_millis(300));
    let found = console_window_of(cmd.0.id());
    assert_eq!(
        found.as_ref().map_err(io::Error::raw_os_error),
        Err(Some(ERROR_INVALID_HANDLE)),
        "{found:?}"
    );
    Ok(())
}

#[test]
fn ids_that_are_not_a_process_are_refused_before_asking_windows() {
    for id in [0, u32::MAX] {
        assert_eq!(
            console_window_of(id).map_err(|error| error.kind()),
            Err(io::ErrorKind::InvalidInput)
        );
    }
}

#[test]
fn a_window_that_is_not_there_is_not_found() {
    assert_eq!(
        bring_to_front(0).map_err(|error| error.kind()),
        Err(io::ErrorKind::NotFound)
    );
}
