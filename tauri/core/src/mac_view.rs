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

mod build_alerts;
mod over_elo;
mod read_trail;

pub use build_alerts::{
    ALERT_BODY_UNNAMED, ALERT_TITLE, BuildAlert, BuildAlerts, alert_body, alert_project,
};
pub use over_elo::{CurrentMac, OverElo, mac_source};

pub const MAC_READ_EVERY: Duration = Duration::from_secs(15);
pub const MAC_FRESH_FOR: Duration = Duration::from_secs(45);
pub const NOT_LINKED: &str =
    "Os agentes do Mac aparecem aqui quando as duas Bridges estiverem ligadas.";
pub const LINK_LOST: &str = "O elo com o Mac caiu.";
pub const NO_ANSWER_YET: &str =
    "O Mac está ligado, mas não respondeu. A Bridge de lá pode estar desatualizada.";
pub const NO_ANSWER: &str = "O Mac está ligado, mas não respondeu.";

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

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct MacTask {
    pub id: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MacSeat {
    pub channel: String,
    pub handle: String,
    pub role: Option<String>,
    pub state: Option<String>,
    pub task: Option<MacTask>,
    pub needs_person: bool,
    pub session: Option<String>,
    pub running: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct MacSeats {
    pub channels: bool,
    pub seats: Vec<MacSeat>,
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
    pub channels_role: Option<String>,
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
pub struct MacBuild {
    pub request: String,
    pub repo: String,
    pub commit: String,
    pub command: String,
    pub from: String,
    pub channel: String,
    #[serde(default)]
    pub task: Option<String>,
    pub until: Stamp,
    #[serde(default)]
    pub run: Option<String>,
    #[serde(default)]
    pub branch: Option<String>,
    #[serde(default)]
    pub subject: Option<String>,
    #[serde(default)]
    pub asked: Option<Stamp>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct MacBuilds {
    pub builds: Vec<MacBuild>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildLine {
    pub request: String,
    pub repo: String,
    pub commit: String,
    pub command: String,
    pub from: String,
    pub channel: String,
    pub task: Option<String>,
    pub waits: String,
    pub run: Option<String>,
    pub branch: Option<String>,
    pub subject: Option<String>,
    pub asked: Option<String>,
}

impl BuildLine {
    pub fn title(&self) -> String {
        format!("{}: {} em {}", self.repo, self.command, self.commit)
    }
}

fn build_line(build: &MacBuild, now: Stamp) -> Option<BuildLine> {
    let left = build.until.unix() - now.unix();
    (left > 0).then(|| BuildLine {
        request: build.request.clone(),
        repo: build.repo.clone(),
        commit: build.commit.chars().take(10).collect(),
        command: build.command.clone(),
        from: build.from.clone(),
        channel: build.channel.clone(),
        task: build.task.clone(),
        waits: if left < 60 {
            format!("Espera mais {left} s")
        } else {
            format!("Espera mais {} min", left / 60)
        },
        run: build.run.as_deref().and_then(outside_line),
        branch: build.branch.as_deref().and_then(outside_line),
        subject: build.subject.as_deref().and_then(outside_line),
        asked: build
            .asked
            .map(|asked| ago((now.unix() - asked.unix()).max(0))),
    })
}

pub const OUTSIDE_LINE_MAX: usize = 120;

fn hidden(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{ad}'
                | '\u{600}'..='\u{605}'
                | '\u{61c}'
                | '\u{6dd}'
                | '\u{70f}'
                | '\u{890}'..='\u{891}'
                | '\u{8e2}'
                | '\u{180e}'
                | '\u{200b}'..='\u{200f}'
                | '\u{2028}'..='\u{202e}'
                | '\u{2060}'..='\u{206f}'
                | '\u{e000}'..='\u{f8ff}'
                | '\u{feff}'
                | '\u{fff0}'..='\u{fffb}'
                | '\u{fffe}'..='\u{ffff}'
                | '\u{110bd}'
                | '\u{110cd}'
                | '\u{13430}'..='\u{1343f}'
                | '\u{1bca0}'..='\u{1bca3}'
                | '\u{1d173}'..='\u{1d17a}'
                | '\u{323b0}'..='\u{dffff}'
                | '\u{e0000}'..='\u{e00ff}'
                | '\u{e01f0}'..='\u{10ffff}'
        )
}

pub fn outside_line(text: &str) -> Option<String> {
    let clean: String = text
        .chars()
        .map(|c| if hidden(c) { ' ' } else { c })
        .collect();
    let clean = clean.trim();
    if clean.is_empty() {
        return None;
    }
    if clean.chars().count() <= OUTSIDE_LINE_MAX {
        return Some(clean.to_owned());
    }
    let cut: String = clean.chars().take(OUTSIDE_LINE_MAX).collect();
    Some(format!("{}…", cut.trim_end()))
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

pub const STUCK_NOTE: &str = "O \"Devolver ao Windows\" se faz na Bridge do Mac, por enquanto.";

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
            || "Nenhum passo tinha sido feito.".to_owned(),
            |step| format!("O último passo feito foi \"{step}\"."),
        );
        let reached = if crossing.partly_undone {
            format!("{last} A Bridge já desfez parte dela.")
        } else {
            last
        };
        let seconds = crossing.seconds.max(0).saturating_add(elapsed.max(0));
        Self {
            session: crossing.session.clone(),
            title: format!("A travessia do {} ficou no meio", crossing.agent),
            reached,
            since: format!("Começou {}.", ago(seconds)),
            note: STUCK_NOTE.to_owned(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacReading {
    pub status: MacStatus,
    pub sessions: MacSessions,
    pub seats: MacSeats,
    pub settings: Option<MacSettings>,
    pub builds: Option<Vec<MacBuild>>,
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

pub const HOME_CLOSED: &str = "A Bridge não usa o acesso de casa ao Mac.";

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
    pub task: Option<String>,
    pub mood: Mood,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MacCardAgent {
    #[serde(flatten)]
    pub agent: MacAgent,
    pub under: String,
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
    pub builds: Option<Vec<BuildLine>>,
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
            builds: None,
            starts: Vec::new(),
            stuck: Vec::new(),
            computer: None,
        }
    }

    pub fn home_closed() -> Self {
        Self::not_linked(Some(HOME_CLOSED.to_owned()))
    }

    pub fn build_title(&self, request: &str) -> Result<String, &'static str> {
        self.builds
            .iter()
            .flatten()
            .find(|build| build.request == request)
            .map(BuildLine::title)
            .ok_or(BUILD_GONE)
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
    if seconds < 5 {
        return "agora".to_owned();
    }
    if seconds < 60 {
        return format!("há {seconds} s");
    }
    if seconds < 3600 {
        return format!("há {} min", seconds / 60);
    }
    if seconds < 86_400 {
        let minutes = seconds % 3600 / 60;
        return if minutes == 0 {
            format!("há {} h", seconds / 3600)
        } else {
            format!("há {} h {minutes} min", seconds / 3600)
        };
    }
    format!("há {} d {} h", seconds / 86_400, seconds % 86_400 / 3600)
}

fn shown(state: &str) -> Shown {
    match state {
        "ready" => Shown::Ready,
        "working" => Shown::Working,
        "waiting" => Shown::Waiting,
        "needsYou" => Shown::NeedsYou,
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
        .unwrap_or_else(|| "agente".to_owned())
}

fn seat_of<'a>(session: &MacSession, seats: &'a [MacSeat]) -> Option<&'a MacSeat> {
    session.session.as_deref().and_then(|id| {
        seats
            .iter()
            .find(|seat| seat.session.as_deref() == Some(id))
    })
}

fn mac_role(session: &MacSession, seat: Option<&MacSeat>) -> Option<AgentRole> {
    seat.and_then(|seat| seat.role.as_deref())
        .and_then(|role| AgentRole::from_key(role).or_else(|| AgentRole::from_word(role)))
        .or_else(|| seat.and_then(|seat| AgentRole::from_word(&seat.handle)))
        .or_else(|| session.name.as_deref().and_then(AgentRole::from_word))
}

fn line(session: &MacSession, seats: &[MacSeat]) -> AgentLine {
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
        role: mac_role(session, seat_of(session, seats)),
        seat: None,
    }
}

fn agent(session: &MacSession, seats: &[MacSeat]) -> MacAgent {
    let seat = seat_of(session, seats);
    let name = seat.map_or_else(|| label(session), |seat| format!("@{}", seat.handle));
    let role = mac_role(session, seat);
    let mood = if seat.is_some_and(|seat| seat.needs_person) || session.state == "needsYou" {
        Mood::NeedsYou
    } else if session.state == "working" {
        Mood::Working
    } else {
        Mood::Resting
    };
    MacAgent {
        session: session.session.clone(),
        name,
        role,
        project: folder_name(&session.folder),
        task: seat
            .and_then(|seat| seat.task.as_ref())
            .map(|task| task.title.clone()),
        mood,
    }
}

fn card_agent(session: &MacSession, seats: &[MacSeat]) -> MacCardAgent {
    let agent = agent(session, seats);
    let under = seat_of(session, seats)
        .and_then(|seat| {
            let state = seat.state.as_deref()?;
            Some(seat.task.as_ref().map_or_else(
                || {
                    if state == "idle" {
                        "descansando".to_owned()
                    } else {
                        "sem tarefa".to_owned()
                    }
                },
                |task| task.title.clone(),
            ))
        })
        .unwrap_or_else(|| agent.project.clone());
    MacCardAgent {
        under,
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
    now: Stamp,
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
        .map(|session| line(session, &reading.seats.seats))
        .partition(|line| line.in_terminal);
    let agents = sessions
        .iter()
        .filter(|session| is_on_the_ponte(session))
        .map(|session| agent(session, &reading.seats.seats))
        .collect();
    let (terminal, away): (Vec<&MacSession>, Vec<&MacSession>) = sessions
        .iter()
        .partition(|session| session.kind == "terminal");
    let card = away
        .into_iter()
        .chain(terminal)
        .map(|session| card_agent(session, &reading.seats.seats))
        .collect();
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
        builds: reading.builds.as_ref().map(|builds| {
            builds
                .iter()
                .filter_map(|build| build_line(build, now))
                .collect()
        }),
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
pub const BUILDS_ACTION: &str = "build.pending";
pub const BUILD_GONE: &str = "Esse pedido não espera mais.";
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
        | EloError::NotSignable => MacProblem::Failed(
            "O Mac respondeu num formato que esta Bridge não conhece.".to_owned(),
        ),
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
    let seats = asked(mac, Command::MacSeats(NoArgs {})).await?;
    let settings = if mac
        .announced()
        .iter()
        .any(|action| action == SETTINGS_ACTION)
    {
        Some(asked(mac, Command::MacSettings(NoArgs {})).await?)
    } else {
        None
    };
    let builds = if mac.announced().iter().any(|action| action == BUILDS_ACTION) {
        let pending: MacBuilds = asked(mac, Command::BuildPending(NoArgs {})).await?;
        Some(pending.builds)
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
        seats,
        settings,
        builds,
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

    pub fn waiting_builds(&self) -> Vec<MacBuild> {
        let watched = self.watched.lock().unwrap_or_else(PoisonError::into_inner);
        if watched.problem.is_some() {
            return Vec::new();
        }
        watched
            .last
            .as_ref()
            .and_then(|(reading, _)| reading.builds.clone())
            .unwrap_or_default()
    }

    pub fn view(&self, now: Moment) -> MacView {
        let watched = self.watched.lock().unwrap_or_else(PoisonError::into_inner);
        let problem = watched.problem.as_ref().map(|problem| match problem {
            MacProblem::NotLinked => LINK_LOST.to_owned(),
            MacProblem::NoAnswer => NO_ANSWER.to_owned(),
            MacProblem::Failed(why) => why.clone(),
        });
        let no_answer = matches!(watched.problem, Some(MacProblem::NoAnswer));
        let Some((reading, read_at)) = &watched.last else {
            return MacView {
                no_answer,
                ..MacView::not_linked(match &watched.problem {
                    Some(MacProblem::Failed(why)) => Some(why.clone()),
                    Some(MacProblem::NoAnswer) => Some(NO_ANSWER_YET.to_owned()),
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
            ..view_of(reading, link, seen, problem, elapsed, now.wall)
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
    alerts: BuildAlerts,
}

impl MacLink {
    pub fn new(source: std::sync::Arc<dyn MacSource>) -> Self {
        Self {
            watch: MacWatch::default(),
            source,
            reading: tokio::sync::Mutex::new(()),
            alerts: BuildAlerts::default(),
        }
    }

    pub fn view(&self) -> MacView {
        self.watch.view(Moment::now())
    }

    pub async fn look_now(&self) -> MacView {
        self.refresh_once(Moment::now()).await;
        self.view()
    }

    pub async fn read_once(&self, now: Moment) -> Vec<BuildAlert> {
        self.refresh_once(now).await;
        self.alerts.fresh(&self.watch.waiting_builds(), now.wall)
    }

    async fn refresh_once(&self, now: Moment) {
        match self.reading.try_lock() {
            Ok(_turn) => self.watch.refresh(self.source.as_ref(), now).await,
            Err(_reading) => drop(self.reading.lock().await),
        }
    }

    pub fn clicked(&self, id: i32) -> Option<String> {
        self.alerts.clicked(id)
    }

    pub fn unseen_build(&self) -> Option<String> {
        self.alerts
            .unseen(&self.watch.waiting_builds(), Stamp::now())
    }

    pub fn builds_seen(&self) {
        self.alerts.all_seen();
    }

    pub async fn watch_forever(&self, alert: &(dyn Fn(BuildAlert) + Send + Sync)) {
        let mut last_read = None;
        let mut last_tick = Moment::now();
        loop {
            let now = Moment::now();
            if due(last_read, last_tick, now) {
                for fresh in self.read_once(now).await {
                    alert(fresh);
                }
                last_read = Some(now);
            }
            last_tick = now;
            tokio::time::sleep(MAC_TICK).await;
        }
    }
}

#[cfg(test)]
mod tests;
