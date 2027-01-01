use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use bridge_core::Computer;
use bridge_core::log::LogFile;
use bridge_core::words::erasing::{erase_done, erase_leaves, erase_not};
use iroh::SecretKey;
use tokio::runtime::{Builder, Runtime};
use tokio::time::timeout;

use super::{Erased, Ground, Outside, Stays, erase, finish, has_a_rest};
use crate::account::{Desk, Done, Signs, Why};
use crate::client::{Server, Web};
use crate::peers::MachineId;

const CLOSES_IN: Duration = Duration::from_secs(10);
const ANSWERS_IN: Duration = Duration::from_secs(20);
const WITH_A_NOTE: u8 = 6;
const STAYED: u8 = 7;
const TITLE: &str = "Bridge";

pub struct Real {
    pub accounts: Option<&'static str>,
}

impl Outside for Real {
    async fn leaves(&self, who: &SecretKey) -> bool {
        let Some((place, web)) = self.accounts.and_then(|it| Some((it, Web::new(it)?))) else {
            return false;
        };
        let (here, secret) = (MachineId::new(*who.public().as_bytes()), who.clone());
        let sign: Signs = Box::new(move |text| secret.sign(text.as_bytes()).to_bytes().to_vec());
        let desk = Desk::new(Server::new(web, place.to_owned(), here, sign), None, None);
        matches!(
            timeout(ANSWERS_IN, desk.leave()).await,
            Ok(Done::LeftAccount | Done::NotDone(Why::NotInAnAccount))
        )
    }

    #[cfg(all(windows, not(feature = "keys-from-the-bridge")))]
    fn deletes_the_shared_key(&self) -> bool {
        bridge_win_sys::delete_key().is_ok()
    }

    #[cfg(all(windows, not(feature = "keys-from-the-bridge")))]
    fn deletes_orders(&self, of: MachineId) -> bool {
        crate::chip::ChipSigner::delete(of)
    }

    #[cfg(all(windows, not(feature = "keys-from-the-bridge")))]
    fn deletes_confirm(&self, name: &str) -> bool {
        let bridge = bridge_win_sys::BridgeName::new(name);
        bridge.is_none_or(|it| bridge_win_sys::delete_confirm_key(&it).is_ok())
    }

    #[cfg(any(unix, feature = "keys-from-the-bridge"))]
    fn deletes_the_shared_key(&self) -> bool {
        true
    }

    #[cfg(any(unix, feature = "keys-from-the-bridge"))]
    fn deletes_orders(&self, _: MachineId) -> bool {
        true
    }

    #[cfg(any(unix, feature = "keys-from-the-bridge"))]
    fn deletes_confirm(&self, _: &str) -> bool {
        true
    }
}

pub fn ground(data: PathBuf) -> Ground {
    let set = |name: &str| std::env::var(name).ok();
    let computer = if cfg!(windows) {
        Some(Computer::Windows)
    } else {
        cfg!(target_os = "macos").then_some(Computer::Mac)
    };
    let log = computer.and_then(|it| {
        let file = LogFile::standard(it, set("LOCALAPPDATA").as_deref(), set("HOME").as_deref());
        Some(file?.folder().to_owned())
    });
    Ground::new(data, log, CLOSES_IN)
}

fn runtime() -> Option<Runtime> {
    Builder::new_current_thread().enable_all().build().ok()
}

pub fn ends_the_rest(ground: &Ground, outside: &Real) -> ExitCode {
    if !has_a_rest(ground) {
        return ExitCode::SUCCESS;
    }
    let done = runtime().map(|it| it.block_on(finish(ground, outside)));
    if matches!(done, Some(Ok(done)) if done.is_clean()) {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(WITH_A_NOTE)
    }
}

pub fn erases(ground: &Ground, outside: &Real, now: u64) -> Result<Erased, Stays> {
    let runtime = runtime().ok_or(Stays::Disk)?;
    runtime.block_on(erase(ground, outside, now))
}

pub fn says(told: &Result<Erased, Stays>, ground: &Ground, in_a_box: bool) -> ExitCode {
    let lines = match told {
        Ok(done) => done.lines(ground.log.as_deref()),
        Err(why) if in_a_box => why.as_the_program_leaves(),
        Err(why) => why.lines(),
    };
    if in_a_box {
        shows(&lines.join("\n\n"));
    } else {
        lines.iter().for_each(|it| println!("{it}"));
    }
    match told {
        Ok(done) if done.is_clean() => ExitCode::SUCCESS,
        Ok(_) => ExitCode::from(WITH_A_NOTE),
        Err(_) => ExitCode::from(STAYED),
    }
}

pub fn refuses_an_administrator(in_a_box: bool) {
    if in_a_box {
        shows(&format!(
            "{}\n\n{}",
            erase_leaves::administrator(),
            erase_leaves::later()
        ));
    } else {
        eprintln!("bridge-host: {}", erase_not::administrator());
    }
}

#[cfg(windows)]
fn shows(text: &str) {
    bridge_win_sys::show_message(TITLE, text);
}

#[cfg(not(windows))]
fn shows(text: &str) {
    println!("{TITLE}\n\n{text}");
}

impl Erased {
    fn lines(self, log: Option<&Path>) -> Vec<String> {
        if !self.had_any {
            return vec![erase_done::had_none().to_owned()];
        }
        let mut lines = vec![erase_done::erased().to_owned()];
        if self.is_still_in_the_account {
            lines.push(erase_done::still_in_the_account().to_owned());
        }
        if self.had_others {
            lines.push(erase_done::others_show_it().to_owned());
        }
        if self.is_a_key_left {
            lines.push(erase_done::key_left().to_owned());
        }
        if let Some(log) = log.filter(|_| self.is_the_log_left) {
            lines.push(erase_done::log_left(&shown(log)));
        }
        lines
    }
}

fn shown(place: &Path) -> String {
    place.display().to_string()
}

const fn here_or(linux: &'static str, app: &'static str) -> &'static str {
    if cfg!(target_os = "linux") {
        linux
    } else {
        app
    }
}

impl Stays {
    fn as_the_program_leaves(&self) -> Vec<String> {
        let (why, then) = match self {
            Self::Link(to) => (
                format!("{}\n{}", erase_leaves::shortcut(), to.display()),
                erase_leaves::later(),
            ),
            Self::Open => (erase_leaves::open().to_owned(), erase_leaves::later()),
            Self::Updating => (erase_leaves::updating().to_owned(), erase_leaves::later()),
            Self::Held(held) => return held.as_the_program_leaves(),
            Self::Disk => (erase_leaves::disk().to_owned(), erase_leaves::later()),
            Self::Halfway | Self::Cut => {
                (erase_leaves::halfway().to_owned(), erase_leaves::finishes())
            }
        };
        vec![why, then.to_owned()]
    }

    fn lines(&self) -> Vec<String> {
        let mut lines = match self {
            Self::Link(to) => vec![erase_not::shortcut(&shown(to))],
            Self::Open => {
                vec![here_or(erase_not::open_terminal(), erase_not::open_here()).to_owned()]
            }
            Self::Updating => vec![erase_not::updating().to_owned()],
            Self::Held(held) => held.lines(),
            Self::Disk => vec![erase_not::disk().to_owned()],
            Self::Halfway | Self::Cut => return vec![erase_not::halfway().to_owned()],
        };
        lines.push(erase_not::nothing().to_owned());
        lines
    }
}

impl super::Held {
    fn as_the_program_leaves(&self) -> Vec<String> {
        let names: Vec<_> = self.work.iter().map(|it| shown(it)).collect();
        let names = names.join("\n");
        let mut reasons = self.moves.clone();
        if self.is_one_unread {
            reasons.push(erase_leaves::unread().to_owned());
        }
        if self.from_windows.is_some() {
            reasons.push(erase_leaves::from_windows().to_owned());
        }
        if self.parked.is_some() {
            reasons.push(erase_leaves::parked().to_owned());
        }
        if reasons.is_empty() {
            let (why, then) = if self.work.len() == 1 {
                (erase_leaves::work_in_one(), erase_leaves::later_moves_one())
            } else {
                (
                    erase_leaves::work_in_many(),
                    erase_leaves::later_moves_many(),
                )
            };
            return vec![format!("{why}\n{names}"), then.to_owned()];
        }
        if !self.work.is_empty() {
            reasons.push(format!("{}\n{names}", erase_leaves::work()));
        }
        let mut lines = vec![erase_leaves::kept().to_owned()];
        lines.append(&mut reasons);
        lines.push(erase_leaves::later_solves().to_owned());
        lines
    }

    fn lines(&self) -> Vec<String> {
        let mut lines = self.moves.clone();
        if !self.moves.is_empty() {
            lines.push(here_or(erase_not::moving_terminal(), erase_not::moving_here()).to_owned());
        }
        if self.is_one_unread {
            lines.push(here_or(erase_not::unread_terminal(), erase_not::unread_here()).to_owned());
        }
        if let Some(place) = &self.from_windows {
            lines.push(erase_not::from_windows(&shown(place)));
        }
        if let Some(place) = &self.parked {
            lines.push(erase_not::parked(&shown(place)));
        }
        for place in &self.work {
            lines.push(erase_not::work(&shown(place)));
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::super::Held;
    use super::*;

    #[test]
    fn a_refusal_says_where_and_that_nothing_went_and_a_cut_does_not() {
        let held = Held {
            moves: vec!["O agente docs está mudando para: Mac.".to_owned()],
            is_one_unread: true,
            from_windows: Some("moves".into()),
            parked: Some("parked".into()),
            work: vec!["sobras".into(), "resultados".into()],
        };
        let lines = Stays::Held(held).lines();
        assert_eq!(lines.len(), 8);
        for place in ["moves", "parked", "sobras", "resultados"] {
            assert!(lines.iter().any(|it| it.ends_with(place)), "{place}");
        }
        for why in [
            Stays::Link("there".into()),
            Stays::Open,
            Stays::Updating,
            Stays::Disk,
        ] {
            assert_eq!(why.lines().last().unwrap(), "Nada foi apagado.");
        }
        let cut = Stays::Halfway.lines();
        assert!(!cut.iter().any(|it| it == "Nada foi apagado."));
    }

    #[test]
    fn as_the_program_leaves_nobody_is_told_to_try_again() {
        let work = |places: &[&str]| Held {
            work: places.iter().map(PathBuf::from).collect(),
            ..Held::default()
        };
        assert_eq!(
            Stays::Held(work(&["sobras"])).as_the_program_leaves(),
            [
                "Os dados da Bridge ficaram neste computador, porque há trabalho seu guardado aqui:\nsobras",
                "O programa sai agora. Para apagar os dados depois, mude essa pasta de lugar, instale a Bridge de novo e abra os Ajustes.",
            ]
        );
        let many = Held {
            moves: vec!["O agente docs está mudando para: Mac.".to_owned()],
            is_one_unread: true,
            from_windows: Some("moves".into()),
            parked: Some("parked".into()),
            ..work(&["sobras", "resultados"])
        };
        assert_eq!(Stays::Held(many).as_the_program_leaves().len(), 7);
        for why in [
            Stays::Held(work(&["sobras", "resultados"])),
            Stays::Link("there".into()),
            Stays::Open,
            Stays::Updating,
            Stays::Disk,
            Stays::Halfway,
            Stays::Cut,
        ] {
            let lines = why.as_the_program_leaves();
            assert!(
                !lines.iter().any(|it| it.contains("ente de novo")),
                "{lines:?}"
            );
            assert!(lines.last().unwrap().starts_with("O programa sai agora."));
        }
    }

    #[test]
    fn what_is_left_over_is_said_and_never_more_than_it() {
        let clean = Erased {
            had_any: true,
            ..Erased::default()
        };
        assert_eq!(clean.lines(None).len(), 1);
        assert_eq!(Erased::default().lines(None).len(), 1);
        let all = Erased {
            had_others: true,
            is_still_in_the_account: true,
            is_a_key_left: true,
            is_the_log_left: true,
            ..clean
        };
        let lines = all.lines(Some(Path::new("logs")));
        assert_eq!(lines.len(), 5);
        assert!(lines.last().unwrap().contains("logs"));
    }
}
