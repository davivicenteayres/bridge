use std::sync::{Mutex, PoisonError};

use super::*;
use crate::sessions::State;

const OPEN: &str = "9e0f1a2b-0000-4000-8000-000000000002";
const BACKGROUND: &str = "4c86d518-0000-4000-8000-000000000001";
const CLAUDE: u32 = 4242;
const SHELL: u32 = 3100;
const CONHOST: u32 = 3101;
const TERMINAL: u32 = 2900;
const EXPLORER: u32 = 1800;
const BRIDGE: u32 = 2200;
const CONSOLE: isize = 0x0005_0a10;
const TERMINAL_WINDOW: isize = 0x0007_0c20;
const OTHER_TERMINAL_WINDOW: isize = 0x0007_0c40;

#[derive(Default)]
struct FakeDesktop {
    processes: Vec<Process>,
    windows: Vec<TopWindow>,
    started: Vec<(u32, u64)>,
    broken: bool,
    refused: bool,
    console: Option<isize>,
    seen: Mutex<Vec<isize>>,
    asked: Mutex<usize>,
}

impl Desktop for FakeDesktop {
    fn processes(&self) -> Result<Vec<Process>, String> {
        *self.asked.lock().unwrap_or_else(PoisonError::into_inner) += 1;
        if self.broken {
            return Err("o Windows não deu a lista".to_owned());
        }
        Ok(self.processes.clone())
    }

    fn windows(&self) -> Result<Vec<TopWindow>, String> {
        Ok(self.windows.clone())
    }

    fn started(&self, process_id: u32) -> Option<u64> {
        self.started
            .iter()
            .find(|(id, _)| *id == process_id)
            .map(|(_, at)| *at)
    }

    fn console_of(&self, _process_id: u32) -> Option<isize> {
        self.console
    }

    fn bring(&self, window: isize) -> Result<bool, String> {
        self.seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(window);
        Ok(!self.refused)
    }
}

impl FakeDesktop {
    fn seen(&self) -> Vec<isize> {
        self.seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn asked(&self) -> usize {
        *self.asked.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn with(mut self, id: u32, parent: u32, name: &str, started: u64) -> Self {
        self.processes.push(Process {
            id,
            parent,
            name: name.to_owned(),
        });
        self.started.push((id, started));
        self
    }

    fn showing(self, handle: isize, process_id: u32, class: &str) -> Self {
        self.window(handle, process_id, class, true, 0)
    }

    fn window(
        mut self,
        handle: isize,
        process_id: u32,
        class: &str,
        visible: bool,
        owner: isize,
    ) -> Self {
        self.windows.push(TopWindow {
            handle,
            process_id,
            class: class.to_owned(),
            visible,
            owner,
        });
        self
    }
}

fn classic_console() -> FakeDesktop {
    FakeDesktop::default()
        .with(EXPLORER, 900, "explorer.exe", 10)
        .with(SHELL, EXPLORER, "cmd.exe", 20)
        .with(CONHOST, SHELL, "conhost.exe", 21)
        .with(CLAUDE, SHELL, "claude.exe", 30)
        .showing(0x0001_0010, EXPLORER, "CabinetWClass")
}

fn windows_terminal() -> FakeDesktop {
    FakeDesktop::default()
        .with(EXPLORER, 900, "explorer.exe", 10)
        .with(TERMINAL, EXPLORER, "WindowsTerminal.exe", 15)
        .with(3000, TERMINAL, "OpenConsole.exe", 19)
        .with(SHELL, TERMINAL, "pwsh.exe", 20)
        .with(CLAUDE, SHELL, "claude.exe", 30)
        .showing(TERMINAL_WINDOW, TERMINAL, "CASCADIA_HOSTING_WINDOW_CLASS")
        .window(
            0x0009_0001,
            CLAUDE,
            "PseudoConsoleWindow",
            false,
            TERMINAL_WINDOW,
        )
}

fn session(id: &str, kind: Kind, pid: Option<i64>) -> Session {
    Session {
        short_id: (kind == Kind::Background).then(|| id[..8].to_owned()),
        session_id: Some(id.to_owned()),
        name: Some("side-project-b1".to_owned()),
        cwd: "C:\\Users\\dev\\code\\side-project".to_owned(),
        kind,
        state: Some(State::Working),
        pid,
        status: None,
        waiting_for: None,
        started_at_ms: Some(1.0),
    }
}

fn list() -> SessionList {
    SessionList {
        computer: Computer::Windows,
        sessions: vec![
            session(BACKGROUND, Kind::Background, Some(41)),
            session(OPEN, Kind::Interactive, Some(i64::from(CLAUDE))),
        ],
        problem: None,
    }
}

fn ask<'a>(list: &'a SessionList, session_id: &'a str) -> WindowAsk<'a> {
    WindowAsk {
        computer: Computer::Windows,
        list,
        session_id,
    }
}

#[test]
fn a_classic_console_brings_the_window_of_the_shell_of_its_conhost_or_of_claude() {
    for owner in [SHELL, CONHOST, CLAUDE] {
        let desktop = classic_console().showing(CONSOLE, owner, "ConsoleWindowClass");
        let list = list();
        assert_eq!(
            go_to_terminal(&ask(&list, OPEN), &desktop),
            Ok("Trouxe o terminal de side-project-b1.".to_owned()),
            "{owner}"
        );
        assert_eq!(desktop.seen(), [CONSOLE]);
    }
}

#[test]
fn windows_terminal_brings_its_window_and_with_several_only_the_one_holding_the_session() {
    assert_eq!(
        terminal_window_of(CLAUDE, &windows_terminal()),
        Found::Window(TERMINAL_WINDOW)
    );
    let two = windows_terminal()
        .showing(
            OTHER_TERMINAL_WINDOW,
            TERMINAL,
            "CASCADIA_HOSTING_WINDOW_CLASS",
        )
        .window(
            0x0009_0002,
            5000,
            "PseudoConsoleWindow",
            false,
            OTHER_TERMINAL_WINDOW,
        );
    assert_eq!(
        terminal_window_of(CLAUDE, &two),
        Found::Window(TERMINAL_WINDOW)
    );
    let mut unknown = two;
    unknown
        .windows
        .retain(|window| window.class != "PseudoConsoleWindow" || window.process_id != CLAUDE);
    assert_eq!(terminal_window_of(CLAUDE, &unknown), Found::NotFound);
}

#[test]
fn a_window_that_is_not_a_terminal_is_never_brought() {
    let started_from_the_menu = classic_console();
    let list = list();
    assert_eq!(
        go_to_terminal(&ask(&list, OPEN), &started_from_the_menu),
        Err(to_terminal_on_windows::not_found().to_owned())
    );
    assert!(started_from_the_menu.seen().is_empty());
    let under_the_bridge = || {
        FakeDesktop::default()
            .with(BRIDGE, EXPLORER, "bridge.exe", 12)
            .with(SHELL, BRIDGE, "cmd.exe", 20)
            .with(CLAUDE, SHELL, "claude.exe", 30)
    };
    let cases = [
        classic_console().showing(CONSOLE, EXPLORER, "ConsoleWindowClass"),
        classic_console().showing(0x0002_0020, SHELL, "Chrome_WidgetWin_1"),
        classic_console().showing(CONSOLE, 7777, "ConsoleWindowClass"),
        classic_console().window(CONSOLE, SHELL, "ConsoleWindowClass", false, 0),
        under_the_bridge().showing(0x0003_0030, BRIDGE, "Tauri Window"),
        under_the_bridge().showing(CONSOLE, BRIDGE, "ConsoleWindowClass"),
        classic_console()
            .showing(CONSOLE, SHELL, "ConsoleWindowClass")
            .showing(0x0005_0a30, CONHOST, "ConsoleWindowClass"),
    ];
    for desktop in cases {
        assert_eq!(terminal_window_of(CLAUDE, &desktop), Found::NotFound);
        assert!(desktop.seen().is_empty());
    }
}

#[test]
fn a_parent_born_after_its_child_is_a_reused_id_and_the_climb_stops_there() {
    let reused = FakeDesktop::default()
        .with(SHELL, EXPLORER, "cmd.exe", 50)
        .with(CLAUDE, SHELL, "claude.exe", 30)
        .showing(CONSOLE, SHELL, "ConsoleWindowClass");
    assert_eq!(terminal_window_of(CLAUDE, &reused), Found::NotFound);
    let mut unknown = classic_console().showing(CONSOLE, SHELL, "ConsoleWindowClass");
    unknown.started.retain(|(id, _)| *id != SHELL);
    assert_eq!(terminal_window_of(CLAUDE, &unknown), Found::NotFound);
    let old_conhost = FakeDesktop::default()
        .with(CONHOST, SHELL, "conhost.exe", 5)
        .with(SHELL, EXPLORER, "cmd.exe", 20)
        .with(CLAUDE, SHELL, "claude.exe", 30)
        .showing(CONSOLE, CONHOST, "ConsoleWindowClass");
    assert_eq!(terminal_window_of(CLAUDE, &old_conhost), Found::NotFound);
}

#[test]
fn a_session_pid_now_held_by_another_program_is_a_closed_session() {
    let reused = FakeDesktop::default()
        .with(EXPLORER, 900, "explorer.exe", 10)
        .with(SHELL, EXPLORER, "cmd.exe", 20)
        .with(CLAUDE, SHELL, "notepad.exe", 30)
        .showing(CONSOLE, SHELL, "ConsoleWindowClass");
    assert_eq!(terminal_window_of(CLAUDE, &reused), Found::Gone);
    let list = list();
    assert_eq!(
        go_to_terminal(&ask(&list, OPEN), &reused),
        Err(to_terminal::gone().to_owned())
    );
    assert!(reused.seen().is_empty());
    let upper = FakeDesktop::default()
        .with(EXPLORER, 900, "explorer.exe", 10)
        .with(SHELL, EXPLORER, "cmd.exe", 20)
        .with(CLAUDE, SHELL, "CLAUDE.EXE", 30)
        .showing(CONSOLE, SHELL, "ConsoleWindowClass");
    assert_eq!(terminal_window_of(CLAUDE, &upper), Found::Window(CONSOLE));
}

#[test]
fn the_climb_ends_on_an_orphan_on_a_loop_and_after_a_few_steps() {
    let orphan = FakeDesktop::default().with(CLAUDE, 6000, "claude.exe", 30);
    assert_eq!(terminal_window_of(CLAUDE, &orphan), Found::NotFound);
    let own_parent = FakeDesktop::default().with(CLAUDE, CLAUDE, "claude.exe", 30);
    assert_eq!(terminal_window_of(CLAUDE, &own_parent), Found::NotFound);
    let looped = FakeDesktop::default()
        .with(CLAUDE, SHELL, "claude.exe", 30)
        .with(SHELL, CLAUDE, "cmd.exe", 30);
    assert_eq!(terminal_window_of(CLAUDE, &looped), Found::NotFound);
    let mut deep = FakeDesktop::default().with(CLAUDE, 100, "claude.exe", 30);
    for level in 0..12 {
        deep = deep.with(100 + level, 101 + level, "cmd.exe", 20 - u64::from(level));
    }
    let deep = deep.showing(CONSOLE, 111, "ConsoleWindowClass");
    assert_eq!(terminal_window_of(CLAUDE, &deep), Found::NotFound);
}

#[test]
fn a_session_gone_a_broken_list_and_windows_keeping_the_window_back_each_say_so() {
    let list = list();
    let gone = FakeDesktop::default().with(SHELL, EXPLORER, "cmd.exe", 20);
    assert_eq!(
        go_to_terminal(&ask(&list, OPEN), &gone),
        Err(to_terminal::gone().to_owned())
    );
    let broken = FakeDesktop {
        broken: true,
        ..classic_console().showing(CONSOLE, SHELL, "ConsoleWindowClass")
    };
    assert_eq!(
        go_to_terminal(&ask(&list, OPEN), &broken),
        Err(to_terminal_on_windows::not_found().to_owned())
    );
    assert!(broken.seen().is_empty());
    let refused = FakeDesktop {
        refused: true,
        ..classic_console().showing(CONSOLE, SHELL, "ConsoleWindowClass")
    };
    assert_eq!(
        go_to_terminal(&ask(&list, OPEN), &refused),
        Err(to_terminal_on_windows::not_in_front().to_owned())
    );
    assert_eq!(refused.seen(), [CONSOLE]);
}

#[test]
fn anything_else_is_refused_before_looking_at_the_desktop() {
    let list = list();
    let broken = SessionList {
        problem: Some("O claude não respondeu.".to_owned()),
        ..list.clone()
    };
    let closed = SessionList {
        sessions: vec![session(OPEN, Kind::Interactive, None)],
        ..list.clone()
    };
    let odd_pid = SessionList {
        sessions: vec![session(OPEN, Kind::Interactive, Some(-3))],
        ..list.clone()
    };
    let mut mac = ask(&list, OPEN);
    mac.computer = Computer::Mac;
    let cases = [
        (
            mac,
            to_terminal_on_windows::goes_only_on_windows().to_owned(),
        ),
        (
            ask(&list, "9e0f1a2b & calc"),
            "Agente inválido: 9e0f1a2b & calc".to_owned(),
        ),
        (ask(&list, "--help"), "Agente inválido: --help".to_owned()),
        (ask(&list, BACKGROUND), to_terminal::gone().to_owned()),
        (
            ask(&list, "0123abcd-0000-4000-8000-000000000009"),
            to_terminal::gone().to_owned(),
        ),
        (ask(&broken, OPEN), "O claude não respondeu.".to_owned()),
        (ask(&closed, OPEN), to_terminal::gone().to_owned()),
        (ask(&odd_pid, OPEN), to_terminal::gone().to_owned()),
    ];
    for (asked, why) in cases {
        let desktop = classic_console().showing(CONSOLE, SHELL, "ConsoleWindowClass");
        assert_eq!(go_to_terminal(&asked, &desktop), Err(why));
        assert_eq!(desktop.asked(), 0);
        assert!(desktop.seen().is_empty());
    }
}

#[test]
fn no_desktop_finds_nothing_and_brings_nothing() {
    assert_eq!(terminal_window_of(CLAUDE, &NoDesktop), Found::Gone);
    assert_eq!(NoDesktop.bring(CONSOLE), Ok(false));
    assert_eq!(NoDesktop.started(CLAUDE), None);
    assert_eq!(NoDesktop.windows(), Ok(Vec::new()));
}

#[test]
fn only_a_live_session_open_in_a_terminal_on_windows_goes_to_its_terminal() {
    let open = session(OPEN, Kind::Interactive, Some(4242));
    assert!(goes_to_terminal(&open, Computer::Windows));
    assert!(!goes_to_terminal(&open, Computer::Mac));
    assert!(!goes_to_terminal(
        &session(BACKGROUND, Kind::Background, Some(41)),
        Computer::Windows
    ));
    assert!(!goes_to_terminal(
        &session(OPEN, Kind::Interactive, None),
        Computer::Windows
    ));
    assert!(!goes_to_terminal(
        &session(OPEN, Kind::Interactive, Some(0)),
        Computer::Windows
    ));
    let mut nameless = open.clone();
    nameless.session_id = None;
    assert!(!goes_to_terminal(&nameless, Computer::Windows));
    let mut odd = open;
    odd.session_id = Some("not-a-session".to_owned());
    assert!(!goes_to_terminal(&odd, Computer::Windows));
}

#[test]
fn a_terminal_handed_to_windows_terminal_is_told_by_its_console() {
    let handed = |console: Option<isize>| {
        let mut desktop = FakeDesktop::default()
            .with(BRIDGE, EXPLORER, "bridge.exe", 12)
            .with(CLAUDE, BRIDGE, "claude.exe", 30)
            .with(TERMINAL, 900, "WindowsTerminal.exe", 31)
            .showing(TERMINAL_WINDOW, TERMINAL, TERMINAL_CLASS)
            .showing(OTHER_TERMINAL_WINDOW, TERMINAL, TERMINAL_CLASS)
            .window(7, 5000, PSEUDO_CONSOLE_CLASS, false, TERMINAL_WINDOW)
            .window(8, CLAUDE, PSEUDO_CONSOLE_CLASS, false, 0)
            .window(9, CLAUDE, PSEUDO_CONSOLE_CLASS, false, CONSOLE)
            .showing(CONSOLE, EXPLORER, "Chrome_WidgetWin_1")
            .window(10, CLAUDE, CONSOLE_CLASS, false, 0);
        desktop.console = console;
        desktop
    };
    let opened = Opened {
        process_id: CLAUDE,
        started: 30,
    };
    let found = Found::Window(TERMINAL_WINDOW);
    assert_eq!(window_opened(opened, &handed(Some(7))), found);
    assert_eq!(terminal_window_of(CLAUDE, &handed(Some(7))), found);
    for console in [None, Some(8), Some(9), Some(10), Some(CONSOLE), Some(99)] {
        let desktop = handed(console);
        assert_eq!(window_opened(opened, &desktop), Found::NotFound);
    }
    let later = Opened {
        started: 29,
        ..opened
    };
    assert_eq!(window_opened(later, &handed(Some(7))), Found::Gone);
}

#[test]
fn only_a_whole_question_about_a_console_is_answered() {
    let asked = |words: &[&str]| {
        let program = std::iter::once("bridge.exe").chain(words.iter().copied());
        asked_console(program.map(str::to_owned))
    };
    assert_eq!(asked(&[CONSOLE_OF, "4242"]), Some(4242));
    for words in [
        &[][..],
        &[CONSOLE_OF],
        &[CONSOLE_OF, "x"],
        &[CONSOLE_OF, "-1"],
        &[CONSOLE_OF, "1", "2"],
        &["--demo", CONSOLE_OF, "1"],
    ] {
        assert_eq!(asked(words), None);
    }
}

#[cfg(windows)]
const ASKED: &str = "BRIDGE_TEST_CONSOLE_OF";

#[cfg(windows)]
#[test]
fn answers_about_a_console_when_asked() {
    if let Ok(process_id) = std::env::var(ASKED) {
        tell_console(process_id.parse().unwrap());
    }
}

#[cfg(windows)]
#[test]
fn two_real_consoles_opened_by_the_bridge_are_told_apart() {
    use crate::terminal::{NewConsole, TerminalLauncher};

    let desktop = SystemDesktop {
        asker: |process_id| {
            let mut asker = std::process::Command::new(std::env::current_exe().ok()?);
            asker.args([
                "--exact",
                "terminal_window::tests::answers_about_a_console_when_asked",
            ]);
            asker.env(ASKED, process_id.to_string());
            Some(asker)
        },
    };
    let opened = [(); 2].map(|()| {
        let process_id = NewConsole
            .launch("cmd.exe", &["/d", "/c", "ping -n 60 127.0.0.1"])
            .unwrap()
            .unwrap();
        let started = desktop.started(process_id).unwrap();
        Opened {
            process_id,
            started,
        }
    });
    let mut found = [Found::NotFound; 2];
    for _ in 0..200 {
        found = opened.map(|one| window_opened(one, &desktop));
        if found.iter().all(|one| matches!(one, Found::Window(_))) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let windows = desktop.windows().unwrap();
    let seen: Vec<_> = windows
        .iter()
        .filter(|it| [CONSOLE_CLASS, TERMINAL_CLASS, PSEUDO_CONSOLE_CLASS].contains(&&*it.class))
        .collect();
    println!("opened {opened:?}, found {found:?}, among {seen:#?}");
    for one in opened {
        let id = one.process_id.to_string();
        let killed = std::process::Command::new("taskkill")
            .args(["/PID", &id, "/T", "/F"])
            .output();
        assert!(killed.is_ok());
    }
    assert!(
        found.iter().all(|one| matches!(one, Found::Window(_))),
        "{seen:#?}"
    );
    assert_ne!(found[0], found[1]);
}
