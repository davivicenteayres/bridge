use std::cell::{Cell, RefCell};
use std::env::var_os;
use std::fs;
use std::io;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::{mpsc, oneshot};
use tokio::time::timeout;

use crate::account::{Done, Here, Why};
use crate::client::Short;
use crate::errands::News;
use crate::in_the_way::Asks;
use crate::joins::Asked;
use crate::login::{Code, Provider};
use crate::readiness::Ready;

#[cfg(test)]
pub(crate) mod tests;

pub const VERSION: u32 = 1;
const NAME: &str = "bridge-host.sock";
const LONGEST_LINE: u64 = 16 * 1024;
const FIRST_WORD: Duration = Duration::from_secs(5);
const LAST_WORDS: Duration = Duration::from_secs(5);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Says {
    Login { with: Provider },
    Join,
    StartOver,
    StartOverAnyway { seen: String },
    Status,
    Updates,
    Number(String),
    GivesUp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Tells {
    Open {
        version: u32,
    },
    Busy,
    Code(Code),
    WaitsForOther,
    Met {
        number: String,
        seconds_left: u64,
        with: Short,
    },
    WaitsForTheirYes,
    WaitsForAVouch,
    Ended(Done),
    AsksFirst(Asks),
    StartedOver {
        has_left: bool,
    },
    Ready(Ready),
    Closed,
    Moving,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoPlace {
    NotSet,
    NotOnlyOurs,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Held {
    Because(Why),
    UntilAsked(Asks),
}

pub trait People {
    fn login(
        &self,
        with: Provider,
        shows: impl Fn(Code),
        is_given_up: impl Fn() -> bool,
    ) -> impl Future<Output = Done>;

    fn join(
        &self,
        asked: Asked<impl Fn(News)>,
        is_given_up: impl Fn() -> bool,
    ) -> impl Future<Output = Done>;

    fn start_over(&self, seen: Option<String>) -> impl Future<Output = Result<bool, Held>>;

    fn ready(&self) -> impl Future<Output = Ready>;

    fn closes_to_moves(&self) -> bool;
}

impl People for Here {
    async fn login(
        &self,
        with: Provider,
        shows: impl Fn(Code),
        is_given_up: impl Fn() -> bool,
    ) -> Done {
        let done = self.account.enter_by_code(with, shows, is_given_up).await;
        if matches!(done, Done::Entered { .. }) {
            self.entered.notify_one();
        }
        done
    }

    async fn join(&self, asked: Asked<impl Fn(News)>, is_given_up: impl Fn() -> bool) -> Done {
        self.joins.join(asked, is_given_up).await
    }

    async fn start_over(&self, seen: Option<String>) -> Result<bool, Held> {
        let over = self.switch_account(seen).await;
        over.map_err(|why| match (self.asks_first)() {
            Some(asks) if why == Why::Moving => Held::UntilAsked(asks),
            _ => Held::Because(why),
        })
    }

    async fn ready(&self) -> Ready {
        (self.looks)().await
    }

    fn closes_to_moves(&self) -> bool {
        (self.closes)()
    }
}

pub fn place() -> Result<PathBuf, NoPlace> {
    let folder = var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
    place_in(&folder.ok_or(NoPlace::NotSet)?)
}

fn place_in(folder: &Path) -> Result<PathBuf, NoPlace> {
    if !folder.is_absolute() {
        return Err(NoPlace::NotSet);
    }
    let facts = fs::symlink_metadata(folder).map_err(|_| NoPlace::NotSet)?;
    let is_ours = facts.is_dir() && facts.uid() == us() && facts.mode() & 0o077 == 0;
    is_ours
        .then(|| folder.join(NAME))
        .ok_or(NoPlace::NotOnlyOurs)
}

fn us() -> u32 {
    rustix::process::geteuid().as_raw()
}

fn is_by(line: &UnixStream, whom: u32) -> bool {
    line.peer_cred().is_ok_and(|it| it.uid() == whom)
}

pub struct Door {
    listener: UnixListener,
    place: PathBuf,
}

impl Door {
    pub fn open(place: &Path) -> io::Result<Self> {
        match fs::remove_file(place) {
            Err(why) if why.kind() != io::ErrorKind::NotFound => return Err(why),
            _ => {}
        }
        let listener = UnixListener::bind(place)?;
        let door = Self {
            listener,
            place: place.to_owned(),
        };
        fs::set_permissions(place, fs::Permissions::from_mode(0o600))?;
        Ok(door)
    }

    pub async fn keep(&self, people: &impl People) {
        self.keep_for(us(), people).await;
    }

    async fn keep_for(&self, whom: u32, people: &impl People) {
        let mut serving: Option<Pin<Box<dyn Future<Output = bool> + '_>>> = None;
        loop {
            let served = async {
                match &mut serving {
                    Some(serving) => serving.as_mut().await,
                    None => std::future::pending().await,
                }
            };
            tokio::select! {
                is_over = served => {
                    if is_over {
                        return;
                    }
                    serving = None;
                }
                came = self.listener.accept() => match came {
                    Ok((line, _)) if !is_by(&line, whom) => {}
                    Ok((line, _)) if serving.is_some() => say_busy(&line),
                    Ok((line, _)) => serving = Some(Box::pin(serve(line, people))),
                    Err(_) => tokio::time::sleep(Duration::from_millis(100)).await,
                },
            }
        }
    }
}

impl Drop for Door {
    fn drop(&mut self) {
        drop(fs::remove_file(&self.place));
    }
}

fn say_busy(line: &UnixStream) {
    if let Some(busy) = written(&Tells::Busy) {
        let _ = line.try_write(&busy);
    }
}

fn written(what: &impl Serialize) -> Option<Vec<u8>> {
    let mut line = serde_json::to_vec(what).ok()?;
    line.push(b'\n');
    Some(line)
}

async fn put(to: &mut (impl AsyncWrite + Unpin), what: &impl Serialize) -> bool {
    match written(what) {
        Some(line) => to.write_all(&line).await.is_ok(),
        None => false,
    }
}

async fn heard<T: DeserializeOwned>(from: &mut BufReader<impl AsyncRead + Unpin>) -> Option<T> {
    let mut line = Vec::new();
    let mut from = from.take(LONGEST_LINE);
    from.read_until(b'\n', &mut line).await.ok()?;
    (line.pop() == Some(b'\n')).then_some(())?;
    serde_json::from_slice(&line).ok()
}

async fn serve(line: UnixStream, people: &impl People) -> bool {
    let (from, mut to) = line.into_split();
    let mut from = BufReader::new(from);
    if !put(&mut to, &Tells::Open { version: VERSION }).await {
        return false;
    }
    let Ok(Some(first)) = timeout(FIRST_WORD, heard(&mut from)).await else {
        return false;
    };
    let is_over = Cell::new(false);
    let is_given_up = AtomicBool::new(false);
    let gives_up = || is_given_up.store(true, Ordering::Relaxed);
    let was_given_up = || is_given_up.load(Ordering::Relaxed);
    let (tells, mut told) = mpsc::unbounded_channel();
    let (types, typed) = oneshot::channel();
    let types = RefCell::new(Some(types));
    let work = async {
        let done = match first {
            Says::Login { with } => {
                let shows = |code| drop(tells.send(Tells::Code(code)));
                people.login(with, shows, was_given_up).await
            }
            Says::Join => {
                let asked = Asked {
                    errand: 0,
                    news: |what| drop(told_of(what).map(|it| tells.send(it))),
                    typed: Some(typed),
                };
                people.join(asked, was_given_up).await
            }
            again @ (Says::StartOver | Says::StartOverAnyway { .. }) => {
                let seen = match again {
                    Says::StartOverAnyway { seen } => Some(seen),
                    _ => None,
                };
                match people.start_over(seen).await {
                    Ok(has_left) => {
                        is_over.set(true);
                        drop(tells.send(Tells::StartedOver { has_left }));
                        return;
                    }
                    Err(Held::UntilAsked(asks)) => {
                        drop(tells.send(Tells::AsksFirst(asks)));
                        return;
                    }
                    Err(Held::Because(why)) => Done::NotDone(why),
                }
            }
            Says::Status => {
                drop(tells.send(Tells::Ready(people.ready().await)));
                return;
            }
            Says::Updates => {
                let is_closed = people.closes_to_moves();
                drop(tells.send(if is_closed {
                    Tells::Closed
                } else {
                    Tells::Moving
                }));
                return;
            }
            Says::Number(_) | Says::GivesUp => return,
        };
        drop(tells.send(Tells::Ended(done)));
    };
    let hears = async {
        while let Some(Says::Number(number)) = heard(&mut from).await {
            if let Some(types) = types.borrow_mut().take() {
                drop(types.send(number));
            }
        }
        gives_up();
        std::future::pending::<()>().await;
    };
    let writes = async {
        while let Some(what) = told.recv().await {
            if !put(&mut to, &what).await {
                gives_up();
            }
        }
        std::future::pending::<()>().await;
    };
    tokio::select! {
        () = work => {}
        () = hears => {}
        () = writes => {}
    }
    told.close();
    let last = async {
        while let Some(what) = told.recv().await {
            put(&mut to, &what).await;
        }
    };
    drop(timeout(LAST_WORDS, last).await);
    is_over.get()
}

fn told_of(news: News) -> Option<Tells> {
    match news {
        News::WaitsForOther => Some(Tells::WaitsForOther),
        News::Met {
            number,
            seconds_left,
            with,
        } => Some(Tells::Met {
            number,
            seconds_left,
            with,
        }),
        News::WaitsForTheirYes => Some(Tells::WaitsForTheirYes),
        News::WaitsForAVouch { .. } => Some(Tells::WaitsForAVouch),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoAnswer {
    NobodyThere,
    NotUs,
    Busy,
    OtherVersion,
}

pub struct Knock {
    from: BufReader<OwnedReadHalf>,
    to: OwnedWriteHalf,
}

impl Knock {
    pub async fn at(place: &Path) -> Result<Self, NoAnswer> {
        Self::by(place, us()).await
    }

    async fn by(place: &Path, whom: u32) -> Result<Self, NoAnswer> {
        let line = UnixStream::connect(place).await;
        let line = line.map_err(|_| NoAnswer::NobodyThere)?;
        let there = line.peer_cred().map_err(|_| NoAnswer::NobodyThere)?;
        if there.uid() != whom {
            return Err(NoAnswer::NotUs);
        }
        let (from, to) = line.into_split();
        let mut from = BufReader::new(from);
        match timeout(FIRST_WORD, heard(&mut from)).await {
            Ok(Some(Tells::Open { version: VERSION })) => Ok(Self { from, to }),
            Ok(Some(Tells::Open { .. })) => Err(NoAnswer::OtherVersion),
            Ok(Some(Tells::Busy)) => Err(NoAnswer::Busy),
            _ => Err(NoAnswer::NobodyThere),
        }
    }

    pub fn split(self) -> (Hears, Speaks) {
        (Hears(self.from), Speaks(self.to))
    }
}

pub struct Hears(BufReader<OwnedReadHalf>);

impl Hears {
    pub async fn next(&mut self) -> Option<Tells> {
        heard(&mut self.0).await
    }
}

pub struct Speaks(OwnedWriteHalf);

impl Speaks {
    pub async fn say(&mut self, what: &Says) -> bool {
        put(&mut self.0, what).await
    }
}

#[cfg(test)]
impl Knock {
    async fn say(&mut self, what: &Says) -> bool {
        put(&mut self.to, what).await
    }

    async fn hear(&mut self) -> Option<Tells> {
        heard(&mut self.from).await
    }
}
