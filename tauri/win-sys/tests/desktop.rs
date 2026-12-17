#![cfg(windows)]

use std::io;
use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use bridge_win_sys::{
    DesktopProcess, DesktopWindow, bring_to_front, process_started, processes, top_windows,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{IsIconic, SW_MINIMIZE, ShowWindow};

const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;

struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = Command::new("taskkill")
            .args(["/PID", &self.0.id().to_string(), "/T", "/F"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let _ = self.0.wait();
    }
}

fn console_with_a_child() -> io::Result<Running> {
    Command::new("cmd.exe")
        .args(["/d", "/c", "ping -n 60 127.0.0.1"])
        .creation_flags(CREATE_NEW_CONSOLE)
        .stdin(Stdio::null())
        .spawn()
        .map(Running)
}

fn waiting_for<T>(mut look: impl FnMut() -> io::Result<Option<T>>) -> io::Result<T> {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(found) = look()? {
            return Ok(found);
        }
        if Instant::now() > deadline {
            return Err(io::Error::other("não apareceu em 10 s"));
        }
        sleep(Duration::from_millis(100));
    }
}

fn child_of(parent: u32, name: &str) -> io::Result<Option<DesktopProcess>> {
    Ok(processes()?
        .into_iter()
        .find(|process| process.parent == parent && process.name.eq_ignore_ascii_case(name)))
}

fn console_window_of(shell: u32) -> io::Result<Option<DesktopWindow>> {
    let hosts: Vec<u32> = processes()?
        .into_iter()
        .filter(|process| {
            process.parent == shell && process.name.eq_ignore_ascii_case("conhost.exe")
        })
        .map(|process| process.id)
        .collect();
    Ok(top_windows()?.into_iter().find(|window| {
        window.class == "ConsoleWindowClass"
            && window.visible
            && (window.process_id == shell || hosts.contains(&window.process_id))
    }))
}

#[test]
fn the_process_list_has_the_shell_its_child_and_who_was_born_first() -> io::Result<()> {
    let shell = console_with_a_child()?;
    let shell_id = shell.0.id();
    let ping = waiting_for(|| child_of(shell_id, "PING.EXE"))?;
    let listed = processes()?;
    let me = listed
        .iter()
        .find(|process| process.id == std::process::id())
        .ok_or_else(|| io::Error::other("o processo do teste não está na lista"))?;
    assert!(me.name.ends_with(".exe"), "{me:?}");
    assert!(
        listed.iter().any(|process| {
            process.id == shell_id && process.name.eq_ignore_ascii_case("cmd.exe")
        })
    );
    let shell_born =
        process_started(shell_id).ok_or_else(|| io::Error::other("sem a hora do cmd"))?;
    let ping_born =
        process_started(ping.id).ok_or_else(|| io::Error::other("sem a hora do ping"))?;
    assert!(shell_born <= ping_born, "{shell_born} > {ping_born}");
    assert_eq!(process_started(0), None);
    Ok(())
}

#[test]
fn a_console_window_belongs_to_its_shell_or_its_conhost_and_comes_back_from_the_taskbar()
-> io::Result<()> {
    let shell = console_with_a_child()?;
    let shell_id = shell.0.id();
    let window = waiting_for(|| console_window_of(shell_id)).map_err(|_| {
        let listed = processes().unwrap_or_default();
        let near: Vec<&DesktopProcess> = listed
            .iter()
            .filter(|process| {
                process.id == shell_id
                    || process.parent == shell_id
                    || process.name.eq_ignore_ascii_case("conhost.exe")
            })
            .collect();
        let ids: Vec<u32> = near.iter().map(|process| process.id).collect();
        let windows: Vec<DesktopWindow> = top_windows()
            .unwrap_or_default()
            .into_iter()
            .filter(|window| {
                ids.contains(&window.process_id) || window.class == "ConsoleWindowClass"
            })
            .collect();
        io::Error::other(format!(
            "a janela do cmd {shell_id} não apareceu; processos: {near:?}; janelas: {windows:?}"
        ))
    })?;
    let handle = window.handle as windows_sys::Win32::Foundation::HWND;
    // SAFETY: `handle` names the cmd's live console window; SW_MINIMIZE only sends it to the taskbar.
    unsafe { ShowWindow(handle, SW_MINIMIZE) };
    // SAFETY: IsIconic accepts any value and only reads the window's state.
    assert_ne!(unsafe { IsIconic(handle) }, 0);
    assert!(bring_to_front(window.handle).is_ok());
    // SAFETY: IsIconic accepts any value and only reads the window's state.
    assert_eq!(unsafe { IsIconic(handle) }, 0);
    Ok(())
}

#[test]
fn every_top_window_has_a_handle_and_some_have_a_class_and_a_process() -> io::Result<()> {
    let windows = top_windows()?;
    assert!(!windows.is_empty());
    assert!(windows.iter().all(|window| window.handle != 0));
    assert!(
        windows
            .iter()
            .any(|window| window.process_id != 0 && !window.class.is_empty())
    );
    Ok(())
}

#[test]
fn a_window_that_is_not_there_is_not_found() {
    assert_eq!(
        bring_to_front(0).map_err(|error| error.kind()),
        Err(io::ErrorKind::NotFound)
    );
}
