mod house;
mod meet;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::io;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use aws_lc_rs::digest::{SHA256, digest};
use aws_lc_rs::signature::{ED25519, UnparsedPublicKey};
use axum::Router;
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::header::{CONTENT_TYPE, LOCATION};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use data_encoding::HEXLOWER;
use serde::Deserialize;
use serde_json::Value;
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

use house::House;

pub use house::LONGEST_NOTICE;

pub type Id = [u8; 32];
type Said = Result<Value, &'static str>;

const NONCE_LIFE: Duration = Duration::from_secs(60);
const LONGEST_BODY: usize = 8 * 1024;
const CONTRACT: &str = include_str!("../../../Tests/shared/accounts/cases.json");

#[derive(Clone)]
pub struct Fake {
    name: Arc<str>,
    held: Arc<Mutex<Held>>,
}

struct Held {
    nonces: BTreeMap<String, (Instant, bool)>,
    statuses: BTreeMap<String, StatusCode>,
    next: VecDeque<String>,
    browser: Option<String>,
    logins: Vec<&'static str>,
    house: House,
}

#[derive(Deserialize)]
struct Contract {
    refusals: Vec<Refusal>,
}

#[derive(Deserialize)]
struct Refusal {
    why: String,
    status: u16,
}

impl Fake {
    pub fn new(name: &str) -> io::Result<Self> {
        let contract: Contract = serde_json::from_str(CONTRACT)?;
        let refusals = contract.refusals.into_iter();
        let statuses = refusals.map(|it| {
            let status = StatusCode::from_u16(it.status).map_err(io::Error::other)?;
            Ok((it.why, status))
        });
        let held = Held {
            nonces: BTreeMap::new(),
            statuses: statuses.collect::<io::Result<_>>()?,
            next: VecDeque::new(),
            browser: None,
            logins: vec!["github", "google"],
            house: House::default(),
        };
        Ok(Self {
            name: name.into(),
            held: Arc::new(Mutex::new(held)),
        })
    }

    pub fn enter(&self, account: u8, machine: Id) {
        self.held().house.enter(account, machine, "linux", false);
    }

    pub fn the_person_is(&self, name: &str, photo: Option<&str>) {
        self.held().house.the_person_is(name, photo);
    }

    pub fn end_the_account_of(&self, machine: Id) {
        self.held().house.end(machine);
    }

    pub fn may_relay(&self, machines: impl IntoIterator<Item = Id>) -> BTreeSet<Id> {
        let held = self.held();
        let machines = machines.into_iter();
        machines
            .filter(|it| held.house.has_any_bridge(*it))
            .collect()
    }

    pub fn says_no_next(&self, why: &str) {
        self.held().next.push_back(why.to_owned());
    }

    pub fn the_browser_fails(&self, why: Option<&str>) {
        self.held().browser = why.map(str::to_owned);
    }

    pub fn has_no_google(&self) {
        self.held().logins = vec!["github"];
    }

    pub async fn serve(&self, port: u16) -> io::Result<(SocketAddr, JoinHandle<()>)> {
        let door = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await?;
        let place = door.local_addr()?;
        let router = Router::new()
            .route("/v1/nonce", get(nonce))
            .route("/v1/logins", get(logins))
            .route("/v1/{action}", post(asked))
            .route("/go/{ticket}", get(go))
            .layer(DefaultBodyLimit::max(LONGEST_BODY))
            .with_state(self.clone());
        let serving = async move { drop(axum::serve(door, router).await) };
        Ok((place, tokio::spawn(serving)))
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn answer(&self, headers: &HeaderMap, action: &str, body: &[u8]) -> Said {
        let word = |name| headers.get(name).and_then(|it| it.to_str().ok());
        let bytes = |name| HEXLOWER.decode(word(name)?.as_bytes()).ok();
        let from: Option<Id> = bytes("x-bridge-from").and_then(|it| it.try_into().ok());
        let (Some(from), Some(nonce), Some(signature)) =
            (from, word("x-bridge-nonce"), bytes("x-bridge-signature"))
        else {
            return Err("notSigned");
        };
        let mut held = self.held();
        let kept = held.nonces.get_mut(nonce).ok_or("badNonce")?;
        if kept.0.elapsed() >= NONCE_LIFE {
            return Err("oldNonce");
        }
        if kept.1 {
            return Err("usedNonce");
        }
        let hash = HEXLOWER.encode(digest(&SHA256, body).as_ref());
        let text = format!(
            "kiwibridge-accounts-v1\nserver:{}\nfrom:{}\naction:{action}\nbody:{hash}\nnonce:{nonce}\n",
            self.name,
            HEXLOWER.encode(&from)
        );
        UnparsedPublicKey::new(&ED25519, from)
            .verify(text.as_bytes(), &signature)
            .map_err(|_| "badSignature")?;
        kept.1 = true;
        held.house.answer(&self.name, from, action, body)
    }

    fn told(&self, why: &str) -> Response {
        let status = self.held().statuses.get(why).copied();
        let status = status.unwrap_or(StatusCode::NOT_IMPLEMENTED);
        json(status, &serde_json::json!({ "error": why }))
    }
}

fn json(status: StatusCode, body: &Value) -> Response {
    (
        status,
        [(CONTENT_TYPE, "application/json")],
        body.to_string(),
    )
        .into_response()
}

fn drawn() -> Option<String> {
    let mut bytes = [0; 32];
    aws_lc_rs::rand::fill(&mut bytes).ok()?;
    Some(HEXLOWER.encode(&bytes))
}

async fn nonce(State(fake): State<Fake>) -> Response {
    let Some(nonce) = drawn() else {
        return fake.told("noRandom");
    };
    let new = (Instant::now(), false);
    fake.held().nonces.insert(nonce.clone(), new);
    nonce.into_response()
}

async fn logins(State(fake): State<Fake>) -> Response {
    let logins = serde_json::json!({ "logins": fake.held().logins });
    json(StatusCode::OK, &logins)
}

async fn asked(
    State(fake): State<Fake>,
    Path(action): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let next = fake.held().next.pop_front();
    if let Some(why) = next {
        return fake.told(&why);
    }
    match fake.answer(&headers, &action, &body) {
        Ok(said) => json(StatusCode::OK, &said),
        Err(why) => fake.told(why),
    }
}

async fn go(State(fake): State<Fake>, Path(ticket): Path<String>) -> Response {
    let mut held = fake.held();
    let fails = held.browser.clone();
    match held.house.go(&ticket, fails.as_deref()) {
        Some(home) => (StatusCode::SEE_OTHER, [(LOCATION, home)]).into_response(),
        None => StatusCode::BAD_REQUEST.into_response(),
    }
}
