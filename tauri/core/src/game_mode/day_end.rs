use crate::words::asking::both_ends;
use std::sync::Mutex;
use std::sync::PoisonError;
use std::sync::atomic::AtomicBool;

use serde::{Deserialize, Serialize};

use super::{Emit, GameMode, ModeEvent, ModeTarget, TurnsRule};
use crate::elo::{Approver, MacMove, MacMover, MoveOutcome, MoveStep, Progress, run_move};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DayEndAsk {
    Park,
    ParkNow,
    StopAnyway { knowing: Vec<String> },
    Resume,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DayEndAgain {
    pub with_windows: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DayEndReach {
    pub with_mac: bool,
    pub again: Option<DayEndAgain>,
}

impl DayEndAsk {
    const fn mac_move(&self) -> MacMove {
        match self {
            Self::Park => MacMove::Park,
            Self::ParkNow | Self::StopAnyway { .. } => MacMove::ParkNow,
            Self::Resume => MacMove::Resume,
        }
    }

    fn windows(&self) -> ModeTarget {
        match self {
            Self::Park => ModeTarget::Game(TurnsRule::Wait),
            Self::ParkNow => ModeTarget::Game(TurnsRule::Now),
            Self::StopAnyway { knowing } => ModeTarget::Game(TurnsRule::StopAnyway {
                knowing: knowing.clone(),
            }),
            Self::Resume => ModeTarget::Code,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "is")]
pub enum MacSide {
    Left,
    Settled,
    Asks { text: String },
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asks: Option<Asks>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Asks {
    pub mac: bool,
    pub windows: Option<Vec<String>>,
}

pub enum MacPart<'a> {
    Away,
    Settled,
    Asked(&'a dyn MacMover, &'a dyn Approver),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Moved {
    #[serde(default)]
    problems: Vec<String>,
    #[serde(default)]
    still_working: Option<String>,
}

pub fn still_working_in(answer: &str) -> Option<String> {
    let moved = serde_json::from_str::<Moved>(answer).ok()?;
    moved.still_working.filter(|text| !text.trim().is_empty())
}

fn answered(answer: &str) -> MacSide {
    if let Some(text) = still_working_in(answer) {
        return MacSide::Asks { text };
    }
    let problems = serde_json::from_str::<Moved>(answer)
        .map(|moved| moved.problems)
        .unwrap_or_default();
    MacSide::Done { problems }
}

fn mac_side(outcome: MoveOutcome) -> MacSide {
    match outcome {
        MoveOutcome::Done(answer) => answered(&answer),
        MoveOutcome::Refused => MacSide::Refused,
        MoveOutcome::Expired => MacSide::Expired,
        MoveOutcome::NotOffered | MoveOutcome::NotTried | MoveOutcome::Unread => MacSide::Failed {
            why: both_ends::mac_down().to_owned(),
        },
        MoveOutcome::Failed(why) | MoveOutcome::Unanswered(why) => MacSide::Failed { why },
    }
}

fn stopped_before(ask: &DayEndAsk, mac: &MacSide) -> Option<String> {
    let first = match mac {
        MacSide::Left | MacSide::Settled | MacSide::Asks { .. } | MacSide::Done { .. } => {
            return None;
        }
        MacSide::Refused => both_ends::refused().to_owned(),
        MacSide::Expired => both_ends::expired().to_owned(),
        MacSide::Failed { why } => {
            let why = why.trim_end_matches('.');
            if *ask == DayEndAsk::Resume {
                both_ends::mac_not_resumed(why)
            } else {
                both_ends::mac_not_paused(why)
            }
        }
    };
    Some(format!("{first} {}", both_ends::nothing_changed()))
}

fn mac_line(ask: &DayEndAsk, problems: &[String]) -> String {
    let why = problems.join("; ");
    match (*ask == DayEndAsk::Resume, problems.is_empty()) {
        (true, true) => both_ends::mac_resumed().to_owned(),
        (true, false) => both_ends::mac_resumed_but(&why),
        (false, true) => both_ends::mac_paused().to_owned(),
        (false, false) => both_ends::mac_paused_but(&why),
    }
}

fn windows_line(ask: &DayEndAsk, ok: bool, finished: Option<String>) -> String {
    let finished = finished.unwrap_or_default();
    let said = finished.trim_end_matches('.');
    match (ok, ask) {
        (true, _) => format!("{said}."),
        (false, DayEndAsk::Resume) => both_ends::windows_not_back(said),
        (false, _) => both_ends::windows_not_free(said),
    }
}

pub async fn end_the_day(
    mac: MacPart<'_>,
    game: Option<&GameMode>,
    ask: DayEndAsk,
    cancel: &AtomicBool,
    on_mac: impl FnMut(Progress) + Send,
    on_windows: Emit<'_>,
) -> DayEnd {
    let mac_side = match mac {
        MacPart::Away => MacSide::Left,
        MacPart::Settled => MacSide::Settled,
        MacPart::Asked(mover, approver) => {
            let kind = ask.mac_move();
            mac_side(run_move(mover, approver, kind.what(None), &kind, on_mac).await)
        }
    };
    if let Some(message) = stopped_before(&ask, &mac_side) {
        return DayEnd {
            mac: mac_side,
            windows: None,
            message,
            asks: None,
        };
    }
    let mac_asks = matches!(mac_side, MacSide::Asks { .. });
    let mac_words = match &mac_side {
        MacSide::Done { problems } => Some(mac_line(&ask, problems)),
        MacSide::Asks { text } => Some(text.clone()),
        _ => None,
    };
    let Some(game) = game else {
        return DayEnd {
            mac: mac_side,
            windows: None,
            message: mac_words.unwrap_or_default(),
            asks: mac_asks.then_some(Asks {
                mac: true,
                windows: None,
            }),
        };
    };
    let finished = Mutex::new(None);
    let question = Mutex::new(None);
    let ok = game
        .switch(ask.windows(), cancel, &|event| {
            if let ModeEvent::Finished { message, .. } = &event {
                *finished.lock().unwrap_or_else(PoisonError::into_inner) = Some(message.clone());
            }
            if let ModeEvent::StillWorking { text, session_ids } = &event {
                *question.lock().unwrap_or_else(PoisonError::into_inner) =
                    Some((text.clone(), session_ids.clone()));
            }
            on_windows(event);
        })
        .await;
    let question = question
        .into_inner()
        .unwrap_or_else(PoisonError::into_inner);
    let finished = finished
        .into_inner()
        .unwrap_or_else(PoisonError::into_inner);
    let (windows, knowing) = match question {
        Some((text, knowing)) => (text, Some(knowing)),
        None => (windows_line(&ask, ok, finished), None),
    };
    let message = match (&mac_side, mac_words) {
        (_, Some(mac)) => format!("{mac} {windows}"),
        (MacSide::Settled, None) => windows,
        (_, None) => {
            format!("{windows} {}", both_ends::mac_as_was(both_ends::mac_down()))
        }
    };
    DayEnd {
        mac: mac_side,
        windows: Some(ok),
        message,
        asks: (mac_asks || knowing.is_some()).then_some(Asks {
            mac: mac_asks,
            windows: knowing,
        }),
    }
}
