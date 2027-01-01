use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use bridge_core::Computer;
use bridge_core::log::LogFile;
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
const KEPT: &str = "Os dados da Bridge ficaram neste computador";
const LATER: &str = "O programa sai agora. Para apagar os dados depois, instale a Bridge de novo e abra os Ajustes.";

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
            "{KEPT}: ela não os apaga como administrador.\n\n{LATER}"
        ));
    } else {
        eprintln!("bridge-host: A Bridge não apaga os dados como administrador. Nada foi apagado.");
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
            return vec!["A Bridge não tinha dados neste computador.".to_owned()];
        }
        let mut lines = vec!["Os dados da Bridge foram apagados deste computador.".to_owned()];
        if self.is_still_in_the_account {
            lines.push(
                "O servidor não respondeu: este computador ainda aparece na conta. Tire-o dela em outro computador seu."
                    .to_owned(),
            );
        }
        if self.had_others {
            lines.push(
                "Nos seus outros computadores ele ainda aparece, sem ligação, até você escolher Esquecer."
                    .to_owned(),
            );
        }
        if self.is_a_key_left {
            lines.push(
                "Uma chave deste computador não saiu. A Bridge tenta de novo quando for aberta."
                    .to_owned(),
            );
        }
        if let Some(log) = log.filter(|_| self.is_the_log_left) {
            lines.push(format!("O log ficou em {}.", log.display()));
        }
        lines
    }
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
                format!(
                    "{KEPT}, porque a pasta deles é um atalho para outro lugar:\n{}",
                    to.display()
                ),
                LATER,
            ),
            Self::Open => (
                format!("{KEPT}, porque a Bridge ou outro programa ainda usa os arquivos dela."),
                LATER,
            ),
            Self::Updating => (
                format!("{KEPT}, porque uma atualização ficou pela metade."),
                LATER,
            ),
            Self::Held(held) => return held.as_the_program_leaves(),
            Self::Disk => (
                format!("{KEPT}, porque o disco não deixou mexer neles."),
                LATER,
            ),
            Self::Halfway | Self::Cut => (
                "Comecei a apagar os dados da Bridge e não acabei.".to_owned(),
                "O programa sai agora. Para acabar, instale a Bridge de novo e abra-a: ela acaba sozinha.",
            ),
        };
        vec![why, then.to_owned()]
    }

    fn lines(&self) -> Vec<String> {
        let mut lines = match self {
            Self::Link(to) => vec![format!(
                "A pasta de dados da Bridge é um atalho para {}, e eu não apago o que está em outro lugar.",
                to.display()
            )],
            Self::Open => vec![here_or(
                "A Bridge ainda está aberta em outro terminal. Feche-a e tente de novo.",
                "A Bridge ainda está aberta neste computador, ou outro programa usa os arquivos dela. Feche-os e tente de novo.",
            )
            .to_owned()],
            Self::Updating => vec![
                "Uma atualização da Bridge ficou pela metade. Rode antes: bridge-host install"
                    .to_owned(),
            ],
            Self::Held(held) => held.lines(),
            Self::Disk => vec!["O disco não deixou mexer nos dados da Bridge. Tente de novo.".to_owned()],
            Self::Halfway | Self::Cut => {
                return vec![
                    "Comecei a apagar os dados da Bridge e não acabei. Tente de novo, ou abra a Bridge: ela acaba sozinha."
                        .to_owned(),
                ];
            }
        };
        lines.push("Nada foi apagado.".to_owned());
        lines
    }
}

impl super::Held {
    fn as_the_program_leaves(&self) -> Vec<String> {
        let all = |places: &[PathBuf]| {
            let names: Vec<_> = places.iter().map(|it| it.display().to_string()).collect();
            names.join("\n")
        };
        let mut reasons = self.moves.clone();
        if self.is_one_unread {
            reasons.push("Não consigo ler o registro de uma mudança de agente.".to_owned());
        }
        if self.from_windows.is_some() {
            reasons.push("Há agentes que vieram do Windows e não voltaram.".to_owned());
        }
        if self.parked.is_some() {
            reasons.push("Há agentes parados à espera de voltar.".to_owned());
        }
        if reasons.is_empty() {
            let (folders, them) = if self.work.len() == 1 {
                ("aqui", "essa pasta")
            } else {
                ("nestas pastas", "essas pastas")
            };
            return vec![
                format!(
                    "{KEPT}, porque há trabalho seu guardado {folders}:\n{}",
                    all(&self.work)
                ),
                format!(
                    "O programa sai agora. Para apagar os dados depois, mude {them} de lugar, instale a Bridge de novo e abra os Ajustes."
                ),
            ];
        }
        if !self.work.is_empty() {
            reasons.push(format!(
                "Há trabalho seu guardado aqui:\n{}",
                all(&self.work)
            ));
        }
        let mut lines = vec![format!("{KEPT}.")];
        lines.append(&mut reasons);
        lines.push(
            "O programa sai agora. Para apagar os dados depois, instale a Bridge de novo, resolva isto e abra os Ajustes."
                .to_owned(),
        );
        lines
    }

    fn lines(&self) -> Vec<String> {
        let mut lines = self.moves.clone();
        if !self.moves.is_empty() {
            lines.push(
                here_or(
                    "Espere acabar, ou recomece antes: bridge-host start-over",
                    "Espere acabar, ou resolva no cartão do agente, na aba Ponte.",
                )
                .to_owned(),
            );
        }
        if self.is_one_unread {
            lines.push(
                here_or(
                    "Não consigo ler o registro de uma mudança de agente. Ponha-o de lado antes: bridge-host install --set-aside",
                    "Não consigo ler o registro de uma mudança de agente. Ponha-o de lado na aba Ponte e tente de novo.",
                )
                .to_owned(),
            );
        }
        if let Some(place) = &self.from_windows {
            lines.push(format!(
                "Há agentes que vieram do Windows e não voltaram. Devolva-os, ou tire os arquivos deles daqui: {}",
                place.display()
            ));
        }
        if let Some(place) = &self.parked {
            lines.push(format!(
                "Há agentes parados à espera de voltar. Traga-os de volta, ou tire a lista deles daqui: {}",
                place.display()
            ));
        }
        for place in &self.work {
            lines.push(format!(
                "Há trabalho seu guardado aqui. Mude a pasta de lugar, ou apague-a, e tente de novo: {}",
                place.display()
            ));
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
