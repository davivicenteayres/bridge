#![cfg(windows)]

use std::env;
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
const ASKED: &str = "BRIDGE_TEST_CONSOLE_OF";
const ANSWER: &str = "ANSWER ";

#[derive(Debug, PartialEq, Eq)]
enum Found {
    Window(isize),
    NoWindow,
    Refused(Option<i32>, String),
}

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

#[test]
fn answers_for_a_test_that_asks_from_a_process_without_a_console() {
    let Ok(asked) = env::var(ASKED) else {
        return;
    };
    let line = match asked.parse::<u32>().map(console_window_of) {
        Ok(Ok(Some(window))) => format!("window {window}"),
        Ok(Ok(None)) => "none".to_owned(),
        Ok(Err(error)) => format!("error {:?} {error}", error.raw_os_error()),
        Err(error) => format!("error None {error}"),
    };
    println!("{ANSWER}{line}");
}

fn ask_without_a_console(process_id: u32) -> io::Result<Found> {
    let output = Command::new(env::current_exe()?)
        .args([
            "answers_for_a_test_that_asks_from_a_process_without_a_console",
            "--exact",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(ASKED, process_id.to_string())
        .creation_flags(DETACHED_PROCESS)
        .stdin(Stdio::null())
        .output()?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let line = stdout
        .lines()
        .find_map(|line| line.split_once(ANSWER).map(|(_, answer)| answer))
        .ok_or_else(|| {
            io::Error::other(format!("o processo sem console não respondeu: {stdout}"))
        })?;
    let mut words = line.splitn(3, ' ');
    Ok(match (words.next(), words.next(), words.next()) {
        (Some("window"), Some(number), None) => Found::Window(
            number
                .parse()
                .map_err(|_| io::Error::other(format!("janela torta: {line}")))?,
        ),
        (Some("none"), None, None) => Found::NoWindow,
        (Some("error"), Some(code), rest) => Found::Refused(
            code.strip_prefix("Some(")
                .and_then(|code| code.strip_suffix(')'))
                .and_then(|code| code.parse().ok()),
            rest.unwrap_or_default().to_owned(),
        ),
        _ => return Err(io::Error::other(format!("resposta torta: {line}"))),
    })
}

fn window_of(process_id: u32) -> io::Result<Found> {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let found = ask_without_a_console(process_id)?;
        if matches!(found, Found::Window(_)) || Instant::now() > deadline {
            return Ok(found);
        }
        sleep(Duration::from_millis(300));
    }
}

#[test]
fn a_console_with_a_window_gives_its_window_and_the_window_comes_back_from_the_taskbar()
-> io::Result<()> {
    let cmd = start(CREATE_NEW_CONSOLE)?;
    let found = window_of(cmd.0.id())?;
    let Found::Window(window) = found else {
        return Err(io::Error::other(format!(
            "o cmd com janela devia dar a janela, e deu {found:?}"
        )));
    };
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
    assert!(matches!(first, Found::Window(_)), "{first:?}");
    assert_eq!(ask_without_a_console(cmd.0.id())?, first);
    Ok(())
}

#[test]
fn a_process_without_a_console_has_no_window() -> io::Result<()> {
    let cmd = start(DETACHED_PROCESS)?;
    sleep(Duration::from_millis(300));
    let found = ask_without_a_console(cmd.0.id())?;
    assert!(
        matches!(found, Found::Refused(Some(5 | 6), _) | Found::NoWindow),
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
