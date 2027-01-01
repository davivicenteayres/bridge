use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::called::Called;
use crate::computers::{ForgotYou, Listed};
use crate::forgetting::{Mail, Notice, Stand, Standing, ToDeliver};
use crate::joining::{JoinKeys, delete_left_keys};
use crate::marks::Marks;
use crate::order::OrderSignature;
use crate::peers::{MachineId, Peer};
use crate::roads::Bridges;
use crate::roster::{Roster, RosterError, is_of_the_disk};
use crate::starting_again::Again;

pub type Transcript = [u8; 32];
pub type TellControllers = Box<dyn Fn(BTreeSet<MachineId>) + Send + Sync>;

pub trait Members: Send + Sync {
    fn waiting(&self, now: u64) -> Vec<MachineId>;
    fn transcript_of(&self, machine: MachineId) -> Option<Transcript>;
    fn met(&self, machine: MachineId, said: &Transcript, now: u64) -> Result<Peer, RosterError>;
    fn leave(&self, machine: MachineId, how: Leaving) -> Result<Vec<MachineId>, RosterError>;
    fn look_again(&self) {}
    fn to_tell(&self, _machine: MachineId) -> Vec<Notice> {
        Vec::new()
    }
    fn hear(
        &self,
        _from: MachineId,
        _notice: &Notice,
    ) -> Result<(Notice, Vec<MachineId>), RosterError> {
        Err(RosterError::NotThere)
    }
    fn heard(&self, _from: MachineId, _said: &[Notice]) -> Result<(), RosterError> {
        Err(RosterError::NotThere)
    }
    fn forget_with(
        &self,
        _machine: MachineId,
        _orders: &[ToDeliver],
    ) -> Result<Vec<MachineId>, RosterError> {
        Err(RosterError::NotThere)
    }
    fn to_sign(&self, _gone: MachineId) -> Vec<(String, Standing)> {
        Vec::new()
    }
    fn obey(&self, _order: &Stand) -> Result<Vec<MachineId>, RosterError> {
        Err(RosterError::NotThere)
    }
    fn keep_to_deliver(&self, _from: MachineId, _order: &ToDeliver) -> Result<(), RosterError> {
        Err(RosterError::NotThere)
    }
    fn to_deliver(&self, _machine: MachineId) -> Vec<ToDeliver> {
        Vec::new()
    }
    fn was_delivered(&self, _order: &ToDeliver) -> Result<(), RosterError> {
        Err(RosterError::NotThere)
    }
    fn not_told(&self) -> BTreeMap<MachineId, BTreeSet<MachineId>> {
        BTreeMap::new()
    }
    fn gone(&self) -> BTreeMap<MachineId, bool> {
        BTreeMap::new()
    }
    fn shown_out(&self) -> Vec<MachineId> {
        Vec::new()
    }
    fn who_ordered(&self, _gone: MachineId) -> Option<MachineId> {
        None
    }
    fn notice_of(&self, _gone: MachineId) -> Option<Notice> {
        None
    }
    fn was_forgotten_by(
        &self,
        _by: MachineId,
        _signature: OrderSignature,
        _ordered_by: Option<MachineId>,
    ) -> Result<Vec<MachineId>, RosterError> {
        Err(RosterError::NotThere)
    }
    fn forgotten_by(&self) -> Vec<MachineId> {
        Vec::new()
    }
    fn who_forgot_us(&self) -> Vec<ForgotYou> {
        Vec::new()
    }
    fn who_controls(&self) -> BTreeMap<MachineId, bool> {
        BTreeMap::new()
    }
    fn mail(&self) -> BTreeMap<MachineId, Mail> {
        BTreeMap::new()
    }
    fn start_again(
        &self,
        _again: Again,
        _is_free: &dyn Fn() -> bool,
    ) -> Result<BTreeSet<MachineId>, RosterError> {
        Err(RosterError::NotThere)
    }
    fn controls(&self, _machine: MachineId) -> bool {
        false
    }
    fn marked_bridges(&self) -> Option<Bridges> {
        None
    }
    fn goes_with(&self, _machine: MachineId) -> BTreeSet<MachineId> {
        BTreeSet::new()
    }
    fn is_called(&self, _machine: MachineId, _called: Called) {}
    fn listed(&self, _now: u64) -> Vec<Listed> {
        Vec::new()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leaving {
    Forgotten,
    TakenOut,
}

pub struct Book<K> {
    list: Arc<Mutex<Roster<K>>>,
    tell: TellControllers,
    bridges: Bridges,
    cut: Mutex<BTreeSet<MachineId>>,
}

impl<K: JoinKeys + Send> Book<K> {
    pub fn new(list: Arc<Mutex<Roster<K>>>, tell: TellControllers) -> Self {
        let folder = list.lock().unwrap_or_else(PoisonError::into_inner);
        let bridges = Bridges::with(Marks::at(folder.folder()));
        drop(folder);
        let book = Self {
            list,
            tell,
            bridges,
            cut: Mutex::default(),
        };
        book.publish(&book.list());
        book
    }

    pub fn bridges(&self) -> Bridges {
        self.bridges.clone()
    }

    fn publish(&self, list: &Roster<K>) {
        let still_listed = list.machines();
        let mut cut = self.cut();
        cut.retain(|machine| still_listed.contains(machine));
        let mut bridged = list.bridged();
        bridged.retain(|machine, _| !cut.contains(machine));
        self.bridges.put(bridged);
        (self.tell)(list.controllers().difference(&cut).copied().collect());
    }

    fn cuts(
        &self,
        machine: MachineId,
        leave: impl FnOnce(&mut Roster<K>) -> Result<Vec<String>, RosterError>,
    ) -> Result<Vec<MachineId>, RosterError> {
        self.cut().insert(machine);
        self.bridges.cut(machine);
        let mut list = self.list();
        let before = list.machines();
        let left = leave(&mut list);
        self.publish(&list);
        left?;
        let after = list.machines();
        let _ = delete_left_keys(&mut list);
        Ok(before.difference(&after).copied().collect())
    }

    fn cut(&self) -> MutexGuard<'_, BTreeSet<MachineId>> {
        self.cut.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn list(&self) -> MutexGuard<'_, Roster<K>> {
        self.list.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl<K: JoinKeys + Send> Members for Book<K> {
    fn marked_bridges(&self) -> Option<Bridges> {
        Some(self.bridges.clone())
    }

    fn waiting(&self, now: u64) -> Vec<MachineId> {
        self.list().waiting(now).collect()
    }

    fn transcript_of(&self, machine: MachineId) -> Option<Transcript> {
        self.list().transcript_of(machine)
    }

    fn met(&self, machine: MachineId, said: &Transcript, now: u64) -> Result<Peer, RosterError> {
        let mut list = self.list();
        list.met(machine, said, now)?;
        let peer = list.peers().get(machine).cloned();
        self.publish(&list);
        peer.ok_or(RosterError::NotThere)
    }

    fn leave(&self, machine: MachineId, how: Leaving) -> Result<Vec<MachineId>, RosterError> {
        self.cuts(machine, |list| match how {
            Leaving::Forgotten => list.forget(machine),
            Leaving::TakenOut => list.take_out(machine),
        })
    }

    fn forget_with(
        &self,
        machine: MachineId,
        orders: &[ToDeliver],
    ) -> Result<Vec<MachineId>, RosterError> {
        self.cuts(machine, |list| list.forget_with(machine, orders))
    }

    fn to_sign(&self, gone: MachineId) -> Vec<(String, Standing)> {
        self.list().to_sign(gone)
    }

    fn obey(&self, order: &Stand) -> Result<Vec<MachineId>, RosterError> {
        let mut list = self.list();
        let before = list.machines();
        let obeyed = list.obey(order);
        if obeyed.as_ref().is_err_and(|why| is_of_the_disk(*why)) {
            self.cut().insert(order.gone);
        }
        self.publish(&list);
        obeyed?;
        let after = list.machines();
        let _ = delete_left_keys(&mut list);
        Ok(before.difference(&after).copied().collect())
    }

    fn keep_to_deliver(&self, from: MachineId, order: &ToDeliver) -> Result<(), RosterError> {
        self.list().keep_to_deliver(from, order)
    }

    fn to_deliver(&self, machine: MachineId) -> Vec<ToDeliver> {
        self.list().to_deliver(machine)
    }

    fn was_delivered(&self, order: &ToDeliver) -> Result<(), RosterError> {
        self.list().was_delivered(order)
    }

    fn look_again(&self) {
        self.publish(&self.list());
    }

    fn to_tell(&self, machine: MachineId) -> Vec<Notice> {
        self.list().to_tell(machine)
    }

    fn hear(
        &self,
        from: MachineId,
        notice: &Notice,
    ) -> Result<(Notice, Vec<MachineId>), RosterError> {
        let mut list = self.list();
        let before = list.machines();
        let heard = list.hear(from, notice);
        if heard.as_ref().is_err_and(|why| is_of_the_disk(*why)) {
            self.cut().insert(notice.gone);
        }
        self.publish(&list);
        let (ours, _) = heard?;
        let after = list.machines();
        let _ = delete_left_keys(&mut list);
        Ok((ours, before.difference(&after).copied().collect()))
    }

    fn heard(&self, from: MachineId, said: &[Notice]) -> Result<(), RosterError> {
        let mut list = self.list();
        list.heard(from, said)?;
        self.publish(&list);
        Ok(())
    }

    fn gone(&self) -> BTreeMap<MachineId, bool> {
        self.list().gone()
    }

    fn not_told(&self) -> BTreeMap<MachineId, BTreeSet<MachineId>> {
        self.list().not_told()
    }

    fn shown_out(&self) -> Vec<MachineId> {
        self.list().shown_out().collect()
    }

    fn who_ordered(&self, gone: MachineId) -> Option<MachineId> {
        self.list().who_ordered(gone)
    }

    fn notice_of(&self, gone: MachineId) -> Option<Notice> {
        self.list().notice_of(gone)
    }

    fn was_forgotten_by(
        &self,
        by: MachineId,
        signature: OrderSignature,
        ordered_by: Option<MachineId>,
    ) -> Result<Vec<MachineId>, RosterError> {
        let mut list = self.list();
        let before = list.machines();
        list.was_forgotten_by(by, signature, ordered_by)?;
        self.publish(&list);
        let after = list.machines();
        let _ = delete_left_keys(&mut list);
        Ok(before.difference(&after).copied().collect())
    }

    fn forgotten_by(&self) -> Vec<MachineId> {
        self.list().forgotten_by().collect()
    }

    fn who_forgot_us(&self) -> Vec<ForgotYou> {
        self.list().who_forgot_us().collect()
    }

    fn who_controls(&self) -> BTreeMap<MachineId, bool> {
        self.list().who_controls()
    }

    fn mail(&self) -> BTreeMap<MachineId, Mail> {
        self.list().mail()
    }

    fn start_again(
        &self,
        again: Again,
        is_free: &dyn Fn() -> bool,
    ) -> Result<BTreeSet<MachineId>, RosterError> {
        let mut list = self.list();
        K::start_again(&mut list, again, is_free)?;
        let left = list.machines();
        self.cut().extend(&left);
        self.publish(&list);
        Ok(left)
    }

    fn controls(&self, machine: MachineId) -> bool {
        let list = self.list();
        list.controllers().contains(&machine) && !self.cut().contains(&machine)
    }

    fn goes_with(&self, machine: MachineId) -> BTreeSet<MachineId> {
        let mut going = self.list().leaving_with(machine);
        going.remove(&machine);
        going
    }

    fn is_called(&self, machine: MachineId, called: Called) {
        let mut list = self.list();
        if list.is_called(machine, called) == Ok(true) {
            self.publish(&list);
        }
    }

    fn listed(&self, now: u64) -> Vec<Listed> {
        let list = self.list();
        let cut = self.cut();
        let all = list.listed(now);
        all.filter(|it| !cut.contains(&it.machine)).collect()
    }
}
