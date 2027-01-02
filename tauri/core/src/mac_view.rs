use std::future::Future;
use std::pin::Pin;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::agents::{AgentLine, Shown, folder_name};
use crate::elo::{Command, EloClient, EloError, NoArgs, OfComputer};
use crate::roles::AgentRole;
use crate::stamp::Stamp;

mod over_elo;
mod read_trail;

use crate::words::asking::{mac_seen, since_then, stuck_move};
use crate::words::opening::opening_refused;

pub use over_elo::{CurrentMac, OverElo, mac_source};

pub const MAC_READ_EVERY: Duration = Duration::from_secs(15);
pub const MAC_FRESH_FOR: Duration = Duration::from_secs(45);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MacStatus {
    pub bridge: String,
    pub on_power: Option<bool>,
    pub lid_open: Option<bool>,
    pub external_display: Option<bool>,
    pub memory_used_bytes: u64,
    pub memory_total_bytes: u64,
    pub available_bytes: u64,
    #[serde(default)]
    pub park_wait_seconds: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MacSession {
    pub session: Option<String>,
    #[serde(rename = "shortID")]
    pub short_id: Option<String>,
    pub name: Option<String>,
    pub folder: String,
    pub kind: String,
    pub state: String,
    pub started_at: Stamp,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct MacSessions {
    pub sessions: Vec<MacSession>,
    pub problem: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectFolder {
    pub project: String,
    pub folder: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MacSettings {
    pub live_crossing: bool,
    #[serde(default)]
    pub stay_here: Option<Vec<String>>,
    pub project_folders: Vec<ProjectFolder>,
    #[serde(default)]
    pub default_folder: Option<String>,
    #[serde(default)]
    pub windows_hello: Option<WindowsHello>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowsHello {
    pub registered: bool,
    #[serde(default)]
    pub sha256: Option<String>,
}

impl WindowsHello {
    fn checked(&self) -> Self {
        Self {
            registered: self.registered,
            sha256: self
                .sha256
                .clone()
                .filter(|digest| self.registered && is_digest(digest)),
        }
    }
}

pub fn is_digest(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

impl MacSettings {
    fn names_only(&self) -> Self {
        Self {
            live_crossing: self.live_crossing,
            stay_here: self
                .stay_here
                .as_ref()
                .map(|folders| folders.iter().map(|folder| name_only(folder)).collect()),
            project_folders: self
                .project_folders
                .iter()
                .map(|kept| ProjectFolder {
                    project: kept.project.clone(),
                    folder: name_only(&kept.folder),
                })
                .collect(),
            default_folder: self.default_folder.as_deref().map(name_only),
            windows_hello: self.windows_hello.as_ref().map(WindowsHello::checked),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MacPreset {
    pub id: String,
    pub name: String,
    pub shortcut: String,
    pub model: String,
    pub effort: String,
    #[serde(default)]
    pub role: Option<String>,
    pub open_from_outside: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct MacPresets {
    pub presets: Vec<MacPreset>,
}

fn name_only(folder: &str) -> String {
    let trimmed = folder.trim_end_matches(['/', '\\']);
    trimmed
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(trimmed)
        .to_owned()
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MacStuckCrossing {
    pub agent: String,
    pub session: String,
    #[serde(default)]
    pub last_step: Option<String>,
    pub partly_undone: bool,
    pub seconds: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct MacStuck {
    pub crossings: Vec<MacStuckCrossing>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StuckCard {
    pub session: String,
    pub title: String,
    pub reached: String,
    pub since: String,
    pub note: String,
}

impl StuckCard {
    pub fn of(crossing: &MacStuckCrossing, elapsed: i64) -> Self {
        let last = crossing.last_step.as_ref().map_or_else(
            || stuck_move::no_step().to_owned(),
            |step| stuck_move::last_step(step),
        );
        let reached = if crossing.partly_undone {
            stuck_move::partly_undone(&last)
        } else {
            last
        };
        let seconds = crossing.seconds.max(0).saturating_add(elapsed.max(0));
        Self {
            session: crossing.session.clone(),
            title: stuck_move::title(&crossing.agent),
            reached,
            since: stuck_move::began(&ago(seconds)),
            note: stuck_move::note().to_owned(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacReading {
    pub status: MacStatus,
    pub sessions: MacSessions,
    pub settings: Option<MacSettings>,
    pub presets: Option<Vec<MacPreset>>,
    pub stuck: Option<Vec<MacStuckCrossing>>,
    pub computer: Option<Option<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MacProblem {
    NotLinked,
    NoAnswer,
    Failed(String),
}

pub type MacFuture<'a> = Pin<Box<dyn Future<Output = Result<MacReading, MacProblem>> + Send + 'a>>;

pub trait MacSource: Send + Sync {
    fn read(&self) -> MacFuture<'_>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Link {
    NotLinked,
    Live,
    Stale,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Mood {
    Working,
    NeedsYou,
    Resting,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MacAgent {
    pub session: Option<String>,
    pub name: String,
    pub role: Option<AgentRole>,
    pub project: String,
    pub mood: Mood,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MacCardAgent {
    #[serde(flatten)]
    pub agent: MacAgent,
    pub in_terminal: bool,
    pub comes: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MacView {
    pub link: Link,
    pub seen: Option<String>,
    pub problem: Option<String>,
    pub no_answer: bool,
    pub status: Option<MacStatus>,
    pub background: Vec<AgentLine>,
    pub in_terminal: Vec<AgentLine>,
    pub agents: Vec<MacAgent>,
    pub card: Vec<MacCardAgent>,
    pub settings: Option<MacSettings>,
    pub starts: Vec<MacPreset>,
    pub stuck: Vec<StuckCard>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub computer: Option<Option<String>>,
}

impl MacView {
    fn not_linked(problem: Option<String>) -> Self {
        Self {
            link: Link::NotLinked,
            seen: None,
            problem,
            no_answer: false,
            status: None,
            background: Vec::new(),
            in_terminal: Vec::new(),
            agents: Vec::new(),
            card: Vec::new(),
            settings: None,
            starts: Vec::new(),
            stuck: Vec::new(),
            computer: None,
        }
    }

    pub fn home_closed() -> Self {
        Self::not_linked(Some(mac_seen::home_closed().to_owned()))
    }

    pub fn name_of(&self, session: &str) -> Option<String> {
        self.agents
            .iter()
            .find(|agent| agent.session.as_deref() == Some(session))
            .map(|agent| agent.name.clone())
            .or_else(|| {
                self.background
                    .iter()
                    .chain(&self.in_terminal)
                    .find(|line| line.session_id.as_deref() == Some(session))
                    .map(|line| line.label.clone())
            })
    }
}

pub fn ago(seconds: i64) -> String {
    let (minutes, hours) = (seconds % 3600 / 60, seconds / 3600);
    match seconds {
        ..5 => since_then::just_now().to_owned(),
        5..60 => since_then::seconds(&seconds.to_string()),
        60..3600 => since_then::minutes(&minutes.to_string()),
        3600..86_400 if minutes == 0 => since_then::hours(&hours.to_string()),
        3600..86_400 => since_then::hours_and_minutes(&hours.to_string(), &minutes.to_string()),
        _ => since_then::days(
            &(seconds / 86_400).to_string(),
            &(seconds % 86_400 / 3600).to_string(),
        ),
    }
}

fn shown(state: &str) -> Shown {
    match state {
        "ready" => Shown::Ready,
        "working" => Shown::Working,
        "waiting" => Shown::Waiting,
        "needsYou" => Shown::NeedsYou,
        "leftWaiting" => Shown::LeftWaiting,
        "asleep" => Shown::Asleep,
        "stopped" => Shown::Stopped,
        "failed" => Shown::Failed,
        _ => Shown::Unknown,
    }
}

fn label(session: &MacSession) -> String {
    session
        .name
        .clone()
        .filter(|name| !name.is_empty())
        .or_else(|| session.short_id.clone())
        .unwrap_or_else(|| opening_refused::nameless().to_owned())
}

fn role(session: &MacSession) -> Option<AgentRole> {
    session.name.as_deref().and_then(AgentRole::from_name)
}

fn line(session: &MacSession) -> AgentLine {
    let label = label(session);
    let id = session
        .session
        .clone()
        .or_else(|| session.short_id.clone())
        .unwrap_or_else(|| format!("{label}\n{}\n{}", session.folder, session.started_at));
    AgentLine {
        id,
        label,
        folder: session.folder.clone(),
        folder_name: folder_name(&session.folder),
        short_id: session.short_id.clone(),
        session_id: session.session.clone(),
        shown: shown(&session.state),
        in_terminal: session.kind == "terminal",
        can_resume: false,
        end_action: None,
        attach_command: None,
        resume_command: None,
        opens_terminal: false,
        goes_to_terminal: false,
        parked: None,
        running_since_ms: None,
        is_alive: false,
        role: role(session),
    }
}

fn agent(session: &MacSession) -> MacAgent {
    let mood = if session.state == "needsYou" {
        Mood::NeedsYou
    } else if session.state == "working" {
        Mood::Working
    } else {
        Mood::Resting
    };
    MacAgent {
        session: session.session.clone(),
        name: label(session),
        role: role(session),
        project: folder_name(&session.folder),
        mood,
    }
}

fn card_agent(session: &MacSession) -> MacCardAgent {
    let agent = agent(session);
    MacCardAgent {
        in_terminal: session.kind == "terminal",
        comes: is_on_the_ponte(session),
        agent,
    }
}

fn is_on_the_ponte(session: &MacSession) -> bool {
    session.kind == "background"
        && matches!(
            session.state.as_str(),
            "ready" | "working" | "waiting" | "needsYou"
        )
}

fn view_of(
    reading: &MacReading,
    link: Link,
    seen: Option<String>,
    problem: Option<String>,
    elapsed: i64,
) -> MacView {
    let mut sessions: Vec<&MacSession> = reading
        .sessions
        .sessions
        .iter()
        .filter(|session| matches!(session.kind.as_str(), "background" | "terminal"))
        .collect();
    sessions.sort_by_key(|session| std::cmp::Reverse(session.started_at));
    let (in_terminal, background): (Vec<AgentLine>, Vec<AgentLine>) = sessions
        .iter()
        .map(|session| line(session))
        .partition(|line| line.in_terminal);
    let agents = sessions
        .iter()
        .filter(|session| is_on_the_ponte(session))
        .map(|session| agent(session))
        .collect();
    let (terminal, away): (Vec<&MacSession>, Vec<&MacSession>) = sessions
        .iter()
        .partition(|session| session.kind == "terminal");
    let card = away.into_iter().chain(terminal).map(card_agent).collect();
    MacView {
        link,
        seen,
        problem: problem.or_else(|| reading.sessions.problem.clone()),
        no_answer: false,
        status: Some(reading.status.clone()),
        background,
        in_terminal,
        agents,
        card,
        settings: reading.settings.as_ref().map(MacSettings::names_only),
        starts: reading
            .presets
            .iter()
            .flatten()
            .filter(|preset| preset.open_from_outside)
            .cloned()
            .collect(),
        stuck: reading
            .stuck
            .iter()
            .flatten()
            .map(|crossing| StuckCard::of(crossing, elapsed))
            .collect(),
        computer: reading.computer.clone(),
    }
}

pub const SETTINGS_ACTION: &str = "mac.settings";
pub const PRESETS_ACTION: &str = "mac.presets";
pub const STUCK_ACTION: &str = "mac.stuck";
pub const COMPUTER_ACTION: &str = "elo.computer";
pub const START_ACTION: &str = "session.start";

pub trait MacAsk {
    fn announced(&self) -> &[String];
    fn ask<T: DeserializeOwned + Send>(
        &self,
        command: &Command,
    ) -> impl Future<Output = Result<T, EloError>> + Send;
}

impl MacAsk for EloClient {
    fn announced(&self) -> &[String] {
        &self.mac().actions
    }

    fn ask<T: DeserializeOwned + Send>(
        &self,
        command: &Command,
    ) -> impl Future<Output = Result<T, EloError>> + Send {
        EloClient::ask(self, command)
    }
}

fn problem_of(error: EloError) -> MacProblem {
    match error {
        EloError::Closed
        | EloError::Bye(_)
        | EloError::Io(_)
        | EloError::Silent
        | EloError::Replaced => MacProblem::NotLinked,
        EloError::TimedOut => MacProblem::NoAnswer,
        EloError::Refused(failure) => MacProblem::Failed(failure.message),
        EloError::TooLong
        | EloError::BadLine
        | EloError::OtherVersion
        | EloError::BadResult
        | EloError::NotSignable => MacProblem::Failed(mac_seen::unknown_answer().to_owned()),
    }
}

pub struct Missed {
    pub action: &'static str,
    pub error: EloError,
}

async fn asked<T: DeserializeOwned + Send>(
    mac: &impl MacAsk,
    command: Command,
) -> Result<T, Missed> {
    mac.ask(&command).await.map_err(|error| Missed {
        action: command.action(),
        error,
    })
}

async fn who_it_is(mac: &impl MacAsk, ours: Option<Option<String>>) -> Option<Option<String>> {
    if !mac
        .announced()
        .iter()
        .any(|action| action == COMPUTER_ACTION)
    {
        return Some(None);
    }
    let ask = Command::EloComputer(OfComputer { computer: ours });
    let said = mac.ask::<OfComputer>(&ask).await;
    said.ok().and_then(OfComputer::checked)
}

pub async fn read_traced(
    mac: &impl MacAsk,
    ours: Option<Option<String>>,
) -> Result<MacReading, Missed> {
    let computer = who_it_is(mac, ours).await;
    let status = asked(mac, Command::MacStatus(NoArgs {})).await?;
    let sessions = asked(mac, Command::MacSessions(NoArgs {})).await?;
    let settings = if mac
        .announced()
        .iter()
        .any(|action| action == SETTINGS_ACTION)
    {
        Some(asked(mac, Command::MacSettings(NoArgs {})).await?)
    } else {
        None
    };
    let starts = [PRESETS_ACTION, START_ACTION]
        .iter()
        .all(|wanted| mac.announced().iter().any(|action| action == wanted));
    let presets = if starts {
        let read: MacPresets = asked(mac, Command::MacPresets(NoArgs {})).await?;
        Some(read.presets)
    } else {
        None
    };
    let stuck = if mac.announced().iter().any(|action| action == STUCK_ACTION) {
        let read: MacStuck = asked(mac, Command::MacStuck(NoArgs {})).await?;
        Some(read.crossings)
    } else {
        None
    };
    Ok(MacReading {
        status,
        sessions,
        settings,
        presets,
        stuck,
        computer,
    })
}

pub async fn read_over_elo(mac: &impl MacAsk) -> Result<MacReading, MacProblem> {
    read_traced(mac, None)
        .await
        .map_err(|missed| problem_of(missed.error))
}

pub const MAC_TICK: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moment {
    pub steady: Instant,
    pub wall: Stamp,
}

impl Moment {
    pub fn now() -> Self {
        Self {
            steady: Instant::now(),
            wall: Stamp::now(),
        }
    }
}

pub fn woke(before: Stamp, now: Stamp, tick: Duration) -> bool {
    let expected = i64::try_from(tick.as_secs()).unwrap_or(i64::MAX);
    now.unix().saturating_sub(before.unix()) > expected.saturating_add(30)
}

fn age(read_at: Moment, now: Moment) -> Option<Duration> {
    let steady = now.steady.checked_duration_since(read_at.steady)?;
    let wall = u64::try_from(now.wall.unix().saturating_sub(read_at.wall.unix()))
        .map_or(Duration::ZERO, Duration::from_secs);
    Some(steady.max(wall))
}

#[derive(Default)]
struct Watched {
    last: Option<(MacReading, Moment)>,
    problem: Option<MacProblem>,
}

#[derive(Default)]
pub struct MacWatch {
    watched: Mutex<Watched>,
}

impl MacWatch {
    pub async fn refresh(&self, source: &dyn MacSource, now: Moment) {
        let read = source.read().await;
        let mut watched = self.watched.lock().unwrap_or_else(PoisonError::into_inner);
        match read {
            Ok(reading) => {
                watched.last = Some((reading, now));
                watched.problem = None;
            }
            Err(problem) => watched.problem = Some(problem),
        }
    }

    pub fn view(&self, now: Moment) -> MacView {
        let watched = self.watched.lock().unwrap_or_else(PoisonError::into_inner);
        let problem = watched.problem.as_ref().map(|problem| match problem {
            MacProblem::NotLinked => mac_seen::link_lost().to_owned(),
            MacProblem::NoAnswer => mac_seen::no_answer().to_owned(),
            MacProblem::Failed(why) => why.clone(),
        });
        let no_answer = matches!(watched.problem, Some(MacProblem::NoAnswer));
        let Some((reading, read_at)) = &watched.last else {
            return MacView {
                no_answer,
                ..MacView::not_linked(match &watched.problem {
                    Some(MacProblem::Failed(why)) => Some(why.clone()),
                    Some(MacProblem::NoAnswer) => Some(mac_seen::no_answer_yet().to_owned()),
                    Some(MacProblem::NotLinked) | None => None,
                })
            };
        };
        let age = age(*read_at, now);
        let elapsed = age.map_or(0, |age| i64::try_from(age.as_secs()).unwrap_or(i64::MAX));
        let link = match age {
            Some(age) if watched.problem.is_none() && age <= MAC_FRESH_FOR => Link::Live,
            _ => Link::Stale,
        };
        let seen = (link == Link::Stale).then(|| ago(elapsed));
        MacView {
            no_answer,
            ..view_of(reading, link, seen, problem, elapsed)
        }
    }
}

pub fn due(last_read: Option<Moment>, last_tick: Moment, now: Moment) -> bool {
    let Some(read) = last_read else {
        return true;
    };
    now.steady
        .checked_duration_since(read.steady)
        .is_none_or(|since| since >= MAC_READ_EVERY)
        || woke(last_tick.wall, now.wall, MAC_TICK)
}

pub struct NoElo;

impl MacSource for NoElo {
    fn read(&self) -> MacFuture<'_> {
        Box::pin(std::future::ready(Err(MacProblem::NotLinked)))
    }
}

pub struct MacLink {
    watch: MacWatch,
    source: std::sync::Arc<dyn MacSource>,
    reading: tokio::sync::Mutex<()>,
}

impl MacLink {
    pub fn new(source: std::sync::Arc<dyn MacSource>) -> Self {
        Self {
            watch: MacWatch::default(),
            source,
            reading: tokio::sync::Mutex::new(()),
        }
    }

    pub fn view(&self) -> MacView {
        self.watch.view(Moment::now())
    }

    pub async fn look_now(&self) -> MacView {
        self.refresh_once(Moment::now()).await;
        self.view()
    }

    async fn refresh_once(&self, now: Moment) {
        match self.reading.try_lock() {
            Ok(_turn) => self.watch.refresh(self.source.as_ref(), now).await,
            Err(_reading) => drop(self.reading.lock().await),
        }
    }

    pub async fn watch_forever(&self) {
        let mut last_read = None;
        let mut last_tick = Moment::now();
        loop {
            let now = Moment::now();
            if due(last_read, last_tick, now) {
                self.refresh_once(now).await;
                last_read = Some(now);
            }
            last_tick = now;
            tokio::time::sleep(MAC_TICK).await;
        }
    }
}

#[cfg(test)]
mod tests;
