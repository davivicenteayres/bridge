use std::collections::BTreeMap;
use std::io;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use aws_lc_rs::constant_time::verify_slices_are_equal;
use axum::Router;
use axum::body::Bytes;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::header::{
    CACHE_CONTROL, CONTENT_TYPE, COOKIE, LOCATION, REFERRER_POLICY, SET_COOKIE,
    X_CONTENT_TYPE_OPTIONS,
};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use data_encoding::{BASE64, HEXLOWER};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use tokio::net::TcpListener;

use crate::book::{self, AccountId, Book, Role, System, Way};
use crate::codes::{self, Codes, Place};
use crate::groups::{self, Account};
use crate::guests::Undo;
use crate::letters::{self, Letters, has_any_bridge};
use crate::login::{self, Logins, Provider, Secret, Wish};
use crate::meet::{self, LONGEST_MESSAGE, Meetings, Next, Side};
use crate::providers::{Failed, Polled, Providers, why};
use crate::request::{Counter, Identity, Refusal, Request, Site, Source};

#[cfg(test)]
mod tests;

pub const FROM: &str = "x-bridge-from";
pub const NONCE: &str = "x-bridge-nonce";
pub const SIGNATURE: &str = "x-bridge-signature";
pub const ADMIN: &str = "x-bridge-admin";
pub const RELAY: &str = "x-bridge-relay";
pub const ADDRESS: &str = "x-forwarded-for";
pub const LONGEST_BODY: usize = 8 * 1024;
const TIDIES_EVERY: Duration = Duration::from_secs(60);
const COOKIE_NAME: &str = "__Host-kb-login";
const LOST: &str = "Este pedido de login já não vale. Volte à Bridge e tente outra vez.\n\
                    This login request is no longer valid. Go back to Bridge and try again.\n";

type Clock = Box<dyn Fn() -> Instant + Send + Sync>;
type Said = Result<String, No>;

pub struct Counts {
    pub accounts: usize,
    pub unreadable: usize,
    pub not_revoked: u64,
}

pub struct Server {
    origin: String,
    relay: Secret,
    admin: Secret,
    clock: Clock,
    providers: Providers,
    counter: Mutex<Counter>,
    logins: Mutex<Logins>,
    codes: Mutex<Codes>,
    meetings: Mutex<Meetings>,
    letters: Mutex<Letters>,
    book: Mutex<Book>,
}

#[derive(Debug, PartialEq, Eq)]
struct No(StatusCode, &'static str);

const NOT_IN: &str = "notInAnAccount";

#[derive(Clone, Copy)]
struct Who {
    from: Identity,
    site: Site,
}

struct Hex(Secret);

impl<'de> Deserialize<'de> for Hex {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        let bytes = unhex(&text).ok_or_else(|| serde::de::Error::custom("not 32 bytes"))?;
        Ok(Self(bytes))
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AskBrowser {
    provider: Provider,
    secret_hash: Hex,
    port: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AskCode {
    provider: Provider,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Finish {
    pass: Hex,
    secret: Hex,
    system: System,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Me {
    system: System,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Numbered {
    number: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Other {
    machine: Hex,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Nothing {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Join {
    role: Role,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct JoinNext {
    seen: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct JoinSend {
    turn: usize,
    message: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Short {
    number: u64,
    since: u64,
    says_it_is: System,
    entered_by_code: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase", tag = "state")]
enum Joining {
    Waiting,
    TwoOthers {
        others: Vec<Short>,
    },
    Met {
        session: String,
        side: &'static str,
        with: Short,
        message: Option<String>,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AddressKey {
    key: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AddressPut {
    machine: Hex,
    letter: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Addresses {
    account: Option<String>,
    has_your_key: bool,
    has_notices: bool,
    with: Vec<Letter>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Letter {
    machine: String,
    key: Option<String>,
    letter: Option<String>,
    has_yours: bool,
}

#[derive(Deserialize)]
struct CameBack {
    state: String,
    code: Option<String>,
    error: Option<String>,
}

#[derive(Serialize)]
struct Page {
    page: String,
}

#[derive(Serialize)]
struct Code {
    code: String,
    page: String,
    life: u64,
    wait: u64,
}

#[derive(Clone, Copy)]
enum Wants {
    ToEnter(System),
    ToDelete,
}

fn word_of(account: AccountId) -> String {
    let word = login::hash(&[b"kiwibridge-account-word\n", &account[..]].concat());
    HEXLOWER.encode(&word)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase", tag = "state")]
enum Ended {
    NotYet,
    Entered {
        profile: login::Profile,
        account: String,
    },
    Deleted,
    DeletedLater {
        at: u64,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Proof {
    pass: Hex,
    secret: Hex,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Relayed {
    machines: Vec<Hex>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HasPassed {
    batch: String,
    passed: BTreeMap<String, u64>,
}

#[derive(Serialize)]
struct Slow {
    slow: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Undoing {
    at: Option<u64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase", tag = "state")]
enum AfterUndo {
    Closed,
    Nobody,
    Entered { at: u64, seconds: u64 },
    Undone,
}

#[derive(Serialize)]
struct May {
    may: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Leave {
    machine: Hex,
    notice: String,
}

#[derive(Serialize)]
struct Left {
    machine: String,
    notice: String,
}

#[derive(Serialize)]
struct Notices {
    notices: Vec<Left>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Seen {
    account: Option<String>,
    has_no_owner: bool,
    deletes_now: bool,
    may_cancel: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    slow_until: Option<u64>,
    deletion: Option<book::Waiting>,
    not_delivered: Vec<u64>,
    machines: Vec<Machine>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Machine {
    number: u64,
    since: u64,
    says_it_is: System,
    #[serde(skip_serializing_if = "Option::is_none")]
    machine: Option<String>,
    is_you: bool,
    is_linked_to_you: bool,
    is_loose: bool,
    is_forgotten: bool,
    entered_by_code: bool,
}

impl Server {
    pub fn new(
        origin: &str,
        relay: Secret,
        providers: Providers,
        book: Book,
        clock: Clock,
    ) -> Option<Arc<Self>> {
        let counter = Counter::new(origin, clock())?;
        Some(Arc::new(Self {
            origin: origin.to_owned(),
            relay,
            admin: book.admin(),
            clock,
            providers,
            counter: Mutex::new(counter),
            logins: Mutex::default(),
            codes: Mutex::default(),
            meetings: Mutex::default(),
            letters: Mutex::default(),
            book: Mutex::new(book),
        }))
    }

    pub fn counts(&self) -> Counts {
        let book = held(&self.book);
        Counts {
            accounts: book.accounts(),
            unreadable: book.unreadable(),
            not_revoked: self.providers.not_revoked(),
        }
    }

    fn router(self: Arc<Self>) -> Router {
        Router::new()
            .route("/v1/nonce", get(nonce))
            .route("/v1/{action}", post(asked))
            .route("/relay-may", post(relay_may))
            .route("/relay-passed", post(relay_passed))
            .route("/status", post(status))
            .route("/allow-next", post(allow_next))
            .route("/allow-undo", post(allow_undo))
            .route("/go/{ticket}", get(go))
            .route("/back/{provider}", get(back))
            .layer(DefaultBodyLimit::max(LONGEST_BODY))
            .with_state(self)
    }

    pub async fn door(port: u16) -> io::Result<TcpListener> {
        TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await
    }

    pub async fn serve(self: Arc<Self>, door: TcpListener) -> io::Result<()> {
        let server = Arc::clone(&self);
        let tidying = async move {
            loop {
                tokio::time::sleep(TIDIES_EVERY).await;
                server.tidy().await;
            }
        };
        tokio::select! {
            ended = async { axum::serve(door, self.router()).await } => ended,
            () = tidying => Ok(()),
        }
    }

    async fn may_relay(self: &Arc<Self>, headers: &HeaderMap, body: &Bytes) -> Said {
        from_inside(headers, RELAY, &self.relay)?;
        let Relayed { machines } = read(body)?;
        let may = self.on_disk(move |book| {
            let may = machines.into_iter().filter(|it| has_any_bridge(book, it.0));
            Ok(may.map(|it| HEXLOWER.encode(&it.0)).collect())
        });
        said(&May { may: may.await? })
    }

    async fn has_passed(self: &Arc<Self>, headers: &HeaderMap, body: &Bytes) -> Said {
        from_inside(headers, RELAY, &self.relay)?;
        let HasPassed { batch, passed } = read(body)?;
        if batch.len() != 32 {
            return Err(BAD_BODY);
        }
        let read = passed.into_iter().map(|(machine, bytes)| {
            let machine = unhex(&machine).ok_or(BAD_BODY)?;
            Ok((machine, bytes))
        });
        let passed: BTreeMap<Identity, u64> = read.collect::<Result<_, No>>()?;
        let told = self.on_disk(move |book| Ok(book.passed(&batch, &passed, unix_now())?));
        let told = told.await?;
        if let Some(percent) = told.warns {
            eprintln!("bridge-accounts: a passagem já vai em {percent}% do mês.");
        }
        said(&Slow {
            slow: told.slow.iter().map(|it| HEXLOWER.encode(it)).collect(),
        })
    }

    async fn status(self: &Arc<Self>, headers: &HeaderMap) -> Said {
        from_inside(headers, ADMIN, &self.admin)?;
        let month = self.on_disk(|book| Ok(book.month(unix_now()))).await?;
        said(&month)
    }

    async fn allow_next(self: &Arc<Self>, headers: &HeaderMap) -> Said {
        from_inside(headers, ADMIN, &self.admin)?;
        let at = self.now();
        self.on_disk(move |book| Ok(book.allow_next(at)?)).await?;
        said(&Nothing {})
    }

    async fn allow_undo(self: &Arc<Self>, headers: &HeaderMap, body: &Bytes) -> Said {
        from_inside(headers, ADMIN, &self.admin)?;
        let Undoing { at: agreed } = read(body)?;
        let server = Arc::clone(self);
        let undo = move |book: &mut Book| {
            let undone = book.undo_the_last(agreed, (unix_now(), server.now()))?;
            held(&server.letters).forget_the_cut(book);
            Ok(undone)
        };
        said(&match self.on_disk(undo).await? {
            Undo::Closed => AfterUndo::Closed,
            Undo::Nobody => AfterUndo::Nobody,
            Undo::Entered { at, seconds } => AfterUndo::Entered { at, seconds },
            Undo::Undone => AfterUndo::Undone,
        })
    }

    async fn tidy(self: &Arc<Self>) {
        held(&self.logins).drop_the_old(self.now());
        let _ = self.on_disk(|_| Ok(())).await;
    }

    fn now(&self) -> Instant {
        (self.clock)()
    }

    async fn on_disk<T: Send + 'static>(
        self: &Arc<Self>,
        act: impl FnOnce(&mut Book) -> Result<T, No> + Send + 'static,
    ) -> Result<T, No> {
        let server = Arc::clone(self);
        apart(tokio::task::spawn_blocking(move || {
            let mut book = held(&server.book);
            let _ = book.delete_the_due(unix_now());
            act(&mut book)
        }))
        .await
    }

    async fn check(
        self: &Arc<Self>,
        headers: &HeaderMap,
        action: &str,
        body: &Bytes,
    ) -> Result<Who, No> {
        let address = address(headers)?;
        let bytes = |name| {
            let text = headers.get(name).map(|value| value.as_bytes());
            let bytes = text.and_then(|text| HEXLOWER.decode(text).ok());
            bytes.ok_or(No(StatusCode::UNAUTHORIZED, "notSigned"))
        };
        let from: Identity = bytes(FROM)?
            .try_into()
            .map_err(|_| No(StatusCode::UNAUTHORIZED, "notSigned"))?;
        let is_known = self.on_disk(move |book| Ok(book.is_in(from))).await?;
        let source = if is_known {
            Source::Known(from)
        } else {
            Source::stranger(address)
        };
        let request = Request {
            from,
            action,
            body,
            nonce: &bytes(NONCE)?,
            signature: &bytes(SIGNATURE)?,
        };
        held(&self.counter).accept(&request, source, self.now())?;
        let site = Site::of(address);
        Ok(Who { from, site })
    }

    async fn why_not_in(self: &Arc<Self>, from: Identity) -> Option<No> {
        let why = self.on_disk(move |book| Ok(book.why_not_in(from))).await;
        why.map_or_else(Some, |why| why.map(No::from))
    }

    async fn answer(self: &Arc<Self>, who: Who, action: &str, body: &Bytes) -> Said {
        match action {
            "login" => self.ask_browser(who, &read(body)?),
            "login-finish" => self.finish(who, read(body)?).await,
            "login-give-up" => {
                let Nothing {} = read(body)?;
                held(&self.logins).give_up(who.from);
                held(&self.codes).give_up(who.from);
                said(&Nothing {})
            }
            "code" => {
                let AskCode { provider } = read(body)?;
                let server = Arc::clone(self);
                let opening = async move { server.open_code(who, provider).await };
                apart(tokio::spawn(opening)).await
            }
            "code-ask" => {
                let Me { system } = read(body)?;
                self.end_code(who, Wants::ToEnter(system)).await
            }
            "code-delete" => {
                let Nothing {} = read(body)?;
                self.end_code(who, Wants::ToDelete).await
            }
            "delete" => {
                let Proof { pass, secret } = read(body)?;
                let account =
                    held(&self.logins).finish(who.from, &pass.0, &secret.0, self.now())?;
                self.end(who.from, account, Way::Browser, Wants::ToDelete)
                    .await
            }
            "delete-cancel" => {
                let Nothing {} = read(body)?;
                self.on_disk(move |book| Ok(book.cancel_the_deletion(who.from, unix_now())?))
                    .await?;
                said(&Nothing {})
            }
            "notice" => {
                let Leave { machine, notice } = read(body)?;
                let text = BASE64.decode(notice.as_bytes()).map_err(|_| BAD_BODY)?;
                self.on_disk(move |book| {
                    Ok(book.leave_a_notice(who.from, machine.0, text, unix_now())?)
                })
                .await?;
                said(&Nothing {})
            }
            "notices" => {
                let Nothing {} = read(body)?;
                self.on_disk(move |book| {
                    let notices = book.notices_for(who.from).into_iter();
                    let notices = notices.map(|(by, text)| Left {
                        machine: HEXLOWER.encode(&by),
                        notice: BASE64.encode(&text),
                    });
                    said(&Notices {
                        notices: notices.collect(),
                    })
                })
                .await
            }
            "notices-read" => {
                let Leave { machine, notice } = read(body)?;
                let text = BASE64.decode(notice.as_bytes()).map_err(|_| BAD_BODY)?;
                self.on_disk(move |book| {
                    Ok(book.a_notice_was_read(who.from, machine.0, &text, unix_now())?)
                })
                .await?;
                said(&Nothing {})
            }
            "account" => {
                let Nothing {} = read(body)?;
                self.on_disk(move |book| see(book, who.from)).await
            }
            "leave" => {
                let Nothing {} = read(body)?;
                let server = Arc::clone(self);
                self.on_disk(move |book| {
                    book.leave(who.from, unix_now())?;
                    held(&server.letters).forget_the_cut(book);
                    Ok(())
                })
                .await?;
                said(&Nothing {})
            }
            "say-bridge" => self.change(who, body, Account::say_bridge).await,
            "undo-bridge" => {
                let undo = |account: &mut Account, by, with| {
                    account.undo_bridge(by, with);
                    Ok(())
                };
                self.change(who, body, undo).await
            }
            "forget" => self.change(who, body, Account::forget).await,
            "was-not-me" => {
                let Numbered { number } = read(body)?;
                let act = move |account: &mut Account, by| {
                    let gone = account.with_number(number)?;
                    if !account.sees(by, gone) {
                        return Err(groups::Refused::NotThere);
                    }
                    account.was_not_me(by, gone)
                };
                self.changed(who, act).await
            }
            "join" => {
                let Join { role } = read(body)?;
                self.meet(move |book, meetings, now| {
                    let others = match meetings.open(book, who.from, role, now) {
                        Err(meet::Refused::TwoOthersAreJoining(others)) => others,
                        done => {
                            done?;
                            return joining(book, meetings, who.from, 0, now);
                        }
                    };
                    let others = others.map(|it| short(book, it));
                    let others = others.into_iter().collect::<Result<_, _>>()?;
                    said(&Joining::TwoOthers { others })
                })
                .await
            }
            "join-next" => {
                let JoinNext { seen } = read(body)?;
                self.meet(move |book, meetings, now| joining(book, meetings, who.from, seen, now))
                    .await
            }
            "join-send" => {
                let JoinSend { turn, message } = read(body)?;
                let message = BASE64.decode(message.as_bytes()).map_err(|_| BAD_BODY)?;
                if message.len() > LONGEST_MESSAGE {
                    return Err(BAD_BODY);
                }
                self.meet(move |book, meetings, now| {
                    meetings.send(book, who.from, turn, message, now)?;
                    said(&Nothing {})
                })
                .await
            }
            "join-give-up" => {
                let Nothing {} = read(body)?;
                self.meet(move |book, meetings, _| {
                    meetings.leave(book, who.from);
                    said(&Nothing {})
                })
                .await
            }
            "address-key" => {
                let AddressKey { key } = read(body)?;
                let key = BASE64.decode(key.as_bytes()).map_err(|_| BAD_BODY)?;
                self.post(move |book, letters, now| {
                    letters.keep_key(book, who.from, key, now)?;
                    said(&Nothing {})
                })
                .await
            }
            "address-put" => {
                let AddressPut { machine, letter } = read(body)?;
                let letter = BASE64.decode(letter.as_bytes()).map_err(|_| BAD_BODY)?;
                self.post(move |book, letters, now| {
                    letters.put(book, who.from, machine.0, letter, now)?;
                    said(&Nothing {})
                })
                .await
            }
            "addresses" => {
                let Nothing {} = read(body)?;
                self.post(move |book, letters, now| {
                    let with = letters.with(book, who.from, now)?.into_iter();
                    let with = with.map(|it| Letter {
                        machine: HEXLOWER.encode(&it.machine),
                        key: it.key.map(|key| BASE64.encode(&key)),
                        letter: it.letter.map(|letter| BASE64.encode(&letter)),
                        has_yours: it.has_yours,
                    });
                    said(&Addresses {
                        account: book.home_of(who.from).map(word_of),
                        with: with.collect(),
                        has_your_key: letters.has_key_of(who.from),
                        has_notices: book.has_unread(who.from),
                    })
                })
                .await
            }
            _ => Err(No(StatusCode::NOT_FOUND, "unknownAction")),
        }
    }

    async fn post(
        self: &Arc<Self>,
        act: impl FnOnce(&Book, &mut Letters, Instant) -> Said + Send + 'static,
    ) -> Said {
        let (server, now) = (Arc::clone(self), self.now());
        self.on_disk(move |book| act(book, &mut held(&server.letters), now))
            .await
    }

    async fn meet(
        self: &Arc<Self>,
        act: impl FnOnce(&Book, &mut Meetings, Instant) -> Said + Send + 'static,
    ) -> Said {
        let (server, now) = (Arc::clone(self), self.now());
        self.on_disk(move |book| act(book, &mut held(&server.meetings), now))
            .await
    }

    fn ask_browser(&self, who: Who, ask: &AskBrowser) -> Said {
        self.providers.open_to(ask.provider)?;
        let wish = Wish {
            from: who.from,
            provider: ask.provider,
            secret_hash: ask.secret_hash.0,
            port: ask.port,
            site: who.site,
        };
        let ticket = held(&self.logins).ask(wish, self.now())?;
        let ticket = HEXLOWER.encode(&ticket);
        said(&Page {
            page: format!("{}/go/{ticket}", self.origin),
        })
    }

    async fn finish(self: &Arc<Self>, who: Who, asked: Finish) -> Said {
        let (pass, secret) = (asked.pass.0, asked.secret.0);
        let account = held(&self.logins).finish(who.from, &pass, &secret, self.now())?;
        self.end(
            who.from,
            account,
            Way::Browser,
            Wants::ToEnter(asked.system),
        )
        .await
    }

    async fn end_code(self: &Arc<Self>, who: Who, wants: Wants) -> Said {
        let server = Arc::clone(self);
        let asking = async move { server.ask_code(who, wants).await };
        apart(tokio::spawn(asking)).await
    }

    async fn open_code(&self, who: Who, provider: Provider) -> Said {
        self.providers.open_to(provider)?;
        let place = held(&self.codes).open(who.from, who.site, self.now())?;
        let (opened, shown) = self.providers.open_code(provider).await?;
        let (life, wait) = held(&self.codes).keep(who.from, place, opened, self.now())?;
        said(&Code {
            code: shown.code,
            page: shown.page,
            life: life.as_secs(),
            wait: wait.as_secs(),
        })
    }

    async fn ask_code(self: &Arc<Self>, who: Who, wants: Wants) -> Said {
        let (place, opened) = held(&self.codes).ask(who.from, self.now())?;
        let polled = self.providers.poll(&opened, unix_now()).await?;
        let Some(account) = self.ended(who.from, place, polled)? else {
            return said(&Ended::NotYet);
        };
        self.end(who.from, account, Way::Code, wants).await
    }

    fn ended(
        &self,
        from: Identity,
        place: Place,
        polled: Polled,
    ) -> Result<Option<login::Account>, No> {
        let mut codes = held(&self.codes);
        let account = match polled {
            Polled::NotYet => return Ok(None),
            Polled::SlowDown => {
                codes.slow_down(from, place, self.now());
                return Ok(None);
            }
            Polled::Expired => Err(codes::Refused::Expired.into()),
            Polled::SaidNo => Err(Failed::SaidNo.into()),
            Polled::Number(account) => Ok(Some(account)),
        };
        codes.finish(from, place, self.now())?;
        account
    }

    async fn end(
        self: &Arc<Self>,
        machine: Identity,
        account: login::Account,
        way: Way,
        wants: Wants,
    ) -> Said {
        let server = Arc::clone(self);
        let ending = move |book: &mut Book| {
            let (profile, now) = (account.profile.clone(), unix_now());
            let at = server.now();
            let account = book.id_of(&account);
            let Wants::ToEnter(system) = wants else {
                let at = book.ask_to_delete(machine, account, way, now)?;
                held(&server.letters).forget_the_cut(book);
                return Ok(at.map_or(Ended::Deleted, |at| Ended::DeletedLater { at }));
            };
            book.enter_if_allowed(account, machine, way, system, (now, at))?;
            let account = word_of(account);
            Ok(Ended::Entered { profile, account })
        };
        said(&self.on_disk(ending).await?)
    }

    async fn change(
        self: &Arc<Self>,
        who: Who,
        body: &Bytes,
        act: impl FnOnce(&mut Account, Identity, Identity) -> Result<(), groups::Refused>
        + Send
        + 'static,
    ) -> Said {
        let Other { machine } = read(body)?;
        let act = move |account: &mut Account, by| act(account, by, machine.0);
        self.changed(who, act).await
    }

    async fn changed(
        self: &Arc<Self>,
        who: Who,
        act: impl FnOnce(&mut Account, Identity) -> Result<(), groups::Refused> + Send + 'static,
    ) -> Said {
        let server = Arc::clone(self);
        let changing = move |book: &mut Book| {
            let done = book.change(who.from, unix_now(), |account| act(account, who.from))?;
            done?;
            held(&server.letters).forget_the_cut(book);
            Ok(())
        };
        self.on_disk(changing).await?;
        said(&Nothing {})
    }

    async fn home(
        &self,
        provider: Provider,
        came: &CameBack,
        cookie: Option<Secret>,
    ) -> Option<String> {
        let state = unhex(&came.state)?;
        let returned = held(&self.logins).come_back(&state, cookie.as_ref(), self.now());
        let returned = returned.ok().filter(|it| it.provider() == provider)?;
        let account = match (&came.code, &came.error) {
            (_, Some(error)) => Err(why(error)),
            (Some(code), None) => self.providers.account(&returned, code, unix_now()).await,
            (None, None) => Err(Failed::Strange),
        };
        let port = returned.port();
        let said = match account {
            Ok(account) => {
                let home = held(&self.logins).send_home(&returned, account, self.now());
                format!("pass={}", HEXLOWER.encode(&home.ok()?.pass))
            }
            Err(failed) => format!("failed={}", No::from(failed).1),
        };
        Some(format!("http://127.0.0.1:{port}/entered?{said}"))
    }
}

async fn nonce(State(server): State<Arc<Server>>) -> Response {
    let nonce = held(&server.counter).nonce(server.now());
    let nonce = nonce.ok_or(No(StatusCode::SERVICE_UNAVAILABLE, "noRandom"));
    answered(nonce.map(|nonce| HEXLOWER.encode(&nonce)))
}

async fn allow_next(State(server): State<Arc<Server>>, headers: HeaderMap) -> Response {
    answered(server.allow_next(&headers).await)
}

async fn allow_undo(
    State(server): State<Arc<Server>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    answered(server.allow_undo(&headers, &body).await)
}

fn from_inside(headers: &HeaderMap, name: &str, ours: &Secret) -> Result<(), No> {
    let key = headers.get(name).map(|value| value.as_bytes());
    let key = key.and_then(|text| HEXLOWER.decode(text).ok());
    let is_ours = key.is_some_and(|key| verify_slices_are_equal(&key, ours).is_ok());
    if !is_ours || headers.contains_key(ADDRESS) {
        return Err(No(StatusCode::NOT_FOUND, "unknownAction"));
    }
    Ok(())
}

async fn relay_passed(
    State(server): State<Arc<Server>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    answered(server.has_passed(&headers, &body).await)
}

async fn status(State(server): State<Arc<Server>>, headers: HeaderMap) -> Response {
    answered(server.status(&headers).await)
}

async fn relay_may(State(server): State<Arc<Server>>, headers: HeaderMap, body: Bytes) -> Response {
    answered(server.may_relay(&headers, &body).await)
}

async fn asked(
    State(server): State<Arc<Server>>,
    Path(action): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let who = match server.check(&headers, &action, &body).await {
        Ok(who) => who,
        Err(no) => return answered(Err(no)),
    };
    let said = server.answer(who, &action, &body).await;
    answered(match said {
        Err(no) if no.1 == NOT_IN => Err(server.why_not_in(who.from).await.unwrap_or(no)),
        said => said,
    })
}

async fn go(State(server): State<Arc<Server>>, Path(ticket): Path<String>) -> Response {
    let Some(ticket) = unhex(&ticket) else {
        return lost();
    };
    let leaving = held(&server.logins).leave(&ticket, server.now());
    let Ok(leaving) = leaving else {
        return lost();
    };
    match server.providers.page(&leaving) {
        Ok(page) => sent_to(&page, &HEXLOWER.encode(&leaving.cookie), 300),
        Err(_) => lost(),
    }
}

async fn back(
    State(server): State<Arc<Server>>,
    provider: Result<Path<Provider>, PathRejection>,
    headers: HeaderMap,
    came: Result<Query<CameBack>, QueryRejection>,
) -> Response {
    let (Ok(Path(provider)), Ok(Query(came))) = (provider, came) else {
        return lost();
    };
    let cookie = cookie(&headers);
    let going = async move { server.home(provider, &came, cookie).await };
    match tokio::spawn(going).await {
        Ok(Some(home)) => sent_to(&home, "", 0),
        _ => lost(),
    }
}

fn joining(
    book: &Book,
    meetings: &mut Meetings,
    from: Identity,
    seen: usize,
    now: Instant,
) -> Said {
    let next = meetings.next(book, from, seen, now)?;
    let Next::Met {
        session,
        side,
        with,
        message,
    } = next
    else {
        return said(&Joining::Waiting);
    };
    said(&Joining::Met {
        session: HEXLOWER.encode(&session),
        side: match side {
            Side::A => "a",
            Side::B => "b",
        },
        with: short(book, with)?,
        message: message.map(|message| BASE64.encode(&message)),
    })
}

fn short(book: &Book, machine: Identity) -> Result<Short, No> {
    let account = book.account_of(machine);
    let number = account.and_then(|it| it.number_of(machine));
    let (number, about) = number.zip(book.about(machine)).ok_or(BROKEN)?;
    Ok(Short {
        number,
        since: about.since,
        says_it_is: about.system,
        entered_by_code: book.entered_by_code(machine),
    })
}

fn see(book: &Book, from: Identity) -> Said {
    let account = book.account_of(from).filter(|_| book.is_in(from));
    let account = account.ok_or(book::Refused::NotThere)?;
    let seen = account.machines().filter(|it| account.sees(from, *it));
    let linked = account.linked_to(from);
    let shown = seen.filter_map(|machine| {
        let about = book.about(machine)?;
        let is_you = machine == from;
        let is_met = is_you || account.met(from, machine);
        Some(Machine {
            number: account.number_of(machine)?,
            since: about.since,
            says_it_is: about.system,
            machine: is_met.then(|| HEXLOWER.encode(&machine)),
            is_you,
            is_linked_to_you: linked.contains(&machine),
            is_loose: account.is_loose(machine),
            is_forgotten: account.is_forgotten(machine),
            entered_by_code: book.entered_by_code(machine),
        })
    });
    let mut machines: Vec<Machine> = shown.collect();
    machines.sort_by_key(|it| it.number);
    let not_delivered = book.not_delivered(from).into_iter();
    let not_delivered = not_delivered.filter_map(|it| account.number_of(it));
    said(&Seen {
        account: book.home_of(from).map(word_of),
        has_no_owner: account.has_no_owner(),
        deletes_now: account.deletes_now(from),
        may_cancel: account.may_cancel_a_deletion(from),
        slow_until: book.slow_until(from, unix_now()),
        deletion: book.deletion(from),
        not_delivered: not_delivered.collect(),
        machines,
    })
}

fn address(headers: &HeaderMap) -> Result<IpAddr, No> {
    let last = headers.get_all(ADDRESS).iter().next_back();
    let last = last.and_then(|value| value.to_str().ok()?.rsplit(',').next());
    let address = last.and_then(|text| text.trim().parse().ok());
    address.ok_or(No(StatusCode::BAD_REQUEST, "noAddress"))
}

fn cookie(headers: &HeaderMap) -> Option<Secret> {
    let lines = headers.get_all(COOKIE).iter();
    let mut pairs = lines
        .filter_map(|line| line.to_str().ok())
        .flat_map(|line| line.split(';'));
    pairs.find_map(|pair| unhex(pair.trim().strip_prefix(COOKIE_NAME)?.strip_prefix('=')?))
}

fn sent_to(place: &str, cookie: &str, life: u32) -> Response {
    let cookie =
        format!("{COOKIE_NAME}={cookie}; Path=/; Max-Age={life}; Secure; HttpOnly; SameSite=Lax");
    let headers = [
        (LOCATION, place),
        (SET_COOKIE, &cookie),
        (CACHE_CONTROL, "no-store"),
        (REFERRER_POLICY, "no-referrer"),
    ];
    (StatusCode::SEE_OTHER, headers).into_response()
}

fn lost() -> Response {
    let headers = [
        (CONTENT_TYPE, "text/plain; charset=utf-8"),
        (CACHE_CONTROL, "no-store"),
        (REFERRER_POLICY, "no-referrer"),
        (X_CONTENT_TYPE_OPTIONS, "nosniff"),
    ];
    (StatusCode::BAD_REQUEST, headers, LOST).into_response()
}

fn answered(said: Said) -> Response {
    let (status, body) = match said {
        Ok(body) => (StatusCode::OK, body),
        Err(No(status, why)) => (status, format!(r#"{{"error":"{why}"}}"#)),
    };
    let headers = [
        (CONTENT_TYPE, "application/json"),
        (CACHE_CONTROL, "no-store"),
    ];
    (status, headers, body).into_response()
}

fn said(what: &impl Serialize) -> Said {
    serde_json::to_string(what).map_err(|_| BROKEN)
}

fn read<T: DeserializeOwned>(body: &Bytes) -> Result<T, No> {
    serde_json::from_slice(body).map_err(|_| BAD_BODY)
}

fn unhex(text: &str) -> Option<Secret> {
    HEXLOWER.decode(text.as_bytes()).ok()?.try_into().ok()
}

fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

fn unix_now() -> u64 {
    let since = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    since.unwrap_or(Duration::ZERO).as_secs()
}

async fn apart<T>(task: tokio::task::JoinHandle<Result<T, No>>) -> Result<T, No> {
    task.await.unwrap_or(Err(BROKEN))
}

const BAD_BODY: No = No(StatusCode::BAD_REQUEST, "badBody");
const BROKEN: No = No(StatusCode::INTERNAL_SERVER_ERROR, "broken");

impl From<Refusal> for No {
    fn from(why: Refusal) -> Self {
        match why {
            Refusal::BadNonce => Self(StatusCode::UNAUTHORIZED, "badNonce"),
            Refusal::Expired => Self(StatusCode::UNAUTHORIZED, "oldNonce"),
            Refusal::Repeated => Self(StatusCode::UNAUTHORIZED, "usedNonce"),
            Refusal::BadSignature => Self(StatusCode::UNAUTHORIZED, "badSignature"),
            Refusal::Busy => Self(StatusCode::TOO_MANY_REQUESTS, "busy"),
        }
    }
}

impl From<login::Refused> for No {
    fn from(why: login::Refused) -> Self {
        use login::Refused as Why;
        match why {
            Why::Busy => Self(StatusCode::TOO_MANY_REQUESTS, "busy"),
            Why::NoRandom => Self(StatusCode::SERVICE_UNAVAILABLE, "noRandom"),
            Why::BadPort => Self(StatusCode::BAD_REQUEST, "badPort"),
            Why::Expired => Self(StatusCode::CONFLICT, "expired"),
            Why::Unknown | Why::AnotherBrowser | Why::NotTheOneThatAsked => {
                Self(StatusCode::CONFLICT, "unknownLogin")
            }
        }
    }
}

impl From<codes::Refused> for No {
    fn from(why: codes::Refused) -> Self {
        use codes::Refused as Why;
        match why {
            Why::Busy => Self(StatusCode::TOO_MANY_REQUESTS, "busy"),
            Why::TooSoon => Self(StatusCode::TOO_MANY_REQUESTS, "tooSoon"),
            Why::Expired => Self(StatusCode::CONFLICT, "expired"),
            Why::Unknown => Self(StatusCode::CONFLICT, "unknownLogin"),
        }
    }
}

impl From<Failed> for No {
    fn from(why: Failed) -> Self {
        match why {
            Failed::NoAnswer => Self(StatusCode::BAD_GATEWAY, "providerNoAnswer"),
            Failed::Strange => Self(StatusCode::BAD_GATEWAY, "providerStrange"),
            Failed::Expired => Self(StatusCode::CONFLICT, "expired"),
            Failed::SaidNo => Self(StatusCode::CONFLICT, "saidNo"),
            Failed::NotAllowed => Self(StatusCode::CONFLICT, "notAllowed"),
            Failed::Busy => Self(StatusCode::TOO_MANY_REQUESTS, "providerBusy"),
            Failed::Closed => Self(StatusCode::CONFLICT, "providerClosed"),
        }
    }
}

impl From<book::Refused> for No {
    fn from(why: book::Refused) -> Self {
        use book::Refused as Why;
        match why {
            Why::OnlyReceives => Self(StatusCode::CONFLICT, "onlyReceives"),
            Why::InAnotherAccount => Self(StatusCode::CONFLICT, "inAnotherAccount"),
            Why::TooManyMachines => Self(StatusCode::CONFLICT, "tooManyMachines"),
            Why::TooManyNow => Self(StatusCode::TOO_MANY_REQUESTS, "busy"),
            Why::TooManyToday => Self(StatusCode::CONFLICT, "tooManyToday"),
            Why::NotThere => Self(StatusCode::CONFLICT, NOT_IN),
            Why::Ended => Self(StatusCode::CONFLICT, "accountEnded"),
            Why::Left => Self(StatusCode::CONFLICT, "leftTheAccount"),
            Why::AnotherAccount => Self(StatusCode::CONFLICT, "anotherAccount"),
            Why::TooManyNotices => Self(StatusCode::CONFLICT, "tooManyNotices"),
            Why::MayNotCancel => Self(StatusCode::CONFLICT, "mayNotCancel"),
            Why::TooLong => BAD_BODY,
            Why::NotOpenYet => Self(StatusCode::FORBIDDEN, "notOpenYet"),
            Why::Unreadable => Self(StatusCode::SERVICE_UNAVAILABLE, "unreadable"),
            Why::Disk => Self(StatusCode::SERVICE_UNAVAILABLE, "disk"),
        }
    }
}

impl From<groups::Refused> for No {
    fn from(why: groups::Refused) -> Self {
        use groups::Refused as Why;
        let name = match why {
            Why::NotThere => "notThere",
            Why::Forgotten => "forgotten",
            Why::NoPower => "noPower",
            Why::SameGroup => "sameGroup",
            Why::NotNewer => "notNewer",
            Why::NeverHadABridge => "neverHadABridge",
        };
        Self(StatusCode::CONFLICT, name)
    }
}

impl From<meet::Refused> for No {
    fn from(why: meet::Refused) -> Self {
        use meet::Refused as Why;
        match why {
            Why::MayNot => Self(StatusCode::CONFLICT, NOT_IN),
            Why::OnlyReceives => Self(StatusCode::CONFLICT, "onlyReceives"),
            Why::TwoOthersAreJoining(_) => Self(StatusCode::CONFLICT, "twoOthers"),
            Why::NoRandom => Self(StatusCode::SERVICE_UNAVAILABLE, "noRandom"),
            Why::NotOpen => Self(StatusCode::CONFLICT, "joinNotOpen"),
            Why::OutOfTurn => Self(StatusCode::CONFLICT, "outOfTurn"),
            Why::NotWhatWasSaid => Self(StatusCode::CONFLICT, "notWhatWasSaid"),
        }
    }
}

impl From<letters::Refused> for No {
    fn from(why: letters::Refused) -> Self {
        use letters::Refused as Why;
        match why {
            Why::TooLong => BAD_BODY,
            Why::NotInAnAccount => Self(StatusCode::CONFLICT, NOT_IN),
            Why::NoBridge => Self(StatusCode::CONFLICT, "noBridge"),
        }
    }
}
