use std::sync::Arc;

use bridge_core::elo::{
    Asked, LINK_DOWN, MOVING, MacMove, MoveGate, MoveKind, MoveResult, MoveStep, MoveTurn,
    Progress, StartAnswer, StartAsked, answer_of, outcome_of, plan_message, plan_start, run_move,
    run_moves,
};
use bridge_core::mac_view::MacLink;
use bridge_core::sessions::{MessageAnswer, MessageOutcome};
use tauri::State;
use tauri::ipc::Channel;

use crate::agents::Agents;
use crate::elo::Elo;

pub const NOT_A_MOVE: &str = "A tela pediu uma ação que o Mac não tem.";

#[derive(Default)]
pub struct Moves {
    gate: MoveGate,
}

impl Moves {
    pub fn try_start(&self) -> Option<MoveTurn<'_>> {
        self.gate.try_start()
    }

    pub fn busy(&self) -> bool {
        self.gate.busy()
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
            MacMove::Message(said) => view.name_of(&said.session),
            MacMove::Park | MacMove::ParkNow | MacMove::Resume | MacMove::Start(_) => None,
            MacMove::Approve { request } | MacMove::Deny { request } => {
                Some(view.build_title(request).map_err(str::to_owned)?)
            }
        };
        asked.push(Asked { kind: one, name });
    }
    let mover = elo.mover().ok_or_else(|| LINK_DOWN.to_owned())?;
    let approver = elo.approver();
    let total = asked.len();
    let outcomes = run_moves(&*mover, &*approver, &asked, |agent, event: Progress| {
        let step = MoveStep::of_agent(agent, total, event);
        if let Err(error) = on_event.send(step) {
            eprintln!("o andamento da ação no Mac não chegou à tela: {error}");
        }
    })
    .await;
    Ok(outcomes.into_iter().map(MoveResult::from).collect())
}

#[tauri::command]
pub async fn mac_start(
    elo: State<'_, Elo>,
    mac: State<'_, Arc<MacLink>>,
    moves: State<'_, Moves>,
    asked: StartAsked,
) -> Result<StartAnswer, String> {
    let Some(_turn) = moves.gate.try_start() else {
        return Ok(StartAnswer::problem(MOVING));
    };
    let planned = match plan_start(&mac.view(), &asked) {
        Ok(planned) => planned,
        Err(why) => return Ok(StartAnswer::problem(why)),
    };
    let Some(mover) = elo.mover() else {
        return Ok(StartAnswer::problem(LINK_DOWN));
    };
    let approver = elo.approver();
    let what = planned.kind.what(Some(&planned.preset_name));
    let outcome = run_move(&*mover, &*approver, what, &planned.kind, |_| {}).await;
    Ok(answer_of(outcome))
}

async fn say(elo: &Elo, mac: &MacLink, moves: &Moves, session: &str, text: &str) -> MessageOutcome {
    let not_sent = |why: &str| MessageOutcome::NotDelivered(why.to_owned());
    let Some(_turn) = moves.gate.try_start() else {
        return not_sent(MOVING);
    };
    let view = mac.view();
    let kind = match plan_message(&view, session, text) {
        Ok(kind) => kind,
        Err(why) => return MessageOutcome::NotDelivered(why),
    };
    let Some(mover) = elo.mover() else {
        return not_sent(LINK_DOWN);
    };
    let approver = elo.approver();
    let what = kind.what(view.name_of(session).as_deref());
    outcome_of(run_move(&*mover, &*approver, what, &kind, |_| {}).await)
}

#[tauri::command]
pub async fn mac_message(
    elo: State<'_, Elo>,
    mac: State<'_, Arc<MacLink>>,
    moves: State<'_, Moves>,
    session_id: String,
    text: String,
) -> Result<MessageAnswer, String> {
    Ok(say(&elo, &mac, &moves, &session_id, &text).await.answer())
}
