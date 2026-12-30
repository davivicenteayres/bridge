use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use bridge_core::session_end::{self, HeldSeat};
use bridge_core::sessions::Session;
use serde::{Deserialize, Serialize};

use super::{Core, Why};
use crate::crossing::home::TalkId;
use crate::kept;

const TRY_AGAIN: Duration = Duration::from_secs(60);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SeatThere {
    pub channel: String,
    pub handle: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MuteHere {
    pub agent: String,
    pub name: Option<String>,
    pub channel: String,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Waiting {
    channel: String,
    handle: String,
    token: String,
}

impl Core {
    pub(super) async fn seat_there(&self, agent: &str) -> Result<Option<SeatThere>, Why> {
        let session = self.running(agent).await?;
        let seat = session_end::seat_of(&self.kiwi, &session).await;
        let seat = seat.map_err(|_| Why::SeatsUnread)?;
        Ok(seat.map(|seat| SeatThere {
            channel: seat.channel,
            handle: seat.handle,
        }))
    }

    pub(super) async fn hold_seat(&self, session: &Session) -> Result<(), Why> {
        let agent = session.session_id.as_deref().ok_or(Why::NotFound)?;
        let seat = session_end::seat_of(&self.kiwi, session).await;
        let Some(seat) = seat.map_err(|_| Why::SeatsUnread)? else {
            return Ok(());
        };
        let held = self.kiwi.hold(&seat, &session.cwd).await;
        let held = held.map_err(|_| Why::SeatNotHeld)?;
        if self.keep_seat(agent, &held).is_err() {
            let _is_back = self.kiwi.bind(&held, agent, &session.cwd).await.is_none();
            return Err(Why::SeatNotHeld);
        }
        Ok(())
    }

    fn keep_seat(&self, agent: &str, held: &HeldSeat) -> Result<(), Why> {
        let waiting = Waiting {
            channel: held.channel.clone(),
            handle: held.handle.clone(),
            token: held.token().reveal().to_owned(),
        };
        let bytes = serde_json::to_vec(&waiting).map_err(|_| Why::SeatNotHeld)?;
        let (folder, name) = self.waiting_seat(agent)?;
        kept::write(&folder, &name, &bytes).map_err(|_| Why::SeatNotHeld)
    }

    fn waiting_seat(&self, agent: &str) -> Result<(PathBuf, String), Why> {
        let agent = TalkId::new(agent).ok_or(Why::NotFound)?;
        let folder = self.mover()?.arrivals.ledger().folder().to_owned();
        Ok((folder, format!("seat-{}.json", agent.as_str())))
    }

    pub(super) async fn sit_again(&self, agent: &str) {
        if self.sits(agent).await == Some(false) {
            eprintln!("bridge-host: o lugar de um agente no canal ainda não voltou para ele.");
        }
    }

    async fn sits(&self, agent: &str) -> Option<bool> {
        let (folder, name) = self.waiting_seat(agent).ok()?;
        let waiting = kept::read::<Waiting>(&folder, &name)?;
        let session = self.listed(agent).await.ok().flatten()?;
        if !session.is_alive() {
            return None;
        }
        let seat = session_end::seat_of(&self.kiwi, &session).await;
        let is_there = seat.is_ok_and(|seat| {
            seat.is_some_and(|it| it.channel == waiting.channel && it.handle == waiting.handle)
        });
        let held = HeldSeat::kept(waiting.channel, waiting.handle, waiting.token);
        let is_bound = is_there || self.kiwi.bind(&held, agent, &session.cwd).await.is_none();
        Some(is_bound && fs::remove_file(folder.join(&name)).is_ok())
    }

    pub(super) async fn seats_sit(&self) {
        let _turn = self.changing.lock().await;
        for agent in self.agents_with_a_seat() {
            self.sits(&agent).await;
        }
    }

    pub(super) fn seats_sit_from_now_on(self: &Arc<Self>) {
        if self.watches_seats.swap(true, Ordering::AcqRel) {
            return;
        }
        let core = Arc::downgrade(self);
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(TRY_AGAIN).await;
                let Some(core) = core.upgrade() else { return };
                core.seats_sit().await;
            }
        });
    }

    pub(super) async fn mute_here(&self) -> Vec<MuteHere> {
        let mut mute = Vec::new();
        for agent in self.agents_with_a_seat() {
            let Ok(Some(session)) = self.listed(&agent).await else {
                continue;
            };
            let waiting = self.waiting_seat(&agent).ok();
            let waiting = waiting.and_then(|(folder, name)| kept::read::<Waiting>(&folder, &name));
            if let Some(waiting) = waiting.filter(|_| session.is_alive()) {
                mute.push(MuteHere {
                    agent,
                    name: session.name,
                    channel: waiting.channel,
                });
            }
        }
        mute
    }

    fn agents_with_a_seat(&self) -> Vec<String> {
        let folder = self
            .mover()
            .map(|mover| mover.arrivals.ledger().folder().to_owned());
        let files = folder.ok().and_then(|folder| fs::read_dir(folder).ok());
        let names = files.into_iter().flatten().flatten();
        names
            .filter_map(|file| {
                let name = file.file_name().to_string_lossy().into_owned();
                let agent = name.strip_prefix("seat-")?.strip_suffix(".json")?;
                Some(agent.to_owned())
            })
            .collect()
    }
}
