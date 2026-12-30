use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use tokio::sync::watch;
use tokio::time::sleep;

use crate::client::System;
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
}

pub async fn keep_telling(
    host: Arc<Host>,
    mut seen: watch::Receiver<BTreeMap<MachineId, Bridged>>,
    tells: impl Fn(Vec<Listed>),
) {
    let mut last = None;
    loop {
        seen.mark_unchanged();
        let now = host.listed().await;
        let one_waits = now.iter().any(|it| it.waiting);
        if last.as_ref() != Some(&now) {
            tells(now.clone());
            last = Some(now);
        }
        tokio::select! {
            changed = seen.changed() => {
                if changed.is_err() {
                    return;
                }
            }
            () = sleep(WHILE_ONE_WAITS), if one_waits => {}
        }
    }
}
