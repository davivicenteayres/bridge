use std::io;

use crate::peers::Peers;

pub const WEIGH: &str = "--weigh";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Serve,
    Weigh,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Open,
    NoBridge,
    Privileged,
}

impl Verdict {
    pub const fn exit_code(self) -> u8 {
        match self {
            Self::Open | Self::NoBridge => 0,
            Self::Privileged => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Until {
    Bridge,
    Parent,
    System,
}

pub const fn open_until(mode: Mode, is_linux: bool) -> Until {
    match mode {
        Mode::Weigh => Until::Parent,
        Mode::Serve if is_linux => Until::System,
        Mode::Serve => Until::Bridge,
    }
}

pub fn mode_of<'a>(arguments: impl IntoIterator<Item = &'a str>) -> Option<Mode> {
    let mut arguments = arguments.into_iter();
    match (arguments.next(), arguments.next()) {
        (None, _) => Some(Mode::Serve),
        (Some(WEIGH), None) => Some(Mode::Weigh),
        _ => None,
    }
}

pub fn peers_for(mode: Mode, read: impl FnOnce() -> Peers) -> Peers {
    match mode {
        Mode::Serve => read(),
        Mode::Weigh => Peers::default(),
    }
}

pub fn verdict(mode: Mode, is_privileged: &io::Result<bool>, bridges: usize) -> Verdict {
    match (mode, is_privileged) {
        (Mode::Weigh, _) => Verdict::Open,
        (Mode::Serve, Ok(false)) if bridges == 0 => Verdict::NoBridge,
        (Mode::Serve, Ok(false)) => Verdict::Open,
        (Mode::Serve, _) => Verdict::Privileged,
    }
}

#[cfg(windows)]
pub fn is_privileged() -> io::Result<bool> {
    bridge_win_sys::is_elevated()
}

#[cfg(unix)]
pub fn is_privileged() -> io::Result<bool> {
    Ok(rustix::process::geteuid().is_root())
}

#[cfg(windows)]
pub fn keep_stdio() -> io::Result<()> {
    bridge_win_sys::keep_stdio_from_children()
}

#[cfg(unix)]
pub const fn keep_stdio() -> io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    #[test]
    fn it_never_opens_as_admin_or_when_it_cannot_tell() {
        let unknown = Err(io::Error::other("no token"));
        for (is_privileged, bridges) in [(Ok(true), 0), (Ok(true), 2), (unknown, 2)] {
            assert_eq!(
                verdict(Mode::Serve, &is_privileged, bridges),
                Verdict::Privileged
            );
        }
    }

    #[test]
    fn without_a_bridge_it_stays_shut_and_with_one_it_opens() {
        assert_eq!(verdict(Mode::Serve, &Ok(false), 0), Verdict::NoBridge);
        assert_eq!(verdict(Mode::Serve, &Ok(false), 1), Verdict::Open);
    }

    #[test]
    fn weighing_never_reads_who_may_come_in() {
        let read = Cell::new(false);
        let listed = || {
            read.set(true);
            Peers::default()
        };
        assert_eq!(peers_for(Mode::Weigh, listed).machines().count(), 0);
        assert!(!read.get());
        peers_for(Mode::Serve, listed);
        assert!(read.get());
    }

    #[test]
    fn as_a_service_only_the_system_closes_it() {
        assert_eq!(open_until(Mode::Serve, true), Until::System);
        assert_eq!(open_until(Mode::Serve, false), Until::Bridge);
        for is_linux in [true, false] {
            assert_eq!(open_until(Mode::Weigh, is_linux), Until::Parent);
        }
    }

    #[test]
    fn an_argument_it_does_not_know_is_refused() {
        assert_eq!(mode_of([]), Some(Mode::Serve));
        assert_eq!(mode_of([WEIGH]), Some(Mode::Weigh));
        assert_eq!(mode_of(["--open"]), None);
        assert_eq!(mode_of([WEIGH, "extra"]), None);
    }
}
