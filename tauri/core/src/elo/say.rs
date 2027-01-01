use crate::words::asking::say_mac;
use serde::Deserialize;

use super::command::Said;
use super::message::{Message, message_problem};
use super::moves::{MacMove, MoveOutcome};
use crate::mac_view::MacView;
use crate::sessions::MessageOutcome;

pub fn no_messages() -> &'static str {
    say_mac::no_messages()
}

pub fn not_there() -> &'static str {
    say_mac::not_there()
}

fn refused() -> &'static str {
    say_mac::refused()
}

fn expired() -> &'static str {
    say_mac::expired()
}

fn unclear() -> &'static str {
    say_mac::unclear()
}

fn waits_there() -> &'static str {
    say_mac::waits_there()
}

pub fn plan_message(view: &MacView, session: &str, text: &str) -> Result<MacMove, String> {
    if let Some(problem) = message_problem(text) {
        return Err(problem);
    }
    let there = view
        .background
        .iter()
        .any(|line| line.session_id.as_deref() == Some(session) && !line.in_terminal);
    if !there || !crate::log::is_session_id(session) {
        return Err(not_there().to_owned());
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
        MoveOutcome::NotOffered => MessageOutcome::NotDelivered(no_messages().to_owned()),
        MoveOutcome::Refused => MessageOutcome::NotDelivered(refused().to_owned()),
        MoveOutcome::Expired => MessageOutcome::NotDelivered(expired().to_owned()),
        MoveOutcome::Failed(why) => MessageOutcome::NotDelivered(why),
        MoveOutcome::Unanswered(why) => MessageOutcome::Unsure(why),
        MoveOutcome::NotTried | MoveOutcome::Unread => MessageOutcome::Unsure(unclear().to_owned()),
    }
}

fn told(raw: &str) -> MessageOutcome {
    let Ok(told) = serde_json::from_str::<Told>(raw) else {
        return MessageOutcome::Unsure(unclear().to_owned());
    };
    let why = told
        .note
        .filter(|note| !note.trim().is_empty())
        .unwrap_or_else(|| say_mac::no_reason().to_owned());
    match told.delivery {
        Delivery::Delivered => MessageOutcome::Delivered,
        Delivery::Queued if told.asks_permission => MessageOutcome::QueuedBehindPermissionOnTheMac,
        Delivery::Queued => MessageOutcome::Queued,
        Delivery::NeedsAnswer => MessageOutcome::NotDelivered(waits_there().to_owned()),
        Delivery::NotDelivered => MessageOutcome::NotDelivered(why),
        Delivery::Unsure => MessageOutcome::Unsure(why),
    }
}
