use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;

use crate::crossing::bundle::Total;
use crate::crossing::ledger::{Crossing, CrossingId, Landing, LeftOut};
use crate::hands::{CoreHands, Errand, Far, Followed, Moved, Why};
use crate::link::{Link, ToBridge, Wish};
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
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum News {
    Goes { at: u64, total: Total },
    OpensWithout(LeftOut),
    Ended(Ended),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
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
}

pub trait Roads: Send + Sync + 'static {
    type Road: Far + Send;
    fn to(&self, machine: MachineId, errand: u64) -> Option<Self::Road>;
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
        Wanted::SendAway { to, agent, landing } => match roads.to(to, wish.errand) {
            Some(road) => Ended::Moved(hands.send_away(&road, &agent, landing, errand).await),
            None => Ended::NoRoad,
        },
        Wanted::BringHere {
            from,
            agent,
            landing,
        } => match roads.to(from, wish.errand) {
            Some(road) => Ended::Moved(hands.bring_here(&road, &agent, landing, errand).await),
            None => Ended::NoRoad,
        },
        Wanted::TurnOnHere { agent } => here(hands.turn_on_here_anyway(&agent).await),
        Wanted::CancelComing { crossing } => here(hands.cancel_coming(&crossing).await),
        Wanted::Crossings => match hands.crossings() {
            Ok((known, unreadable)) => Ended::Crossings { known, unreadable },
            Err(why) => Ended::Refused(why),
        },
        Wanted::SetUnreadableAside => match hands.set_unreadable_aside().await {
            Ok(aside) => Ended::SetAside(aside),
            Err(why) => Ended::Refused(why),
        },
    }
}

fn here(done: Result<Followed, Why>) -> Ended {
    done.map_or_else(Ended::Refused, Ended::Here)
}

#[cfg(test)]
mod tests;
