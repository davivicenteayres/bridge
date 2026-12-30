use std::collections::BTreeMap;
use std::io::{self, BufRead, Read, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak, mpsc as threads};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::sync::{mpsc, oneshot};

use crate::order::encoded;
use crate::signing::{Confirmer, Joining, OrderSigner, ToConfirm, Unsigned};

pub const VERSION: u32 = 1;
pub const LONGEST_LINE: usize = 256 * 1024;
pub const QUICK: Duration = Duration::from_secs(5);
const MOST_UNREAD: usize = 256;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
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
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Question {
    SignOrder(Unsigned),
    Confirm(ToConfirm),
    OrderKey,
    MakeOrderKey,
    SignList {
        text: String,
    },
    AcceptJoin {
        bridge: String,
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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CouldNotAsk;

enum Waiting {
    Task(oneshot::Sender<Answer>),
    Thread(threads::Sender<Answer>),
}

pub struct Link {
    lines: mpsc::Sender<Vec<u8>>,
    waiting: Mutex<Option<BTreeMap<u64, Waiting>>>,
    next: AtomicU64,
    ended: Mutex<Option<oneshot::Sender<End>>>,
}

impl Link {
    pub fn over(
        read: impl Read + Send + 'static,
        write: impl Write + Send + 'static,
    ) -> (Arc<Self>, oneshot::Receiver<End>) {
        let (lines, said) = mpsc::channel(MOST_UNREAD);
        let (link, end) = Self::new(lines);
        let (reader, writer) = (Arc::downgrade(&link), Arc::downgrade(&link));
        std::thread::spawn(move || read_lines(read, &reader));
        std::thread::spawn(move || {
            write_lines(write, said);
            if let Some(link) = writer.upgrade() {
                link.end(End::BridgeGone);
            }
        });
        (link, end)
    }

    fn new(lines: mpsc::Sender<Vec<u8>>) -> (Arc<Self>, oneshot::Receiver<End>) {
        let (ended, end) = oneshot::channel();
        let link = Arc::new(Self {
            lines,
            waiting: Mutex::new(Some(BTreeMap::new())),
            next: AtomicU64::new(1),
            ended: Mutex::new(Some(ended)),
        });
        link.say(&ToBridge::Ready { version: VERSION });
        (link, end)
    }

    pub const fn signer(self: &Arc<Self>, errand: Option<u64>) -> LinkSigner<'_> {
        LinkSigner { link: self, errand }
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
        let Ok(FromBridge::Answers { number, answer }) = serde_json::from_slice(line) else {
            return false;
        };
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
        if let Some(ended) = held(&self.ended).take() {
            let _is_heard = ended.send(end).is_ok();
        }
    }

    fn say(&self, what: &ToBridge) -> bool {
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

pub struct LinkSigner<'a> {
    link: &'a Arc<Link>,
    errand: Option<u64>,
}

impl LinkSigner<'_> {
    async fn bytes(&self, what: Question) -> Option<Vec<u8>> {
        match self.link.ask(self.errand, what).await {
            Ok(Answer::Bytes(bytes)) => Some(bytes),
            _ => None,
        }
    }
}

impl OrderSigner for LinkSigner<'_> {
    async fn sign(&self, order: &Unsigned) -> Option<[u8; 64]> {
        let signature = self.bytes(Question::SignOrder(order.clone())).await?;
        signature.try_into().ok()
    }
}

impl Confirmer for LinkSigner<'_> {
    async fn confirm(&self, what: &ToConfirm) -> Option<Vec<u8>> {
        self.bytes(Question::Confirm(what.clone())).await
    }
}

fn write_lines(mut write: impl Write, mut said: mpsc::Receiver<Vec<u8>>) {
    while let Some(line) = said.blocking_recv() {
        if write.write_all(&line).and_then(|()| write.flush()).is_err() {
            return;
        }
    }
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
mod tests;
