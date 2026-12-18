use crate::agents::label;
use crate::computer::Computer;
use crate::log::is_session_id;
use crate::sessions::{Kind, Session, SessionList};

pub const ONLY_ON_WINDOWS: &str = "Ir pro terminal por aqui é só no Windows.";
pub const SESSION_GONE: &str = "Essa sessão fechou.";
pub const NOT_FOUND: &str = "Não achei a janela do terminal dessa sessão. Se o Windows Terminal é o terminal padrão e esse terminal foi aberto pelo Iniciar, a Bridge ainda não chega nele.";
pub const NOT_IN_FRONT: &str =
    "O Windows não deixou o terminal vir pra frente: ele está piscando na barra de tarefas.";

const CONSOLE_CLASS: &str = "ConsoleWindowClass";
const TERMINAL_CLASS: &str = "CASCADIA_HOSTING_WINDOW_CLASS";
const PSEUDO_CONSOLE_CLASS: &str = "PseudoConsoleWindow";
const WINDOWS_TERMINAL: &str = "WindowsTerminal.exe";
const CLAUDE: &str = "claude.exe";
const CONSOLE_HOSTS: [&str; 2] = ["conhost.exe", "OpenConsole.exe"];
const WALKED_THROUGH: [&str; 8] = [
    "cmd.exe",
    "powershell.exe",
    "pwsh.exe",
    "bash.exe",
    CLAUDE,
    "conhost.exe",
    "OpenConsole.exe",
    WINDOWS_TERMINAL,
];
const MOST_STEPS: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Process {
    pub id: u32,
    pub parent: u32,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopWindow {
    pub handle: isize,
    pub process_id: u32,
    pub class: String,
    pub visible: bool,
    pub owner: isize,
}

pub trait Desktop: Send + Sync {
    fn processes(&self) -> Result<Vec<Process>, String>;
    fn windows(&self) -> Result<Vec<TopWindow>, String>;
    fn started(&self, process_id: u32) -> Option<u64>;
    fn bring(&self, window: isize) -> Result<bool, String>;
    fn title(&self, window: isize) -> Option<String>;
}

pub struct NoDesktop;

impl Desktop for NoDesktop {
    fn processes(&self) -> Result<Vec<Process>, String> {
        Ok(Vec::new())
    }

    fn windows(&self) -> Result<Vec<TopWindow>, String> {
        Ok(Vec::new())
    }

    fn started(&self, _process_id: u32) -> Option<u64> {
        None
    }

    fn bring(&self, _window: isize) -> Result<bool, String> {
        Ok(false)
    }

    fn title(&self, _window: isize) -> Option<String> {
        None
    }
}

#[cfg(windows)]
pub struct SystemDesktop;

#[cfg(windows)]
impl Desktop for SystemDesktop {
    fn processes(&self) -> Result<Vec<Process>, String> {
        bridge_win_sys::processes()
            .map(|found| {
                found
                    .into_iter()
                    .map(|process| Process {
                        id: process.id,
                        parent: process.parent,
                        name: process.name,
                    })
                    .collect()
            })
            .map_err(|error| error.to_string())
    }

    fn windows(&self) -> Result<Vec<TopWindow>, String> {
        bridge_win_sys::top_windows()
            .map(|found| {
                found
                    .into_iter()
                    .map(|window| TopWindow {
                        handle: window.handle,
                        process_id: window.process_id,
                        class: window.class,
                        visible: window.visible,
                        owner: window.owner,
                    })
                    .collect()
            })
            .map_err(|error| error.to_string())
    }

    fn started(&self, process_id: u32) -> Option<u64> {
        bridge_win_sys::process_started(process_id)
    }

    fn bring(&self, window: isize) -> Result<bool, String> {
        bridge_win_sys::bring_to_front(window).map_err(|_| NOT_FOUND.to_owned())
    }

    fn title(&self, window: isize) -> Option<String> {
        bridge_win_sys::window_title(window)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Found {
    Window(isize),
    NotFound,
    Gone,
}

fn named(process: &Process, name: &str) -> bool {
    process.name.eq_ignore_ascii_case(name)
}

fn named_any(process: &Process, names: &[&str]) -> bool {
    names.iter().any(|name| named(process, name))
}

struct Tree<'a> {
    processes: &'a [Process],
    windows: &'a [TopWindow],
    desktop: &'a dyn Desktop,
}

impl Tree<'_> {
    fn process(&self, process_id: u32) -> Option<&Process> {
        self.processes
            .iter()
            .find(|process| process.id == process_id)
    }

    fn born_before(&self, older: u32, younger: u32) -> bool {
        matches!(
            (self.desktop.started(older), self.desktop.started(younger)),
            (Some(older), Some(younger)) if older <= younger
        )
    }

    fn with_console_hosts(&self, process: &Process) -> Vec<u32> {
        std::iter::once(process.id)
            .chain(
                self.processes
                    .iter()
                    .filter(|child| {
                        child.parent == process.id
                            && child.id != process.id
                            && named_any(child, &CONSOLE_HOSTS)
                            && self.born_before(process.id, child.id)
                    })
                    .map(|child| child.id),
            )
            .collect()
    }

    fn shown(&self, class: &str, owners: &[u32]) -> Vec<&TopWindow> {
        self.windows
            .iter()
            .filter(|window| {
                window.visible
                    && window.handle != 0
                    && window.class == class
                    && owners.contains(&window.process_id)
            })
            .collect()
    }

    fn console_window(&self, process: &Process) -> Option<isize> {
        let owners = self.with_console_hosts(process);
        match self.shown(CONSOLE_CLASS, &owners).as_slice() {
            [only] => Some(only.handle),
            _ => None,
        }
    }

    fn terminal_window(&self, terminal: &Process, walked: &[u32]) -> Found {
        let candidates = self.shown(TERMINAL_CLASS, &[terminal.id]);
        if let [only] = candidates.as_slice() {
            return Found::Window(only.handle);
        }
        let mut owners: Vec<isize> = self
            .windows
            .iter()
            .filter(|window| {
                window.class == PSEUDO_CONSOLE_CLASS
                    && walked.contains(&window.process_id)
                    && candidates
                        .iter()
                        .any(|candidate| candidate.handle == window.owner)
            })
            .map(|window| window.owner)
            .collect();
        owners.sort_unstable();
        owners.dedup();
        match owners.as_slice() {
            [only] => Found::Window(*only),
            _ => Found::NotFound,
        }
    }
}

pub fn terminal_window_of(process_id: u32, desktop: &dyn Desktop) -> Found {
    let (Ok(processes), Ok(windows)) = (desktop.processes(), desktop.windows()) else {
        return Found::NotFound;
    };
    let tree = Tree {
        processes: &processes,
        windows: &windows,
        desktop,
    };
    let Some(mut current) = tree
        .process(process_id)
        .filter(|process| named(process, CLAUDE))
    else {
        return Found::Gone;
    };
    let mut walked = Vec::new();
    for _ in 0..MOST_STEPS {
        if let Some(window) = tree.console_window(current) {
            return Found::Window(window);
        }
        if named(current, WINDOWS_TERMINAL) {
            return tree.terminal_window(current, &walked);
        }
        walked.extend(tree.with_console_hosts(current));
        let Some(parent) = tree.process(current.parent) else {
            return Found::NotFound;
        };
        if parent.id == current.id
            || !named_any(parent, &WALKED_THROUGH)
            || !tree.born_before(parent.id, current.id)
        {
            return Found::NotFound;
        }
        current = parent;
    }
    Found::NotFound
}

pub fn terminal_titled(desktop: &dyn Desktop, title: &str) -> Option<isize> {
    let processes = desktop.processes().ok()?;
    let windows = desktop.windows().ok()?;
    let terminals: Vec<u32> = processes
        .iter()
        .filter(|process| named(process, WINDOWS_TERMINAL))
        .map(|process| process.id)
        .collect();
    windows
        .iter()
        .filter(|window| window.class == TERMINAL_CLASS && terminals.contains(&window.process_id))
        .find(|window| desktop.title(window.handle).as_deref() == Some(title))
        .map(|window| window.handle)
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
    pub list: &'a SessionList,
    pub session_id: &'a str,
}

pub fn go_to_terminal(ask: &WindowAsk<'_>, desktop: &dyn Desktop) -> Result<String, String> {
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
    match terminal_window_of(process_id, desktop) {
        Found::Window(window) => {
            if desktop.bring(window)? {
                Ok(format!("Trouxe o terminal de {}.", label(session)))
            } else {
                Err(NOT_IN_FRONT.to_owned())
            }
        }
        Found::Gone => Err(SESSION_GONE.to_owned()),
        Found::NotFound => Err(NOT_FOUND.to_owned()),
    }
}

#[cfg(test)]
mod tests;
