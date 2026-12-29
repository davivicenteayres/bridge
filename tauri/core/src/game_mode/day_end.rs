use std::sync::Mutex;
use std::sync::PoisonError;
use std::sync::atomic::AtomicBool;

use serde::{Deserialize, Serialize};

use super::{Emit, GameMode, ModeEvent, ModeTarget};
use crate::elo::{Approver, MacMove, MacMover, MoveOutcome, MoveStep, Progress, run_move};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DayEndAsk {
    Park,
    ParkNow,
    Resume,
}

impl DayEndAsk {
    const fn mac_move(self) -> MacMove {
        match self {
            Self::Park => MacMove::Park,
            Self::ParkNow => MacMove::ParkNow,
            Self::Resume => MacMove::Resume,
        }
    }

    const fn windows(self) -> ModeTarget {
        match self {
            Self::Park => ModeTarget::Game { now: false },
            Self::ParkNow => ModeTarget::Game { now: true },
            Self::Resume => ModeTarget::Code,
        }
    }

    const fn mac_verb(self) -> &'static str {
        match self {
            Self::Park | Self::ParkNow => "desligou",
            Self::Resume => "religou",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "is")]
pub enum MacSide {
    Left,
    Done { problems: Vec<String> },
    Refused,
    Expired,
    Failed { why: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "side", content = "event")]
pub enum DayEndStep {
    Mac(MoveStep),
    Windows(ModeEvent),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayEnd {
    pub mac: MacSide,
    pub windows: Option<bool>,
    pub message: String,
}

const NOTHING_CHANGED: &str = "Nada mudou no Mac nem no Windows.";
const MAC_DOWN: &str = "o Mac não responde";

#[derive(Deserialize)]
struct Moved {
    #[serde(default)]
    problems: Vec<String>,
}

fn problems_in(answer: &str) -> Vec<String> {
    serde_json::from_str::<Moved>(answer)
        .map(|moved| moved.problems)
        .unwrap_or_default()
}

fn mac_side(outcome: MoveOutcome) -> MacSide {
    match outcome {
        MoveOutcome::Done(answer) => MacSide::Done {
            problems: problems_in(&answer),
        },
        MoveOutcome::Refused => MacSide::Refused,
        MoveOutcome::Expired => MacSide::Expired,
        MoveOutcome::NotOffered | MoveOutcome::NotTried | MoveOutcome::Unread => MacSide::Failed {
            why: MAC_DOWN.to_owned(),
        },
        MoveOutcome::Failed(why) | MoveOutcome::Unanswered(why) => MacSide::Failed { why },
    }
}

fn stopped_before(ask: DayEndAsk, mac: &MacSide) -> Option<String> {
    let first = match mac {
        MacSide::Left | MacSide::Done { .. } => return None,
        MacSide::Refused => "Você recusou o pedido.".to_owned(),
        MacSide::Expired => "O pedido venceu sem resposta.".to_owned(),
        MacSide::Failed { why } => format!(
            "O Mac não {}: {}.",
            ask.mac_verb(),
            why.trim_end_matches('.')
        ),
    };
    Some(format!("{first} {NOTHING_CHANGED}"))
}

fn mac_line(ask: DayEndAsk, problems: &[String]) -> String {
    if problems.is_empty() {
        format!("O Mac {}.", ask.mac_verb())
    } else {
        format!(
            "O Mac {}, mas com problema: {}.",
            ask.mac_verb(),
            problems.join("; ")
        )
    }
}

fn windows_line(ask: DayEndAsk, ok: bool, finished: Option<String>) -> String {
    let finished = finished.unwrap_or_default();
    let said = finished.trim_end_matches('.');
    match (ok, ask) {
        (true, _) => format!("{said}."),
        (false, DayEndAsk::Resume) => {
            format!(
                "O Windows não voltou ao trabalho: {said}. O \"Religar o Windows\" continua à mão."
            )
        }
        (false, _) => {
            format!("O Windows não ficou livre: {said}. O \"Liberar\" continua à mão.")
        }
    }
}

pub async fn end_the_day(
    mac: Option<(&dyn MacMover, &dyn Approver)>,
    game: &GameMode,
    ask: DayEndAsk,
    cancel: &AtomicBool,
    on_mac: impl FnMut(Progress) + Send,
    on_windows: Emit<'_>,
) -> DayEnd {
    let mac_side = match mac {
        None => MacSide::Left,
        Some((mover, approver)) => {
            let kind = ask.mac_move();
            mac_side(run_move(mover, approver, kind.what(None), &kind, on_mac).await)
        }
    };
    if let Some(message) = stopped_before(ask, &mac_side) {
        return DayEnd {
            mac: mac_side,
            windows: None,
            message,
        };
    }
    let finished = Mutex::new(None);
    let ok = game
        .switch(ask.windows(), cancel, &|event| {
            if let ModeEvent::Finished { message, .. } = &event {
                *finished.lock().unwrap_or_else(PoisonError::into_inner) = Some(message.clone());
            }
            on_windows(event);
        })
        .await;
    let windows = windows_line(
        ask,
        ok,
        finished
            .into_inner()
            .unwrap_or_else(PoisonError::into_inner),
    );
    let message = match &mac_side {
        MacSide::Done { problems } => format!("{} {windows}", mac_line(ask, problems)),
        _ => format!("{windows} O Mac ficou como estava: {MAC_DOWN}."),
    };
    DayEnd {
        mac: mac_side,
        windows: Some(ok),
        message,
    }
}
