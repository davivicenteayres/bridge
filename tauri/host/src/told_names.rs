use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};
use tokio::sync::watch;

use crate::account::Seen;
use crate::called::clean;
use crate::computers::Listed;
use crate::peers::MachineId;

const MOST: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ToldName {
    pub number: u64,
    pub name: String,
}

#[derive(Default)]
struct Kept {
    numbers: BTreeMap<MachineId, u64>,
    unmet: BTreeSet<u64>,
    told: BTreeMap<MachineId, BTreeMap<u64, String>>,
}

#[derive(Default)]
pub struct ToldNames {
    kept: Mutex<Kept>,
    changed: watch::Sender<()>,
}

impl ToldNames {
    fn held(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn account_is(&self, seen: &Seen) {
        let others = seen.machines.iter();
        let others = others.filter(|it| !it.is_you && !it.is_forgotten);
        let (mut numbers, mut unmet) = (BTreeMap::new(), BTreeSet::new());
        for one in others {
            match one.machine {
                Some(machine) => drop(numbers.insert(machine, one.number)),
                None => drop(unmet.insert(one.number)),
            }
        }
        let mut kept = self.held();
        (kept.numbers, kept.unmet) = (numbers, unmet);
        drop(kept);
        self.changed.send_replace(());
    }

    pub fn account_is_gone(&self) {
        *self.held() = Kept::default();
        self.changed.send_replace(());
    }

    pub fn to_tell(&self, listed: &[Listed], to: MachineId) -> Vec<ToldName> {
        let kept = self.held();
        let met = listed.iter().filter(|it| !it.waiting && it.machine != to);
        let named = met.filter_map(|it| {
            Some(ToldName {
                number: *kept.numbers.get(&it.machine)?,
                name: it.name.as_deref().and_then(clean)?,
            })
        });
        named.take(MOST).collect()
    }

    pub fn hears(&self, from: MachineId, names: Vec<ToldName>) {
        let names = names.into_iter().take(MOST);
        let names = names.filter_map(|it| Some((it.number, clean(&it.name)?)));
        self.held().told.insert(from, names.collect());
        self.changed.send_replace(());
    }

    pub fn shown(&self, controlling: &BTreeSet<MachineId>) -> Vec<ToldName> {
        let mut kept = self.held();
        kept.told.retain(|from, _| controlling.contains(from));
        let named = kept.unmet.iter().filter_map(|number| {
            let mut said = kept.told.values().filter_map(|names| names.get(number));
            let name = said.next()?;
            said.all(|other| other == name).then(|| ToldName {
                number: *number,
                name: name.clone(),
            })
        });
        named.collect()
    }

    #[cfg(test)]
    pub fn has_heard(&self, from: MachineId) -> bool {
        self.held().told.contains_key(&from)
    }

    pub fn seen(&self) -> watch::Receiver<()> {
        self.changed.subscribe()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account::Computer;
    use crate::client::System;

    const ONE: MachineId = MachineId::new([1; 32]);
    const TWO: MachineId = MachineId::new([2; 32]);
    const THREE: MachineId = MachineId::new([3; 32]);

    fn account(machines: &[(u64, Option<MachineId>)]) -> Seen {
        let row = |&(number, machine): &(u64, Option<MachineId>)| Computer {
            number,
            since: 1,
            says_it_is: System::Linux,
            machine,
            is_you: number == 1,
            is_linked_to_you: true,
            is_loose: false,
            is_forgotten: number == 9,
            entered_by_code: false,
        };
        Seen {
            account: None,
            has_no_owner: false,
            deletes_now: false,
            may_cancel: false,
            slow_until: None,
            deletion: None,
            not_delivered: Vec::new(),
            links: None,
            machines: machines.iter().map(row).collect(),
        }
    }

    fn listed(machine: MachineId, name: Option<&str>, waiting: bool) -> Listed {
        Listed {
            machine,
            name: name.map(str::to_owned),
            system: None,
            controls: true,
            waiting,
            vouched: BTreeSet::new(),
            stopped: None,
        }
    }

    fn name(number: u64, name: &str) -> ToldName {
        ToldName {
            number,
            name: name.to_owned(),
        }
    }

    #[test]
    fn a_name_is_told_by_number_and_never_of_who_asks_or_still_waits() {
        let names = ToldNames::default();
        names.account_is(&account(&[
            (1, Some(ONE)),
            (2, Some(TWO)),
            (3, Some(THREE)),
        ]));
        let all = [
            listed(TWO, Some("Torre"), false),
            listed(THREE, Some(" Nu\u{202e}vem"), false),
        ];
        assert_eq!(names.to_tell(&all, TWO), [name(3, "Nuvem")]);
        let all = [listed(TWO, None, false), listed(THREE, Some("Nuvem"), true)];
        assert_eq!(names.to_tell(&all, ONE), []);
        let unknown = [listed(MachineId::new([8; 32]), Some("Outro"), false)];
        assert_eq!(names.to_tell(&unknown, ONE), []);
    }

    #[test]
    fn only_one_never_met_takes_a_told_name_and_two_that_disagree_give_none() {
        let names = ToldNames::default();
        names.account_is(&account(&[
            (1, Some(ONE)),
            (2, Some(TWO)),
            (4, None),
            (9, None),
        ]));
        let both = BTreeSet::from([TWO, THREE]);
        names.hears(
            TWO,
            vec![
                name(1, "Eu"),
                name(2, "Falso"),
                name(4, "Port\u{200b}átil"),
                name(9, "Ido"),
                name(7, "Nada"),
            ],
        );
        assert_eq!(names.shown(&both), [name(4, "Portátil")]);
        names.hears(THREE, vec![name(4, "Portátil")]);
        assert_eq!(names.shown(&both), [name(4, "Portátil")]);
        names.hears(THREE, vec![name(4, "MacBook")]);
        assert_eq!(names.shown(&both), []);
        assert_eq!(names.shown(&BTreeSet::from([TWO])), [name(4, "Portátil")]);
        names.hears(TWO, Vec::new());
        assert_eq!(names.shown(&both), []);
    }

    #[test]
    fn what_one_told_goes_with_it_and_with_the_account() {
        let names = ToldNames::default();
        let seen = account(&[(1, Some(ONE)), (2, Some(TWO)), (4, None)]);
        names.account_is(&seen);
        names.hears(TWO, vec![name(4, "Portátil")]);
        assert_eq!(names.shown(&BTreeSet::new()), []);
        assert_eq!(names.shown(&BTreeSet::from([TWO])), []);
        names.hears(TWO, vec![name(4, "Portátil")]);
        names.account_is_gone();
        names.account_is(&seen);
        assert_eq!(names.shown(&BTreeSet::from([TWO])), []);
    }
}
