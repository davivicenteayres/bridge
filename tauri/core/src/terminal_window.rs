use std::time::Duration;

use crate::agents::label;
use crate::command::{CommandRequest, CommandRunner};
use crate::computer::Computer;
use crate::log::{Area, is_session_id};
use crate::sessions::{Kind, Session, SessionList};

pub const CONSOLE_WINDOW_FLAG: &str = "--console-window";
pub const ONLY_ON_WINDOWS: &str = "Ir pro terminal por aqui é só no Windows.";
pub const SESSION_GONE: &str = "Essa sessão fechou.";
pub const NOT_FOUND: &str = "Não achei a janela do terminal dessa sessão.";
pub const ELEVATED: &str =
    "O terminal dessa sessão está aberto como administrador, e a Bridge não chega nele.";
pub const NOT_IN_FRONT: &str =
    "O Windows não deixou o terminal vir pra frente: ele está piscando na barra de tarefas.";

const ACCESS_DENIED: i32 = 5;
const INVALID_HANDLE: i32 = 6;
const INVALID_PARAMETER: i32 = 87;
const HELPER_TIME: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsoleWindow {
    Window(isize),
    NoWindow,
    Elevated,
    Gone,
    Failed,
}

impl ConsoleWindow {
    pub fn of(found: Result<Option<isize>, Option<i32>>) -> Self {
        match found {
            Ok(Some(window)) if window != 0 => Self::Window(window),
            Ok(_) | Err(Some(INVALID_HANDLE)) => Self::NoWindow,
            Err(Some(ACCESS_DENIED)) => Self::Elevated,
            Err(Some(INVALID_PARAMETER)) => Self::Gone,
            Err(_) => Self::Failed,
        }
    }

    pub fn line(self) -> String {
        match self {
            Self::Window(window) => format!("window {window}"),
            Self::NoWindow => "none".to_owned(),
            Self::Elevated => "denied".to_owned(),
            Self::Gone => "gone".to_owned(),
            Self::Failed => "failed".to_owned(),
        }
    }

    pub fn read(stdout: &str) -> Self {
        let mut words = stdout.split_whitespace();
        match (words.next(), words.next(), words.next()) {
            (Some("window"), Some(number), None) => number
                .parse::<isize>()
                .ok()
                .filter(|window| *window != 0)
                .map_or(Self::Failed, Self::Window),
            (Some("none"), None, None) => Self::NoWindow,
            (Some("denied"), None, None) => Self::Elevated,
            (Some("gone"), None, None) => Self::Gone,
            _ => Self::Failed,
        }
    }
}

pub fn console_window_asked(arguments: impl IntoIterator<Item = String>) -> Option<Option<u32>> {
    let mut arguments = arguments.into_iter().skip(1);
    if arguments.next().as_deref() != Some(CONSOLE_WINDOW_FLAG) {
        return None;
    }
    let process_id = arguments
        .next()
        .filter(|text| !text.is_empty() && text.chars().all(|character| character.is_ascii_digit()))
        .and_then(|text| text.parse::<u32>().ok())
        .filter(|process_id| *process_id != 0 && *process_id != u32::MAX);
    Some(process_id.filter(|_| arguments.next().is_none()))
}

pub trait WindowFront: Send + Sync {
    fn bring(&self, window: isize) -> Result<bool, String>;
}

pub struct NoFront;

impl WindowFront for NoFront {
    fn bring(&self, _window: isize) -> Result<bool, String> {
        Ok(true)
    }
}

pub fn goes_to_terminal(session: &Session, computer: Computer) -> bool {
    computer == Computer::Windows
        && session.kind == Kind::Interactive
        && session.session_id.as_deref().is_some_and(is_session_id)
        && process_id(session).is_some()
}

fn process_id(session: &Session) -> Option<u32> {
    session
        .pid
        .and_then(|pid| u32::try_from(pid).ok())
        .filter(|pid| *pid != 0 && *pid != u32::MAX)
}

pub struct WindowAsk<'a> {
    pub computer: Computer,
    pub helper: Option<&'a str>,
    pub list: &'a SessionList,
    pub session_id: &'a str,
}

pub async fn go_to_terminal(
    ask: &WindowAsk<'_>,
    runner: &dyn CommandRunner,
    front: &dyn WindowFront,
) -> Result<String, String> {
    if ask.computer != Computer::Windows {
        return Err(ONLY_ON_WINDOWS.to_owned());
    }
    if !is_session_id(ask.session_id) {
        return Err(format!("Sessão inválida: {}", ask.session_id));
    }
    if let Some(problem) = &ask.list.problem {
        return Err(problem.clone());
    }
    let session = ask
        .list
        .sessions
        .iter()
        .find(|session| {
            session.kind == Kind::Interactive
                && session.session_id.as_deref() == Some(ask.session_id)
        })
        .ok_or_else(|| SESSION_GONE.to_owned())?;
    let process_id = process_id(session).ok_or_else(|| SESSION_GONE.to_owned())?;
    let helper = ask.helper.ok_or_else(|| NOT_FOUND.to_owned())?;
    let answer = runner
        .run(
            CommandRequest::new(
                helper,
                [CONSOLE_WINDOW_FLAG.to_owned(), process_id.to_string()],
                HELPER_TIME,
            )
            .in_area(Area::Sessoes),
        )
        .await;
    let found = if answer.succeeded() {
        ConsoleWindow::read(&answer.stdout)
    } else {
        ConsoleWindow::Failed
    };
    match found {
        ConsoleWindow::Window(window) => {
            if front.bring(window)? {
                Ok(format!("Trouxe o terminal de {}.", label(session)))
            } else {
                Err(NOT_IN_FRONT.to_owned())
            }
        }
        ConsoleWindow::Elevated => Err(ELEVATED.to_owned()),
        ConsoleWindow::Gone => Err(SESSION_GONE.to_owned()),
        ConsoleWindow::NoWindow | ConsoleWindow::Failed => Err(NOT_FOUND.to_owned()),
    }
}

#[cfg(test)]
mod tests;
