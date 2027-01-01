use crate::words::asking::start_there;
use serde::{Deserialize, Serialize};

use super::command::Start;
use super::message::{Message, message_problem};
use super::moves::{MacMove, MoveOutcome, unknown_answer};
use crate::mac_view::MacView;

pub fn not_offered() -> &'static str {
    start_there::not_offered()
}

pub const BAD_NAME: &str = "O nome usa só letras, números, ponto, hífen e sublinhado, até 64, e não começa com - nem com ponto.";
pub use super::approvals::{expired, refused};
pub fn no_start() -> &'static str {
    start_there::no_start()
}

pub fn opened() -> &'static str {
    start_there::started()
}

#[derive(Clone, Deserialize)]
pub struct StartAsked {
    pub preset: String,
    pub project: Option<String>,
    pub name: Option<String>,
    pub message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StartAnswer {
    pub opened: bool,
    pub note: String,
}

impl StartAnswer {
    pub fn problem(note: impl Into<String>) -> Self {
        Self {
            opened: false,
            note: note.into(),
        }
    }
}

pub fn is_name(text: &str) -> bool {
    (1..=64).contains(&text.len())
        && !text.starts_with(['-', '.'])
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

pub struct Planned {
    pub kind: MacMove,
    pub preset_name: String,
}

pub fn plan_start(view: &MacView, asked: &StartAsked) -> Result<Planned, String> {
    let preset = view
        .starts
        .iter()
        .find(|offered| offered.id == asked.preset)
        .ok_or(not_offered())?;
    let project_known = view
        .settings
        .as_ref()
        .is_some_and(|settings| match &asked.project {
            None => settings.default_folder.is_some(),
            Some(asked) => settings
                .project_folders
                .iter()
                .any(|kept| kept.project == *asked),
        });
    if !project_known {
        return Err(not_offered().to_owned());
    }
    let name = asked
        .name
        .as_deref()
        .map(str::trim)
        .filter(|typed| !typed.is_empty());
    if name.is_some_and(|typed| !is_name(typed)) {
        return Err(BAD_NAME.to_owned());
    }
    let message = asked
        .message
        .as_deref()
        .filter(|typed| !typed.trim().is_empty());
    if let Some(problem) = message.and_then(message_problem) {
        return Err(problem);
    }
    Ok(Planned {
        kind: MacMove::Start(Start {
            preset: preset.id.clone(),
            project: asked.project.clone(),
            name: name.map(str::to_owned),
            message: message.map(Message::new),
        }),
        preset_name: preset.name.clone(),
    })
}

#[derive(Deserialize)]
struct SessionDone {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    note: Option<String>,
}

pub fn answer_of(outcome: MoveOutcome) -> StartAnswer {
    match outcome {
        MoveOutcome::Done(raw) => {
            let done = serde_json::from_str::<SessionDone>(&raw).ok();
            let note = done
                .as_ref()
                .and_then(|done| done.note.clone())
                .filter(|note| !note.trim().is_empty())
                .or_else(|| {
                    done.and_then(|done| done.name)
                        .map(|name| start_there::started_named(&name))
                })
                .unwrap_or_else(|| opened().to_owned());
            StartAnswer { opened: true, note }
        }
        MoveOutcome::NotOffered => StartAnswer::problem(no_start()),
        MoveOutcome::Refused => StartAnswer::problem(refused()),
        MoveOutcome::Expired => StartAnswer::problem(expired()),
        MoveOutcome::Failed(why) | MoveOutcome::Unanswered(why) => StartAnswer::problem(why),
        MoveOutcome::NotTried | MoveOutcome::Unread => StartAnswer::problem(unknown_answer()),
    }
}
