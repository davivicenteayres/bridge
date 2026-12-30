use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;

use crate::crossing::bundle::Total;
use crate::crossing::ledger::{Crossing, CrossingId, Landing, LeftOut};
use crate::hands::{
    CoreHands, Errand, Far, Followed, Lost, Moved, Opening, Orders, Outcome, Saying, Which, Why,
};
use crate::link::{Link, ToBridge, Wish};
use crate::order::Action;
use crate::peers::MachineId;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Wanted {
    SendAway {
        to: MachineId,
        agent: String,
        landing: Landing,
    },
    BringHere {
        from: MachineId,
        agent: String,
        landing: Landing,
    },
    TurnOnHere {
        agent: String,
    },
    CancelComing {
        crossing: CrossingId,
    },
    Crossings,
    SetUnreadableAside,
    Agents {
        on: MachineId,
    },
    Stop {
        on: MachineId,
        agent: Which,
    },
    Open {
        on: MachineId,
        opening: Opening,
    },
    Say {
        on: MachineId,
        saying: Saying,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum News {
    Goes { at: u64, total: Total },
    OpensWithout(LeftOut),
    Ended(Ended),
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Ended {
    Moved(Moved),
    Here(Followed),
    Crossings {
        known: Vec<Crossing>,
        unreadable: usize,
    },
    SetAside(usize),
    NoRoad,
    Refused(Why),
    Done(Outcome),
    NotSent,
    NotConfirmed,
    Cancelled,
    Unsure,
    Forgotten,
}

pub trait Roads: Send + Sync + 'static {
    type Road: Far + Orders + Send;
    fn to(&self, machine: MachineId, errand: Option<u64>) -> Option<Self::Road>;
}

pub async fn serve(
    link: Arc<Link>,
    hands: CoreHands,
    roads: Arc<impl Roads>,
    mut wishes: mpsc::Receiver<Wish>,
) {
    while let Some(wish) = wishes.recv().await {
        let (link, hands, roads) = (Arc::clone(&link), hands.clone(), Arc::clone(&roads));
        tokio::spawn(async move {
            let ended = done(&link, &hands, &*roads, &wish).await;
            link.ended(wish.errand, ended);
        });
    }
}

pub async fn settle(link: &Link, hands: &CoreHands, road: &impl Far) {
    for (crossing, how) in hands.settle(road).await {
        link.settled(crossing, how);
    }
}

async fn done(link: &Link, hands: &CoreHands, roads: &impl Roads, wish: &Wish) -> Ended {
    let news = |what| {
        link.say(&ToBridge::News {
            errand: wish.errand,
            what,
        });
    };
    let errand = Errand {
        told: &|at, total| news(News::Goes { at, total }),
        is_cancelled: &|| wish.is_given_up(),
        opens_without: &|left_out| news(News::OpensWithout(left_out)),
    };
    match wish.what.clone() {
        Wanted::SendAway { to, agent, landing } => match roads.to(to, Some(wish.errand)) {
            Some(road) => Ended::Moved(hands.send_away(&road, &agent, landing, errand).await),
            None => Ended::NoRoad,
        },
        Wanted::BringHere {
            from,
            agent,
            landing,
        } => match roads.to(from, Some(wish.errand)) {
            Some(road) => Ended::Moved(hands.bring_here(&road, &agent, landing, errand).await),
            None => Ended::NoRoad,
        },
        Wanted::TurnOnHere { agent } => here(hands.turn_on_here_anyway(&agent).await),
        Wanted::CancelComing { crossing } => here(hands.cancel_coming(&crossing).await),
        Wanted::Crossings => match hands.crossings() {
            Ok((known, unreadable)) => Ended::Crossings { known, unreadable },
            Err(why) => Ended::Refused(why),
        },
        Wanted::Agents { on } => order(roads, wish, on, Action::Agents, "").await,
        Wanted::Stop { on, agent } => told(roads, wish, on, Action::Stop, &agent).await,
        Wanted::Open { on, opening } => told(roads, wish, on, Action::Open, &opening).await,
        Wanted::Say { on, saying } => told(roads, wish, on, Action::Message, &saying).await,
        Wanted::SetUnreadableAside => match hands.set_unreadable_aside().await {
            Ok(aside) => Ended::SetAside(aside),
            Err(why) => Ended::Refused(why),
        },
    }
}

async fn told(
    roads: &impl Roads,
    wish: &Wish,
    on: MachineId,
    action: Action,
    data: &(impl Serialize + Sync),
) -> Ended {
    match serde_json::to_string(data) {
        Ok(data) => order(roads, wish, on, action, &data).await,
        Err(_) => Ended::NotSent,
    }
}

async fn order(
    roads: &impl Roads,
    wish: &Wish,
    on: MachineId,
    action: Action,
    data: &str,
) -> Ended {
    let Some(road) = roads.to(on, Some(wish.errand)) else {
        return Ended::NoRoad;
    };
    if wish.is_given_up() {
        return Ended::Cancelled;
    }
    match road.order(action, data, &|| wish.is_given_up()).await {
        Ok(outcome) => Ended::Done(outcome),
        Err(Lost::Line) => Ended::Unsure,
        Err(Lost::Forgotten) => Ended::Forgotten,
        Err(_) if wish.is_given_up() => Ended::Cancelled,
        Err(Lost::NeverSent) => Ended::NotSent,
        Err(Lost::NotConfirmed) => Ended::NotConfirmed,
    }
}

fn here(done: Result<Followed, Why>) -> Ended {
    done.map_or_else(Ended::Refused, Ended::Here)
}

#[cfg(test)]
mod tests;
