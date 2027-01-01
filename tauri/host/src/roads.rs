use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use iroh::{Endpoint, EndpointAddr, RelayUrl};
use tokio::sync::watch;

use crate::account;
use crate::confirm::Role;
use crate::errands::{self, IsFree, Roads};
use crate::hands::{Cancelled, CoreHands};
use crate::link::Link;
use crate::marks::{Mark, Marks};
use crate::members::Transcript;
use crate::net::{CallError, Caller, Host, Road};
use crate::peers::MachineId;
use crate::roster::RosterError;
use crate::signing::NoYes;
use crate::starting_again::Again;
use crate::touch::Settles;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bridged {
    pub there: Role,
    pub exchange: Transcript,
    pub name: String,
    pub is_marked: bool,
}

#[derive(Clone, Default)]
pub struct Bridges {
    marks: Marks,
    open: Arc<watch::Sender<BTreeMap<MachineId, Bridged>>>,
    all: Arc<Mutex<BTreeMap<MachineId, Bridged>>>,
    closed: Arc<watch::Sender<bool>>,
    shut: Arc<Mutex<BTreeSet<MachineId>>>,
}

fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Bridges {
    pub fn with(marks: Marks) -> Self {
        Self {
            marks,
            ..Self::default()
        }
    }

    pub const fn marks(&self) -> &Marks {
        &self.marks
    }

    pub async fn meet(
        &self,
        endpoint: &Endpoint,
        address: EndpointAddr,
        relays: &[RelayUrl],
        bridged: &Bridged,
    ) -> Result<Caller, CallError> {
        let line = Caller::meet(endpoint, address, relays, bridged.exchange).await?;
        self.check(&line, bridged).await?;
        Ok(line)
    }

    pub async fn check(&self, line: &Caller, bridged: &Bridged) -> Result<(), CallError> {
        if !bridged.is_marked {
            return Ok(());
        }
        let machine = line.there();
        let before = self.marks.why_stopped(machine);
        let checked = self.marks.check(line, machine, bridged.exchange).await;
        if self.marks.why_stopped(machine) != before {
            self.show(&held(&self.all));
        }
        checked
    }

    pub fn lets_in(&self, machine: MachineId, mark: Option<Mark>, knows_marks: bool) -> bool {
        let Some(bridged) = self.known(machine).filter(|it| it.is_marked) else {
            return true;
        };
        let is_in = self
            .marks
            .lets_in(machine, bridged.exchange, mark, knows_marks);
        if !is_in {
            self.open.send_modify(|_| ());
        }
        is_in
    }

    pub fn known(&self, machine: MachineId) -> Option<Bridged> {
        held(&self.all).get(&machine).cloned()
    }

    pub fn has_stopped(&self, machine: MachineId) -> bool {
        let is_marked = self.known(machine).is_some_and(|it| it.is_marked);
        is_marked && self.marks.is_stopped(machine)
    }

    pub async fn is_stopped(&self, machine: MachineId) {
        let mut seen = self.open.subscribe();
        let has_ended = seen
            .wait_for(|_| self.marks.is_stopped(machine))
            .await
            .is_err();
        if has_ended {
            std::future::pending().await
        }
    }

    pub fn put(&self, all: BTreeMap<MachineId, Bridged>) {
        held(&self.shut).retain(|machine| all.contains_key(machine));
        let mut kept = held(&self.all);
        for (machine, now) in all.iter().filter(|(_, it)| it.is_marked) {
            if kept.get(machine).map(|it| it.exchange) != Some(now.exchange) {
                self.marks.starts(*machine, now.exchange);
            }
        }
        if kept.is_empty() {
            self.marks.sweep(&all.keys().copied().collect());
        }
        *kept = all;
        self.show(&kept);
    }

    pub fn cut(&self, machine: MachineId) {
        let mut kept = held(&self.all);
        kept.remove(&machine);
        self.show(&kept);
    }

    pub fn close(&self, is_closed: bool) {
        let kept = held(&self.all);
        self.closed.send_replace(is_closed);
        self.show(&kept);
    }

    fn show(&self, kept: &BTreeMap<MachineId, Bridged>) {
        let shown = if self.is_closed() {
            BTreeMap::new()
        } else {
            let mut shown = kept.clone();
            shown.retain(|machine, _| !self.marks.is_stopped(*machine));
            shown
        };
        self.open.send_replace(shown);
    }

    pub fn is_closed(&self) -> bool {
        *self.closed.borrow()
    }

    pub async fn while_open<T>(&self, work: impl Future<Output = T>) -> Option<T> {
        let mut closed = self.closed.subscribe();
        tokio::select! {
            biased;
            _ = closed.wait_for(|it| *it) => None,
            done = work => Some(done),
        }
    }

    pub fn all_machines(&self) -> BTreeSet<MachineId> {
        held(&self.all).keys().copied().collect()
    }

    pub fn shut_us_out(&self, machine: MachineId) {
        if held(&self.shut).insert(machine) {
            self.open.send_modify(|_| ());
        }
    }

    pub fn has_shut_us_out(&self, machine: MachineId) -> bool {
        held(&self.shut).contains(&machine)
    }

    pub fn of(&self, machine: MachineId) -> Option<Bridged> {
        self.open.borrow().get(&machine).cloned()
    }

    pub fn machines(&self) -> BTreeSet<MachineId> {
        self.open.borrow().keys().copied().collect()
    }

    pub fn seen(&self) -> watch::Receiver<BTreeMap<MachineId, Bridged>> {
        self.open.subscribe()
    }

    pub async fn gone(&self, machine: MachineId, exchange: Transcript) {
        let mut seen = self.open.subscribe();
        let is_gone = |all: &BTreeMap<MachineId, Bridged>| {
            all.get(&machine).map(|bridged| bridged.exchange) != Some(exchange)
        };
        drop(seen.wait_for(is_gone).await);
    }
}

#[derive(Clone, Debug, Default)]
pub struct Found {
    addresses: BTreeMap<MachineId, EndpointAddr>,
    searched: BTreeSet<MachineId>,
    fresh: BTreeSet<MachineId>,
    letters: BTreeMap<MachineId, u64>,
}

impl Found {
    pub fn addresses(&self) -> impl Iterator<Item = (MachineId, &EndpointAddr)> {
        self.addresses.iter().map(|(machine, it)| (*machine, it))
    }

    pub fn letters(&self, machine: MachineId) -> u64 {
        self.letters.get(&machine).copied().unwrap_or(0)
    }
}

#[derive(Clone, Default)]
pub struct Addresses(Arc<watch::Sender<Found>>);

impl Addresses {
    pub fn put(&self, machine: MachineId, address: EndpointAddr) -> bool {
        if machine != MachineId::new(*address.id.as_bytes()) {
            return false;
        }
        self.0.send_if_modified(|all| {
            let is_new = all.addresses.get(&machine) != Some(&address);
            all.addresses.insert(machine, address);
            all.fresh.insert(machine);
            *all.letters.entry(machine).or_default() += 1;
            is_new
        });
        true
    }

    pub fn put_old(&self, machine: MachineId, address: EndpointAddr) {
        self.0.send_modify(|all| {
            all.addresses.entry(machine).or_insert(address);
        });
    }

    pub fn drop_expired(&self, expired: &BTreeMap<MachineId, u64>) {
        self.0.send_if_modified(|all| {
            let before = all.addresses.len();
            for (machine, letters) in expired {
                if all.letters(*machine) == *letters {
                    all.addresses.remove(machine);
                    all.fresh.remove(machine);
                }
            }
            all.addresses.len() != before
        });
    }

    pub fn is_fresh(&self, machine: MachineId) -> bool {
        self.0.borrow().fresh.contains(&machine)
    }

    pub fn keep_only(&self, machines: &BTreeSet<MachineId>) {
        self.0.send_if_modified(|all| {
            let before = all.addresses.len();
            all.addresses
                .retain(|machine, _| machines.contains(machine));
            all.searched.retain(|machine| machines.contains(machine));
            all.fresh.retain(|machine| machines.contains(machine));
            all.addresses.len() != before
        });
    }

    pub fn were_searched(&self, machines: &BTreeSet<MachineId>) {
        self.0.send_if_modified(|all| {
            let is_new = !machines.is_subset(&all.searched);
            all.searched.extend(machines);
            is_new
        });
    }

    pub fn was_searched(&self, machine: MachineId) -> bool {
        self.0.borrow().searched.contains(&machine)
    }

    pub fn of(&self, machine: MachineId) -> Option<EndpointAddr> {
        self.0.borrow().addresses.get(&machine).cloned()
    }

    pub fn seen(&self) -> watch::Receiver<Found> {
        self.0.subscribe()
    }
}

pub struct Ways {
    pub endpoint: Endpoint,
    pub relays: Vec<RelayUrl>,
    pub link: Arc<Link>,
    pub addresses: Addresses,
    pub bridges: Bridges,
    pub host: Arc<Host>,
}

impl Ways {
    async fn answers(&self, machine: MachineId) -> bool {
        let known = self.bridges.of(machine).zip(self.addresses.of(machine));
        let Some((bridged, address)) = known else {
            return false;
        };
        let met = self
            .bridges
            .meet(&self.endpoint, address, &self.relays, &bridged);
        self.bridges
            .while_open(met)
            .await
            .is_some_and(|it| it.is_ok())
    }
}

#[derive(Clone)]
pub struct Settler {
    pub hands: CoreHands,
    pub ways: Arc<Ways>,
}

impl Settles for Settler {
    fn is_open_with(&self, machine: MachineId) -> bool {
        self.hands.is_open_with(machine)
    }

    async fn settle(&self, machine: MachineId) {
        if !self.ways.answers(machine).await {
            return;
        }
        if let Some(road) = self.ways.to(machine, None) {
            errands::settle(&self.ways.link, &self.hands, &road).await;
        }
    }
}

impl Roads for Ways {
    type Road = Road<here::Signer, here::Signer>;

    fn to(&self, machine: MachineId, errand: Option<u64>) -> Option<Self::Road> {
        let bridged = self.bridges.of(machine)?;
        let address = self.addresses.of(machine)?;
        let signer = here::signer(&self.link, errand, &bridged.name);
        let confirmer = signer.clone();
        let (endpoint, relays) = (self.endpoint.clone(), self.relays.clone());
        let road = Road::new(endpoint, address, relays, bridged.there, signer, confirmer);
        Some(road.of_bridge(self.bridges.clone(), bridged))
    }

    async fn forget(
        &self,
        machine: MachineId,
        errand: u64,
        is_cancelled: Cancelled<'_>,
    ) -> Result<bool, NoYes> {
        let signer = |bridge: &str| here::signer(&self.link, Some(errand), bridge);
        let forgets = self.host.forget_confirmed(machine, signer, is_cancelled);
        let has_left = forgets.await?;
        if let Some(names) = self.host.names().filter(|_| has_left) {
            drop(names.give(machine, ""));
        }
        Ok(has_left)
    }

    async fn name(&self, machine: MachineId, name: String) -> Result<(), account::Why> {
        self.host.name_computer(machine, name).await
    }

    async fn start_again(&self, is_free: IsFree) -> Result<(), RosterError> {
        self.host.start_again(Again::WasForgotten, is_free).await
    }
}

#[cfg(any(unix, feature = "keys-from-the-bridge"))]
mod here {
    use std::sync::Arc;

    use crate::link::{Link, LinkSigner};

    pub type Signer = LinkSigner;

    pub fn signer(link: &Arc<Link>, errand: Option<u64>, bridge: &str) -> Signer {
        link.signer(errand, bridge)
    }
}

#[cfg(all(windows, not(feature = "keys-from-the-bridge")))]
mod here {
    use std::sync::Arc;

    use bridge_win_sys::BridgeName;

    use crate::chip::{ChipSigner, yes_here};
    use crate::link::{Link, ToBridge};
    use crate::signing::{Confirmer, NoYes, OrderSigner, ToConfirm, Unsigned};

    #[derive(Clone)]
    pub struct Signer {
        bridge: String,
        errand: Option<u64>,
        link: Arc<Link>,
    }

    struct OpenBox(Signer);

    impl OpenBox {
        fn of(signer: &Signer) -> Self {
            signer.says_box(true);
            Self(signer.clone())
        }
    }

    impl Drop for OpenBox {
        fn drop(&mut self) {
            self.0.says_box(false);
        }
    }

    impl Signer {
        fn says_box(&self, is_open: bool) {
            if let Some(errand) = self.errand {
                self.link.say(&ToBridge::Confirming { errand, is_open });
            }
        }
    }

    pub fn signer(link: &Arc<Link>, errand: Option<u64>, bridge: &str) -> Signer {
        Signer {
            bridge: bridge.to_owned(),
            errand,
            link: Arc::clone(link),
        }
    }

    impl OrderSigner for Signer {
        async fn sign(&self, order: &Unsigned) -> Option<[u8; 64]> {
            if let (Some(errand), Some(crossing)) = (self.errand, order.crossing()) {
                self.link.say(&ToBridge::Crosses { errand, crossing });
            }
            let order = order.clone();
            let signed = tokio::task::spawn_blocking(move || {
                ChipSigner::open(order.from).ok()?.sign_order(&order)
            });
            signed.await.ok()?
        }
    }

    impl Confirmer for Signer {
        async fn confirm(&self, what: &ToConfirm) -> Result<Vec<u8>, NoYes> {
            let bridge = BridgeName::new(&self.bridge).ok_or(NoYes::Failed)?;
            let _open = OpenBox::of(self);
            yes_here(bridge, what.text()).await
        }
    }
}
