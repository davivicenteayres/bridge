use std::collections::{BTreeMap, BTreeSet};

use crate::request::Identity;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    NotThere,
    Forgotten,
    SameGroup,
    NotNewer,
    HadABridge,
    NeverHadABridge,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deletion {
    Now,
    AfterAWait,
}

#[derive(Clone, Copy, Debug)]
struct Machine {
    age: u64,
    is_forgotten: bool,
}

#[derive(Clone, Debug, Default)]
struct Bridge {
    said_by: BTreeSet<Identity>,
    was_whole: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Account {
    machines: BTreeMap<Identity, Machine>,
    bridges: BTreeMap<(Identity, Identity), Bridge>,
    next: u64,
}

impl Account {
    pub fn enter(&mut self, machine: Identity) {
        if !self.machines.contains_key(&machine) {
            let age = self.draw();
            let is_forgotten = false;
            self.machines.insert(machine, Machine { age, is_forgotten });
        }
    }

    pub fn has(&self, machine: Identity) -> bool {
        self.machines.contains_key(&machine)
    }

    pub fn is_forgotten(&self, machine: Identity) -> bool {
        self.machines
            .get(&machine)
            .is_some_and(|it| it.is_forgotten)
    }

    pub fn has_bridge(&self, one: Identity, other: Identity) -> bool {
        self.bridge(one, other)
            .is_some_and(|bridge| bridge.said_by.len() == 2)
    }

    pub fn say_bridge(&mut self, by: Identity, with: Identity) -> Result<(), Refused> {
        self.standing(by)?;
        self.standing(with)?;
        if by == with {
            return Err(Refused::SameGroup);
        }
        let bridge = self.bridges.entry(pair(by, with)).or_default();
        bridge.said_by.insert(by);
        bridge.was_whole |= bridge.said_by.len() == 2;
        Ok(())
    }

    pub fn undo_bridge(&mut self, by: Identity, with: Identity) {
        self.keep_the_age_of(by);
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
        self.keep_the_age_of(by);
        self.undo_bridge(by, gone);
        let age = self.draw();
        self.machines.insert(
            gone,
            Machine {
                age,
                is_forgotten: true,
            },
        );
        Ok(())
    }

    pub fn was_not_me(&mut self, by: Identity, gone: Identity) -> Result<(), Refused> {
        self.standing(by)?;
        if !self.has(gone) {
            return Err(Refused::NotThere);
        }
        let ours = self.group_of(by);
        if ours.contains(&gone) {
            return Err(Refused::SameGroup);
        }
        if ours.iter().any(|&machine| self.had_a_bridge(machine, gone)) {
            return Err(Refused::HadABridge);
        }
        let theirs = self.group_of(gone);
        if self.age_of(&theirs) <= self.age_of(&ours) {
            return Err(Refused::NotNewer);
        }
        self.machines.remove(&gone);
        self.bridges.retain(|(a, b), _| *a != gone && *b != gone);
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

    pub fn may_cancel_a_deletion(&self, by: Identity) -> bool {
        self.is_of_the_oldest(by)
    }

    fn is_of_the_oldest(&self, by: Identity) -> bool {
        if self.standing(by).is_err() {
            return false;
        }
        let standing = self.machines.values().filter(|it| !it.is_forgotten);
        let oldest = standing.map(|it| it.age).min();
        self.age_of(&self.group_of(by)) == oldest
    }

    fn standing(&self, machine: Identity) -> Result<(), Refused> {
        match self.machines.get(&machine) {
            None => Err(Refused::NotThere),
            Some(it) if it.is_forgotten => Err(Refused::Forgotten),
            Some(_) => Ok(()),
        }
    }

    fn group_of(&self, machine: Identity) -> BTreeSet<Identity> {
        let mut group = BTreeSet::from([machine]);
        if self.standing(machine).is_err() {
            return group;
        }
        let mut to_see = vec![machine];
        while let Some(from) = to_see.pop() {
            for &other in self.machines.keys() {
                let joins = self.standing(other).is_ok() && self.has_bridge(from, other);
                if joins && group.insert(other) {
                    to_see.push(other);
                }
            }
        }
        group
    }

    fn age_of(&self, group: &BTreeSet<Identity>) -> Option<u64> {
        let ages = group.iter().filter_map(|it| self.machines.get(it));
        ages.map(|it| it.age).min()
    }

    fn keep_the_age_of(&mut self, machine: Identity) {
        let group = self.group_of(machine);
        let Some(age) = self.age_of(&group) else {
            return;
        };
        for member in group {
            if let Some(it) = self.machines.get_mut(&member) {
                it.age = age;
            }
        }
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
