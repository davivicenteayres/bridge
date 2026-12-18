#![cfg(windows)]

use std::io;
use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use bridge_win_sys::{
    DesktopProcess, bring_to_front, process_started, processes, top_windows, window_title,
};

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
    assert_eq!(window_title(0), None);
}

#[test]
fn some_top_window_has_a_title() -> io::Result<()> {
    let windows = top_windows()?;
    assert!(
        windows
            .iter()
            .any(|window| window_title(window.handle).is_some_and(|title| !title.is_empty()))
    );
    Ok(())
}
