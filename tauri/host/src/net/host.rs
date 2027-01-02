use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::UNIX_EPOCH;

use iroh::endpoint::{ConnectingError, Connection, Incoming, ReadToEndError, RecvStream};
use iroh::{Endpoint, EndpointAddr, RelayUrl};
use tokio::sync::{Semaphore, watch};
use tokio::time::{MissedTickBehavior, interval, timeout};

use super::frame::{Frame, LONGEST_FRAME, MARK};
use super::origin::{Crowd, Origin};
use super::{
    ALPN, Answer, Asked, CallError, Caller, FORGOTTEN, Guests, NEWER_LINE, NO_ACCOUNT,
    NOT_AN_ORDER, PATIENCE, PIECE_PATIENCE, Seen, ShownOut, TELL_EVERY, held, machine_of_address,
    peer_of,
};
use crate::about_you::AboutYou;
use crate::account;
use crate::called::Called;
use crate::computers::{ForgotYou, Forgotten, Gone, Listed};
use crate::confirm::Role;
use crate::crossing::ledger::CrossingId;
use crate::desk::{Desk, Line, Moment, Refusal};
use crate::errands::IsFree;
use crate::forgetting::{MOST_AT_ONCE, Mail, Notice, ToDeliver, opened};
use crate::hands::{Followed, Hands, Outcome, Why};
use crate::marks::{Holds, Mark};
use crate::members::{Leaving, Members, Transcript};
use crate::names::Names;
use crate::order::{Action, Base64Bytes, MAX_ORDER_BYTES, OrderSignature};
use crate::peers::{MachineId, Peer};
use crate::roads::Bridges;
use crate::roster::{RosterError, is_of_the_disk};
use crate::signing::{Confirmer, NoYes, ToConfirm};
use crate::starting_again::Again;
use crate::told_names::ToldNames;
use crate::uses::{Begun, Road, Uses, Went, What};
use crate::vouching::going::GoesWith;
use crate::vouching::{Doorbell, Landed, Petitions};

const HANDSHAKES: usize = 32;
const UNPROVEN_ADDRESSES: usize = 8;
const LINES_PER_PEER: usize = 4;
const MOST_TALKS_AT_THE_DOOR: usize = 16;
pub(super) const ORDERS_PER_PEER: usize = 8;

pub type Journal = Box<dyn Fn(&str) + Send + Sync>;

pub(super) struct Rules {
    pub(super) clock: Box<dyn Fn() -> Moment + Send + Sync>,
    pub(super) unproven_addresses: usize,
}

pub struct Host {
    here: MachineId,
    desk: Mutex<Desk>,
    guests: Guests,
    open: Mutex<BTreeMap<u64, Connection>>,
    count: AtomicU64,
    worker: Box<dyn Hands>,
    doing: Mutex<BTreeMap<MachineId, usize>>,
    pub(super) handshakes: Arc<Semaphore>,
    pub(super) crowd: Crowd,
    rules: Rules,
    journal: Journal,
    members: OnceLock<Box<dyn Members>>,
    about_you: OnceLock<Arc<AboutYou>>,
    names: OnceLock<Arc<Names>>,
    told_names: ToldNames,
    bell: Doorbell,
    goes_with: OnceLock<Arc<GoesWith>>,
    uses: OnceLock<Arc<Uses>>,
    door: Mutex<()>,
    seen_at: watch::Sender<BTreeMap<MachineId, u64>>,
    #[cfg(test)]
    pub(super) knows_no_code: std::sync::atomic::AtomicBool,
}

impl Host {
    pub fn new(desk: Desk, worker: Box<dyn Hands>, journal: Journal) -> Arc<Self> {
        let rules = Rules {
            clock: Box::new(Moment::now),
            unproven_addresses: UNPROVEN_ADDRESSES,
        };
        Self::with(desk, worker, journal, rules)
    }

    pub(super) fn with(
        desk: Desk,
        worker: Box<dyn Hands>,
        journal: Journal,
        rules: Rules,
    ) -> Arc<Self> {
        Arc::new(Self {
            here: desk.here(),
            seen_at: watch::Sender::default(),
            #[cfg(test)]
            knows_no_code: std::sync::atomic::AtomicBool::default(),
            guests: Guests::new(desk.peers().machines()),
            desk: Mutex::new(desk),
            open: Mutex::default(),
            count: AtomicU64::new(0),
            worker,
            doing: Mutex::default(),
            handshakes: Arc::new(Semaphore::new(HANDSHAKES)),
            crowd: Crowd::default(),
            rules,
            journal,
            members: OnceLock::new(),
            about_you: OnceLock::new(),
            names: OnceLock::new(),
            told_names: ToldNames::default(),
            bell: Doorbell::default(),
            goes_with: OnceLock::new(),
            uses: OnceLock::new(),
            door: Mutex::default(),
        })
    }

    pub fn bell(&self) -> Doorbell {
        self.bell.clone()
    }

    pub fn guests(&self) -> Guests {
        self.guests.clone()
    }

    pub fn closes(&self, is_closed: bool) {
        self.guests.close(is_closed);
        if is_closed {
            for line in held(&self.open).values() {
                line.close(NO_ACCOUNT.into(), b"no account");
            }
        }
    }

    pub async fn has_computers(self: &Arc<Self>) -> bool {
        !self.listed().await.is_empty()
    }

    pub async fn serve(self: Arc<Self>, endpoint: Endpoint) {
        let mut tick = interval(TELL_EVERY);
        tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            let incoming = tokio::select! {
                incoming = endpoint.accept() => incoming,
                _ = tick.tick() => {
                    self.tell_missed();
                    self.sweep();
                    continue;
                }
            };
            let Some(incoming) = incoming else { break };
            let origin = Origin::of(&incoming.remote_addr());
            if matches!(origin, Origin::Relayed(machine) if !self.guests.may_knock(machine)) {
                self.guests.miss(|tally| &mut tally.strangers);
                incoming.refuse();
                continue;
            }
            let busy = HANDSHAKES.saturating_sub(self.handshakes.available_permits());
            if busy >= self.rules.unproven_addresses && !incoming.remote_addr_validated() {
                drop(incoming.retry());
                continue;
            }
            let hand = Arc::clone(&self.handshakes).try_acquire_owned().ok();
            let is_proven = incoming.remote_addr_validated();
            let place = is_proven.then(|| self.crowd.enter(origin));
            let (Some(hand), None | Some(Some(_))) = (hand, &place) else {
                self.guests.miss(|tally| &mut tally.full);
                incoming.refuse();
                continue;
            };
            let host = Arc::clone(&self);
            tokio::spawn(async move {
                let shaken = host.shake(incoming).await;
                drop((hand, place));
                if let Some(connection) = shaken {
                    host.attend(connection).await;
                }
            });
        }
        self.tell_missed();
    }

    fn sweep(self: &Arc<Self>) {
        let host = Arc::clone(self);
        tokio::task::spawn_blocking(move || {
            if !host.worker.sweep() {
                (host.journal)("não limpei tudo o que ficou das travessias.");
            }
        });
    }

    fn tell_missed(&self) {
        if let Some(line) = self.guests.take_missed().line() {
            (self.journal)(&line);
        }
    }

    pub fn keep_members(&self, members: Box<dyn Members>) {
        for machine in members.waiting(self.now()) {
            self.guests.expect(machine);
        }
        drop(self.members.set(members));
        self.see_who_is_out();
    }

    fn see_who_is_out(&self) {
        if let Some(members) = self.members.get() {
            self.guests.only_these_are_out(members.shown_out());
            self.guests.only_these_are_called(members.forgotten_by());
        }
    }

    fn bridges(&self) -> Option<Bridges> {
        self.members.get()?.marked_bridges()
    }

    fn has_stopped(&self, machine: MachineId) -> bool {
        self.bridges().is_some_and(|it| it.has_stopped(machine))
    }

    pub async fn waiting(self: &Arc<Self>) -> BTreeSet<MachineId> {
        let host = Arc::clone(self);
        let waiting = tokio::task::spawn_blocking(move || {
            let members = host.members.get();
            members.map_or_else(Vec::new, |members| members.waiting(host.now()))
        });
        waiting.await.unwrap_or_default().into_iter().collect()
    }

    async fn listed_as_they_say(self: &Arc<Self>) -> Vec<Listed> {
        let host = Arc::clone(self);
        let listed = tokio::task::spawn_blocking(move || {
            let members = host.members.get();
            members.map_or_else(Vec::new, |it| it.listed(host.now()))
        });
        listed.await.unwrap_or_default()
    }

    pub async fn listed(self: &Arc<Self>) -> Vec<Listed> {
        let host = Arc::clone(self);
        let listed = tokio::task::spawn_blocking(move || {
            let members = host.members.get();
            let mut listed = members.map_or_else(Vec::new, |it| it.listed(host.now()));
            for one in &mut listed {
                if let Some(name) = host.names.get().and_then(|it| it.of(one.machine)) {
                    one.name = Some(name);
                }
                if let Some(goes_with) = host.goes_with.get() {
                    one.vouched = goes_with.of(one.machine);
                }
                one.stopped = host
                    .bridges()
                    .and_then(|it| it.marks().why_stopped(one.machine));
            }
            listed
        });
        listed.await.unwrap_or_default()
    }

    pub async fn gone(self: &Arc<Self>) -> Vec<Gone> {
        let host = Arc::clone(self);
        let gone = tokio::task::spawn_blocking(move || {
            let members = host.members.get();
            members.map_or_else(BTreeMap::new, |members| members.gone())
        });
        let gone = gone.await.unwrap_or_default().into_iter();
        gone.map(|(machine, is_from_here)| Gone {
            machine,
            is_from_here,
        })
        .collect()
    }

    pub async fn not_told(self: &Arc<Self>) -> Vec<Forgotten> {
        let host = Arc::clone(self);
        let missing = tokio::task::spawn_blocking(move || {
            let members = host.members.get();
            members.map_or_else(BTreeMap::new, |members| members.not_told())
        });
        let missing = missing.await.unwrap_or_default().into_iter();
        let missing = missing.map(|(machine, not_told)| Forgotten { machine, not_told });
        missing.collect()
    }

    pub fn joined(&self, machine: MachineId) {
        let _one_at_a_time = held(&self.door);
        self.hang_up(machine);
        if let Some(members) = self.members.get() {
            members.look_again();
        }
        self.guests.expect(machine);
    }

    pub fn expect(&self, machine: MachineId) {
        self.guests.expect(machine);
    }

    pub async fn go_meet(
        self: &Arc<Self>,
        endpoint: &Endpoint,
        address: EndpointAddr,
        relays: &[RelayUrl],
    ) -> Result<(), CallError> {
        let machine = machine_of_address(&address);
        let host = Arc::clone(self);
        let ours = tokio::task::spawn_blocking(move || {
            let members = host.members.get()?;
            members.transcript_of(machine)
        });
        let ours = ours.await.ok().flatten().ok_or(CallError::NotTheSame)?;
        let line = Caller::dial(endpoint, address, relays).await?;
        self.says_the_same(&line, ours).await?;
        match self.same_bridge(machine, ours).await {
            Answer::SameBridge(_) => Ok(()),
            _ => Err(CallError::NotTheSame),
        }
    }

    pub fn has_to_tell(&self, machine: MachineId) -> bool {
        let members = self.members.get();
        members.is_some_and(|members| {
            let orders = members.to_deliver(machine);
            !members.to_tell(machine).is_empty()
                || orders.iter().any(|it| it.at == machine)
                || members
                    .marked_bridges()
                    .is_some_and(|it| it.marks().has_to_ask(machine))
        })
    }

    pub async fn go_tell(
        self: &Arc<Self>,
        endpoint: &Endpoint,
        address: EndpointAddr,
        relays: &[RelayUrl],
    ) -> Result<(), CallError> {
        let machine = machine_of_address(&address);
        let host = Arc::clone(self);
        let known = tokio::task::spawn_blocking(move || {
            let members = host.members.get()?;
            let (orders, notices) = (members.to_deliver(machine), members.to_tell(machine));
            Some((members.transcript_of(machine), orders, notices))
        });
        let known = known.await.ok().flatten();
        let (ours, orders, notices) = known.ok_or(CallError::NotTheSame)?;
        let mut line = Caller::knock(endpoint, address.clone(), relays).await?;
        if line.shown_out().is_none() {
            let ours = ours.ok_or(CallError::NotTheSame)?;
            self.says_the_same(&line, ours).await?;
            if !self.deliver(&line, machine, orders).await? {
                line = Caller::knock(endpoint, address, relays).await?;
                self.says_the_same(&line, ours).await?;
            }
        }
        for some in notices.chunks(MOST_AT_ONCE) {
            if self.has_stopped(machine) {
                break;
            }
            let said = line.tell(some.to_vec()).await?;
            let host = Arc::clone(self);
            let kept = tokio::task::spawn_blocking(move || {
                let members = host.members.get();
                members.is_some_and(|members| members.heard(machine, &said).is_ok())
            });
            if !kept.await.unwrap_or(false) {
                return Err(CallError::NotUnderstood);
            }
        }
        let Some(ShownOut { signature, by }) = line.shown_out() else {
            let has_stopped = self.has_stopped(machine);
            return (!has_stopped).then_some(()).ok_or(CallError::Stopped);
        };
        let host = Arc::clone(self);
        let kept =
            tokio::task::spawn_blocking(move || host.was_forgotten_by(machine, signature, by));
        let is_kept = matches!(kept.await, Ok(Ok(())));
        is_kept.then_some(()).ok_or(CallError::NotUnderstood)
    }

    async fn says_the_same(
        self: &Arc<Self>,
        line: &Caller,
        ours: Transcript,
    ) -> Result<(), CallError> {
        let there = line.there();
        if self.has_stopped(there) {
            return Err(CallError::Stopped);
        }
        let holds = self.holds(there).await;
        let mark = match holds {
            Some(Holds::Mark(mark)) => Some(mark),
            _ => None,
        };
        line.is_the_same_marked(ours, mark).await?;
        let known = self.bridges().and_then(|it| Some((it.known(there)?, it)));
        match known {
            Some((bridged, bridges)) => match bridges.check(line, &bridged).await {
                Err(CallError::Closed(Some(NOT_AN_ORDER))) => Ok(()),
                checked => checked,
            },
            None => Ok(()),
        }
    }

    async fn holds(self: &Arc<Self>, from: MachineId) -> Option<Holds> {
        let host = Arc::clone(self);
        let holds = tokio::task::spawn_blocking(move || {
            let members = host.members.get().filter(|it| it.controls(from))?;
            let marks = members.marked_bridges()?.marks().clone();
            Some(marks.holds(from, members.transcript_of(from)?))
        });
        holds.await.ok().flatten()
    }

    async fn about_marks(self: &Arc<Self>, asked: Asked, from: MachineId) -> Answer {
        let Asked::TakeMark(next) = asked else {
            return self
                .holds(from)
                .await
                .map_or(Answer::Refused, Answer::Holds);
        };
        let host = Arc::clone(self);
        let took = tokio::task::spawn_blocking(move || {
            let members = host.members.get().filter(|it| it.controls(from))?;
            let marks = members.marked_bridges()?.marks().clone();
            Some(marks.takes(from, members.transcript_of(from)?, next))
        });
        let took = took.await.ok().flatten();
        took.map_or(Answer::Refused, Answer::Took)
    }

    fn was_forgotten_by(
        &self,
        by: MachineId,
        signature: OrderSignature,
        ordered_by: Option<MachineId>,
    ) -> Result<(), RosterError> {
        let _one_at_a_time = held(&self.door);
        let members = self.members.get().ok_or(RosterError::NotThere)?;
        for machine in members.was_forgotten_by(by, signature, ordered_by)? {
            self.forget(machine);
        }
        self.see_who_is_out();
        Ok(())
    }

    pub async fn mail(self: &Arc<Self>) -> BTreeMap<MachineId, Mail> {
        let host = Arc::clone(self);
        let mail = tokio::task::spawn_blocking(move || {
            let members = host.members.get();
            members.map_or_else(BTreeMap::new, |members| members.mail())
        });
        mail.await.unwrap_or_default()
    }

    pub async fn reads_mail(self: &Arc<Self>, from: MachineId, mail: &[u8]) -> bool {
        let (host, notices) = (Arc::clone(self), opened(mail));
        let read = tokio::task::spawn_blocking(move || {
            let mut is_kept = true;
            for notice in notices {
                is_kept &= !host.reads_one(from, &notice).is_err_and(is_of_the_disk);
            }
            is_kept
        });
        read.await.unwrap_or(false)
    }

    fn reads_one(&self, from: MachineId, notice: &Notice) -> Result<(), RosterError> {
        if notice.gone == self.here {
            return self.was_forgotten_by(from, notice.signature, None);
        }
        let members = self.members.get().ok_or(RosterError::NotThere)?;
        if members.forgotten_by().contains(&from) {
            return members.heard(from, std::slice::from_ref(notice));
        }
        self.hear_from(from, notice).map(drop)
    }

    pub async fn forgotten_by(self: &Arc<Self>) -> Vec<MachineId> {
        let host = Arc::clone(self);
        let by = tokio::task::spawn_blocking(move || {
            let members = host.members.get();
            members.map_or_else(Vec::new, |members| members.forgotten_by())
        });
        by.await.unwrap_or_default()
    }

    pub(super) async fn deliver(
        self: &Arc<Self>,
        line: &Caller,
        to: MachineId,
        orders: Vec<ToDeliver>,
    ) -> Result<bool, CallError> {
        for order in orders {
            if self.has_stopped(to) {
                return Err(CallError::Stopped);
            }
            let said = line.deliver(order.clone()).await;
            if order.at != to {
                if said.is_err() {
                    return Ok(false);
                }
                continue;
            }
            said?;
            let host = Arc::clone(self);
            let kept = tokio::task::spawn_blocking(move || {
                let members = host.members.get();
                members.is_some_and(|members| members.was_delivered(&order).is_ok())
            });
            if !kept.await.unwrap_or(false) {
                (self.journal)("não gravei que uma ordem foi entregue; volta a ir.");
            }
        }
        Ok(true)
    }

    async fn is_ordered(self: &Arc<Self>, from: MachineId, order: ToDeliver) -> Answer {
        let Some(_place) = Place::take(self, from) else {
            return Answer::Refused;
        };
        let host = Arc::clone(self);
        let kept = tokio::task::spawn_blocking(move || host.stands(from, &order));
        match kept.await {
            Ok(Err(why)) if is_of_the_disk(why) => Answer::Refused,
            Ok(_) => Answer::Stood,
            Err(_) => Answer::Refused,
        }
    }

    fn stands(&self, from: MachineId, order: &ToDeliver) -> Result<(), RosterError> {
        let _one_at_a_time = held(&self.door);
        let members = self.members.get().ok_or(RosterError::NotThere)?;
        if !self.guests.has(from) || !members.controls(from) {
            return Err(RosterError::NotThere);
        }
        if order.at != self.here {
            return members.keep_to_deliver(from, order);
        }
        let gone = members.obey(&order.stand).inspect_err(|why| {
            if is_of_the_disk(*why) {
                (self.journal)("não gravei a ordem de esquecer um computador; fica cortado.");
                self.forget(order.stand.gone);
            }
        })?;
        for machine in gone {
            self.forget(machine);
        }
        self.see_who_is_out();
        Ok(())
    }

    pub async fn who_forgot_us(self: &Arc<Self>) -> Vec<ForgotYou> {
        self.of_members(|members| members.who_forgot_us()).await
    }

    pub async fn who_controls(self: &Arc<Self>) -> BTreeMap<MachineId, bool> {
        self.of_members(|members| members.who_controls()).await
    }

    async fn of_members<T: Default + Send + 'static>(
        self: &Arc<Self>,
        asks: impl FnOnce(&dyn Members) -> T + Send + 'static,
    ) -> T {
        let host = Arc::clone(self);
        let said = tokio::task::spawn_blocking(move || {
            let members = host.members.get();
            members.map_or_else(T::default, |it| asks(&**it))
        });
        said.await.unwrap_or_default()
    }

    async fn hear(self: &Arc<Self>, from: MachineId, notices: Vec<Notice>) -> Answer {
        let Some(_place) = Place::take(self, from) else {
            return Answer::Refused;
        };
        let host = Arc::clone(self);
        let said = tokio::task::spawn_blocking(move || {
            let some = notices.iter().take(MOST_AT_ONCE);
            some.filter_map(|notice| host.hear_one(from, notice))
                .collect()
        });
        said.await.map_or(Answer::Refused, Answer::Forgot)
    }

    pub(super) fn hear_one(&self, from: MachineId, notice: &Notice) -> Option<Notice> {
        self.hear_from(from, notice).ok()
    }

    fn hear_from(&self, from: MachineId, notice: &Notice) -> Result<Notice, RosterError> {
        let _one_at_a_time = held(&self.door);
        if !self.guests.has(from) && !self.guests.was_shown_out(from) {
            return Err(RosterError::NotThere);
        }
        let members = self.members.get().ok_or(RosterError::NotThere)?;
        let (ours, gone) = members.hear(from, notice).inspect_err(|why| {
            if is_of_the_disk(*why) {
                (self.journal)("não gravei que outro computador foi esquecido; fica cortado.");
                self.forget(notice.gone);
            }
        })?;
        for machine in gone {
            self.forget(machine);
        }
        self.see_who_is_out();
        Ok(ours)
    }

    pub fn saw(&self, machine: MachineId) {
        let now = self.now();
        self.seen_at.send_modify(|all| {
            all.insert(machine, now);
        });
    }

    pub fn last_seen(&self, machine: MachineId) -> Option<u64> {
        self.seen_at.borrow().get(&machine).copied()
    }

    pub fn sightings(&self) -> watch::Receiver<BTreeMap<MachineId, u64>> {
        self.seen_at.subscribe()
    }

    pub async fn keep_names(self: &Arc<Self>, names: Arc<Names>) {
        let listed = self.listed().await;
        let still = listed.into_iter().map(|it| it.machine).collect();
        if names.keep_only(&still).is_err() {
            (self.journal)("não consegui guardar os nomes dos computadores.");
        }
        drop(self.names.set(names));
    }

    pub async fn keep_who_goes_with(self: &Arc<Self>, goes_with: Arc<GoesWith>) {
        let listed = self.listed().await;
        goes_with.keep_only(&listed.into_iter().map(|it| it.machine).collect());
        drop(self.goes_with.set(goes_with));
    }

    pub fn keep_uses(&self, uses: Arc<Uses>) {
        drop(self.uses.set(uses));
    }

    pub fn uses(&self) -> Option<Arc<Uses>> {
        self.uses.get().map(Arc::clone)
    }

    async fn notes<T: Send + 'static>(
        self: &Arc<Self>,
        from: MachineId,
        note: impl FnOnce(&Uses, Option<String>) -> T + Send + 'static,
    ) -> Option<T> {
        let uses = self.uses()?;
        let listed = self.listed().await;
        let name = listed.into_iter().find(|it| it.machine == from);
        let name = name.and_then(|it| it.name);
        let noted = tokio::task::spawn_blocking(move || note(&uses, name));
        noted.await.ok()
    }

    pub fn goes_with(&self) -> Option<Arc<GoesWith>> {
        self.goes_with.get().map(Arc::clone)
    }

    pub fn names(&self) -> Option<Arc<Names>> {
        self.names.get().map(Arc::clone)
    }

    pub async fn name_computer(
        self: &Arc<Self>,
        machine: MachineId,
        name: String,
    ) -> Result<(), account::Why> {
        let is_there = self.listed().await.iter().any(|it| it.machine == machine);
        let names = self.names().filter(|_| is_there);
        let names = names.ok_or(account::Why::NotThere)?;
        let given = tokio::task::spawn_blocking(move || names.give(machine, &name));
        match given.await {
            Ok(Ok(())) => Ok(()),
            _ => Err(account::Why::Failed),
        }
    }

    pub fn keep_about_you(&self, about: Arc<AboutYou>) {
        drop(self.about_you.set(about));
    }

    pub async fn about_you_with(self: &Arc<Self>, machine: MachineId) -> Option<Arc<AboutYou>> {
        let about = Arc::clone(self.about_you.get()?);
        self.is_controlled_by(machine).await.then_some(about)
    }

    pub async fn is_controlled_by(self: &Arc<Self>, machine: MachineId) -> bool {
        let host = Arc::clone(self);
        let controls = tokio::task::spawn_blocking(move || {
            let members = host.members.get();
            members.is_some_and(|it| it.controls(machine))
        });
        controls.await.unwrap_or(false)
    }

    pub async fn is_called(self: &Arc<Self>, machine: MachineId, called: Called) {
        let host = Arc::clone(self);
        let kept = tokio::task::spawn_blocking(move || {
            if let Some(members) = host.members.get() {
                members.is_called(machine, called);
            }
        });
        drop(kept.await);
    }

    pub async fn start_again(
        self: &Arc<Self>,
        again: Again,
        is_free: IsFree,
    ) -> Result<(), RosterError> {
        let host = Arc::clone(self);
        let done = tokio::task::spawn_blocking(move || {
            let _one_at_a_time = held(&host.door);
            let members = host.members.get().ok_or(RosterError::NotThere)?;
            let is_free = |listed: &BTreeSet<MachineId>| {
                let is_idle = held(&host.doing).is_empty();
                is_idle.then(|| is_free(listed)).flatten()
            };
            let left = members.start_again(again, &is_free)?;
            host.guests.only_these_are_out([]);
            host.guests.only_these_are_called([]);
            for machine in left {
                host.forget(machine);
            }
            Ok(())
        });
        done.await.unwrap_or(Err(RosterError::Disk))
    }

    pub async fn leave(self: &Arc<Self>, peer: MachineId, how: Leaving) -> bool {
        let host = Arc::clone(self);
        let left = tokio::task::spawn_blocking(move || host.show_out(peer, how));
        left.await.unwrap_or(false)
    }

    pub async fn forget_confirmed<C: Confirmer>(
        self: &Arc<Self>,
        gone: MachineId,
        confirmer: impl Fn(&str) -> C,
        is_cancelled: impl Fn() -> bool,
    ) -> Result<bool, NoYes> {
        let asked = self.of_members(move |members| members.to_sign(gone)).await;
        let mut orders = Vec::new();
        for (bridge, standing) in asked {
            let what = ToConfirm::Forget(standing);
            let signature = confirmer(&bridge).confirm(&what).await?;
            if is_cancelled() {
                return Err(NoYes::SaidNo);
            }
            orders.push(standing.signed(signature));
        }
        Ok(self.forget_with(gone, orders).await)
    }

    pub async fn forget_with(self: &Arc<Self>, peer: MachineId, orders: Vec<ToDeliver>) -> bool {
        let host = Arc::clone(self);
        let left = tokio::task::spawn_blocking(move || {
            host.shows_out(peer, |members| members.forget_with(peer, &orders))
        });
        left.await.unwrap_or(false)
    }

    pub(super) fn show_out(&self, peer: MachineId, how: Leaving) -> bool {
        self.shows_out(peer, |members| members.leave(peer, how))
    }

    fn shows_out(
        &self,
        peer: MachineId,
        leave: impl FnOnce(&dyn Members) -> Result<Vec<MachineId>, RosterError>,
    ) -> bool {
        let _one_at_a_time = held(&self.door);
        self.hang_up(peer);
        let Some(members) = self.members.get() else {
            return false;
        };
        let Ok(gone) = leave(members.as_ref()) else {
            (self.journal)("não gravei a saída de um computador da lista.");
            return false;
        };
        for machine in gone {
            self.forget(machine);
        }
        self.see_who_is_out();
        true
    }

    fn now(&self) -> u64 {
        let wall = (self.rules.clock)().wall.duration_since(UNIX_EPOCH);
        wall.map_or(0, |since| since.as_secs())
    }

    fn welcome(&self, machine: MachineId, said: &[u8; 32]) -> Option<[u8; 32]> {
        let _one_at_a_time = held(&self.door);
        if self.guests.is_closed() {
            return None;
        }
        let members = self.members.get()?;
        let ours = members.transcript_of(machine)?;
        if self.guests.has(machine) {
            let ours = (ours == *said).then_some(ours)?;
            self.saw(machine);
            return Some(ours);
        }
        let peer = members.met(machine, said, self.now()).ok()?;
        self.saw(machine);
        held(&self.desk).change_peer(machine, peer);
        self.guests.add(machine);
        Some(ours)
    }

    pub fn forget(&self, peer: MachineId) {
        self.seen_at.send_modify(|all| {
            all.remove(&peer);
        });
        self.hang_up(peer);
        if !self.worker.forget(peer) {
            (self.journal)("não apaguei tudo o que era do computador esquecido.");
        }
    }

    #[cfg(test)]
    pub(super) fn cut_every_line(&self) {
        for line in held(&self.open).values() {
            line.close(NEWER_LINE.into(), b"cut");
        }
    }

    #[cfg(test)]
    pub(super) fn transcript_for_tests(&self, machine: MachineId) -> [u8; 32] {
        let members = self.members.get().unwrap();
        members.transcript_of(machine).unwrap()
    }

    #[cfg(test)]
    pub(super) fn lines_so_far(&self) -> u64 {
        self.count.load(Ordering::Relaxed)
    }

    fn hang_up(&self, peer: MachineId) {
        self.guests.remove(peer);
        held(&self.desk).forget(peer);
        for line in held(&self.open).values() {
            if peer_of(line) == peer {
                line.close(FORGOTTEN.into(), b"forgotten");
            }
        }
    }

    pub fn change_peer(&self, machine: MachineId, peer: Peer) {
        self.hang_up(machine);
        if !self.worker.change(machine) {
            (self.journal)("não parei tudo o que vinha do computador que trocou de chave.");
        }
        held(&self.desk).change_peer(machine, peer);
        self.guests.add(machine);
    }

    pub fn set_role(&self, role: Role) {
        held(&self.desk).set_role(role);
        self.worker.forget_everyone();
    }

    async fn shake(&self, incoming: Incoming) -> Option<Connection> {
        match timeout(PATIENCE, incoming).await {
            Ok(Ok(connection)) => Some(connection),
            Ok(Err(why)) => {
                if !matches!(why, ConnectingError::LocallyRejected { .. }) {
                    self.guests.miss(|tally| &mut tally.unproven);
                }
                None
            }
            Err(_) => {
                self.guests.miss(|tally| &mut tally.late);
                None
            }
        }
    }

    async fn attend(self: &Arc<Self>, connection: Connection) {
        let line = Line {
            peer: peer_of(&connection),
            number: self.count.fetch_add(1, Ordering::Relaxed),
        };
        self.seat(line, &connection);
        self.receive(&connection, line).await;
        held(&self.open).remove(&line.number);
        held(&self.desk).hang_up(line);
        connection.close(NOT_AN_ORDER.into(), b"done");
    }

    fn seat(&self, line: Line, connection: &Connection) {
        let mut open = held(&self.open);
        open.insert(line.number, connection.clone());
        let theirs: Vec<u64> = open
            .iter()
            .filter(|(_, other)| peer_of(other) == line.peer)
            .map(|(&number, _)| number)
            .collect();
        for number in theirs.iter().rev().skip(LINES_PER_PEER) {
            if let Some(oldest) = open.remove(number) {
                oldest.close(NEWER_LINE.into(), b"newer line");
            }
        }
    }

    async fn receive(self: &Arc<Self>, connection: &Connection, line: Line) -> Option<()> {
        if self.guests.was_shown_out(line.peer) {
            return self.show_the_door(connection, line).await;
        }
        let mut greeting = connection.open_uni().await.ok()?;
        greeting.write_all(&words(&Answer::Ready)?).await.ok()?;
        greeting.finish().ok()?;
        let may_order = self.guests.has(line.peer);
        if self.members.get().is_some() || !may_order {
            self.meet(connection, line).await?;
        }
        if may_order {
            self.talk(connection, line).await?;
        }
        Some(())
    }

    async fn show_the_door(self: &Arc<Self>, connection: &Connection, line: Line) -> Option<()> {
        let (host, gone) = (Arc::clone(self), line.peer);
        let ours = tokio::task::spawn_blocking(move || {
            let members = host.members.get()?;
            Some((members.notice_of(gone)?, members.who_ordered(gone)))
        });
        let (ours, by) = ours.await.ok()??;
        let mut greeting = connection.open_uni().await.ok()?;
        let said = words(&Answer::ShownOut {
            signature: ours.signature,
            by,
        })?;
        greeting.write_all(&said).await.ok()?;
        greeting.finish().ok()?;
        for _ in 0..MOST_TALKS_AT_THE_DOOR {
            let accepted = timeout(PATIENCE, connection.accept_bi()).await;
            let (mut send, mut recv) = accepted.ok()?.ok()?;
            let read = timeout(PATIENCE, recv.read_to_end(MAX_ORDER_BYTES)).await;
            let Some(Asked::Forgot(notices)) = Asked::read(&read.ok()?.ok()?) else {
                self.guests.miss(|tally| &mut tally.orders.garbled);
                return None;
            };
            let answer = self.hear(gone, notices).await;
            send.write_all(&words(&answer)?).await.ok()?;
            send.finish().ok()?;
        }
        Some(())
    }

    async fn meet(self: &Arc<Self>, connection: &Connection, line: Line) -> Option<()> {
        let accepted = timeout(PATIENCE, connection.accept_bi()).await;
        let (mut send, mut recv) = accepted.ok()?.ok()?;
        let read = timeout(PATIENCE, recv.read_to_end(MAX_ORDER_BYTES)).await;
        let (said, mark) = match Asked::read(&read.ok()?.ok()?) {
            Some(Asked::SameBridge(said)) => (said.0, None),
            Some(Asked::SameBridgeMarked { exchange, mark }) => (exchange.0, Some(mark)),
            _ => {
                self.guests.miss(|tally| &mut tally.orders.garbled);
                return None;
            }
        };
        let knows_marks = connection.alpn() == ALPN;
        let answer = if self.is_marked_right(line.peer, mark, knows_marks).await {
            self.same_bridge(line.peer, said).await
        } else {
            Answer::Refused
        };
        send.write_all(&words(&answer)?).await.ok()?;
        send.finish().ok()?;
        drop(timeout(PATIENCE, send.stopped()).await);
        matches!(answer, Answer::SameBridge(_)).then_some(())
    }

    async fn is_marked_right(
        self: &Arc<Self>,
        from: MachineId,
        mark: Option<Mark>,
        knows_marks: bool,
    ) -> bool {
        let host = Arc::clone(self);
        let is_right = tokio::task::spawn_blocking(move || {
            let Some(bridges) = host.bridges() else {
                return true;
            };
            bridges.lets_in(from, mark, knows_marks)
        });
        is_right.await.unwrap_or(false)
    }

    async fn same_bridge(self: &Arc<Self>, from: MachineId, said: [u8; 32]) -> Answer {
        let host = Arc::clone(self);
        let welcome = tokio::task::spawn_blocking(move || host.welcome(from, &said));
        let ours = welcome.await.ok().flatten();
        ours.map_or(Answer::Refused, |ours| {
            Answer::SameBridge(Base64Bytes(ours))
        })
    }

    async fn talk(self: &Arc<Self>, connection: &Connection, line: Line) -> Option<()> {
        loop {
            let (mut send, mut recv) = tokio::select! {
                biased;
                () = self.is_stopped(line.peer) => return None,
                asked = connection.accept_bi() => asked.ok()?,
            };
            let mut mark = [0];
            timeout(PATIENCE, recv.read_exact(&mut mark))
                .await
                .ok()?
                .ok()?;
            let answer = if mark == [MARK] {
                self.keep(&mut recv, line).await?
            } else {
                match timeout(PATIENCE, recv.read_to_end(MAX_ORDER_BYTES - 1))
                    .await
                    .ok()?
                {
                    Ok(rest) => {
                        let road = road_of(connection);
                        let said = [&mark[..], &rest].concat();
                        self.answer(&said, line, road).await
                    }
                    Err(ReadToEndError::TooLong) => None,
                    Err(ReadToEndError::Read(_)) => return None,
                }
            };
            let Some(answer) = answer else {
                self.guests.miss(|tally| &mut tally.orders.garbled);
                return None;
            };
            match answer {
                Reply::Words(answer) => send.write_all(&words(&answer)?).await.ok()?,
                Reply::Piece(mut piece) => {
                    piece.truncate(super::most_in_a_piece(connection));
                    send.write_all(&[MARK]).await.ok()?;
                    timeout(PIECE_PATIENCE, send.write_all(&piece))
                        .await
                        .ok()?
                        .ok()?;
                }
            }
            send.finish().ok()?;
        }
    }

    async fn is_stopped(&self, peer: MachineId) {
        match self.bridges() {
            Some(bridges) => bridges.is_stopped(peer).await,
            None => std::future::pending().await,
        }
    }

    async fn keep(self: &Arc<Self>, recv: &mut RecvStream, line: Line) -> Option<Option<Reply>> {
        let told = |why| Some(Some(Reply::Words(Answer::Outcome(Outcome::NotDone(why)))));
        if !self.worker.expects(line.peer) {
            return Some(None);
        }
        let Some(_place) = Place::take(self, line.peer) else {
            return told(Why::TooManyOrders);
        };
        let read = timeout(PIECE_PATIENCE, recv.read_to_end(LONGEST_FRAME)).await;
        let bytes = match read.ok()? {
            Ok(bytes) => bytes,
            Err(ReadToEndError::TooLong) => return Some(None),
            Err(ReadToEndError::Read(_)) => return None,
        };
        let Some(frame) = Frame::read(bytes) else {
            return Some(None);
        };
        let kept = self
            .worker
            .keep(line.peer, &frame.crossing, frame.at, frame.piece)
            .await;
        match kept {
            Ok(have) => Some(Some(Reply::Words(Answer::Outcome(Outcome::Followed(
                Followed::Have(have),
            ))))),
            Err(why) => told(why),
        }
    }

    async fn piece(self: &Arc<Self>, crossing: &CrossingId, at: u64, line: Line) -> Reply {
        let Some(_place) = Place::take(self, line.peer) else {
            return Reply::Words(Answer::Outcome(Outcome::NotDone(Why::TooManyOrders)));
        };
        match self.worker.piece(line.peer, crossing, at).await {
            Ok(piece) => Reply::Piece(piece),
            Err(why) => Reply::Words(Answer::Outcome(Outcome::NotDone(why))),
        }
    }

    async fn answer(self: &Arc<Self>, bytes: &[u8], line: Line, road: Road) -> Option<Reply> {
        let asked = Asked::read(bytes)?;
        #[cfg(test)]
        if matches!(&asked, Asked::Order(order) if order.action == Action::Code)
            && self.knows_no_code.load(Ordering::Relaxed)
        {
            return None;
        }
        if let Asked::Piece { crossing, at } = &asked {
            return Some(self.piece(crossing, *at, line).await);
        }
        if matches!(asked, Asked::Mark | Asked::TakeMark(_)) {
            return Some(Reply::Words(self.about_marks(asked, line.peer).await));
        }
        if asked == Asked::WhoAreYou {
            return Some(Reply::Words(Answer::IAm(Called::here())));
        }
        if matches!(asked, Asked::AboutYou | Asked::PhotoOfYou(_)) {
            return Some(self.about_the_person(asked, line.peer).await);
        }
        if asked == Asked::YourNames {
            return Some(Reply::Words(self.names_for(line.peer).await));
        }
        if matches!(asked, Asked::Petitions | Asked::Vouch { .. }) {
            return Some(Reply::Words(self.about_a_vouch(asked, line.peer).await));
        }
        if let Asked::Forgot(notices) = asked {
            let answer = self.hear(line.peer, notices).await;
            return Some(Reply::Words(answer));
        }
        if let Asked::Stand(order) = asked {
            let answer = self.is_ordered(line.peer, order).await;
            return Some(Reply::Words(answer));
        }
        Some(Reply::Words(match self.check(&asked, line) {
            Ok(Next::Say(answer)) => answer,
            Ok(Next::Act(action, data, standing)) => {
                self.act(line.peer, action, data, standing, road).await
            }
            Err(why) => {
                self.guests.miss(|tally| tally.orders.count_of(why));
                if let Asked::Order(order) = &asked
                    && let Some(what) = What::of(order.action, &order.data)
                    && !is_part_of_asking(why)
                {
                    let from = line.peer;
                    self.notes(from, move |uses, name| uses.refused(from, name, what, road))
                        .await;
                }
                match why {
                    Refusal::Expired => Answer::Expired,
                    Refusal::NeedsPass => Answer::NeedsPass,
                    Refusal::NeedsConfirmation => Answer::NeedsConfirmation,
                    _ => Answer::Refused,
                }
            }
        }))
    }

    async fn names_for(self: &Arc<Self>, from: MachineId) -> Answer {
        if !self.is_controlled_by(from).await {
            return Answer::Refused;
        }
        let listed = self.listed_as_they_say().await;
        Answer::YourNames(self.told_names.to_tell(&listed, from))
    }

    pub const fn told_names(&self) -> &ToldNames {
        &self.told_names
    }

    async fn about_a_vouch(self: &Arc<Self>, asked: Asked, from: MachineId) -> Answer {
        let host = Arc::clone(self);
        let goes_with = tokio::task::spawn_blocking(move || {
            let members = host.members.get().filter(|it| it.controls(from));
            members.map(|it| it.goes_with(from))
        });
        let goes_with = goes_with.await.ok().flatten();
        match (goes_with, asked) {
            (Some(leave_with_you), Asked::Petitions) => Answer::Petitions(Petitions {
                leave_with_you,
                ..self.bell.seen_by(from, self.now())
            }),
            (Some(_), Asked::Vouch { of, says }) => {
                Answer::Vouched(self.bell.hear(from, of, says, self.now()).await)
            }
            (None, Asked::Vouch { .. }) => Answer::Vouched(Landed::NotThere),
            _ => Answer::Refused,
        }
    }

    async fn about_the_person(self: &Arc<Self>, asked: Asked, from: MachineId) -> Reply {
        let about = self.about_you_with(from).await;
        match (about, asked) {
            (Some(about), Asked::AboutYou) => Reply::Words(Answer::AboutYou(about.told())),
            (Some(about), Asked::PhotoOfYou(stamp)) => about
                .photo_of(stamp)
                .map_or(Reply::Words(Answer::Refused), |photo| {
                    Reply::Piece(photo.pixels().to_vec())
                }),
            _ => Reply::Words(Answer::Refused),
        }
    }

    fn check(&self, asked: &Asked, line: Line) -> Result<Next, Refusal> {
        let now = (self.rules.clock)();
        let mut desk = held(&self.desk);
        match asked {
            Asked::Piece { .. }
            | Asked::SameBridge(_)
            | Asked::SameBridgeMarked { .. }
            | Asked::Mark
            | Asked::TakeMark(_)
            | Asked::Forgot(_)
            | Asked::Stand(_)
            | Asked::WhoAreYou
            | Asked::AboutYou
            | Asked::YourNames
            | Asked::PhotoOfYou(_)
            | Asked::Petitions
            | Asked::Vouch { .. } => Err(Refusal::NotAPeer),
            Asked::Number => desk.nonce_for(line, now).map(Answer::Number).map(Next::Say),
            Asked::Pass(pass) => desk
                .take_pass(line, pass, now)
                .map(|()| Next::Say(Answer::PassTaken)),
            Asked::Order(order) => match desk.accept(line, order, now)? {
                Action::See => Ok(Next::Say(Answer::Seen(seen()))),
                action => Ok(Next::Act(
                    action,
                    order.data.clone(),
                    desk.standing(line.peer),
                )),
            },
        }
    }

    async fn act(
        self: &Arc<Self>,
        from: MachineId,
        action: Action,
        data: String,
        standing: (u64, u64),
        road: Road,
    ) -> Answer {
        let mut begun = None;
        if let Some(what) = What::of(action, &data) {
            let begins = move |uses: &Uses, name| uses.begins(from, name, what, road);
            begun = self.notes(from, begins).await;
        }
        let Some(place) = Place::take(self, from) else {
            self.ends(begun, Went::NotDone).await;
            return Answer::Outcome(Outcome::NotDone(Why::TooManyOrders));
        };
        let host = Arc::clone(self);
        let doing = tokio::spawn(async move {
            let is_the_same = || held(&host.desk).standing(from) == standing;
            let still = || !host.guests.is_closed() && is_the_same();
            let outcome = host.worker.act(from, action, &data, &still).await;
            if !is_the_same() {
                let _stopped = host.worker.change(from);
            }
            drop(place);
            host.ends(begun, Went::of(&outcome)).await;
            outcome
        });
        Answer::Outcome(doing.await.unwrap_or(Outcome::NotDone(Why::Failed)))
    }

    async fn ends(&self, begun: Option<Begun>, went: Went) {
        if let Some((uses, begun)) = self.uses().zip(begun) {
            let ends = move || uses.ends(begun, went);
            drop(tokio::task::spawn_blocking(ends).await);
        }
    }
}

fn road_of(connection: &Connection) -> Road {
    if super::is_direct_now(connection) {
        Road::Direct
    } else {
        Road::Internet
    }
}

const fn is_part_of_asking(why: Refusal) -> bool {
    matches!(
        why,
        Refusal::Expired | Refusal::NeedsPass | Refusal::NeedsConfirmation
    )
}

struct Place(Arc<Host>, MachineId);

impl Place {
    fn take(host: &Arc<Host>, from: MachineId) -> Option<Self> {
        let mut doing = held(&host.doing);
        let count = doing.entry(from).or_default();
        if *count >= ORDERS_PER_PEER {
            return None;
        }
        *count += 1;
        drop(doing);
        Some(Self(Arc::clone(host), from))
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let mut doing = held(&self.0.doing);
        if let Some(count) = doing.get_mut(&self.1) {
            *count -= 1;
        }
        doing.retain(|_, count| *count > 0);
    }
}

enum Reply {
    Words(Answer),
    Piece(Vec<u8>),
}

enum Next {
    Say(Answer),
    Act(Action, String, (u64, u64)),
}

fn seen() -> Seen {
    Seen {
        version: bridge_core::VERSION.to_owned(),
        system: std::env::consts::OS.to_owned(),
    }
}

fn words(answer: &Answer) -> Option<Vec<u8>> {
    serde_json::to_vec(answer).ok()
}
