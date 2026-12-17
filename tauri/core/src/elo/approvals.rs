use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use serde::Serialize;
use tokio::sync::{oneshot, watch};
use tokio::time::Instant;

use super::approver::{ApprovalAnswer, ApprovalAsk, Approver, ApproverFuture};
use super::pairing::MAC_KEY_NAME;

pub const EXPIRED: &str = "O prazo pra aprovar venceu. Peça de novo.";
pub const BUSY: &str = "Já tem uma aprovação aberta na tela.";

pub trait Signer: Send + Sync {
    fn sign(&self, text: &[u8]) -> Result<Vec<u8>, String>;
}

pub struct DemoHello;

impl Signer for DemoHello {
    fn sign(&self, text: &[u8]) -> Result<Vec<u8>, String> {
        Ok(text.iter().rev().copied().collect())
    }
}

pub fn demo_ask(deadline: Instant) -> ApprovalAsk {
    ApprovalAsk {
        action: "mac.park",
        what: "Desligar tudo no Mac".to_owned(),
        summary: vec![
            "Estaciona 2 sessões: @b1 e @rev.".to_owned(),
            "O Mac fica livre até você religar.".to_owned(),
        ],
        text: "kiwibridge-elo-action-v1\naction:mac.park\nnonce:demonstracao\n".to_owned(),
        deadline,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApprovalCard {
    pub id: u64,
    pub action: String,
    pub what: String,
    pub summary: Vec<String>,
    pub seconds_left: u64,
    pub signing: bool,
}

#[derive(Debug, Clone)]
struct Open {
    id: u64,
    action: &'static str,
    what: String,
    summary: Vec<String>,
    deadline: Instant,
    signing: bool,
}

pub struct ApprovalChanges(watch::Receiver<Option<Open>>);

impl ApprovalChanges {
    pub async fn changed(&mut self) -> bool {
        self.0.changed().await.is_ok()
    }
}

pub struct Approvals {
    signer: Arc<dyn Signer>,
    open: watch::Sender<Option<Open>>,
    answer: Mutex<Option<(u64, oneshot::Sender<bool>)>>,
    next: AtomicU64,
}

struct CloseOnDrop<'a> {
    approvals: &'a Approvals,
    id: u64,
}

impl Drop for CloseOnDrop<'_> {
    fn drop(&mut self) {
        self.approvals.close(self.id);
    }
}

impl Approvals {
    pub fn new(signer: Arc<dyn Signer>) -> Self {
        Self {
            signer,
            open: watch::Sender::new(None),
            answer: Mutex::new(None),
            next: AtomicU64::new(1),
        }
    }

    pub fn card(&self) -> Option<ApprovalCard> {
        self.open.borrow().as_ref().map(|open| ApprovalCard {
            id: open.id,
            action: open.action.to_owned(),
            what: open.what.clone(),
            summary: open.summary.clone(),
            seconds_left: open
                .deadline
                .saturating_duration_since(Instant::now())
                .as_secs(),
            signing: open.signing,
        })
    }

    pub fn changes(&self) -> ApprovalChanges {
        ApprovalChanges(self.open.subscribe())
    }

    pub fn answer(&self, id: u64, yes: bool) -> bool {
        let waiting = self
            .answer
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take_if(|(open, _)| *open == id);
        waiting.is_some_and(|(_, answer)| answer.send(yes).is_ok())
    }

    fn close(&self, id: u64) {
        self.open
            .send_if_modified(|open| open.take_if(|open| open.id == id).is_some());
        drop(
            self.answer
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take_if(|(open, _)| *open == id),
        );
    }

    async fn ask(&self, ask: ApprovalAsk) -> ApprovalAnswer {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let (said, heard) = oneshot::channel();
        let opened = self.open.send_if_modified(|open| {
            if open.is_some() {
                return false;
            }
            *open = Some(Open {
                id,
                action: ask.action,
                what: ask.what.clone(),
                summary: ask.summary.clone(),
                deadline: ask.deadline,
                signing: false,
            });
            true
        });
        if !opened {
            return ApprovalAnswer::Failed(BUSY.to_owned());
        }
        *self.answer.lock().unwrap_or_else(PoisonError::into_inner) = Some((id, said));
        let _closing = CloseOnDrop {
            approvals: self,
            id,
        };
        let yes = tokio::select! {
            yes = heard => yes.unwrap_or(false),
            () = tokio::time::sleep_until(ask.deadline) => {
                return ApprovalAnswer::Failed(EXPIRED.to_owned());
            }
        };
        if !yes {
            return ApprovalAnswer::Refused;
        }
        self.open.send_modify(|open| {
            if let Some(open) = open.as_mut().filter(|open| open.id == id) {
                open.signing = true;
            }
        });
        let signer = Arc::clone(&self.signer);
        let text = ask.text.into_bytes();
        let signed = tokio::select! {
            signed = tokio::task::spawn_blocking(move || signer.sign(&text)) => signed,
            () = tokio::time::sleep_until(ask.deadline) => {
                return ApprovalAnswer::Failed(EXPIRED.to_owned());
            }
        };
        match signed {
            Ok(Ok(signature)) => ApprovalAnswer::Signed {
                key: MAC_KEY_NAME.to_owned(),
                signature,
            },
            Ok(Err(why)) => {
                ApprovalAnswer::Failed(format!("Não deu pra usar o Windows Hello: {why}."))
            }
            Err(_) => ApprovalAnswer::Failed("O Windows Hello parou no meio.".to_owned()),
        }
    }
}

impl Approver for Approvals {
    fn approve(&self, ask: ApprovalAsk) -> ApproverFuture<'_> {
        Box::pin(self.ask(ask))
    }
}
