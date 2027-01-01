use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use tokio::sync::watch;
use tokio::time::sleep;

use crate::client::System;
use crate::link::ToBridge;
use crate::marks::Stopped;
use crate::net::Host;
use crate::peers::MachineId;
use crate::roads::Bridged;

const WHILE_ONE_WAITS: Duration = Duration::from_secs(3);

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Listed {
    pub machine: MachineId,
    pub name: Option<String>,
    pub system: Option<System>,
    pub controls: bool,
    pub waiting: bool,
    pub vouched: BTreeSet<MachineId>,
    pub stopped: Option<Stopped>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Forgotten {
    pub machine: MachineId,
    pub not_told: BTreeSet<MachineId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct ForgotYou {
    pub machine: MachineId,
    pub controls: bool,
    pub by: Option<MachineId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Gone {
    pub machine: MachineId,
    pub is_from_here: bool,
}

pub async fn keep_telling(
    host: Arc<Host>,
    mut seen: watch::Receiver<BTreeMap<MachineId, Bridged>>,
    tells: impl Fn(ToBridge),
) {
    let mut named = host.names().map(|it| it.seen());
    let mut going = host.goes_with().map(|it| it.seen());
    let (mut last, mut last_gone, mut last_by) = (None, Vec::new(), Vec::new());
    let mut last_all = Vec::new();
    let (mut told, mut last_told) = (Some(host.told_names().seen()), Vec::new());
    loop {
        seen.mark_unchanged();
        if let Some(named) = &mut named {
            named.mark_unchanged();
        }
        if let Some(going) = &mut going {
            going.mark_unchanged();
        }
        if let Some(told) = &mut told {
            told.mark_unchanged();
        }
        let now = host.listed().await;
        let controlling = now.iter().filter(|it| it.controls && !it.waiting);
        let names = host
            .told_names()
            .shown(&controlling.map(|it| it.machine).collect());
        let one_waits = now.iter().any(|it| it.waiting);
        if last.as_ref() != Some(&now) {
            tells(ToBridge::Computers(now.clone()));
            last = Some(now);
        }
        if last_told != names {
            tells(ToBridge::ToldNames(names.clone()));
            last_told = names;
        }
        let gone = host.not_told().await;
        if last_gone != gone {
            tells(ToBridge::Forgotten(gone.clone()));
            last_gone = gone;
        }
        let all = host.gone().await;
        if last_all != all {
            tells(ToBridge::Gone(all.clone()));
            last_all = all;
        }
        let by = host.who_forgot_us().await;
        if last_by != by {
            tells(ToBridge::ForgotYou(by.clone()));
            last_by = by;
        }
        tokio::select! {
            changed = seen.changed() => {
                if changed.is_err() {
                    return;
                }
            }
            () = renamed(&mut named) => {}
            () = renamed(&mut going) => {}
            () = renamed(&mut told) => {}
            () = sleep(WHILE_ONE_WAITS), if one_waits => {}
        }
    }
}

async fn renamed(named: &mut Option<watch::Receiver<()>>) {
    let is_known = match named {
        Some(named) => named.changed().await.is_ok(),
        None => false,
    };
    if !is_known {
        std::future::pending().await
    }
}
