use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;

use bridge_core::agents::{self, AgentLine, ParkedRead, Shown};
use bridge_core::elo::message_problem;
use bridge_core::session_end::{self, EndState, Kiwi};
use bridge_core::sessions::{
    self, Kind, OpenAsk, OpenOutcome, PtyAccepter, Session, Sessions, live_names,
};
use bridge_core::{ClaudeHost, CommandRunner, ParkedStore, ProcessRunner};
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;

use crate::order::Action;

mod shelf;

pub use shelf::Shelf;

pub const MAX_ANSWER_BYTES: usize = 64 * 1024;
const LONGEST_NAME: usize = 80;
const MOST_CHOICES: usize = 50;

pub type Doing<'a> = Pin<Box<dyn Future<Output = Outcome> + Send + 'a>>;
pub type Parked = Box<dyn Fn() -> ParkedRead + Send + Sync>;

pub trait Hands: Send + Sync {
    fn act<'a>(&'a self, action: Action, data: &'a str) -> Doing<'a>;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Agent {
    pub id: String,
    pub name: String,
    pub project: String,
    pub shown: Shown,
    pub in_terminal: bool,
    pub can_stop: bool,
    pub running_since_ms: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentList {
    pub agents: Vec<Agent>,
    pub left_out: usize,
    pub presets: Vec<OpenPreset>,
    pub projects: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenPreset {
    pub id: String,
    pub name: String,
    pub skips_permissions: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Opening {
    pub preset: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Opened {
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Which {
    pub agent: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stopped {
    pub still_listed: bool,
    pub seat_stuck: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Why {
    NotUnderstood,
    ListUnread,
    NotFound,
    InTerminal,
    NotRunning,
    Parked,
    PresetsUnread,
    PresetClosed,
    ProjectOutside,
    NoStandardFolder,
    BadMessage,
    NameTaken,
    NeedsPerson,
    Failed,
    NotYet,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    Agents(AgentList),
    Stopped(Stopped),
    Opened(Opened),
    NotDone(Why),
}

pub struct CoreHands {
    sessions: Sessions,
    kiwi: Kiwi,
    parked: Parked,
    shelf: Shelf,
    changing: Mutex<()>,
    looking: Mutex<()>,
}

impl CoreHands {
    pub fn new(sessions: Sessions, kiwi: Kiwi, parked: Parked, shelf: Shelf) -> Self {
        Self {
            sessions,
            kiwi,
            parked,
            shelf,
            changing: Mutex::default(),
            looking: Mutex::default(),
        }
    }

    pub fn here(data: PathBuf) -> Self {
        let host = ClaudeHost::detect();
        let runner: Arc<dyn CommandRunner> = Arc::new(ProcessRunner);
        let computer = host.computer;
        let kiwi = Kiwi::detect(
            computer,
            host.home.as_deref().map(Path::new),
            runner.clone(),
        );
        let shelf = Shelf::new(&data, computer, host.home.clone());
        let parked: Parked =
            Box::new(move || agents::parked_on(computer, || ParkedStore::windows_in(&data).load()));
        let accepter = Arc::new(PtyAccepter::new(host.clone()));
        let sessions = Sessions::new(host, runner).with_accepter(accepter);
        Self::new(sessions, kiwi, parked, shelf)
    }

    async fn agents(&self) -> Result<Outcome, Why> {
        let _turn = self.looking.lock().await;
        let list = self.sessions.list().await;
        if list.problem.is_some() {
            return Err(Why::ListUnread);
        }
        let mut view = agents::view(&list);
        agents::mark_parked(&mut view, &(self.parked)());
        let agents = view.background.iter().chain(&view.in_terminal);
        let presets = self.shelf.open_presets()?;
        let presets = presets.iter().map(|preset| OpenPreset {
            id: preset.id.clone(),
            name: short(&preset.name),
            skips_permissions: preset.skip_permissions,
        });
        Ok(Outcome::Agents(fitting(AgentList {
            agents: agents.filter_map(told).collect(),
            left_out: 0,
            presets: presets.take(MOST_CHOICES).collect(),
            projects: self
                .shelf
                .projects()
                .into_keys()
                .filter(|name| name.chars().count() <= LONGEST_NAME)
                .take(MOST_CHOICES)
                .collect(),
        })))
    }

    async fn stop(&self, data: &str) -> Result<Outcome, Why> {
        let which: Which = serde_json::from_str(data).map_err(|_| Why::NotUnderstood)?;
        let _turn = self.changing.lock().await;
        let session = self.running(&which.agent).await?;
        let ended = session_end::end(&self.sessions, &self.kiwi, &session).await;
        let still_listed = match ended.state {
            EndState::Removed => false,
            EndState::StoppedButListed(_) => true,
            EndState::Failed(_) => return Err(Why::Failed),
        };
        Ok(Outcome::Stopped(Stopped {
            still_listed,
            seat_stuck: ended.seat_problem.is_some(),
        }))
    }

    async fn open(&self, data: &str) -> Result<Outcome, Why> {
        let ask: Opening = serde_json::from_str(data).map_err(|_| Why::NotUnderstood)?;
        if !ask.message.trim().is_empty() && message_problem(&ask.message).is_some() {
            return Err(Why::BadMessage);
        }
        let _turn = self.changing.lock().await;
        let preset = self.shelf.preset(&ask.preset)?;
        let folder = self.shelf.folder_of(ask.project.as_deref())?;
        let list = self.sessions.list().await;
        if list.problem.is_some() {
            return Err(Why::ListUnread);
        }
        let name = ask.name.trim().to_lowercase();
        let mut live = live_names(&list.sessions).into_iter();
        if live.any(|live| live.to_lowercase() == name) {
            return Err(Why::NameTaken);
        }
        let ask = OpenAsk {
            preset: &preset,
            models: &self.shelf.models(),
            mcp_config: self.shelf.mcp_config(),
            folder: &folder,
            name: &ask.name,
            message: &ask.message,
            accepts: self.shelf.accepted_steps(),
        };
        match sessions::open(&self.sessions, ask).await {
            OpenOutcome::Started { name, short_id } => {
                self.shelf.remember(&short_id, &preset.id);
                Ok(Outcome::Opened(Opened { name: short(&name) }))
            }
            OpenOutcome::NeedsPerson { .. } => Err(Why::NeedsPerson),
            OpenOutcome::Refused { .. } => Err(Why::Failed),
        }
    }

    async fn running(&self, agent: &str) -> Result<Session, Why> {
        let list = self.sessions.list().await;
        if list.problem.is_some() {
            return Err(Why::ListUnread);
        }
        let session = list
            .sessions
            .into_iter()
            .find(|session| session.session_id.as_deref() == Some(agent))
            .ok_or(Why::NotFound)?;
        if session.kind == Kind::Interactive {
            return Err(Why::InTerminal);
        }
        if agents::is_parked(&(self.parked)(), Some(agent)) {
            return Err(Why::Parked);
        }
        if !session.is_alive() {
            return Err(Why::NotRunning);
        }
        session_end::can_end(&session)
            .then_some(session)
            .ok_or(Why::NotFound)
    }
}

impl Hands for CoreHands {
    fn act<'a>(&'a self, action: Action, data: &'a str) -> Doing<'a> {
        Box::pin(async move {
            match action {
                Action::Agents => self.agents().await,
                Action::Stop => self.stop(data).await,
                Action::Open => self.open(data).await,
                Action::See | Action::Message | Action::Move => Err(Why::NotYet),
            }
            .unwrap_or_else(Outcome::NotDone)
        })
    }
}

fn told(line: &AgentLine) -> Option<Agent> {
    Some(Agent {
        id: line.session_id.clone()?,
        name: short(&line.label),
        project: short(&line.folder_name),
        shown: line.shown,
        in_terminal: line.in_terminal,
        can_stop: line.end_action.is_some() && line.running_since_ms.is_some(),
        running_since_ms: line.running_since_ms,
    })
}

fn short(text: &str) -> String {
    text.chars()
        .filter(|letter| !letter.is_control())
        .take(LONGEST_NAME)
        .collect()
}

fn fitting(mut list: AgentList) -> AgentList {
    let room = MAX_ANSWER_BYTES - 1024;
    while serde_json::to_vec(&list).map_or(usize::MAX, |bytes| bytes.len()) > room
        && list.agents.pop().is_some()
    {
        list.left_out += 1;
    }
    list
}

#[cfg(test)]
mod tests;
