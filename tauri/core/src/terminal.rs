use crate::agents::{ParkedRead, is_attach_id, label, refuse_parked};
use crate::computer::Computer;
use crate::session_end::find;
use crate::sessions::{Kind, SessionList};
use crate::terminal_window::{Desktop, NOT_IN_FRONT, terminal_titled};

#[cfg(windows)]
const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;

pub const ONLY_ON_WINDOWS: &str =
    "Abrir no terminal pela Bridge é só no Windows. No Mac, copie o comando.";
pub const NO_CLAUDE: &str = "Não achei o Claude Code neste computador.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Console {
    New,
    Own,
}

pub trait TerminalLauncher: Send + Sync {
    fn launch(&self, executable: &str, arguments: &[&str], console: Console) -> Result<(), String>;
}

pub struct NewConsole;

impl TerminalLauncher for NewConsole {
    fn launch(&self, executable: &str, arguments: &[&str], console: Console) -> Result<(), String> {
        let mut command = std::process::Command::new(executable);
        command.args(arguments);
        in_console(&mut command, console);
        command
            .spawn()
            .map(drop)
            .map_err(|error| format!("Não consegui abrir o terminal: {error}"))
    }
}

#[cfg(windows)]
fn in_console(command: &mut std::process::Command, console: Console) {
    use std::os::windows::process::CommandExt;
    if console == Console::New {
        command.creation_flags(CREATE_NEW_CONSOLE);
    }
}

#[cfg(not(windows))]
fn in_console(_command: &mut std::process::Command, _console: Console) {}

pub struct NoTerminal;

impl TerminalLauncher for NoTerminal {
    fn launch(
        &self,
        _executable: &str,
        _arguments: &[&str],
        _console: Console,
    ) -> Result<(), String> {
        Ok(())
    }
}

pub fn wt_in(local_app_data: Option<&str>, exists: impl Fn(&str) -> bool) -> Option<String> {
    let base = local_app_data.filter(|base| !base.is_empty())?;
    let wt = format!(
        "{}\\Microsoft\\WindowsApps\\wt.exe",
        base.trim_end_matches('\\')
    );
    exists(&wt).then_some(wt)
}

pub fn window_title(short_id: &str) -> String {
    format!("Bridge {short_id}")
}

pub struct TerminalAsk<'a> {
    pub computer: Computer,
    pub claude: Option<&'a str>,
    pub wt: Option<&'a str>,
    pub list: &'a SessionList,
    pub parked: &'a ParkedRead,
    pub short_id: &'a str,
}

pub fn open_attach(
    ask: &TerminalAsk<'_>,
    launcher: &dyn TerminalLauncher,
    desktop: &dyn Desktop,
) -> Result<String, String> {
    if ask.computer != Computer::Windows {
        return Err(ONLY_ON_WINDOWS.to_owned());
    }
    if !is_attach_id(ask.short_id) {
        return Err(format!("Sessão inválida: {}", ask.short_id));
    }
    if let Some(problem) = &ask.list.problem {
        return Err(problem.clone());
    }
    let session = find(ask.list, ask.short_id)
        .filter(|session| session.kind == Kind::Background)
        .ok_or_else(|| format!("Não achei a sessão {} na lista.", ask.short_id))?;
    refuse_parked(ask.parked, session.session_id.as_deref()).map_err(str::to_owned)?;
    let claude = ask.claude.ok_or_else(|| NO_CLAUDE.to_owned())?;
    let title = window_title(ask.short_id);
    if let Some(window) = terminal_titled(desktop, &title) {
        match desktop.bring(window) {
            Ok(true) => return Ok(format!("Trouxe o terminal de {}.", label(session))),
            Ok(false) => return Err(NOT_IN_FRONT.to_owned()),
            Err(gone) => {
                // The window closed between the look and the bring: open a new one below.
                drop(gone);
            }
        }
    }
    match ask.wt.filter(|_| !claude.contains(';')) {
        Some(wt) => launcher.launch(
            wt,
            &[
                "-w",
                "new",
                "new-tab",
                "--title",
                &title,
                "--suppressApplicationTitle",
                "--",
                claude,
                "attach",
                ask.short_id,
            ],
            Console::Own,
        )?,
        None => launcher.launch(claude, &["attach", ask.short_id], Console::New)?,
    }
    Ok(format!(
        "Abri a sessão {} no terminal do Windows.",
        label(session)
    ))
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::parked::ParkedSessions;
    use crate::sessions::{Session, State};
    use crate::terminal_window::{NoDesktop, Process, TopWindow};

    #[derive(Default)]
    struct Launches {
        seen: Mutex<Vec<(String, Vec<String>)>>,
        consoles: Mutex<Vec<Console>>,
        fails: bool,
    }

    impl TerminalLauncher for Launches {
        fn launch(
            &self,
            executable: &str,
            arguments: &[&str],
            console: Console,
        ) -> Result<(), String> {
            self.seen
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push((
                    executable.to_owned(),
                    arguments.iter().map(|word| (*word).to_owned()).collect(),
                ));
            self.consoles
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(console);
            if self.fails {
                Err("Não consegui abrir o terminal: no".to_owned())
            } else {
                Ok(())
            }
        }
    }

    impl Launches {
        fn seen(&self) -> Vec<(String, Vec<String>)> {
            self.seen
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone()
        }
    }

    const CLAUDE: &str = "C:\\Users\\dev\\.local\\bin\\claude.exe";
    const WT: &str = "C:\\Users\\dev\\AppData\\Local\\Microsoft\\WindowsApps\\wt.exe";
    const WT_PID: u32 = 2900;
    const OPEN_WINDOW: isize = 0x0007_0c20;

    #[derive(Default)]
    struct Screen {
        titles: Vec<(isize, String)>,
        refused: bool,
        gone: bool,
        brought: Mutex<Vec<isize>>,
    }

    impl Screen {
        fn showing(title: &str) -> Self {
            Self {
                titles: vec![(OPEN_WINDOW, title.to_owned())],
                ..Self::default()
            }
        }

        fn brought(&self) -> Vec<isize> {
            self.brought
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone()
        }
    }

    impl Desktop for Screen {
        fn processes(&self) -> Result<Vec<Process>, String> {
            Ok(vec![Process {
                id: WT_PID,
                parent: 1,
                name: "WindowsTerminal.exe".to_owned(),
            }])
        }

        fn windows(&self) -> Result<Vec<TopWindow>, String> {
            Ok(self
                .titles
                .iter()
                .map(|(handle, _)| TopWindow {
                    handle: *handle,
                    process_id: WT_PID,
                    class: "CASCADIA_HOSTING_WINDOW_CLASS".to_owned(),
                    visible: true,
                    owner: 0,
                })
                .collect())
        }

        fn started(&self, _process_id: u32) -> Option<u64> {
            None
        }

        fn bring(&self, window: isize) -> Result<bool, String> {
            if self.gone {
                return Err("sumiu".to_owned());
            }
            self.brought
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(window);
            Ok(!self.refused)
        }

        fn title(&self, window: isize) -> Option<String> {
            self.titles
                .iter()
                .find(|(handle, _)| *handle == window)
                .map(|(_, title)| title.clone())
        }
    }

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
            started_at_ms: 1.0,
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
            wt: None,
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
            open_attach(&ask(&list, &parked, "4c86d518"), &launches, &NoDesktop),
            Ok("Abri a sessão side-project-b1 no terminal do Windows.".to_owned())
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
            (mac, ONLY_ON_WINDOWS.to_owned()),
            (
                ask(&list, &free, "4c86d518 & calc"),
                "Sessão inválida: 4c86d518 & calc".to_owned(),
            ),
            (
                ask(&list, &free, "--help"),
                "Sessão inválida: --help".to_owned(),
            ),
            (
                ask(&list, &free, "0123abcd"),
                "Não achei a sessão 0123abcd na lista.".to_owned(),
            ),
            (
                ask(&list, &free, "9e0f1a2b"),
                "Não achei a sessão 9e0f1a2b na lista.".to_owned(),
            ),
            (
                ask(&broken, &free, "4c86d518"),
                "O claude não respondeu.".to_owned(),
            ),
            (
                ask(&list, &parked, "4c86d518"),
                crate::agents::PARKED_NOTE.to_owned(),
            ),
            (
                ask(&list, &unknown, "4c86d518"),
                crate::agents::PARKED_UNKNOWN.to_owned(),
            ),
            (without, NO_CLAUDE.to_owned()),
        ];
        for (asked, why) in cases {
            assert_eq!(
                open_attach(&asked, &launches, &Screen::showing("Bridge 4c86d518")),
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
            open_attach(&ask(&list, &parked, "4c86d518"), &launches, &NoDesktop),
            Err("Não consegui abrir o terminal: no".to_owned())
        );
    }

    #[test]
    fn with_windows_terminal_it_opens_a_new_window_named_after_the_session() {
        let launches = Launches::default();
        let list = list();
        let parked: ParkedRead = Ok(None);
        let mut asked = ask(&list, &parked, "4c86d518");
        asked.wt = Some(WT);
        assert_eq!(
            open_attach(&asked, &launches, &Screen::showing("pwsh")),
            Ok("Abri a sessão side-project-b1 no terminal do Windows.".to_owned())
        );
        assert_eq!(
            launches.seen(),
            [(
                WT.to_owned(),
                [
                    "-w",
                    "new",
                    "new-tab",
                    "--title",
                    "Bridge 4c86d518",
                    "--suppressApplicationTitle",
                    "--",
                    CLAUDE,
                    "attach",
                    "4c86d518"
                ]
                .map(str::to_owned)
                .to_vec()
            )]
        );
        assert_eq!(
            *launches
                .consoles
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
            [Console::Own]
        );
    }

    #[test]
    fn a_session_already_open_brings_its_window_instead_of_a_second_attach() {
        let launches = Launches::default();
        let list = list();
        let parked: ParkedRead = Ok(None);
        let mut asked = ask(&list, &parked, "4c86d518");
        asked.wt = Some(WT);
        let open = Screen::showing("Bridge 4c86d518");
        assert_eq!(
            open_attach(&asked, &launches, &open),
            Ok("Trouxe o terminal de side-project-b1.".to_owned())
        );
        assert_eq!(open.brought(), [OPEN_WINDOW]);
        let refused = Screen {
            refused: true,
            ..Screen::showing("Bridge 4c86d518")
        };
        assert_eq!(
            open_attach(&asked, &launches, &refused),
            Err(NOT_IN_FRONT.to_owned())
        );
        assert_eq!(launches.seen(), []);
        let gone = Screen {
            gone: true,
            ..Screen::showing("Bridge 4c86d518")
        };
        assert!(open_attach(&asked, &launches, &gone).is_ok());
        assert_eq!(launches.seen().len(), 1);
    }

    #[test]
    fn without_windows_terminal_or_with_a_semicolon_in_the_claude_path_it_uses_a_new_console() {
        let launches = Launches::default();
        let list = list();
        let parked: ParkedRead = Ok(None);
        let odd = "C:\\Users\\dev\\a;b\\claude.exe";
        let mut asked = ask(&list, &parked, "4c86d518");
        asked.wt = Some(WT);
        asked.claude = Some(odd);
        open_attach(&asked, &launches, &NoDesktop).unwrap();
        open_attach(&ask(&list, &parked, "4c86d518"), &launches, &NoDesktop).unwrap();
        assert_eq!(
            launches.seen(),
            [
                (
                    odd.to_owned(),
                    vec!["attach".to_owned(), "4c86d518".to_owned()]
                ),
                (
                    CLAUDE.to_owned(),
                    vec!["attach".to_owned(), "4c86d518".to_owned()]
                )
            ]
        );
        assert_eq!(
            *launches
                .consoles
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
            [Console::New, Console::New]
        );
    }

    #[test]
    fn wt_is_looked_for_in_the_windows_apps_folder_of_the_person() {
        let local = "C:\\Users\\dev\\AppData\\Local";
        assert_eq!(wt_in(Some(local), |path| path == WT).as_deref(), Some(WT));
        assert_eq!(
            wt_in(Some("C:\\Users\\dev\\AppData\\Local\\"), |path| path == WT).as_deref(),
            Some(WT)
        );
        assert_eq!(wt_in(Some(local), |_| false), None);
        assert_eq!(wt_in(Some(""), |_| true), None);
        assert_eq!(wt_in(None, |_| true), None);
        assert_eq!(window_title("4c86d518"), "Bridge 4c86d518");
    }
}
