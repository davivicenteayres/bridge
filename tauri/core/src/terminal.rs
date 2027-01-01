use crate::agents::{ParkedRead, is_attach_id, label, refuse_parked};
use crate::computer::Computer;
use crate::session_end::find;
use crate::sessions::{Kind, SessionList};

#[cfg(windows)]
const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;

pub const ONLY_ON_WINDOWS: &str =
    "Abrir no terminal pela Bridge é só no Windows. No Mac, copie o comando.";
pub const NO_CLAUDE: &str = "Não achei o Claude Code neste computador.";

pub trait TerminalLauncher: Send + Sync {
    fn launch(&self, executable: &str, arguments: &[&str]) -> Result<(), String>;
}

pub struct NewConsole;

impl TerminalLauncher for NewConsole {
    fn launch(&self, executable: &str, arguments: &[&str]) -> Result<(), String> {
        let mut command = std::process::Command::new(executable);
        command.args(arguments);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(CREATE_NEW_CONSOLE);
        }
        command
            .spawn()
            .map(drop)
            .map_err(|error| format!("Não consegui abrir o terminal: {error}"))
    }
}

pub struct NoTerminal;

impl TerminalLauncher for NoTerminal {
    fn launch(&self, _executable: &str, _arguments: &[&str]) -> Result<(), String> {
        Ok(())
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
) -> Result<String, String> {
    if ask.computer != Computer::Windows {
        return Err(ONLY_ON_WINDOWS.to_owned());
    }
    if !is_attach_id(ask.short_id) {
        return Err(format!("Agente inválido: {}", ask.short_id));
    }
    if let Some(problem) = &ask.list.problem {
        return Err(problem.clone());
    }
    let session = find(ask.list, ask.short_id)
        .filter(|session| session.kind == Kind::Background)
        .ok_or_else(|| format!("Não achei o agente {} na lista.", ask.short_id))?;
    refuse_parked(ask.parked, session.session_id.as_deref()).map_err(str::to_owned)?;
    let claude = ask.claude.ok_or_else(|| NO_CLAUDE.to_owned())?;
    launcher.launch(claude, &["attach", ask.short_id])?;
    Ok(format!(
        "Abri o agente {} no terminal do Windows.",
        label(session)
    ))
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::parked::ParkedSessions;
    use crate::sessions::{Session, State};

    #[derive(Default)]
    struct Launches {
        seen: Mutex<Vec<(String, Vec<String>)>>,
        fails: bool,
    }

    impl TerminalLauncher for Launches {
        fn launch(&self, executable: &str, arguments: &[&str]) -> Result<(), String> {
            self.seen
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push((
                    executable.to_owned(),
                    arguments.iter().map(|word| (*word).to_owned()).collect(),
                ));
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
            open_attach(&ask(&list, &parked, "4c86d518"), &launches),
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
                crate::agents::PARKED_NOTE.to_owned(),
            ),
            (
                ask(&list, &unknown, "4c86d518"),
                crate::agents::PARKED_UNKNOWN.to_owned(),
            ),
            (without, NO_CLAUDE.to_owned()),
        ];
        for (asked, why) in cases {
            assert_eq!(open_attach(&asked, &launches), Err(why));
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
            open_attach(&ask(&list, &parked, "4c86d518"), &launches),
            Err("Não consegui abrir o terminal: no".to_owned())
        );
    }
}
