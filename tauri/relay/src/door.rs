use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use bridge_accounts::web::RELAY;
use data_encoding::HEXLOWER;
use iroh_base::EndpointId;
use iroh_relay::server::{Access, AccessControl, ClientRequest, ConnectionId};
use serde::{Deserialize, Serialize};

const PATIENCE: Duration = Duration::from_secs(5);
const AT_ONCE: usize = 100;
pub const YES_LASTS: Duration = Duration::from_secs(60 * 60);

pub trait Asks: Send + Sync + 'static {
    fn may(
        &self,
        machines: &[EndpointId],
    ) -> impl Future<Output = Option<BTreeSet<EndpointId>>> + Send;
}

pub struct Accounts {
    client: reqwest::Client,
    place: String,
    key: String,
}

#[derive(Serialize)]
struct Relayed {
    machines: Vec<String>,
}

#[derive(Deserialize)]
struct May {
    may: Vec<String>,
}

impl Accounts {
    pub fn new(place: &str, key: &[u8; 32]) -> Option<Self> {
        let client = reqwest::Client::builder().timeout(PATIENCE).no_proxy();
        Some(Self {
            client: client.build().ok()?,
            place: format!("{place}/relay-may"),
            key: HEXLOWER.encode(key),
        })
    }
}

impl Asks for Accounts {
    async fn may(&self, machines: &[EndpointId]) -> Option<BTreeSet<EndpointId>> {
        let hex = |it: &EndpointId| HEXLOWER.encode(it.as_bytes());
        let machines = machines.iter().map(hex).collect();
        let body = serde_json::to_vec(&Relayed { machines }).ok()?;
        let request = self.client.post(&self.place).header(RELAY, &self.key);
        let answer = request.body(body).send().await.ok()?;
        let answer = answer.error_for_status().ok()?.bytes().await.ok()?;
        let May { may } = serde_json::from_slice(&answer).ok()?;
        let read = |text: &String| {
            let bytes = HEXLOWER.decode(text.as_bytes()).ok()?;
            EndpointId::from_bytes(&bytes.try_into().ok()?).ok()
        };
        may.iter().map(read).collect()
    }
}

#[derive(Default)]
struct Known {
    inside: BTreeMap<EndpointId, usize>,
    said_yes: BTreeMap<EndpointId, Instant>,
}

pub struct Door<A> {
    asks: A,
    known: Mutex<Known>,
    refused: AtomicU64,
}

impl<A> fmt::Debug for Door<A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Door")
    }
}

impl<A: Asks> Door<A> {
    pub fn new(asks: A) -> Self {
        Self {
            asks,
            known: Mutex::default(),
            refused: AtomicU64::new(0),
        }
    }

    fn known(&self) -> MutexGuard<'_, Known> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn inside(&self) -> usize {
        self.known().inside.len()
    }

    pub fn refused(&self) -> u64 {
        self.refused.load(Ordering::Relaxed)
    }

    async fn lets_in(&self, machine: EndpointId, now: Instant) -> bool {
        let may = self.asks.may(&[machine]).await;
        let mut known = self.known();
        let is_in = known.hears(&[machine], may.as_ref(), now).is_empty();
        if is_in {
            *known.inside.entry(machine).or_default() += 1;
        }
        is_in
    }

    fn left(&self, machine: EndpointId) {
        let mut known = self.known();
        if let Some(count) = known.inside.get_mut(&machine) {
            *count -= 1;
            if *count == 0 {
                known.inside.remove(&machine);
            }
        }
    }

    pub async fn no_longer(&self) -> Vec<EndpointId> {
        self.no_longer_at(Instant::now()).await
    }

    async fn no_longer_at(&self, now: Instant) -> Vec<EndpointId> {
        let inside: Vec<EndpointId> = self.known().inside.keys().copied().collect();
        let mut gone = Vec::new();
        for some in inside.chunks(AT_ONCE) {
            let may = self.asks.may(some).await;
            gone.extend(self.known().hears(some, may.as_ref(), now));
        }
        let still = |since: &Instant| now.saturating_duration_since(*since) < YES_LASTS;
        self.known().said_yes.retain(|_, since| still(since));
        gone
    }
}

impl Known {
    fn hears(
        &mut self,
        asked: &[EndpointId],
        may: Option<&BTreeSet<EndpointId>>,
        now: Instant,
    ) -> Vec<EndpointId> {
        let refused = |machine: &&EndpointId| {
            let Some(may) = may else {
                let since = self.said_yes.get(*machine);
                return since.is_none_or(|it| now.saturating_duration_since(*it) >= YES_LASTS);
            };
            if may.contains(*machine) {
                self.said_yes.insert(**machine, now);
                return false;
            }
            self.said_yes.remove(*machine);
            true
        };
        asked.iter().filter(refused).copied().collect()
    }
}

impl<A: Asks> AccessControl for Door<A> {
    async fn on_connect(&self, request: &ClientRequest) -> Access {
        if self.lets_in(request.endpoint_id(), Instant::now()).await {
            return Access::Allow;
        }
        self.refused.fetch_add(1, Ordering::Relaxed);
        Access::Deny { reason: None }
    }

    fn on_disconnect(&self, machine: EndpointId, _: ConnectionId) {
        self.left(machine);
    }
}

#[cfg(test)]
mod tests {
    use iroh_base::SecretKey;

    use super::*;

    #[derive(Default)]
    struct Says(Mutex<Option<BTreeSet<EndpointId>>>);

    impl Asks for Says {
        async fn may(&self, machines: &[EndpointId]) -> Option<BTreeSet<EndpointId>> {
            let says = self.0.lock().unwrap().clone()?;
            let asked: BTreeSet<EndpointId> = machines.iter().copied().collect();
            Some(&says & &asked)
        }
    }

    fn machine(seed: u8) -> EndpointId {
        SecretKey::from_bytes(&[seed; 32]).public()
    }

    #[tokio::test]
    async fn only_whom_the_accounts_say_enters_and_one_forgotten_is_cut() {
        let (one, other, now) = (machine(1), machine(2), Instant::now());
        let door = Door::new(Says::default());
        assert!(!door.lets_in(one, now).await, "no answer, nobody new");
        let says = |all: &[EndpointId]| {
            *door.asks.0.lock().unwrap() = Some(all.iter().copied().collect());
        };
        says(&[one]);
        assert!(door.lets_in(one, now).await && door.lets_in(one, now).await);
        assert!(!door.lets_in(other, now).await);
        assert_eq!(door.no_longer_at(now).await, []);
        says(&[other]);
        assert_eq!(door.no_longer_at(now).await, [one]);
        door.left(one);
        assert_eq!(door.inside(), 1);
        door.left(one);
        assert_eq!(door.inside(), 0);
        *door.asks.0.lock().unwrap() = None;
        assert!(!door.lets_in(one, now).await, "a no is not forgotten");
    }

    #[tokio::test]
    async fn with_the_accounts_away_a_yes_lasts_an_hour() {
        let (one, now) = (machine(1), Instant::now());
        let door = Door::new(Says(Mutex::new(Some(BTreeSet::from([one])))));
        assert!(door.lets_in(one, now).await);
        *door.asks.0.lock().unwrap() = None;
        let almost = now + YES_LASTS - Duration::from_secs(1);
        assert!(door.lets_in(one, almost).await);
        assert_eq!(door.no_longer_at(almost).await, []);
        assert_eq!(door.no_longer_at(now + YES_LASTS).await, [one]);
        assert!(!door.lets_in(one, now + YES_LASTS).await);
    }

    #[tokio::test]
    async fn many_are_asked_about_in_bodies_the_accounts_take() {
        let hex = HEXLOWER.encode(machine(1).as_bytes());
        let machines = vec![hex; AT_ONCE];
        let body = serde_json::to_vec(&Relayed { machines }).unwrap();
        assert!(body.len() <= bridge_accounts::web::LONGEST_BODY);
    }
}
