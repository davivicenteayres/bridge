use std::collections::BTreeMap;
use std::io::{self, BufRead, Read, Write};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak, mpsc as threads};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::sync::{Notify, mpsc, oneshot, watch};
use tokio::time::timeout;

use crate::about_you::{OpenedPhoto, ToOpen, You};
use crate::computers::{ForgotYou, Forgotten, Gone, Listed};
use crate::crossing::ledger::CrossingId;
use crate::errands::{Ended, News, Wanted};
use crate::hands::{Because, Moved};
use crate::inside::Standing;
use crate::order::encoded;
use crate::peers::MachineId;
use crate::signing::{Confirmer, Joining, NoYes, OrderSigner, ToConfirm, Unsigned};
use crate::told_names::ToldName;
use crate::touch::Reach;
use crate::uses::Used;
use crate::visits::Path;
use crate::vouching::VouchAsked;

pub const VERSION: u32 = 1;
pub const LONGEST_LINE: usize = 256 * 1024;
pub const QUICK: Duration = Duration::from_secs(5);
const MOST_UNREAD: usize = 256;
const MOST_ERRANDS: usize = 32;
const TO_GO_ON: Duration = Duration::from_mins(2);
pub const TO_READ_IT_ALL: Duration = Duration::from_mins(10);
const GLANCE: Duration = Duration::from_millis(200);

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ToBridge {
    Ready {
        version: u32,
    },
    Asks {
        number: u64,
        #[serde(skip_serializing_if = "Option::is_none")]
        errand: Option<u64>,
        what: Question,
    },
    NeverMind {
        number: u64,
    },
    News {
        errand: u64,
        what: News,
    },
    Settled {
        crossing: CrossingId,
        how: Moved,
    },
    Crosses {
        errand: u64,
        crossing: CrossingId,
    },
    Confirming {
        errand: u64,
        is_open: bool,
    },
    Computers(Vec<Listed>),
    ToldNames(Vec<ToldName>),
    Forgotten(Vec<Forgotten>),
    ForgotYou(Vec<ForgotYou>),
    Gone(Vec<Gone>),
    Path(Path),
    You(You),
    AccountPhoto(ToOpen),
    Reach(Reach),
    Standing(Standing),
    VouchAsked(Vec<VouchAsked>),
    Guests(usize),
    Used(Used),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Question {
    SignOrder(Unsigned),
    Confirm {
        bridge: String,
        what: ToConfirm,
    },
    OrderKey {
        of: MachineId,
    },
    MakeOrderKey {
        of: MachineId,
    },
    DeleteOrderKey {
        of: MachineId,
    },
    SignList {
        of: MachineId,
        text: String,
    },
    AcceptJoin {
        bridge: String,
        joining: Box<Joining>,
    },
    Vouch {
        bridge: String,
        by: MachineId,
        joining: Box<Joining>,
    },
    MakeConfirmKey {
        bridge: String,
    },
    KeepConfirmKey {
        bridge: String,
    },
    ConfirmKey {
        bridge: String,
    },
    DeleteConfirmKey {
        bridge: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum FromBridge {
    Answers { number: u64, answer: Answer },
    Wants { errand: u64, what: Wanted },
    GivesUp { errand: u64 },
    Typed { errand: u64, number: String },
    GoesOn { errand: u64 },
    Watch(bool),
    InSight(bool),
    OpenedPhoto(OpenedPhoto),
    ToldOfUse(MachineId),
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Answer {
    Bytes(#[serde(with = "encoded")] Vec<u8>),
    Done,
    Nothing,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    BridgeGone,
    NotUnderstood,
    StartsAgain,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CouldNotAsk;

pub struct Wish {
    pub errand: u64,
    pub what: Wanted,
    given_up: Arc<AtomicBool>,
    typed: Mutex<Option<oneshot::Receiver<String>>>,
    goes_on: Arc<Notify>,
}

struct Going {
    goes_far: bool,
    given_up: Arc<AtomicBool>,
    types: Option<oneshot::Sender<String>>,
    goes_on: Arc<Notify>,
}

impl Wish {
    pub fn typed(&self) -> Option<oneshot::Receiver<String>> {
        held(&self.typed).take()
    }

    pub fn is_given_up(&self) -> bool {
        self.given_up.load(Ordering::Acquire)
    }

    pub async fn is_told_to_go_on(&self) -> Result<(), Because> {
        self.is_told_within(TO_GO_ON).await
    }

    pub async fn is_accepted(&self) -> bool {
        self.is_told_within(TO_READ_IT_ALL).await.is_ok()
    }

    async fn is_told_within(&self, most: Duration) -> Result<(), Because> {
        let told = timeout(most, async {
            while !self.is_given_up() {
                let said = timeout(GLANCE, self.goes_on.notified()).await;
                if said.is_ok() && !self.is_given_up() {
                    return Ok(());
                }
            }
            Err(Because::Cancelled)
        });
        told.await.unwrap_or(Err(Because::NoAnswer))
    }
}

pub type Open = (Arc<Link>, oneshot::Receiver<End>, mpsc::Receiver<Wish>);

enum Waiting {
    Task(oneshot::Sender<Answer>),
    Thread(threads::Sender<Answer>),
}

pub struct Link {
    lines: mpsc::Sender<Vec<u8>>,
    waiting: Mutex<Option<BTreeMap<u64, Waiting>>>,
    next: AtomicU64,
    ended: Mutex<Option<oneshot::Sender<End>>>,
    wishes: Mutex<Option<mpsc::Sender<Wish>>>,
    errands: Mutex<BTreeMap<u64, Going>>,
    watched: watch::Sender<bool>,
    in_sight: watch::Sender<bool>,
    opened: watch::Sender<Option<OpenedPhoto>>,
    told_of_use: Mutex<Option<mpsc::UnboundedSender<MachineId>>>,
    far: watch::Sender<usize>,
}

impl Link {
    pub fn over(read: impl Read + Send + 'static, write: impl Write + Send + 'static) -> Open {
        let (lines, said) = mpsc::channel(MOST_UNREAD);
        let (link, end, wishes) = Self::new(lines);
        let (reader, writer) = (Arc::downgrade(&link), Arc::downgrade(&link));
        std::thread::spawn(move || read_lines(read, &reader));
        std::thread::spawn(move || {
            let mut write = write;
            let end = write_lines(&mut write, said);
            if let Some(link) = writer.upgrade() {
                link.end(end);
            }
            drop(write);
        });
        (link, end, wishes)
    }

    fn new(lines: mpsc::Sender<Vec<u8>>) -> Open {
        let (wish, wishes) = mpsc::channel(MOST_ERRANDS);
        let (ended, end) = oneshot::channel();
        let link = Arc::new(Self {
            lines,
            waiting: Mutex::new(Some(BTreeMap::new())),
            next: AtomicU64::new(1),
            ended: Mutex::new(Some(ended)),
            wishes: Mutex::new(Some(wish)),
            errands: Mutex::default(),
            watched: watch::Sender::default(),
            in_sight: watch::Sender::default(),
            opened: watch::Sender::default(),
            told_of_use: Mutex::default(),
            far: watch::Sender::default(),
        });
        link.say(&ToBridge::Ready { version: VERSION });
        (link, end, wishes)
    }

    pub fn signer(self: &Arc<Self>, errand: Option<u64>, bridge: &str) -> LinkSigner {
        LinkSigner {
            link: Arc::clone(self),
            errand,
            bridge: bridge.to_owned(),
        }
    }

    pub fn watched(&self) -> watch::Receiver<bool> {
        self.watched.subscribe()
    }

    pub fn in_sight(&self) -> watch::Receiver<bool> {
        self.in_sight.subscribe()
    }

    pub fn opened(&self) -> watch::Receiver<Option<OpenedPhoto>> {
        self.opened.subscribe()
    }

    pub fn told_of_use(&self) -> mpsc::UnboundedReceiver<MachineId> {
        let (tells, told) = mpsc::unbounded_channel();
        *held(&self.told_of_use) = Some(tells);
        told
    }

    pub fn far_errands(&self) -> watch::Receiver<usize> {
        self.far.subscribe()
    }

    fn count_the_far(&self, errands: &BTreeMap<u64, Going>) {
        let far = errands.values().filter(|it| it.goes_far).count();
        self.far.send_replace(far);
    }

    pub fn ended(&self, errand: u64, how: Ended) {
        let mut errands = held(&self.errands);
        errands.remove(&errand);
        self.count_the_far(&errands);
        drop(errands);
        let what = News::Ended(how);
        self.say_or_end(&ToBridge::News { errand, what });
    }

    pub fn closes(&self) {
        drop(self.lines.try_send(Vec::new()));
    }

    pub fn settled(&self, crossing: CrossingId, how: Moved) {
        self.say_or_end(&ToBridge::Settled { crossing, how });
    }

    pub fn unasked(&self, what: &ToBridge) {
        self.say_or_end(what);
    }

    fn say_or_end(&self, what: &ToBridge) {
        if !self.say(what) {
            self.end(End::BridgeGone);
        }
    }

    pub async fn ask(&self, errand: Option<u64>, what: Question) -> Result<Answer, CouldNotAsk> {
        let (answers, heard) = oneshot::channel();
        let _asked = self.put(errand, what, Waiting::Task(answers))?;
        heard.await.map_err(|_| CouldNotAsk)
    }

    pub fn ask_now(&self, what: Question, patience: Duration) -> Result<Answer, CouldNotAsk> {
        let (answers, heard) = threads::channel();
        let _asked = self.put(None, what, Waiting::Thread(answers))?;
        heard.recv_timeout(patience).map_err(|_| CouldNotAsk)
    }

    fn put(
        &self,
        errand: Option<u64>,
        what: Question,
        waiting: Waiting,
    ) -> Result<Asked<'_>, CouldNotAsk> {
        let number = self.next.fetch_add(1, Ordering::Relaxed);
        held(&self.waiting)
            .as_mut()
            .ok_or(CouldNotAsk)?
            .insert(number, waiting);
        let asked = Asked { link: self, number };
        let what = ToBridge::Asks {
            number,
            errand,
            what,
        };
        if self.say(&what) {
            Ok(asked)
        } else {
            Err(CouldNotAsk)
        }
    }

    fn hear(&self, line: &[u8]) -> bool {
        match serde_json::from_slice(line) {
            Ok(FromBridge::Answers { number, answer }) => self.answered(number, answer),
            Ok(FromBridge::Wants { errand, what }) => self.wanted(errand, what),
            Ok(FromBridge::GivesUp { errand }) => {
                if let Some(going) = held(&self.errands).get(&errand) {
                    going.given_up.store(true, Ordering::Release);
                }
                true
            }
            Ok(FromBridge::Typed { errand, number }) => {
                let mut errands = held(&self.errands);
                let types = errands.get_mut(&errand).and_then(|it| it.types.take());
                if let Some(types) = types {
                    drop(types.send(number));
                }
                true
            }
            Ok(FromBridge::GoesOn { errand }) => {
                if let Some(going) = held(&self.errands).get(&errand) {
                    going.goes_on.notify_one();
                }
                true
            }
            Ok(FromBridge::Watch(is_watched)) => {
                self.watched.send_replace(is_watched);
                true
            }
            Ok(FromBridge::InSight(is_in_sight)) => {
                self.in_sight.send_replace(is_in_sight);
                true
            }
            Ok(FromBridge::OpenedPhoto(opened)) => {
                self.opened.send_replace(Some(opened));
                true
            }
            Ok(FromBridge::ToldOfUse(machine)) => {
                if let Some(tells) = &*held(&self.told_of_use) {
                    let _gone = tells.send(machine);
                }
                true
            }
            Err(_) => false,
        }
    }

    fn wanted(&self, errand: u64, what: Wanted) -> bool {
        let given_up = Arc::new(AtomicBool::new(false));
        let mut errands = held(&self.errands);
        if errands.contains_key(&errand) {
            return false;
        }
        let (types, typed) = oneshot::channel();
        let goes_on = Arc::new(Notify::new());
        let going = Going {
            goes_far: what.goes_far(),
            given_up: Arc::clone(&given_up),
            types: Some(types),
            goes_on: Arc::clone(&goes_on),
        };
        errands.insert(errand, going);
        self.count_the_far(&errands);
        drop(errands);
        let wish = Wish {
            errand,
            what,
            given_up,
            typed: Mutex::new(Some(typed)),
            goes_on,
        };
        held(&self.wishes)
            .as_ref()
            .is_some_and(|wishes| wishes.try_send(wish).is_ok())
    }

    fn answered(&self, number: u64, answer: Answer) -> bool {
        let asked = held(&self.waiting)
            .as_mut()
            .and_then(|all| all.remove(&number));
        match asked {
            Some(Waiting::Task(asked)) => drop(asked.send(answer)),
            Some(Waiting::Thread(asked)) => drop(asked.send(answer)),
            None => return (1..self.next.load(Ordering::Relaxed)).contains(&number),
        }
        true
    }

    fn end(&self, end: End) {
        drop(held(&self.waiting).take());
        drop(held(&self.wishes).take());
        for going in held(&self.errands).values() {
            going.given_up.store(true, Ordering::Release);
        }
        if let Some(ended) = held(&self.ended).take() {
            let _is_heard = ended.send(end).is_ok();
        }
    }

    pub fn say(&self, what: &ToBridge) -> bool {
        let Ok(mut line) = serde_json::to_vec(what) else {
            return false;
        };
        line.push(b'\n');
        line.len() <= LONGEST_LINE && self.lines.try_send(line).is_ok()
    }
}

struct Asked<'a> {
    link: &'a Link,
    number: u64,
}

impl Drop for Asked<'_> {
    fn drop(&mut self) {
        let left = held(&self.link.waiting)
            .as_mut()
            .and_then(|all| all.remove(&self.number));
        if left.is_some() {
            self.link.say(&ToBridge::NeverMind {
                number: self.number,
            });
        }
    }
}

pub(crate) fn yes_of<E>(answer: Result<Answer, E>) -> Result<Vec<u8>, NoYes> {
    match answer {
        Ok(Answer::Bytes(signature)) => Ok(signature),
        Ok(Answer::Nothing) => Err(NoYes::SaidNo),
        _ => Err(NoYes::Failed),
    }
}

#[derive(Clone)]
pub struct LinkSigner {
    link: Arc<Link>,
    errand: Option<u64>,
    bridge: String,
}

impl LinkSigner {
    async fn bytes(&self, what: Question) -> Option<Vec<u8>> {
        match self.link.ask(self.errand, what).await {
            Ok(Answer::Bytes(bytes)) => Some(bytes),
            _ => None,
        }
    }
}

impl OrderSigner for LinkSigner {
    async fn sign(&self, order: &Unsigned) -> Option<[u8; 64]> {
        let signature = self.bytes(Question::SignOrder(order.clone())).await?;
        signature.try_into().ok()
    }
}

impl Confirmer for LinkSigner {
    async fn confirm(&self, what: &ToConfirm) -> Result<Vec<u8>, NoYes> {
        let (bridge, what) = (self.bridge.clone(), what.clone());
        let asked = Question::Confirm { bridge, what };
        yes_of(self.link.ask(self.errand, asked).await)
    }
}

fn write_lines(write: &mut impl Write, mut said: mpsc::Receiver<Vec<u8>>) -> End {
    while let Some(line) = said.blocking_recv() {
        if line.is_empty() {
            return End::StartsAgain;
        }
        if write.write_all(&line).and_then(|()| write.flush()).is_err() {
            return End::BridgeGone;
        }
    }
    End::BridgeGone
}

fn read_lines(read: impl Read, link: &Weak<Link>) {
    let mut read = io::BufReader::new(read);
    loop {
        let mut line = Vec::new();
        let most = LONGEST_LINE as u64 + 1;
        let got = read.by_ref().take(most).read_until(b'\n', &mut line);
        let Some(link) = link.upgrade() else { return };
        if !matches!(got, Ok(1..)) {
            return link.end(End::BridgeGone);
        }
        if line.pop() != Some(b'\n') || !link.hear(&line) {
            return link.end(End::NotUnderstood);
        }
    }
}

fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod shared;
#[cfg(test)]
mod tests;
