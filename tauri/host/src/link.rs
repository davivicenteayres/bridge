use std::collections::BTreeMap;
use std::io::{self, BufRead, Read, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};
use tokio::sync::{mpsc, oneshot};

use crate::confirm::Confirmation;
use crate::signing::{Confirmer, OrderSigner, ToConfirm, Unsigned};

pub const VERSION: u32 = 1;
pub const LONGEST_LINE: usize = 256 * 1024;
const MOST_UNREAD: usize = 256;

type Signature = Option<Vec<u8>>;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ToBridge {
    Ready {
        version: u32,
    },
    Sign {
        number: u64,
        errand: u64,
        what: ToSign,
    },
    NeverMind {
        number: u64,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ToSign {
    Order(Unsigned),
    Confirm(ToConfirm),
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum FromBridge {
    Signed {
        number: u64,
        signature: Option<Confirmation>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    BridgeGone,
    NotUnderstood,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    Whole(Vec<u8>),
    TooLong,
}

pub struct Link {
    lines: mpsc::Sender<Vec<u8>>,
    waiting: Mutex<BTreeMap<u64, oneshot::Sender<Signature>>>,
    next: AtomicU64,
}

impl Link {
    pub fn new(lines: mpsc::Sender<Vec<u8>>) -> Arc<Self> {
        let link = Arc::new(Self {
            lines,
            waiting: Mutex::default(),
            next: AtomicU64::new(1),
        });
        link.say(&ToBridge::Ready { version: VERSION });
        link
    }

    pub async fn listen(&self, mut heard: mpsc::Receiver<Line>) -> End {
        let end = loop {
            tokio::select! {
                () = self.lines.closed() => break End::BridgeGone,
                line = heard.recv() => match line {
                    None => break End::BridgeGone,
                    Some(Line::TooLong) => break End::NotUnderstood,
                    Some(Line::Whole(line)) => {
                        if !self.hear(&line) {
                            break End::NotUnderstood;
                        }
                    }
                },
            }
        };
        self.waiting().clear();
        end
    }

    pub const fn signer(self: &Arc<Self>, errand: u64) -> LinkSigner<'_> {
        LinkSigner { link: self, errand }
    }

    fn hear(&self, line: &[u8]) -> bool {
        let Ok(FromBridge::Signed { number, signature }) = serde_json::from_slice(line) else {
            return false;
        };
        let asked = self.waiting().remove(&number);
        if let Some(asked) = asked {
            drop(asked.send(signature.map(|Confirmation(bytes)| bytes)));
            return true;
        }
        number < self.next.load(Ordering::Relaxed)
    }

    fn say(&self, what: &ToBridge) -> bool {
        let Ok(mut line) = serde_json::to_vec(what) else {
            return false;
        };
        line.push(b'\n');
        line.len() <= LONGEST_LINE && self.lines.try_send(line).is_ok()
    }

    fn waiting(&self) -> MutexGuard<'_, BTreeMap<u64, oneshot::Sender<Signature>>> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }

    async fn ask(&self, errand: u64, what: ToSign) -> Signature {
        let number = self.next.fetch_add(1, Ordering::Relaxed);
        let (signed, heard) = oneshot::channel();
        self.waiting().insert(number, signed);
        let asked = Asked { link: self, number };
        let what = ToBridge::Sign {
            number,
            errand,
            what,
        };
        if !self.say(&what) {
            return None;
        }
        let signature = heard.await.ok().flatten();
        drop(asked);
        signature
    }
}

struct Asked<'a> {
    link: &'a Link,
    number: u64,
}

impl Drop for Asked<'_> {
    fn drop(&mut self) {
        if self.link.waiting().remove(&self.number).is_some() {
            self.link.say(&ToBridge::NeverMind {
                number: self.number,
            });
        }
    }
}

pub struct LinkSigner<'a> {
    link: &'a Arc<Link>,
    errand: u64,
}

impl OrderSigner for LinkSigner<'_> {
    async fn sign(&self, order: &Unsigned) -> Option<[u8; 64]> {
        let signature = self.link.ask(self.errand, ToSign::Order(order.clone()));
        signature.await?.try_into().ok()
    }
}

impl Confirmer for LinkSigner<'_> {
    async fn confirm(&self, what: &ToConfirm) -> Option<Vec<u8>> {
        let signature = self.link.ask(self.errand, ToSign::Confirm(what.clone()));
        signature.await
    }
}

pub fn over(
    read: impl Read + Send + 'static,
    write: impl Write + Send + 'static,
) -> (mpsc::Sender<Vec<u8>>, mpsc::Receiver<Line>) {
    let (say, said) = mpsc::channel(MOST_UNREAD);
    let (hear, heard) = mpsc::channel(MOST_UNREAD);
    std::thread::spawn(move || write_lines(write, said));
    std::thread::spawn(move || read_lines(read, &hear));
    (say, heard)
}

fn write_lines(mut write: impl Write, mut said: mpsc::Receiver<Vec<u8>>) {
    while let Some(line) = said.blocking_recv() {
        if write.write_all(&line).and_then(|()| write.flush()).is_err() {
            return;
        }
    }
}

fn read_lines(read: impl Read, hear: &mpsc::Sender<Line>) {
    let mut read = io::BufReader::new(read);
    loop {
        let mut line = Vec::new();
        let most = LONGEST_LINE as u64 + 1;
        let got = read.by_ref().take(most).read_until(b'\n', &mut line);
        if !matches!(got, Ok(1..)) {
            return;
        }
        let is_whole = line.pop() == Some(b'\n');
        let line = if is_whole {
            Line::Whole(line)
        } else {
            Line::TooLong
        };
        if hear.blocking_send(line).is_err() || !is_whole {
            return;
        }
    }
}

#[cfg(test)]
mod tests;
