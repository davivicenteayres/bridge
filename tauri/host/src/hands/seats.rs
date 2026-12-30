use std::fs;
use std::path::PathBuf;

use bridge_core::session_end::{self, HeldSeat};
use bridge_core::sessions::Session;
use serde::{Deserialize, Serialize};

use super::{Core, Why};
use crate::crossing::home::TalkId;
use crate::kept;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SeatThere {
    pub channel: String,
    pub handle: String,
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
        let Ok((folder, name)) = self.waiting_seat(agent) else {
            return;
        };
        let Some(waiting) = kept::read::<Waiting>(&folder, &name) else {
            return;
        };
        let Ok(Some(session)) = self.listed(agent).await else {
            return;
        };
        if !session.is_alive() {
            return;
        }
        let held = HeldSeat::kept(waiting.channel, waiting.handle, waiting.token);
        let is_bound = self.kiwi.bind(&held, agent, &session.cwd).await.is_none();
        if !is_bound || fs::remove_file(folder.join(&name)).is_err() {
            eprintln!("bridge-host: o lugar de um agente no canal ainda não voltou para ele.");
        }
    }

    pub(super) async fn seats_that_can_sit(&self) {
        let Ok(mover) = self.mover() else { return };
        let Ok(files) = fs::read_dir(mover.arrivals.ledger().folder()) else {
            return;
        };
        for file in files.flatten() {
            let name = file.file_name().to_string_lossy().into_owned();
            let agent = name.strip_prefix("seat-");
            if let Some(agent) = agent.and_then(|name| name.strip_suffix(".json")) {
                self.sit_again(agent).await;
            }
        }
    }
}
