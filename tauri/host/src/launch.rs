use std::io;

use bridge_core::language::{Language, TOLD_IN};

use crate::link::End;
use crate::login::Provider;
use crate::peers::Peers;

pub const WEIGH: &str = "--weigh";
pub const WEIGH_ALONE: &str = "--weigh-alone";
pub const JOIN: &str = "--join";
pub const LOGINS: &str = "--logins";

pub fn spoken(told: impl Fn(&str) -> Option<String>, by_the_system: bool) -> Language {
    if let Some(chosen) = told(TOLD_IN).as_deref().and_then(Language::of) {
        return chosen;
    }
    if !by_the_system {
        return Language::Pt;
    }
    let system = ["LC_ALL", "LC_MESSAGES", "LANG"].into_iter();
    let system = system.filter_map(told).find(|it| !it.is_empty());
    Language::speaks(None, false, system.as_slice())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command<'a> {
    Login(Option<Provider>),
    Join,
    StartOver { anyway: bool },
    FindClaude,
    Uninstall { anyway: bool },
    Erase(Erase),
    Install { sets_aside: bool },
    Status,
    Used,
    Version,
    Allow { off: bool },
    Folder(Folders<'a>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Erase {
    Asks,
    Now { in_a_box: bool },
    OnlyTheRest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Folders<'a> {
    List,
    Add {
        folder: &'a str,
        name: Option<&'a str>,
    },
    Forget(&'a str),
    Default(&'a str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Serve,
    Join,
    Weigh,
    WeighAlone,
    Logins,
}

impl Mode {
    pub const fn weighs(self) -> bool {
        matches!(self, Self::Weigh | Self::WeighAlone)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Open,
    NoBridge,
    Privileged,
    DoesNotRead,
}

impl Verdict {
    pub const fn exit_code(self) -> u8 {
        match self {
            Self::Open | Self::NoBridge => 0,
            Self::Privileged => 3,
            Self::DoesNotRead => 5,
        }
    }
}

pub const fn exit_after(end: Option<End>) -> u8 {
    match end {
        Some(End::BridgeGone) | None => 0,
        Some(End::NotUnderstood) => 1,
        Some(End::StartsAgain) => 4,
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
        Mode::Weigh | Mode::WeighAlone | Mode::Logins => Until::Parent,
        Mode::Serve if is_linux => Until::System,
        Mode::Serve | Mode::Join => Until::Bridge,
    }
}

pub fn mode_of<'a>(arguments: impl IntoIterator<Item = &'a str>) -> Option<Mode> {
    let mut arguments = arguments.into_iter();
    match (arguments.next(), arguments.next()) {
        (None, _) => Some(Mode::Serve),
        (Some(WEIGH), None) => Some(Mode::Weigh),
        (Some(WEIGH_ALONE), None) => Some(Mode::WeighAlone),
        (Some(JOIN), None) => Some(Mode::Join),
        (Some(LOGINS), None) => Some(Mode::Logins),
        _ => None,
    }
}

pub fn command_of<'a>(words: &[&'a str]) -> Option<Command<'a>> {
    match *words {
        ["login"] => Some(Command::Login(None)),
        ["login", "github"] => Some(Command::Login(Some(Provider::GitHub))),
        ["login", "google"] => Some(Command::Login(Some(Provider::Google))),
        ["join"] => Some(Command::Join),
        ["start-over"] => Some(Command::StartOver { anyway: false }),
        ["start-over", "--anyway"] => Some(Command::StartOver { anyway: true }),
        ["find-claude"] => Some(Command::FindClaude),
        ["uninstall"] => Some(Command::Uninstall { anyway: false }),
        ["uninstall", "--anyway"] => Some(Command::Uninstall { anyway: true }),
        ["erase"] => Some(Command::Erase(Erase::Asks)),
        ["erase", "--yes"] => Some(Command::Erase(Erase::Now { in_a_box: false })),
        ["erase", "--yes", "--box"] => Some(Command::Erase(Erase::Now { in_a_box: true })),
        ["erase", "--rest"] => Some(Command::Erase(Erase::OnlyTheRest)),
        ["install"] => Some(Command::Install { sets_aside: false }),
        ["install", "--set-aside"] => Some(Command::Install { sets_aside: true }),
        ["status"] => Some(Command::Status),
        ["used"] => Some(Command::Used),
        ["version"] => Some(Command::Version),
        ["allow"] => Some(Command::Allow { off: false }),
        ["allow", "--off"] => Some(Command::Allow { off: true }),
        ["folder", "list"] => Some(Command::Folder(Folders::List)),
        ["folder", "add", folder] => Some(Command::Folder(Folders::Add { folder, name: None })),
        ["folder", "add", folder, name] => Some(Command::Folder(Folders::Add {
            folder,
            name: Some(name),
        })),
        ["folder", "forget", name] => Some(Command::Folder(Folders::Forget(name))),
        ["folder", "default", folder] => Some(Command::Folder(Folders::Default(folder))),
        _ => None,
    }
}

pub fn peers_for(mode: Mode, read: impl FnOnce() -> Peers) -> Peers {
    match mode {
        Mode::Serve | Mode::Join => read(),
        Mode::Weigh | Mode::WeighAlone | Mode::Logins => Peers::default(),
    }
}

pub fn verdict(mode: Mode, is_privileged: &io::Result<bool>, has_a_reason: bool) -> Verdict {
    match (mode, is_privileged) {
        (Mode::Weigh | Mode::WeighAlone, _) => Verdict::Open,
        (Mode::Serve, Ok(false)) if !has_a_reason => Verdict::NoBridge,
        (Mode::Serve | Mode::Join | Mode::Logins, Ok(false)) => Verdict::Open,
        (Mode::Serve | Mode::Join | Mode::Logins, _) => Verdict::Privileged,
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
    fn it_speaks_what_the_bridge_says_or_what_the_linux_speaks() {
        type Told = &'static [(&'static str, &'static str)];
        let cases: [(Told, bool, Language); 8] = [
            (
                &[("BRIDGE_LANGUAGE", "pt"), ("LANG", "en_US.UTF-8")],
                true,
                Language::Pt,
            ),
            (&[("BRIDGE_LANGUAGE", "en")], false, Language::En),
            (&[("LANG", "en_US.UTF-8")], false, Language::Pt),
            (&[("LANG", "pt_BR.UTF-8")], true, Language::Pt),
            (
                &[("LC_ALL", "en_GB.UTF-8"), ("LANG", "pt_BR.UTF-8")],
                true,
                Language::En,
            ),
            (
                &[("LC_ALL", ""), ("LANG", "pt_PT.UTF-8")],
                true,
                Language::Pt,
            ),
            (&[("LANG", "C.UTF-8")], true, Language::En),
            (&[], true, Language::En),
        ];
        for (told, by_the_system, speaks) in cases {
            let of = |name: &str| {
                let found = told.iter().find(|it| it.0 == name);
                found.map(|it| it.1.to_owned())
            };
            assert_eq!(spoken(of, by_the_system), speaks, "{told:?}");
        }
    }

    #[test]
    fn it_never_opens_as_admin_or_when_it_cannot_tell() {
        let unknown = Err(io::Error::other("no token"));
        for (is_privileged, has_a_reason) in [(Ok(true), false), (Ok(true), true), (unknown, true)]
        {
            assert_eq!(
                verdict(Mode::Serve, &is_privileged, has_a_reason),
                Verdict::Privileged
            );
        }
    }

    #[test]
    fn without_a_bridge_it_stays_shut_and_with_one_it_opens() {
        assert_eq!(verdict(Mode::Serve, &Ok(false), false), Verdict::NoBridge);
        assert_eq!(verdict(Mode::Serve, &Ok(false), true), Verdict::Open);
        assert_eq!(verdict(Mode::Join, &Ok(false), false), Verdict::Open);
        assert_eq!(verdict(Mode::Join, &Ok(true), false), Verdict::Privileged);
    }

    #[test]
    fn weighing_never_reads_who_may_come_in() {
        let read = Cell::new(false);
        let listed = || {
            read.set(true);
            Peers::default()
        };
        for mode in [Mode::Weigh, Mode::WeighAlone] {
            assert_eq!(peers_for(mode, listed).machines().count(), 0);
        }
        assert!(!read.get());
        peers_for(Mode::Serve, listed);
        assert!(read.get());
    }

    #[test]
    fn as_a_service_only_the_system_closes_it() {
        assert_eq!(open_until(Mode::Serve, true), Until::System);
        assert_eq!(open_until(Mode::Serve, false), Until::Bridge);
        assert_eq!(verdict(Mode::Logins, &Ok(false), false), Verdict::Open);
        assert_eq!(verdict(Mode::Logins, &Ok(true), false), Verdict::Privileged);
        for is_linux in [true, false] {
            assert_eq!(open_until(Mode::Weigh, is_linux), Until::Parent);
            assert_eq!(open_until(Mode::WeighAlone, is_linux), Until::Parent);
            assert_eq!(open_until(Mode::Join, is_linux), Until::Bridge);
        }
    }

    #[test]
    fn an_argument_it_does_not_know_is_refused() {
        assert_eq!(mode_of([]), Some(Mode::Serve));
        assert_eq!(mode_of([WEIGH]), Some(Mode::Weigh));
        assert_eq!(mode_of([WEIGH_ALONE]), Some(Mode::WeighAlone));
        assert_eq!(mode_of([JOIN]), Some(Mode::Join));
        assert_eq!(mode_of([LOGINS]), Some(Mode::Logins));
        assert_eq!(mode_of([JOIN, WEIGH]), None);
        assert_eq!(mode_of(["--open"]), None);
        assert_eq!(mode_of([WEIGH, "extra"]), None);
    }

    #[test]
    fn the_terminal_has_these_commands_and_no_other() {
        let google = Some(Provider::Google);
        let added = |name| Command::Folder(Folders::Add { folder: ".", name });
        for (words, wanted) in [
            (&["login"][..], Some(Command::Login(None))),
            (&["login", "google"], Some(Command::Login(google))),
            (&["join"], Some(Command::Join)),
            (&["used"], Some(Command::Used)),
            (&["used", "here"], None),
            (&["start-over"], Some(Command::StartOver { anyway: false })),
            (
                &["start-over", "--anyway"],
                Some(Command::StartOver { anyway: true }),
            ),
            (&["start-over", "now"], None),
            (&["find-claude"], Some(Command::FindClaude)),
            (&["uninstall"], Some(Command::Uninstall { anyway: false })),
            (
                &["uninstall", "--anyway"],
                Some(Command::Uninstall { anyway: true }),
            ),
            (&["uninstall", "--all"], None),
            (&["erase"], Some(Command::Erase(Erase::Asks))),
            (
                &["erase", "--yes"],
                Some(Command::Erase(Erase::Now { in_a_box: false })),
            ),
            (
                &["erase", "--yes", "--box"],
                Some(Command::Erase(Erase::Now { in_a_box: true })),
            ),
            (
                &["erase", "--rest"],
                Some(Command::Erase(Erase::OnlyTheRest)),
            ),
            (&["erase", "--box"], None),
            (&["erase", "KiwiBridge"], None),
            (&["install"], Some(Command::Install { sets_aside: false })),
            (
                &["install", "--set-aside"],
                Some(Command::Install { sets_aside: true }),
            ),
            (&["status"], Some(Command::Status)),
            (&["allow"], Some(Command::Allow { off: false })),
            (&["allow", "--off"], Some(Command::Allow { off: true })),
            (&["allow", "off"], None),
            (&["folder", "list"], Some(Command::Folder(Folders::List))),
            (&["folder", "add", "."], Some(added(None))),
            (&["folder", "add", ".", "docs"], Some(added(Some("docs")))),
            (&["folder", "add"], None),
            (&["folder"], None),
            (&["login", "other"], None),
            (&["join", "now"], None),
            (&["forget"], None),
            (&[], None),
        ] {
            assert_eq!(command_of(words), wanted, "{words:?}");
        }
    }

    #[test]
    fn only_a_bridge_that_left_ends_with_nothing_more_to_do() {
        let ends = [None, Some(End::BridgeGone)].map(exit_after);
        assert_eq!(ends, [0, 0]);
        let ends = [End::NotUnderstood, End::StartsAgain].map(|end| exit_after(Some(end)));
        assert_eq!(ends, [1, 4]);
    }
}
