use serde::Deserialize;

use super::command::Said;
use super::message::{Message, message_problem};
use super::moves::{MacMove, MoveOutcome};
use crate::mac_view::MacView;
use crate::sessions::MessageOutcome;

pub const NO_MESSAGES: &str =
    "a Bridge do Mac ainda não recebe mensagens daqui. Atualiza a Bridge de lá.";
pub const NOT_THERE: &str = "não achei esse agente em segundo plano no Mac.";
const REFUSED: &str = "você recusou o pedido.";
const EXPIRED: &str = "o pedido venceu antes da aprovação.";
const UNCLEAR: &str = "o Mac respondeu num formato que esta Bridge não conhece.";
const WAITS_THERE: &str = "ele está esperando uma resposta tua. Responde no Mac.";

pub fn plan_message(view: &MacView, session: &str, text: &str) -> Result<MacMove, String> {
    if let Some(problem) = message_problem(text) {
        return Err(problem);
    }
    let there = view
        .background
        .iter()
        .any(|line| line.session_id.as_deref() == Some(session) && !line.in_terminal);
    if !there || !crate::log::is_session_id(session) {
        return Err(NOT_THERE.to_owned());
    }
    Ok(MacMove::Message(Said {
        session: session.to_owned(),
        message: Message::new(text),
    }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Told {
    delivery: Delivery,
    #[serde(default)]
    note: Option<String>,
    #[serde(default)]
    asks_permission: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Delivery {
    Delivered,
    Queued,
    NeedsAnswer,
    NotDelivered,
    Unsure,
}

pub fn outcome_of(outcome: MoveOutcome) -> MessageOutcome {
    match outcome {
        MoveOutcome::Done(raw) => told(&raw),
        MoveOutcome::NotOffered => MessageOutcome::NotDelivered(NO_MESSAGES.to_owned()),
        MoveOutcome::Refused => MessageOutcome::NotDelivered(REFUSED.to_owned()),
        MoveOutcome::Expired => MessageOutcome::NotDelivered(EXPIRED.to_owned()),
        MoveOutcome::Failed(why) => MessageOutcome::NotDelivered(why),
        MoveOutcome::Unanswered(why) => MessageOutcome::Unsure(why),
        MoveOutcome::NotTried | MoveOutcome::Unread => MessageOutcome::Unsure(UNCLEAR.to_owned()),
    }
}

fn told(raw: &str) -> MessageOutcome {
    let Ok(told) = serde_json::from_str::<Told>(raw) else {
        return MessageOutcome::Unsure(UNCLEAR.to_owned());
    };
    let why = told
        .note
        .filter(|note| !note.trim().is_empty())
        .unwrap_or_else(|| "o Mac não disse o motivo.".to_owned());
    match told.delivery {
        Delivery::Delivered => MessageOutcome::Delivered,
        Delivery::Queued if told.asks_permission => MessageOutcome::QueuedBehindPermissionOnTheMac,
        Delivery::Queued => MessageOutcome::Queued,
        Delivery::NeedsAnswer => MessageOutcome::NotDelivered(WAITS_THERE.to_owned()),
        Delivery::NotDelivered => MessageOutcome::NotDelivered(why),
        Delivery::Unsure => MessageOutcome::Unsure(why),
    }
}
