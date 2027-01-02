use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use crate::agents::{ParkedRead, is_attach_id, label, refuse_parked};
use crate::computer::Computer;
use crate::session_end::find;
use crate::sessions::{Kind, SessionList};
use crate::terminal_window::{Desktop, Found, Opened, window_opened};
use crate::words::opening::{session_errors, session_errors_on_windows};
use crate::words::terminal::{to_terminal, to_terminal_on_windows};

#[cfg(windows)]
const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;

#[derive(Default)]
pub struct OpenTerminals(Mutex<HashMap<String, Opened>>);

pub trait TerminalLauncher: Send + Sync {
    fn launch(&self, executable: &str, arguments: &[&str]) -> Result<Option<u32>, String>;
}

pub struct NewConsole;

impl TerminalLauncher for NewConsole {
    fn launch(&self, executable: &str, arguments: &[&str]) -> Result<Option<u32>, String> {
        let mut command = std::process::Command::new(executable);
        command.args(arguments);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(CREATE_NEW_CONSOLE);
        }
        command
            .spawn()
            .map(|opened| Some(opened.id()))
            .map_err(|error| to_terminal_on_windows::not_opened(&error.to_string()))
    }
}

pub struct NoTerminal;

impl TerminalLauncher for NoTerminal {
    fn launch(&self, _executable: &str, _arguments: &[&str]) -> Result<Option<u32>, String> {
        Ok(None)
    }
}

pub struct TerminalAsk<'a> {
    pub computer: Computer,
    pub claude: Option<&'a str>,
    pub list: &'a SessionList,
    pub parked: &'a ParkedRead,
    pub short_id: &'a str,
}

pub fn open_attach(
    ask: &TerminalAsk<'_>,
    launcher: &dyn TerminalLauncher,
    desktop: &dyn Desktop,
    terminals: &OpenTerminals,
) -> Result<String, String> {
    if ask.computer != Computer::Windows {
        return Err(to_terminal_on_windows::opens_only_on_windows().to_owned());
    }
    if !is_attach_id(ask.short_id) {
        return Err(session_errors::invalid_agent(ask.short_id));
    }
    if let Some(problem) = &ask.list.problem {
        return Err(problem.clone());
    }
    let session = find(ask.list, ask.short_id)
        .filter(|session| session.kind == Kind::Background)
        .ok_or_else(|| session_errors_on_windows::not_in_list(ask.short_id))?;
    refuse_parked(ask.parked, session.session_id.as_deref()).map_err(str::to_owned)?;
    let claude = ask
        .claude
        .ok_or_else(|| to_terminal_on_windows::no_claude().to_owned())?;
    let mut terminals = terminals.0.lock().unwrap_or_else(PoisonError::into_inner);
    let found = terminals
        .get(ask.short_id)
        .map_or(Found::Gone, |opened| window_opened(*opened, desktop));
    match found {
        Found::Window(window) => match desktop.bring(window) {
            Ok(true) => return Ok(to_terminal::brought(&label(session))),
            Ok(false) => return Err(to_terminal_on_windows::not_in_front().to_owned()),
            Err(_) => {}
        },
        Found::NotFound => return Err(to_terminal_on_windows::already_open().to_owned()),
        Found::Gone => {}
    }
    terminals.remove(ask.short_id);
    let process_id = launcher.launch(claude, &["attach", ask.short_id])?;
    let opened = process_id.and_then(|process_id| {
        let started = desktop.started(process_id)?;
        Some(Opened {
            process_id,
            started,
        })
    });
    if let Some(opened) = opened {
        terminals.insert(ask.short_id.to_owned(), opened);
    }
    drop(terminals);
    Ok(to_terminal_on_windows::opened(&label(session)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parked::ParkedSessions;
    use crate::sessions::{Session, State};
    use crate::terminal_window::{NoDesktop, Process, TopWindow};

    const OPENED: u32 = 4242;

    #[derive(Default)]
    struct Launches {
        seen: Mutex<Vec<(String, Vec<String>)>>,
        fails: bool,
    }

    impl TerminalLauncher for Launches {
        fn launch(&self, executable: &str, arguments: &[&str]) -> Result<Option<u32>, String> {
            self.seen
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push((
                    executable.to_owned(),
                    arguments.iter().map(|word| (*word).to_owned()).collect(),
                ));
            if self.fails {
                Err("Não consegui abrir o terminal: no".to_owned())
            } else {
                Ok(Some(OPENED))
            }
        }
    }

    impl Launches {
        fn seen(&self) -> Vec<(String, Vec<String>)> {
            self.seen
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone()
        }
    }

    const CLAUDE: &str = "C:\\Users\\dev\\.local\\bin\\claude.exe";

    fn session(short: &str, kind: Kind) -> Session {
        Session {
            short_id: Some(short.to_owned()),
            session_id: Some(format!("{short}-0000-4000-8000-000000000001")),
            name: Some("side-project-b1".to_owned()),
            cwd: "C:\\Users\\dev\\code\\side-project".to_owned(),
            kind,
            state: Some(State::Working),
            pid: Some(7),
            status: None,
            waiting_for: None,
            started_at_ms: Some(1.0),
        }
    }

    fn list() -> SessionList {
        SessionList {
            computer: Computer::Windows,
            sessions: vec![
                session("4c86d518", Kind::Background),
                session("9e0f1a2b", Kind::Interactive),
            ],
            problem: None,
        }
    }

    fn ask<'a>(
        list: &'a SessionList,
        parked: &'a ParkedRead,
        short_id: &'a str,
    ) -> TerminalAsk<'a> {
        TerminalAsk {
            computer: Computer::Windows,
            claude: Some(CLAUDE),
            list,
            parked,
            short_id,
        }
    }

    #[test]
    fn a_listed_background_session_opens_claude_attach_in_a_new_terminal() {
        let launches = Launches::default();
        let list = list();
        let parked: ParkedRead = Ok(None);
        assert_eq!(
            open_attach(
                &ask(&list, &parked, "4c86d518"),
                &launches,
                &NoDesktop,
                &OpenTerminals::default()
            ),
            Ok("Abri o agente side-project-b1 no terminal do Windows.".to_owned())
        );
        assert_eq!(
            launches.seen(),
            [(
                CLAUDE.to_owned(),
                vec!["attach".to_owned(), "4c86d518".to_owned()]
            )]
        );
    }

    #[test]
    fn anything_else_is_refused_before_a_terminal_opens() {
        let launches = Launches::default();
        let list = list();
        let free: ParkedRead = Ok(None);
        let parked: ParkedRead = Ok(Some(ParkedSessions::new(
            crate::stamp::Stamp::from_unix(0),
            vec![crate::parked::ParkedSession {
                session_id: "4c86d518-0000-4000-8000-000000000001".to_owned(),
                short_id: None,
                name: None,
                cwd: "C:\\Users\\dev\\code\\side-project".to_owned(),
                seat: None,
                options: None,
                left: None,
            }],
        )));
        let unknown: ParkedRead = Err(crate::parked::ParkedError::Unreadable(
            "diário quebrado".to_owned(),
        ));
        let broken = SessionList {
            problem: Some("O claude não respondeu.".to_owned()),
            ..list.clone()
        };
        let mut mac = ask(&list, &free, "4c86d518");
        mac.computer = Computer::Mac;
        let mut without = ask(&list, &free, "4c86d518");
        without.claude = None;
        let cases = [
            (
                mac,
                to_terminal_on_windows::opens_only_on_windows().to_owned(),
            ),
            (
                ask(&list, &free, "4c86d518 & calc"),
                "Agente inválido: 4c86d518 & calc".to_owned(),
            ),
            (
                ask(&list, &free, "--help"),
                "Agente inválido: --help".to_owned(),
            ),
            (
                ask(&list, &free, "0123abcd"),
                "Não achei o agente 0123abcd na lista.".to_owned(),
            ),
            (
                ask(&list, &free, "9e0f1a2b"),
                "Não achei o agente 9e0f1a2b na lista.".to_owned(),
            ),
            (
                ask(&broken, &free, "4c86d518"),
                "O claude não respondeu.".to_owned(),
            ),
            (
                ask(&list, &parked, "4c86d518"),
                crate::words::opening::paused_agents::note().to_owned(),
            ),
            (
                ask(&list, &unknown, "4c86d518"),
                crate::words::opening::paused_agents::unknown().to_owned(),
            ),
            (without, to_terminal_on_windows::no_claude().to_owned()),
        ];
        for (asked, why) in cases {
            assert_eq!(
                open_attach(&asked, &launches, &NoDesktop, &OpenTerminals::default()),
                Err(why)
            );
        }
        assert_eq!(launches.seen(), []);
    }

    #[test]
    fn a_terminal_that_does_not_open_says_so() {
        let launches = Launches {
            fails: true,
            ..Launches::default()
        };
        let list = list();
        let parked: ParkedRead = Ok(None);
        assert_eq!(
            open_attach(
                &ask(&list, &parked, "4c86d518"),
                &launches,
                &NoDesktop,
                &OpenTerminals::default()
            ),
            Err("Não consegui abrir o terminal: no".to_owned())
        );
    }

    struct Screen {
        started: Mutex<Option<u64>>,
        window: Mutex<Option<isize>>,
        brings: Result<bool, String>,
        brought: Mutex<Vec<isize>>,
    }

    impl Screen {
        fn with(window: Option<isize>, brings: Result<bool, String>) -> Self {
            Self {
                started: Mutex::new(Some(30)),
                window: Mutex::new(window),
                brings,
                brought: Mutex::default(),
            }
        }
    }

    impl Desktop for Screen {
        fn processes(&self) -> Result<Vec<Process>, String> {
            let alive = self.started.lock().unwrap().is_some();
            let it = Process {
                id: OPENED,
                parent: 2200,
                name: "claude.exe".to_owned(),
            };
            Ok(alive.then_some(it).into_iter().collect())
        }

        fn windows(&self) -> Result<Vec<TopWindow>, String> {
            let window = self.window.lock().unwrap().map(|handle| TopWindow {
                handle,
                process_id: OPENED,
                class: "ConsoleWindowClass".to_owned(),
                visible: true,
                owner: 0,
            });
            Ok(window.into_iter().collect())
        }

        fn started(&self, process_id: u32) -> Option<u64> {
            (process_id == OPENED)
                .then(|| *self.started.lock().unwrap())
                .flatten()
        }

        fn console_of(&self, _process_id: u32) -> Option<isize> {
            None
        }

        fn bring(&self, window: isize) -> Result<bool, String> {
            self.brought.lock().unwrap().push(window);
            self.brings.clone()
        }
    }

    fn twice(screen: &Screen, between: impl FnOnce()) -> (Result<String, String>, usize) {
        let launches = Launches::default();
        let (list, parked, terminals) = (list(), Ok(None), OpenTerminals::default());
        let asked = ask(&list, &parked, "4c86d518");
        let first = open_attach(&asked, &launches, screen, &terminals);
        assert!(first.is_ok_and(|said| said.starts_with("Abri o agente")));
        between();
        let second = open_attach(&asked, &launches, screen, &terminals);
        (second, launches.seen().len())
    }

    #[test]
    fn the_second_click_brings_the_terminal_instead_of_opening_another() {
        let screen = Screen::with(Some(9), Ok(true));
        let said = Ok("Trouxe o terminal de side-project-b1.".to_owned());
        assert_eq!(twice(&screen, || {}), (said, 1));
        assert_eq!(*screen.brought.lock().unwrap(), [9]);
        let held_back = Screen::with(Some(9), Ok(false));
        assert_eq!(
            twice(&held_back, || {}),
            (Err(to_terminal_on_windows::not_in_front().to_owned()), 1)
        );
        let not_shown_yet = Screen::with(None, Ok(true));
        assert_eq!(
            twice(&not_shown_yet, || {}),
            (Err(to_terminal_on_windows::already_open().to_owned()), 1)
        );
    }

    #[test]
    fn a_terminal_that_closed_is_opened_again() {
        let closed = Screen::with(Some(9), Ok(true));
        let (said, opened) = twice(&closed, || *closed.started.lock().unwrap() = None);
        assert!(said.is_ok_and(|said| said.starts_with("Abri")) && opened == 2);
        let reused = Screen::with(Some(9), Ok(true));
        let (said, opened) = twice(&reused, || *reused.started.lock().unwrap() = Some(90));
        assert!(said.is_ok_and(|said| said.starts_with("Abri")) && opened == 2);
        assert!(reused.brought.lock().unwrap().is_empty());
        let closing = Screen::with(Some(9), Err("gone".to_owned()));
        let (said, opened) = twice(&closing, || {});
        assert!(said.is_ok_and(|said| said.starts_with("Abri")) && opened == 2);
    }

    #[test]
    fn each_agent_has_its_own_terminal() {
        let launches = Launches::default();
        let mut list = list();
        list.sessions.push(session("0a1b2c3d", Kind::Background));
        let (parked, terminals) = (Ok(None), OpenTerminals::default());
        let screen = Screen::with(Some(9), Ok(true));
        for short_id in ["4c86d518", "0a1b2c3d"] {
            let asked = ask(&list, &parked, short_id);
            let said = open_attach(&asked, &launches, &screen, &terminals);
            assert!(said.is_ok_and(|said| said.starts_with("Abri")));
        }
        assert_eq!(launches.seen().len(), 2);
    }
}
