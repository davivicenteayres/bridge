use serde::{Deserialize, Deserializer};

use super::command::Said;
use super::message::{Message, message_problem};
use super::moves::{MacMove, MoveOutcome};
use crate::mac_view::MacView;
use crate::sessions::MessageOutcome;
use crate::words::agents::{message_reasons, message_to_mac};

pub fn plan_message(view: &MacView, session: &str, text: &str) -> Result<MacMove, String> {
    if let Some(problem) = message_problem(text) {
        return Err(problem);
    }
    let there = view
        .background
        .iter()
        .any(|line| line.session_id.as_deref() == Some(session) && !line.in_terminal);
    if !there || !crate::log::is_session_id(session) {
        return Err(message_to_mac::not_there().to_owned());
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
    #[serde(default, deserialize_with = "known")]
    reason: Option<Reason>,
}

fn known<'de, D: Deserializer<'de>>(reader: D) -> Result<Option<Reason>, D::Error> {
    let raw = serde_json::Value::deserialize(reader)?;
    Ok(Reason::deserialize(raw).ok())
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
enum Reason {
    AsCommand,
    ClaudeRefused,
    NoConversation,
    NoTerminal,
    NotConfirmed,
    AgentGone,
    InTerminal,
    TimedOut,
    WhoWoke,
    CopyStopped,
    ToldOnTheMac,
    Unclear,
}

impl Reason {
    fn says(self) -> &'static str {
        match self {
            Self::AsCommand => message_reasons::as_command(),
            Self::ClaudeRefused => message_reasons::claude_refused(),
            Self::NoConversation => message_reasons::no_conversation(),
            Self::NoTerminal => message_reasons::no_terminal(),
            Self::NotConfirmed => message_reasons::not_confirmed(),
            Self::AgentGone => message_reasons::agent_gone(),
            Self::InTerminal => message_reasons::in_terminal(),
            Self::TimedOut => message_reasons::timed_out(),
            Self::WhoWoke => message_reasons::who_woke(),
            Self::CopyStopped => message_reasons::copy_stopped(),
            Self::ToldOnTheMac => message_reasons::told_on_the_mac(),
            Self::Unclear => message_reasons::unclear(),
        }
    }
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
        MoveOutcome::NotOffered => {
            MessageOutcome::NotDelivered(message_to_mac::old_bridge().to_owned())
        }
        MoveOutcome::Refused => MessageOutcome::NotDelivered(message_to_mac::refused().to_owned()),
        MoveOutcome::Expired => MessageOutcome::NotDelivered(message_to_mac::expired().to_owned()),
        MoveOutcome::Failed(why) => MessageOutcome::NotDelivered(why),
        MoveOutcome::Unanswered(why) => MessageOutcome::Unsure(why),
        MoveOutcome::NotTried | MoveOutcome::Unread => {
            MessageOutcome::Unsure(message_to_mac::strange().to_owned())
        }
    }
}

fn told(raw: &str) -> MessageOutcome {
    let Ok(told) = serde_json::from_str::<Told>(raw) else {
        return MessageOutcome::Unsure(message_to_mac::strange().to_owned());
    };
    let why = told
        .reason
        .map(|reason| reason.says().to_owned())
        .or(told.note)
        .filter(|note| !note.trim().is_empty())
        .unwrap_or_else(|| message_to_mac::no_reason().to_owned());
    match told.delivery {
        Delivery::Delivered => MessageOutcome::Delivered,
        Delivery::Queued if told.asks_permission => MessageOutcome::QueuedBehindPermissionOnTheMac,
        Delivery::Queued => MessageOutcome::Queued,
        Delivery::NeedsAnswer => {
            MessageOutcome::NotDelivered(message_to_mac::waits_there().to_owned())
        }
        Delivery::NotDelivered => MessageOutcome::NotDelivered(why),
        Delivery::Unsure => MessageOutcome::Unsure(why),
    }
}
