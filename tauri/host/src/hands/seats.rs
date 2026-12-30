use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use bridge_core::session_end::{self, HeldSeat};
use bridge_core::sessions::{Session, is_valid_short_id};
use bridge_core::{ChannelSeat, Computer};
use serde::{Deserialize, Serialize};

use super::{Core, Why};
use crate::crossing::home::TalkId;
use crate::crossing::ledger::Hold;
use crate::kept;

const TRY_AGAIN: Duration = Duration::from_secs(60);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SeatThere {
    pub channel: String,
    pub handle: String,
    pub system: Computer,
}

impl SeatThere {
    pub(super) fn is_sound(&self) -> bool {
        is_valid_short_id(&self.channel) && is_valid_short_id(&self.handle)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeatLeft {
    pub channel: String,
    pub handle: String,
    pub release: String,
}

impl From<SeatThere> for SeatLeft {
    fn from(seat: SeatThere) -> Self {
        let release = session_end::release_command(&seat.channel, &seat.handle, seat.system);
        Self {
            channel: seat.channel,
            handle: seat.handle,
            release,
        }
    }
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
            system: Computer::current(),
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
        let Some((file, waiting)) = self.waits(agent) else {
            return;
        };
        let Ok(Some(session)) = self.listed(agent).await else {
            return;
        };
        let seats = self.kiwi.listed_seats().await.map(|all| all.seats);
        if !self.sits(&session, &file, waiting, seats.as_deref()).await {
            eprintln!("bridge-host: o lugar de um agente no canal ainda não voltou para ele.");
        }
    }

    async fn sits(
        &self,
        session: &Session,
        file: &Path,
        waiting: Waiting,
        seats: Option<&[ChannelSeat]>,
    ) -> bool {
        let (Some(agent), Some(seats)) = (session.session_id.as_deref(), seats) else {
            return false;
        };
        let sat: Vec<&str> = seats
            .iter()
            .filter(|seat| {
                seat.session.as_deref() == Some(agent) && seat.channel == waiting.channel
            })
            .map(|seat| &*seat.handle)
            .collect();
        let is_back = sat.contains(&&*waiting.handle);
        let has_another = !sat.is_empty();
        let held = HeldSeat::kept(waiting.channel, waiting.handle, waiting.token);
        let problem = if is_back {
            None
        } else if has_another {
            self.kiwi.release(&held, &session.cwd).await
        } else {
            self.kiwi.bind(&held, agent, &session.cwd).await
        };
        let is_over = problem.is_none_or(|why| session_end::is_spent(&why));
        is_over && fs::remove_file(file).is_ok()
    }

    pub(super) async fn seats_sit(&self) {
        let _turn = self.changing.lock().await;
        let mute = self.awake_without_a_seat().await;
        if mute.is_empty() {
            return;
        }
        let seats = self.kiwi.listed_seats().await.map(|all| all.seats);
        for (session, file, waiting) in mute {
            self.sits(&session, &file, waiting, seats.as_deref()).await;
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
        let mute = self.awake_without_a_seat().await.into_iter();
        mute.filter_map(|(session, _, waiting)| {
            Some(MuteHere {
                agent: session.session_id?,
                name: session.name,
                channel: waiting.channel,
            })
        })
        .collect()
    }

    async fn awake_without_a_seat(&self) -> Vec<(Session, PathBuf, Waiting)> {
        let waiting = self.seats_that_may_sit();
        if waiting.is_empty() {
            return Vec::new();
        }
        let list = self.sessions.list().await;
        if list.problem.is_some() {
            return Vec::new();
        }
        let awake = list.sessions.into_iter().filter(Session::is_alive);
        awake
            .filter_map(|session| {
                let agent = session.session_id.as_ref()?;
                let is_here = waiting.iter().any(|one| one.eq_ignore_ascii_case(agent));
                let (file, waiting) = is_here.then(|| self.waits(agent)).flatten()?;
                Some((session, file, waiting))
            })
            .collect()
    }

    fn waits(&self, agent: &str) -> Option<(PathBuf, Waiting)> {
        let (folder, name) = self.waiting_seat(agent).ok()?;
        let waiting = kept::read(&folder, &name)?;
        Some((folder.join(name), waiting))
    }

    fn seats_that_may_sit(&self) -> Vec<String> {
        let Ok(mover) = self.mover() else {
            return Vec::new();
        };
        let ledger = mover.arrivals.ledger();
        let files = fs::read_dir(ledger.folder()).into_iter().flatten();
        let mut agents: Vec<String> = files
            .flatten()
            .filter_map(|file| {
                let name = file.file_name().to_string_lossy().into_owned();
                let agent = name.strip_prefix("seat-")?.strip_suffix(".json")?;
                Some(agent.to_owned())
            })
            .collect();
        if !agents.is_empty() {
            let holds = ledger.holds().ok();
            agents.retain(|agent| {
                holds
                    .as_ref()
                    .is_some_and(|holds| holds.of(&agent.to_ascii_lowercase()) == Hold::Free)
            });
        }
        agents
    }
}
