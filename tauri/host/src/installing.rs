use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use tokio::time::timeout;

use crate::called::clean;
use crate::checking::{NotYet, drop_the_copy, has_someone_at, names_in, reads_a_copy};
use crate::crossing::ledger::{Crossing, Ledger, Phase};
use crate::door::{Knock, NoAnswer, Says, Tells};
use crate::hands::moving::now;
use crate::peers::MachineId;
use crate::service::{NAME, System};
use crate::terminal::{Screen, decides};
use crate::updating::{Places, Refused, World, is_noted, sum_of};

#[cfg(test)]
mod tests;

const ANSWERS_IN: Duration = Duration::from_secs(5);
const LOOKS_EVERY: Duration = Duration::from_millis(250);
const NOT_SURE: &str = "Não consegui confirmar que não há um agente mudando de computador. Se houver, ele pode \
                        ficar parado até a Bridge ser instalada outra vez.";
const MAY_STAY_STOPPED: &str =
    "Se tirar a Bridge agora, ele pode ficar parado até ela ser instalada outra vez.";
const LEAVES: &str = "Tirar a Bridge mesmo assim?";
const NOBODY_TO_ASK: &str =
    "Nada mudou. Para a tirar sem esta pergunta: bridge-host uninstall --anyway";
const TORN: &str = "O registro de uma mudança de agente está estragado, e sem o ler não atualizo. Posso pô-lo de \
                    lado e continuar: fica guardado no disco, mas a Bridge deixa de acompanhar essa mudança.";
const SETS_ASIDE: &str = "Pôr de lado e atualizar?";
const NOBODY_TO_SET_ASIDE: &str = "A versão nova não entrou. Para o pôr de lado sem esta pergunta: bridge-host install --set-aside";
const COPY: &str = ".checking";

pub struct Installer<'a, S> {
    pub system: &'a S,
    pub places: &'a Places,
    pub door: Option<PathBuf>,
    pub version: &'a str,
    pub patience: Duration,
    pub sets_aside: bool,
}

fn numbers(version: &str) -> Option<Vec<u64>> {
    version
        .trim()
        .split('.')
        .map(|it| it.parse().ok())
        .collect()
}

pub fn is_older(new: &str, here: &str) -> bool {
    matches!((numbers(new), numbers(here)), (Some(new), Some(here)) if new < here)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Said {
    Nobody,
    Closed,
    Moving,
    NotClear,
}

fn closes_the_service(door: &Path) -> Said {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build();
    runtime.map_or(Said::NotClear, |it| it.block_on(asks_to_close(door)))
}

async fn asks_to_close(door: &Path) -> Said {
    let knock = match Knock::at(door).await {
        Ok(knock) => knock,
        Err(NoAnswer::NobodyThere) if !has_someone_at(door) => return Said::Nobody,
        Err(_) => return Said::NotClear,
    };
    let (mut hears, mut says) = knock.split();
    let asks = async {
        says.say(&Says::Updates).await;
        hears.next().await
    };
    match timeout(ANSWERS_IN, asks).await {
        Ok(Some(Tells::Closed)) => Said::Closed,
        Ok(Some(Tells::Moving)) => Said::Moving,
        _ => Said::NotClear,
    }
}

impl<S: System> Installer<'_, S> {
    fn user(&self, words: &[&str]) -> Option<String> {
        self.system.run("systemctl", &[&["--user"], words].concat())
    }

    fn records(&self, name: &str) -> PathBuf {
        self.places.ours.join(name)
    }

    fn shown(&self, what: &str) -> Option<String> {
        self.user(&["show", NAME, &format!("--property={what}"), "--value"])
    }

    fn is_free_on_disk(&self) -> Result<(), Refused> {
        let is_free = Ledger::has_none_open_at(&self.records("crossings"), now());
        is_free.then_some(()).ok_or(Refused::Crossing)
    }

    pub fn what_moves(&self) -> Moves {
        let said = self
            .door
            .as_deref()
            .map_or(Said::Nobody, closes_the_service);
        let Some(open) = Ledger::unfinished_at(&self.records("crossings")) else {
            return Moves::NotSure;
        };
        if open.is_empty() {
            return if said == Said::Moving {
                Moves::NotSure
            } else {
                Moves::None
            };
        }
        let names = names_in(&self.records("computers"), &self.records(COPY), now());
        Moves::These(open.iter().map(|it| told(it, &names)).collect())
    }

    fn is_the_one_open(&self, sum: &str) -> bool {
        let process = self.shown("MainPID").filter(|it| it != "0");
        let program = process.map(|it| Path::new("/proc").join(it).join("exe"));
        let is_it = program.is_some_and(|it| sum_of(&it).is_ok_and(|it| it == sum));
        is_it && self.door.as_deref().is_some_and(has_someone_at)
    }
}

impl<S: System> World for Installer<'_, S> {
    fn looks_at(&self, _: &Path) -> Result<(), Refused> {
        let installed = self.places.program();
        if let Some(installed) = installed.to_str().filter(|_| installed.exists())
            && let Some(here) = self.system.run(installed, &["version"])
            && is_older(self.version, &here)
        {
            return Err(Refused::Older);
        }
        let aside = self.records(COPY);
        let (list, moves) = (self.records("computers"), self.records("crossings"));
        reads_a_copy(&list, &moves, &aside)
            .map_err(|why| match why {
                NotYet::DoesNotRead(_) => Refused::DoesNotRead,
                NotYet::JournalTorn => Refused::JournalTorn,
                NotYet::NotNow(_) => Refused::NotWritten,
            })
            .or_else(|why| {
                let goes = self.sets_aside && why == Refused::JournalTorn;
                goes.then_some(()).ok_or(why)
            })
    }

    fn closes_the_door(&self) -> Result<(), Refused> {
        match self
            .door
            .as_deref()
            .map_or(Said::Nobody, closes_the_service)
        {
            Said::Closed => Ok(()),
            Said::Moving => Err(Refused::Crossing),
            Said::Nobody | Said::NotClear if self.sets_aside => Ok(()),
            Said::Nobody | Said::NotClear => self.is_free_on_disk(),
        }
    }

    fn is_still_free(&self) -> Result<(), Refused> {
        if self.sets_aside {
            let ledger = Ledger::at(&self.records("crossings"), now());
            let aside = ledger.and_then(|it| it.set_unreadable_aside());
            aside.map_err(|_| Refused::NotWritten)?;
        }
        self.is_free_on_disk()
    }

    fn stops(&self) -> bool {
        self.user(&["stop", NAME]).is_some()
    }

    fn starts(&self) -> bool {
        let _ = self.user(&["reset-failed", NAME]);
        self.user(&["daemon-reload"]).is_some()
            && self.user(&["enable", NAME]).is_some()
            && self.user(&["restart", NAME]).is_some()
    }

    fn answers(&self, sum: &str) -> bool {
        let until = Instant::now() + self.patience;
        loop {
            if self.runs(sum) {
                return true;
            }
            let has_failed = self.shown("ActiveState").as_deref() == Some("failed");
            if has_failed || Instant::now() >= until {
                return false;
            }
            std::thread::sleep(LOOKS_EVERY);
        }
    }

    fn runs(&self, sum: &str) -> bool {
        !is_noted(self.places) && self.is_the_one_open(sum)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Moves {
    None,
    These(Vec<String>),
    NotSure,
}

pub fn told(one: &Crossing, names: &BTreeMap<MachineId, String>) -> String {
    let agent = one.name().and_then(clean);
    let agent = agent.map_or("Um agente".to_owned(), |it| format!("O agente {it}"));
    let there = names
        .get(&one.with)
        .map_or("outro computador", String::as_str);
    match one.phase {
        Phase::Dead => format!("{agent} não chegou a este computador. Falta avisar: {there}."),
        Phase::Arrived => format!("{agent} chegou a este computador. Falta avisar: {there}."),
        Phase::Back => format!("{agent} voltou para este computador. Falta avisar: {there}."),
        _ if one.is_leaving() => format!("{agent} está mudando para: {there}."),
        _ => format!("{agent} está chegando de: {there}."),
    }
}

pub async fn may_set_aside(anyway: bool, screen: &impl Screen) -> bool {
    screen.say(TORN);
    if anyway {
        return true;
    }
    match decides(SETS_ASIDE, screen).await {
        Some(is_yes) => is_yes,
        None => {
            screen.say(NOBODY_TO_SET_ASIDE);
            false
        }
    }
}

impl Moves {
    pub fn were_all_in(&self, shown: &Self) -> bool {
        match (self, shown) {
            (Self::None, _) | (Self::NotSure, Self::NotSure) => true,
            (Self::These(now), Self::These(shown)) => now.iter().all(|it| shown.contains(it)),
            (Self::NotSure | Self::These(_), _) => false,
        }
    }
}

pub async fn may_leave(moves: &Moves, anyway: bool, screen: &impl Screen) -> bool {
    match moves {
        Moves::None => return true,
        Moves::NotSure => screen.say(NOT_SURE),
        Moves::These(lines) => {
            lines.iter().for_each(|it| screen.say(it));
            screen.say(MAY_STAY_STOPPED);
        }
    }
    if anyway {
        return true;
    }
    match decides(LEAVES, screen).await {
        Some(is_yes) => is_yes,
        None => {
            screen.say(NOBODY_TO_ASK);
            false
        }
    }
}

pub fn forgets_the_copy(places: &Places) -> bool {
    drop_the_copy(&places.ours.join(COPY)).is_ok()
}
