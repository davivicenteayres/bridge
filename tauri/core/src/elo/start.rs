use serde::{Deserialize, Serialize};

use super::command::Start;
use super::invite::join_from_pasted;
use super::moves::{MacMove, MoveOutcome, UNKNOWN_ANSWER};
use crate::mac_view::MacView;

pub const NOT_OFFERED: &str = "O Mac não oferece esse preset ou esse projeto pra abrir de fora.";
pub const BAD_NAME: &str = "O nome usa só letras, números, ponto, hífen e sublinhado, até 64, e não começa com - nem com ponto.";
pub const REFUSED: &str = "Recusado no Windows Hello: nada mudou no Mac.";
pub const EXPIRED: &str = "O pedido venceu antes da aprovação: nada mudou no Mac.";
pub const NO_START: &str = "O Mac não oferece abrir sessões de fora.";
pub const OPENED: &str = "A sessão abriu no Mac.";

#[derive(Clone, Deserialize)]
pub struct StartAsked {
    pub preset: String,
    pub project: String,
    pub name: Option<String>,
    pub nick: Option<String>,
    pub pasted: String,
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
        .ok_or(NOT_OFFERED)?;
    let project_known = view.settings.as_ref().is_some_and(|settings| {
        settings
            .project_folders
            .iter()
            .any(|kept| kept.project == asked.project)
    });
    if !project_known {
        return Err(NOT_OFFERED.to_owned());
    }
    let name = asked
        .name
        .as_deref()
        .map(str::trim)
        .filter(|typed| !typed.is_empty());
    if name.is_some_and(|typed| !is_name(typed)) {
        return Err(BAD_NAME.to_owned());
    }
    let join = join_from_pasted(&asked.pasted, asked.nick.as_deref())
        .map_err(|problem| problem.words())?;
    Ok(Planned {
        kind: MacMove::Start(Start {
            preset: preset.id.clone(),
            project: asked.project.clone(),
            name: name.map(str::to_owned),
            join,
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
                        .map(|name| format!("A sessão {name} abriu no Mac."))
                })
                .unwrap_or_else(|| OPENED.to_owned());
            StartAnswer { opened: true, note }
        }
        MoveOutcome::NotOffered => StartAnswer::problem(NO_START),
        MoveOutcome::Refused => StartAnswer::problem(REFUSED),
        MoveOutcome::Expired => StartAnswer::problem(EXPIRED),
        MoveOutcome::Failed(why) => StartAnswer::problem(why),
        MoveOutcome::NotTried | MoveOutcome::Unread => StartAnswer::problem(UNKNOWN_ANSWER),
    }
}
