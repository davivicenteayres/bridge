use std::sync::Arc;

use bridge_core::elo::{
    Asked, LINK_DOWN, MOVING, MacMove, MoveGate, MoveKind, MoveOutcome, Progress, run_moves,
};
use bridge_core::mac_view::MacLink;
use serde::Serialize;
use tauri::State;
use tauri::ipc::Channel;

use crate::agents::Agents;
use crate::elo::Elo;

pub const NOT_A_MOVE: &str = "A tela pediu uma ação que o Mac não tem.";

#[derive(Default)]
pub struct Moves {
    gate: MoveGate,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct MoveStep {
    agent: usize,
    agents: usize,
    step: String,
    done: u32,
    of: u32,
}

#[derive(Serialize)]
#[serde(tag = "outcome", rename_all = "camelCase")]
pub enum MoveResult {
    Done,
    NotOffered,
    Refused,
    Expired,
    Failed { why: String },
}

impl From<MoveOutcome> for MoveResult {
    fn from(outcome: MoveOutcome) -> Self {
        match outcome {
            MoveOutcome::Done(_) => Self::Done,
            MoveOutcome::NotOffered => Self::NotOffered,
            MoveOutcome::Refused => Self::Refused,
            MoveOutcome::Expired => Self::Expired,
            MoveOutcome::Failed(why) => Self::Failed { why },
        }
    }
}

#[tauri::command]
pub fn mac_moves_offered(elo: State<'_, Elo>) -> Vec<String> {
    elo.mover()
        .map(|mover| mover.announced())
        .unwrap_or_default()
}

#[tauri::command]
pub async fn mac_move(
    elo: State<'_, Elo>,
    mac: State<'_, Arc<MacLink>>,
    agents: State<'_, Agents>,
    moves: State<'_, Moves>,
    kind: MoveKind,
    sessions: Vec<String>,
    on_event: Channel<MoveStep>,
) -> Result<Vec<MoveResult>, String> {
    let Some(_turn) = moves.gate.try_start() else {
        return Err(MOVING.to_owned());
    };
    let kinds: Option<Vec<MacMove>> = if sessions.is_empty() {
        MacMove::asked(kind, None).map(|one| vec![one])
    } else {
        sessions
            .iter()
            .map(|session| MacMove::asked(kind, Some(session)))
            .collect()
    };
    let kinds = kinds.ok_or_else(|| NOT_A_MOVE.to_owned())?;
    let view = mac.view();
    let mut asked = Vec::new();
    for one in kinds {
        let name = match &one {
            MacMove::ToMac { session } => agents.label_of(session).await,
            MacMove::ToWindows { session } | MacMove::Stop { session } => view.name_of(session),
            MacMove::Park | MacMove::Resume => None,
        };
        asked.push(Asked { kind: one, name });
    }
    let mover = elo.mover().ok_or_else(|| LINK_DOWN.to_owned())?;
    let approver = elo.approver();
    let total = asked.len();
    let outcomes = run_moves(&*mover, &*approver, &asked, |agent, event: Progress| {
        let step = MoveStep {
            agent: agent + 1,
            agents: total,
            step: event.step,
            done: event.done,
            of: event.of,
        };
        if let Err(error) = on_event.send(step) {
            eprintln!("o andamento da ação no Mac não chegou à tela: {error}");
        }
    })
    .await;
    Ok(outcomes.into_iter().map(MoveResult::from).collect())
}
