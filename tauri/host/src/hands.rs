use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, MutexGuard, OnceLock, PoisonError};

use bridge_core::agents::{self, AgentLine, ParkedRead, Shown};
use bridge_core::elo::message_problem;
use bridge_core::session_end::{self, EndState};
use bridge_core::sessions::{
    self, Kind, MessageOutcome, OpenAsk, OpenOutcome, PtyAccepter, Session, SessionError,
    SessionList, Sessions, Status, Up,
};
use bridge_core::{ClaudeHost, CommandRunner, ParkedStore, ProcessRunner};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::Mutex;

use crate::crossing::ledger::{CrossingId, Holds};
use crate::order::Action;
use crate::peers::MachineId;

mod carrying;
mod choosing;
mod conducting;
mod guests;
pub(crate) mod moving;
mod receiving;
mod shelf;
mod starting;
pub(crate) mod stuck;
mod waiting;

pub use carrying::{Accepts, Answers, CodeThere, Digest, Looking, Offer, Room, Wanted, WithCode};
pub use choosing::Claim;
pub use conducting::{
    BIG, Because, Cancelled, Errand, Far, KeptHere, Lost, Moved, OpensWithout, Orders, Told,
};
pub use moving::{Arrival, Followed, Following, Giving, Leaving, Look, Mover, Moves, Moving};
pub use receiving::Taking;
pub use shelf::Shelf;
pub use starting::InTheWay;
pub use stuck::{BothStand, May, Stuck};
pub use waiting::{Ending, LastMessage};
use waiting::{LOOK_AGAIN, Waiting};

pub const MAX_ANSWER_BYTES: usize = 64 * 1024;
const LONGEST_NAME: usize = 80;
const MOST_CHOICES: usize = 50;

pub type Doing<'a> = Pin<Box<dyn Future<Output = Outcome> + Send + 'a>>;
pub type Piece<'a> = Pin<Box<dyn Future<Output = Result<Vec<u8>, Why>> + Send + 'a>>;
pub type Kept<'a> = Pin<Box<dyn Future<Output = Result<u64, Why>> + Send + 'a>>;
pub type Still<'a> = &'a (dyn Fn() -> bool + Send + Sync);
pub type Parked = Box<dyn Fn() -> ParkedRead + Send + Sync>;

pub trait Hands: Send + Sync {
    fn act<'a>(
        &'a self,
        from: MachineId,
        action: Action,
        data: &'a str,
        still: Still<'a>,
    ) -> Doing<'a>;
    fn piece<'a>(&'a self, from: MachineId, crossing: &'a CrossingId, at: u64) -> Piece<'a>;
    fn expects(&self, from: MachineId) -> bool;
    fn keep<'a>(
        &'a self,
        from: MachineId,
        crossing: &'a CrossingId,
        at: u64,
        piece: Vec<u8>,
    ) -> Kept<'a>;
    fn sweep(&self) -> bool;
    fn change(&self, from: MachineId) -> bool;
    fn forget(&self, from: MachineId) -> bool;
    fn forget_everyone(&self);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AgentKind {
    Claude,
    #[serde(other)]
    Unknown,
}

impl AgentKind {
    pub fn known_in(data: &str) -> Result<(), Why> {
        let said: Value = serde_json::from_str(data).unwrap_or_default();
        let inside = said.as_object().and_then(|said| said.values().next());
        let inside = inside.unwrap_or(&Value::Null);
        let places = [&said["kind"], &inside["kind"], &inside["landing"]["kind"]];
        let is_unknown = |place| Self::deserialize(place).is_ok_and(|kind| kind == Self::Unknown);
        if places.into_iter().any(is_unknown) {
            return Err(Why::KindUnknown);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Agent {
    pub kind: AgentKind,
    pub id: String,
    pub name: String,
    pub project: String,
    pub shown: Shown,
    pub in_terminal: bool,
    pub can_stop: bool,
    pub running_since_ms: Option<f64>,
    pub messages_waiting: usize,
    pub is_moving: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentList {
    pub agents: Vec<Agent>,
    pub left_out: usize,
    pub presets: Vec<OpenPreset>,
    pub projects: Vec<String>,
    pub last_messages: Vec<LastMessage>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenPreset {
    pub kind: AgentKind,
    pub id: String,
    pub name: String,
    pub skips_permissions: bool,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Opening {
    pub kind: AgentKind,
    pub preset: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub message: String,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Saying {
    pub agent: String,
    pub text: String,
}

impl fmt::Debug for Opening {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Opening")
            .field("kind", &self.kind)
            .field("preset", &self.preset)
            .field("project", &self.project)
            .field("letters", &self.message.chars().count())
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for Saying {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Saying")
            .field("agent", &self.agent)
            .field("letters", &self.text.chars().count())
            .finish()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Said {
    Delivered,
    Queued,
    QueuedBehindPermission,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Opened {
    pub name: String,
    #[serde(default)]
    pub without_reading: bool,
    #[serde(default)]
    pub seen: Up,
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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Why {
    NotUnderstood,
    KindUnknown,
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
    NeedsAnswer,
    TooManyWaiting,
    TooManyOrders,
    OrderRefused,
    NotDelivered,
    Unsure,
    StoppedNotBack,
    Stopped,
    Forgotten,
    WaitedTooLong,
    Busy,
    OlderThere,
    WorktreeThere,
    MessagesWaiting,
    CodeToSend,
    CodeNotThere,
    CodeBelow,
    CodeNoBranch,
    CodeShallow,
    CodeMidway,
    CodeFilters,
    CodeHidden,
    CodeInnerRepo,
    CodeOtherRepo,
    CodeFolderChanged,
    CodeSomeoneThere,
    CodeLosesCommits,
    CodeBranchElsewhere,
    CodeNames,
    CodeTooBig,
    CodeLink,
    CodeFolderTaken,
    CodeFolderGone,
    CodeNewFiles,
    CodeNotAccepted,
    CodeNotUndone,
    CodeUnread,
    TalkUnread,
    TalkUnpackable,
    TalkTooBig,
    TalkChanged,
    DidNotLeave,
    NoRoom,
    TalkTwice,
    TalkNotTheSame,
    FolderName,
    CopyAwake,
    StillRunning,
    Moving,
    OneAtATime,
    CrossingClosed,
    WentElsewhere,
    CrossingsUnread,
    NotYet,
    NoClaude,
    NoClaudeOnServer,
    NoClaudeHere,
    #[serde(other)]
    Failed,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    Agents(AgentList),
    Stopped(Stopped),
    Opened(Opened),
    Said(Said),
    Leaving(Leaving),
    Code(Box<CodeThere>),
    Room(Room),
    Followed(Followed),
    NotDone(Why),
}

#[derive(Clone)]
pub struct CoreHands(Arc<Core>);

struct Core {
    sessions: Sessions,
    parked: Parked,
    shelf: Shelf,
    changing: Mutex<()>,
    looking: Mutex<()>,
    restarts: bool,
    waiting: std::sync::Mutex<Waiting>,
    watching: AtomicBool,
    moves: Moves,
    waits_for_the_rest: AtomicBool,
    conducting: Mutex<()>,
    advanced: std::sync::Mutex<BTreeMap<String, u64>>,
    controllers: std::sync::Mutex<BTreeSet<MachineId>>,
    this_one: OnceLock<MachineId>,
    wanting: std::sync::Mutex<BTreeMap<String, choosing::Wanting>>,
    silent: std::sync::Mutex<BTreeSet<String>>,
    asked_at: std::sync::Mutex<BTreeMap<MachineId, tokio::time::Instant>>,
}

#[cfg(not(target_os = "linux"))]
pub fn claude_here(_: &Path) -> ClaudeHost {
    ClaudeHost::detect()
}

#[cfg(target_os = "linux")]
pub fn claude_here(data: &Path) -> ClaudeHost {
    let host = ClaudeHost::detect();
    let (home, folder) = (host.home.clone(), data.join("KiwiBridge").join("computers"));
    host.or_from(move || {
        bridge_core::find_claude(bridge_core::Computer::Mac, home.as_deref())
            .map(PathBuf::from)
            .or_else(|| crate::claude_path::kept(&folder))
    })
}

impl CoreHands {
    pub fn new(sessions: Sessions, parked: Parked, shelf: Shelf) -> Self {
        Self::with(
            sessions,
            parked,
            shelf,
            cfg!(target_os = "linux"),
            Moves::Off,
        )
    }

    fn with(
        sessions: Sessions,
        parked: Parked,
        shelf: Shelf,
        restarts: bool,
        moves: Moves,
    ) -> Self {
        Self(Arc::new(Core {
            sessions,
            parked,
            shelf,
            changing: Mutex::default(),
            looking: Mutex::default(),
            restarts,
            waiting: std::sync::Mutex::default(),
            watching: AtomicBool::new(false),
            moves,
            waits_for_the_rest: AtomicBool::new(false),
            conducting: Mutex::default(),
            advanced: std::sync::Mutex::default(),
            controllers: std::sync::Mutex::default(),
            this_one: OnceLock::new(),
            wanting: std::sync::Mutex::default(),
            silent: std::sync::Mutex::default(),
            asked_at: std::sync::Mutex::default(),
        }))
    }

    pub fn is_here(&self, machine: MachineId) {
        let _is_first = self.0.this_one.set(machine).is_ok();
    }

    pub fn these_control(&self, machines: BTreeSet<MachineId>) {
        *held(&self.0.controllers) = machines;
    }

    pub fn here(data: PathBuf, crosses: bool) -> Self {
        let host = claude_here(&data);
        let runner: Arc<dyn CommandRunner> = Arc::new(ProcessRunner);
        let computer = host.computer;
        let shelf = Shelf::new(&data, computer, host.home.clone());
        let crossings = data.join("KiwiBridge").join("crossings");
        let list = data.join("KiwiBridge").join("computers");
        let parked: Parked =
            Box::new(move || agents::parked_on(computer, || ParkedStore::windows_in(&data).load()));
        let accepter = Arc::new(PtyAccepter::new(host.clone()));
        let moves = if crosses {
            Moves::here(&crossings, &list, host.home.as_deref(), runner.clone())
        } else {
            Moves::Off
        };
        let sessions = Sessions::new(host, runner).with_accepter(accepter);
        let restarts = cfg!(target_os = "linux");
        Self::with(sessions, parked, shelf, restarts, moves)
    }

    pub async fn turn_on_what_never_left(&self) {
        self.0.turn_on_what_never_left().await;
    }
}

impl Core {
    async fn agents(&self, still: Still<'_>) -> Result<Outcome, Why> {
        let _turn = self.looking.lock().await;
        go(still)?;
        let mut sessions = self.sessions().await?;
        for gone in self.on_the_way() {
            let is_listed = |one: &Session| one.session_id.as_deref() == Some(&*gone.agent);
            if !sessions.iter().any(is_listed) {
                sessions.extend(moving::off_the_list(gone));
            }
        }
        let list = SessionList {
            computer: self.sessions.computer(),
            sessions,
            problem: None,
        };
        let mut view = agents::view(&list);
        agents::mark_parked(&mut view, &(self.parked)());
        let holds = self.all_holds().unwrap_or_default();
        let agents = view.background.iter().chain(&view.in_terminal);
        let presets = self.shelf.open_presets()?;
        let presets = presets.iter().map(|preset| OpenPreset {
            kind: AgentKind::Claude,
            id: preset.id.clone(),
            name: short(&preset.name),
            skips_permissions: preset.skip_permissions,
        });
        Ok(Outcome::Agents(fitting(AgentList {
            agents: agents.filter_map(|line| self.told(line, &holds)).collect(),
            left_out: 0,
            presets: presets.take(MOST_CHOICES).collect(),
            projects: self
                .shelf
                .projects()
                .into_keys()
                .filter(|name| name.chars().count() <= LONGEST_NAME)
                .take(MOST_CHOICES)
                .collect(),
            last_messages: held(&self.waiting).endings(),
        })))
    }

    async fn stop(&self, data: &str, still: Still<'_>) -> Result<Outcome, Why> {
        let which: Which = serde_json::from_str(data).map_err(|_| Why::NotUnderstood)?;
        let _turn = self.changing.lock().await;
        go(still)?;
        let session = self.running(&which.agent).await?;
        go(still)?;
        if let Some(known) = self.one_of_two(&which.agent)
            && !self.comes_back_whole(&known, &session)
        {
            let short = session.short_id.as_deref().ok_or(Why::NotFound)?;
            self.sessions.stop(short).await.map_err(|_| Why::Failed)?;
            held(&self.waiting).lose_all(&which.agent, Why::Stopped);
            return Ok(Outcome::Stopped(Stopped { still_listed: true }));
        }
        let ended = session_end::end(&self.sessions, &session).await;
        let still_listed = match ended.state {
            EndState::Removed => false,
            EndState::StoppedButListed(_) => true,
            EndState::Failed(_) => return Err(Why::Failed),
        };
        held(&self.waiting).lose_all(&which.agent, Why::Stopped);
        Ok(Outcome::Stopped(Stopped { still_listed }))
    }

    async fn open(&self, from: MachineId, data: &str, still: Still<'_>) -> Result<Outcome, Why> {
        AgentKind::known_in(data)?;
        let ask: Opening = serde_json::from_str(data).map_err(|_| Why::NotUnderstood)?;
        if !ask.message.trim().is_empty() && message_problem(&ask.message).is_some() {
            return Err(Why::BadMessage);
        }
        let _turn = self.changing.lock().await;
        go(still)?;
        let preset = self.shelf.preset(&ask.preset)?;
        let folder = self.shelf.folder_of(ask.project.as_deref())?;
        self.name_is_free(&ask.name).await?;
        let ask = OpenAsk {
            preset: &preset,
            models: &self.shelf.models(),
            mcp_config: self.shelf.mcp_config(),
            folder: &folder,
            name: &ask.name,
            message: &ask.message,
            accepts: self.shelf.accepted_steps(),
        };
        go(still)?;
        match sessions::open(&self.sessions, ask).await {
            OpenOutcome::Started {
                name,
                short_id,
                note,
                seen,
            } => {
                self.shelf.remember(&short_id, &preset.id);
                guests::remember(self.shelf.folder(), &short_id, from);
                Ok(Outcome::Opened(Opened {
                    name: short(&name),
                    without_reading: note.is_some(),
                    seen,
                }))
            }
            OpenOutcome::NeedsPerson { .. } => Err(Why::NeedsPerson),
            OpenOutcome::Refused {
                may_have_opened: true,
                ..
            } => Err(Why::Unsure),
            OpenOutcome::Refused { .. } => Err(Why::Failed),
        }
    }

    async fn message(
        self: &Arc<Self>,
        from: MachineId,
        data: &str,
        still: Still<'_>,
    ) -> Result<Outcome, Why> {
        let saying: Saying = serde_json::from_str(data).map_err(|_| Why::NotUnderstood)?;
        if message_problem(&saying.text).is_some() {
            return Err(Why::BadMessage);
        }
        let _turn = self.changing.lock().await;
        go(still)?;
        let session = self.background(&saying.agent).await?;
        if self.holds(&saying.agent, session.is_alive())? {
            return Err(Why::Moving);
        }
        go(still)?;
        if !self.restarts {
            let said = self.sessions.send(&saying.text, &saying.agent).await;
            return delivered(&said);
        }
        if !session.is_alive() {
            held(&self.waiting).lose_all(&saying.agent, Why::Stopped);
        }
        let is_first = held(&self.waiting).count(&saying.agent) == 0;
        if is_first && !is_busy(&session) {
            return self.restart_with(&session, &saying.text).await;
        }
        if session.status == Some(Status::Waiting) {
            return Err(Why::NeedsAnswer);
        }
        if !held(&self.waiting).keep(from, &saying.agent, saying.text) {
            return Err(Why::TooManyWaiting);
        }
        self.watch();
        Ok(Outcome::Said(Said::Queued))
    }

    async fn restart_with(&self, session: &Session, text: &str) -> Result<Outcome, Why> {
        let (Some(short), Some(id)) = (&session.short_id, &session.session_id) else {
            return Err(Why::NotFound);
        };
        let was_alive = session.is_alive();
        if was_alive {
            self.sessions.stop(short).await.map_err(|_| Why::Failed)?;
        }
        let said = delivered(&self.sessions.send_asleep(text, id).await);
        match said {
            Err(Why::NotDelivered) if was_alive => Err(Why::StoppedNotBack),
            said => said,
        }
    }

    fn watch(self: &Arc<Self>) {
        if self.watching.swap(true, Ordering::AcqRel) {
            return;
        }
        let core = Arc::clone(self);
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(LOOK_AGAIN).await;
                let _turn = core.changing.lock().await;
                held(&core.waiting).pass(LOOK_AGAIN);
                let agents = held(&core.waiting).agents();
                for agent in agents {
                    core.hand_over(&agent).await;
                }
                let is_done = held(&core.waiting).agents().is_empty();
                if is_done {
                    core.watching.store(false, Ordering::Release);
                    return;
                }
            }
        });
    }

    async fn hand_over(&self, agent: &str) {
        let session = match self.background(agent).await {
            Ok(session) => session,
            Err(Why::NotFound) => {
                held(&self.waiting).lose_all(agent, Why::NotFound);
                return;
            }
            Err(_) => return,
        };
        if session.is_alive() {
            held(&self.waiting).seen_alive(agent);
        }
        if is_busy(&session) {
            return;
        }
        if !session.is_alive() && !held(&self.waiting).was_stopped_by_us(agent) {
            held(&self.waiting).lose_all(agent, Why::Stopped);
            return;
        }
        if self.holds(agent, session.is_alive()) != Ok(false) {
            return;
        }
        let Some((number, text)) = held(&self.waiting).send_first(agent) else {
            return;
        };
        let said = self.restart_with(&session, &text).await;
        let mut waiting = held(&self.waiting);
        match said {
            Ok(_) => waiting.end(agent, number, Ending::Delivered),
            Err(Why::Unsure) => waiting.end(agent, number, Ending::Lost(Why::Unsure)),
            Err(why) => waiting.try_again(agent, number, why),
        }
    }

    fn told(&self, line: &AgentLine, holds: &Holds) -> Option<Agent> {
        let id = line.session_id.clone()?;
        Some(Agent {
            kind: AgentKind::Claude,
            messages_waiting: held(&self.waiting).count(&id),
            is_moving: holds.of(&id).keeps(line.running_since_ms.is_some()),
            id,
            name: short(&line.label),
            project: short(&line.folder_name),
            shown: line.shown,
            in_terminal: line.in_terminal,
            can_stop: line.end_action.is_some() && line.running_since_ms.is_some(),
            running_since_ms: line.running_since_ms,
        })
    }

    async fn running(&self, agent: &str) -> Result<Session, Why> {
        let session = self.background(agent).await?;
        if !session.is_alive() {
            return Err(Why::NotRunning);
        }
        session_end::can_end(&session)
            .then_some(session)
            .ok_or(Why::NotFound)
    }

    async fn sessions(&self) -> Result<Vec<Session>, Why> {
        self.sessions.listed().await.map_err(|error| match error {
            SessionError::ClaudeMissing => Why::NoClaudeHere,
            _ => Why::ListUnread,
        })
    }

    fn why_not_listed(&self, agent: &str) -> Why {
        let on_the_way = self.on_the_way();
        let is_locked = self.one_of_two(agent).is_some() && self.holds(agent, false) == Ok(true);
        if is_locked || on_the_way.iter().any(|one| one.agent == agent) {
            Why::Moving
        } else {
            Why::NotFound
        }
    }

    async fn background(&self, agent: &str) -> Result<Session, Why> {
        let sessions = self.sessions().await?;
        let session = sessions
            .into_iter()
            .find(|session| session.session_id.as_deref() == Some(agent))
            .ok_or_else(|| self.why_not_listed(agent))?;
        if session.kind == Kind::Interactive {
            return Err(Why::InTerminal);
        }
        if agents::is_parked(&(self.parked)(), Some(agent)) {
            return Err(Why::Parked);
        }
        Ok(session)
    }
}

impl Hands for CoreHands {
    fn piece<'a>(&'a self, from: MachineId, crossing: &'a CrossingId, at: u64) -> Piece<'a> {
        Box::pin(self.0.piece(from, crossing, at))
    }

    fn expects(&self, from: MachineId) -> bool {
        self.0.expects(from)
    }

    fn keep<'a>(
        &'a self,
        from: MachineId,
        crossing: &'a CrossingId,
        at: u64,
        piece: Vec<u8>,
    ) -> Kept<'a> {
        Box::pin(self.0.keep(from, crossing, at, piece))
    }

    fn sweep(&self) -> bool {
        self.0.sweep()
    }

    fn change(&self, from: MachineId) -> bool {
        held(&self.0.waiting).forget(from);
        self.0.forget_crossings(from, false)
    }

    fn forget(&self, from: MachineId) -> bool {
        held(&self.0.waiting).forget(from);
        self.0.forget_crossings(from, true)
    }

    fn forget_everyone(&self) {
        held(&self.0.waiting).forget_everyone();
    }

    fn act<'a>(
        &'a self,
        from: MachineId,
        action: Action,
        data: &'a str,
        still: Still<'a>,
    ) -> Doing<'a> {
        Box::pin(async move {
            match self.does(from, action, data, still).await {
                Outcome::NotDone(Why::NoClaudeHere) if self.0.restarts => {
                    Outcome::NotDone(Why::NoClaudeOnServer)
                }
                Outcome::NotDone(Why::NoClaudeHere) => Outcome::NotDone(Why::NoClaude),
                outcome => outcome,
            }
        })
    }
}

impl CoreHands {
    async fn does(&self, from: MachineId, action: Action, data: &str, still: Still<'_>) -> Outcome {
        let core = &self.0;
        match action {
            Action::Agents => core.agents(still).await,
            Action::Stop => core.stop(data, still).await,
            Action::Open => core.open(from, data, still).await,
            Action::Message => core.message(from, data, still).await,
            Action::Move => core.move_agent(from, data, still).await,
            Action::Follow => core.follow(from, data, still).await,
            Action::Code => core.look_at_code(from, data, still).await,
            Action::See => Err(Why::NotYet),
        }
        .unwrap_or_else(Outcome::NotDone)
    }
}

fn held<T>(lock: &std::sync::Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

fn go(still: Still<'_>) -> Result<(), Why> {
    if still() { Ok(()) } else { Err(Why::Forgotten) }
}

fn is_busy(session: &Session) -> bool {
    session.is_alive() && session.status != Some(Status::Idle)
}

const fn delivered(said: &MessageOutcome) -> Result<Outcome, Why> {
    match said {
        MessageOutcome::Delivered => Ok(Outcome::Said(Said::Delivered)),
        MessageOutcome::Queued => Ok(Outcome::Said(Said::Queued)),
        MessageOutcome::QueuedBehindPermission | MessageOutcome::QueuedBehindPermissionOnTheMac => {
            Ok(Outcome::Said(Said::QueuedBehindPermission))
        }
        MessageOutcome::NeedsAnswer => Err(Why::NeedsAnswer),
        MessageOutcome::NotDelivered(_) => Err(Why::NotDelivered),
        MessageOutcome::Unsure(_) => Err(Why::Unsure),
    }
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
pub(crate) mod tests;
