use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::request::Identity;
use crate::shelf::{table, words};

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    NotThere,
    Forgotten,
    NoPower,
    SameGroup,
    NotNewer,
    NeverHadABridge,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deletion {
    Now,
    AfterAWait,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Standing {
    Full,
    Loose,
    Forgotten,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Machine {
    entered: u64,
    age: u64,
    standing: Standing,
    owned_when_forgotten: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Bridge {
    #[serde(with = "words")]
    said_by: BTreeSet<Identity>,
    was_whole: bool,
}

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Account {
    #[serde(with = "table")]
    machines: BTreeMap<Identity, Machine>,
    #[serde(with = "table")]
    bridges: BTreeMap<(Identity, Identity), Bridge>,
    #[serde(with = "words")]
    forgotten_by: BTreeSet<(Identity, Identity)>,
    has_no_owner: bool,
    next: u64,
}

shows_only_its_name!(Account);

impl Account {
    pub const fn has_no_owner(&self) -> bool {
        self.has_no_owner
    }

    pub fn enter(&mut self, machine: Identity) {
        if !self.machines.contains_key(&machine) {
            let age = self.draw();
            let standing = Standing::Full;
            let new = Machine {
                entered: age,
                age,
                standing,
                owned_when_forgotten: false,
            };
            self.machines.insert(machine, new);
        }
    }

    pub fn count(&self) -> (usize, usize) {
        let all = self.machines.values();
        let forgotten = all.filter(|it| it.standing == Standing::Forgotten).count();
        (self.machines.len() - forgotten, forgotten)
    }

    pub fn machines(&self) -> impl Iterator<Item = Identity> {
        self.machines.keys().copied()
    }

    pub fn has(&self, machine: Identity) -> bool {
        self.machines.contains_key(&machine)
    }

    pub fn is_forgotten(&self, machine: Identity) -> bool {
        self.standing(machine) == Some(Standing::Forgotten)
    }

    pub fn number_of(&self, machine: Identity) -> Option<u64> {
        self.machines.get(&machine).map(|it| it.entered)
    }

    pub fn with_number(&self, number: u64) -> Result<Identity, Refused> {
        let mut machines = self.machines.iter();
        let found = machines.find(|(_, it)| it.entered == number);
        found.map(|(id, _)| *id).ok_or(Refused::NotThere)
    }

    pub fn met(&self, one: Identity, other: Identity) -> bool {
        let bridge = self.bridges.get(&pair(one, other));
        bridge.is_some_and(|it| it.was_whole || it.said_by.len() == 2)
    }

    pub fn sees(&self, one: Identity, other: Identity) -> bool {
        one == other || !self.is_forgotten(one) || self.forgotten_by.contains(&(other, one))
    }

    pub fn forgot(&self, by: Identity, gone: Identity) -> bool {
        self.forgotten_by.contains(&(by, gone))
    }

    pub fn has_a_mailbox(&self, one: Identity, other: Identity) -> bool {
        self.forgot(one, other) || self.forgot(other, one)
    }

    pub fn is_loose(&self, machine: Identity) -> bool {
        let machine = self.machines.get(&machine);
        machine.is_some_and(|it| it.standing == Standing::Loose)
    }

    pub fn may_join(&self, machine: Identity) -> bool {
        self.has(machine) && !self.is_forgotten(machine)
    }

    pub fn has_bridge(&self, one: Identity, other: Identity) -> bool {
        self.bridge(one, other)
            .is_some_and(|bridge| bridge.said_by.len() == 2)
    }

    pub fn say_bridge(&mut self, by: Identity, with: Identity) -> Result<(), Refused> {
        for machine in [by, with] {
            match self.standing(machine) {
                None => return Err(Refused::NotThere),
                Some(Standing::Forgotten) => return Err(Refused::Forgotten),
                Some(_) => {}
            }
        }
        if by == with {
            return Err(Refused::SameGroup);
        }
        let bridge = self.bridges.entry(pair(by, with)).or_default();
        bridge.said_by.insert(by);
        if bridge.said_by.len() == 2 {
            bridge.was_whole = true;
            self.give_power_to_kin_of(by);
        }
        Ok(())
    }

    pub fn undo_bridge(&mut self, by: Identity, with: Identity) {
        if let Some(bridge) = self.bridges.get_mut(&pair(by, with)) {
            bridge.said_by.clear();
        }
    }

    pub fn forget(&mut self, by: Identity, gone: Identity) -> Result<(), Refused> {
        if !self.has(by) || !self.has(gone) {
            return Err(Refused::NotThere);
        }
        if !self.had_a_bridge(by, gone) {
            return Err(Refused::NeverHadABridge);
        }
        let forgets_back = self.is_forgotten(by);
        if forgets_back && !self.forgotten_by.contains(&(gone, by)) {
            return Err(Refused::Forgotten);
        }
        let owned = |it: &Machine| it.owned_when_forgotten;
        self.has_no_owner |= forgets_back && self.machines.get(&by).is_some_and(owned);
        self.forgotten_by.insert((by, gone));
        self.undo_bridge(by, gone);
        if self.is_forgotten(gone) {
            return Ok(());
        }
        let mut left = self.kin_of(gone);
        let age = self.age_of(&left);
        let had_power = self.standing(gone) == Some(Standing::Full);
        let was_the_oldest = self.is_of_the_oldest(gone);
        self.put(gone, Standing::Forgotten);
        if let Some(it) = self.machines.get_mut(&gone) {
            it.owned_when_forgotten = was_the_oldest;
        }
        left.remove(&gone);
        let first = left.iter().min_by_key(|it| self.entered(**it)).copied();
        let keepers = match first {
            Some(first) if had_power && !forgets_back => self.kin_of(first),
            _ => BTreeSet::new(),
        };
        for &member in left.difference(&keepers) {
            self.put(member, Standing::Loose);
        }
        self.give_age(&keepers, age);
        self.has_no_owner |= was_the_oldest && keepers.is_empty();
        Ok(())
    }

    pub fn was_not_me(&mut self, by: Identity, gone: Identity) -> Result<(), Refused> {
        match self.standing(by) {
            None => return Err(Refused::NotThere),
            Some(Standing::Full) if !self.has_no_owner => {}
            Some(_) => return Err(Refused::NoPower),
        }
        let ours = self.kin_of(by);
        let theirs = self.kin_of(gone);
        match self.standing(gone) {
            None => return Err(Refused::NotThere),
            Some(Standing::Forgotten) => return Err(Refused::Forgotten),
            Some(_) if ours.contains(&gone) => return Err(Refused::SameGroup),
            Some(Standing::Full) if self.age_of(&theirs) <= self.age_of(&ours) => {
                return Err(Refused::NotNewer);
            }
            Some(_) => {}
        }
        self.machines.remove(&gone);
        self.bridges.retain(|(a, b), _| *a != gone && *b != gone);
        self.forgotten_by.retain(|(a, b)| *a != gone && *b != gone);
        Ok(())
    }

    pub fn deletion_by(&self, by: Identity) -> Result<Deletion, Refused> {
        if !self.has(by) {
            return Err(Refused::NotThere);
        }
        Ok(if self.is_of_the_oldest(by) {
            Deletion::Now
        } else {
            Deletion::AfterAWait
        })
    }

    pub fn is_alone(&self, machine: Identity) -> bool {
        self.machines().eq([machine])
    }

    pub fn deletes_now(&self, by: Identity) -> bool {
        self.is_alone(by) || self.deletion_by(by) == Ok(Deletion::Now)
    }

    pub fn linked_to(&self, machine: Identity) -> BTreeSet<Identity> {
        self.kin_of(machine)
    }

    pub fn may_cancel_a_deletion(&self, by: Identity) -> bool {
        self.is_of_the_oldest(by)
    }

    fn is_of_the_oldest(&self, by: Identity) -> bool {
        if self.has_no_owner || self.standing(by) != Some(Standing::Full) {
            return false;
        }
        let full = self.machines.values();
        let full = full.filter(|it| it.standing == Standing::Full);
        self.age_of(&self.kin_of(by)) == full.map(|it| it.age).min()
    }

    fn standing(&self, machine: Identity) -> Option<Standing> {
        self.machines.get(&machine).map(|it| it.standing)
    }

    fn put(&mut self, machine: Identity, standing: Standing) {
        let age = self.draw();
        if let Some(it) = self.machines.get_mut(&machine) {
            it.age = age;
            it.standing = standing;
        }
    }

    fn give_power_to_kin_of(&mut self, machine: Identity) {
        let kin = self.kin_of(machine);
        let has_power = |it: &&Identity| self.standing(**it) == Some(Standing::Full);
        let with_power: BTreeSet<Identity> = kin.iter().filter(has_power).copied().collect();
        let age = self.age_of(&with_power);
        if age.is_none() {
            return;
        }
        for member in &kin {
            if let Some(it) = self.machines.get_mut(member) {
                it.standing = Standing::Full;
            }
        }
        self.give_age(&kin, age);
    }

    fn give_age(&mut self, machines: &BTreeSet<Identity>, age: Option<u64>) {
        for machine in machines {
            if let (Some(it), Some(age)) = (self.machines.get_mut(machine), age) {
                it.age = age;
            }
        }
    }

    fn entered(&self, machine: Identity) -> Option<u64> {
        self.machines.get(&machine).map(|it| it.entered)
    }

    fn kin_of(&self, machine: Identity) -> BTreeSet<Identity> {
        let mut kin = BTreeSet::from([machine]);
        if !self.may_join(machine) {
            return kin;
        }
        let mut to_see = vec![machine];
        while let Some(from) = to_see.pop() {
            for &other in self.machines.keys() {
                let is_kin = self.may_join(other) && self.had_a_bridge(from, other);
                if is_kin && kin.insert(other) {
                    to_see.push(other);
                }
            }
        }
        kin
    }

    fn age_of(&self, group: &BTreeSet<Identity>) -> Option<u64> {
        let ages = group.iter().filter_map(|it| self.machines.get(it));
        ages.map(|it| it.age).min()
    }

    fn had_a_bridge(&self, one: Identity, other: Identity) -> bool {
        self.bridge(one, other).is_some_and(|it| it.was_whole)
    }

    fn bridge(&self, one: Identity, other: Identity) -> Option<&Bridge> {
        self.bridges.get(&pair(one, other))
    }

    const fn draw(&mut self) -> u64 {
        self.next += 1;
        self.next
    }
}

fn pair(one: Identity, other: Identity) -> (Identity, Identity) {
    (one.min(other), one.max(other))
}
