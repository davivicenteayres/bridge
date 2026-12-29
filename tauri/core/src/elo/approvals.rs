use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use serde::Serialize;
use tokio::sync::{oneshot, watch};
use tokio::time::Instant;

use super::approval::TRUST_WORDS;
use super::approver::{ApprovalAnswer, ApprovalAsk, Approver, ApproverFuture};
use super::message::Message;
use super::pairing::MAC_KEY_NAME;
use crate::log::{self, Area, Level, Note};

pub const NOTHING_CHANGED: &str = "nada mudou no Mac.";
pub const EXPIRED: &str = "O pedido venceu antes da aprovação: nada mudou no Mac.";
pub const BUSY: &str = "Já tinha outra aprovação aberta na tela: nada mudou no Mac.";
pub const REFUSED: &str = "Você recusou o pedido: nada mudou no Mac.";
pub const CANCELED: &str = "Você cancelou o Windows Hello: nada mudou no Mac.";
pub const STOPPED: &str = "O Windows Hello parou no meio: nada mudou no Mac.";

pub const BUSY_LINE: &str = "Aprovação pelo elo não abriu: já tinha outra na tela.";
pub const EXPIRED_LINE: &str = "Aprovação pelo elo: o prazo venceu antes da resposta.";
pub const REFUSED_LINE: &str = "Aprovação pelo elo recusada na tela.";
pub const HELLO_SIGNED_LINE: &str = "Windows Hello: aprovado, a assinatura vai pro Mac.";
pub const HELLO_CANCELED_LINE: &str = "Windows Hello: cancelado.";
pub const HELLO_FAILED_LINE: &str = "Windows Hello: falhou.";
pub const HELLO_STOPPED_LINE: &str = "Windows Hello: parou no meio.";

pub fn asked_line(action: &str, agents: usize) -> String {
    let plural = if agents == 1 { "agente" } else { "agentes" };
    format!("Aprovação pelo elo aberta: {action}, {agents} {plural}.")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignFailure {
    Canceled,
    Failed(String),
}

impl SignFailure {
    pub(super) fn words(&self) -> String {
        match self {
            Self::Canceled => CANCELED.to_owned(),
            Self::Failed(what_happened) => {
                format!("O Windows Hello {what_happened}: {NOTHING_CHANGED}")
            }
        }
    }
}

pub trait Signer: Send + Sync {
    fn sign(&self, text: &[u8]) -> Result<Vec<u8>, SignFailure>;
}

pub struct DemoHello;

impl Signer for DemoHello {
    fn sign(&self, text: &[u8]) -> Result<Vec<u8>, SignFailure> {
        Ok(text.iter().rev().copied().collect())
    }
}

pub fn demo_ask(deadline: Instant) -> ApprovalAsk {
    ApprovalAsk {
        action: "mac.park",
        agents: 2,
        what: "Desligar tudo no Mac".to_owned(),
        summary: vec![
            "Estaciona 2 agentes: @b1 e @rev.".to_owned(),
            "O Mac fica livre até você religar.".to_owned(),
        ],
        confirms: Vec::new(),
        message: None,
        text: "kiwibridge-elo-action-v1\naction:mac.park\nnonce:demonstracao\n".to_owned(),
        deadline,
    }
}

pub fn demo_message_ask(deadline: Instant) -> ApprovalAsk {
    ApprovalAsk {
        action: "session.message",
        agents: 1,
        what: "Enviar uma mensagem pra web-server-exp no Mac".to_owned(),
        summary: vec![
            "Enviar uma mensagem ao agente web-server-exp no Mac".to_owned(),
            "Pasta: web-server".to_owned(),
            "Preset: Explorer (age sem pedir confirmação)".to_owned(),
            "Mensagem de 35 caracteres".to_owned(),
        ],
        confirms: Vec::new(),
        message: Some(Message::new("Confere o teste e me diz se passou.")),
        text: "kiwibridge-elo-action-v1\naction:session.message\nnonce:demonstracao\n".to_owned(),
        deadline,
    }
}

pub fn demo_start_ask(deadline: Instant) -> ApprovalAsk {
    let mut message = String::from("Oi! Revisa o projeto e me diz o que falta.\n");
    for step in 1..=20 {
        message.push_str(&format!(
            "\n{step}. Confere a parte {step} e anota o que achar."
        ));
    }
    message.push_str("\n\nFim da mensagem.");
    ApprovalAsk {
        action: "session.start",
        agents: 1,
        what: "Abrir um agente Builder na pasta padrão do Mac".to_owned(),
        summary: vec![
            "Nome: b-1".to_owned(),
            format!(
                "Com mensagem inicial, de {} caracteres",
                message.chars().count()
            ),
        ],
        confirms: vec![TRUST_WORDS.to_owned()],
        message: Some(Message::new(message)),
        text: "kiwibridge-elo-action-v1\naction:session.start\nnonce:demonstracao\n".to_owned(),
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
    pub confirms: Vec<String>,
    pub message: Option<Message>,
    pub seconds_left: u64,
    pub signing: bool,
}

#[derive(Debug, Clone)]
struct Open {
    id: u64,
    action: &'static str,
    what: String,
    summary: Vec<String>,
    confirms: Vec<String>,
    message: Option<Message>,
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
    note: Note,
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
        Self::noting(
            signer,
            Arc::new(|level, text| log::write(level, Area::Elo, text)),
        )
    }

    pub fn noting(signer: Arc<dyn Signer>, note: Note) -> Self {
        Self {
            signer,
            open: watch::Sender::new(None),
            answer: Mutex::new(None),
            next: AtomicU64::new(1),
            note,
        }
    }

    pub fn card(&self) -> Option<ApprovalCard> {
        self.open.borrow().as_ref().map(|open| ApprovalCard {
            id: open.id,
            action: open.action.to_owned(),
            what: open.what.clone(),
            summary: open.summary.clone(),
            confirms: open.confirms.clone(),
            message: open.message.clone(),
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
        (self.note)(Level::Info, &asked_line(ask.action, ask.agents));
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
                confirms: ask.confirms.clone(),
                message: ask.message.clone(),
                deadline: ask.deadline,
                signing: false,
            });
            true
        });
        if !opened {
            (self.note)(Level::Info, BUSY_LINE);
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
                (self.note)(Level::Info, EXPIRED_LINE);
                return ApprovalAnswer::Failed(EXPIRED.to_owned());
            }
        };
        if !yes {
            (self.note)(Level::Info, REFUSED_LINE);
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
                (self.note)(Level::Info, EXPIRED_LINE);
                return ApprovalAnswer::Failed(EXPIRED.to_owned());
            }
        };
        let (line, answer) = match signed {
            Ok(Ok(signature)) => (
                HELLO_SIGNED_LINE,
                ApprovalAnswer::Signed {
                    key: MAC_KEY_NAME.to_owned(),
                    signature,
                },
            ),
            Ok(Err(failure)) => (
                match failure {
                    SignFailure::Canceled => HELLO_CANCELED_LINE,
                    SignFailure::Failed(_) => HELLO_FAILED_LINE,
                },
                ApprovalAnswer::Failed(failure.words()),
            ),
            Err(_) => (
                HELLO_STOPPED_LINE,
                ApprovalAnswer::Failed(STOPPED.to_owned()),
            ),
        };
        (self.note)(Level::Info, line);
        answer
    }
}

impl Approver for Approvals {
    fn approve(&self, ask: ApprovalAsk) -> ApproverFuture<'_> {
        Box::pin(self.ask(ask))
    }

    fn note(&self, level: Level, line: &str) {
        (self.note)(level, line);
    }
}
