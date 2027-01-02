mod accept;
pub(crate) mod checks;
mod falls;
mod fresh;
mod kept;
mod launch;
mod message;
mod pty;
mod reading;
#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Mutex;
use std::sync::{Arc, PoisonError};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::claude::{
    CLAUDE_MISSING, ClaudeHost, FOLDER_MISSING, MAX_WINDOWS_COMMAND_LINE, windows_command_line,
};
use crate::command::{CommandResult, CommandRunner};
use crate::computer::Computer;
use crate::models::{self, ModelList};
use crate::words::opening::{
    paused_agents, session_errors, session_errors_on_windows, session_steps,
};

pub use accept::{Marked, Outcome, PromptTerminal, Timing, answer_prompt, look};
pub use checks::{folder_problem, is_valid_short_id};
use falls::Falls;
use kept::LastMoment;
pub use kept::Left;
pub use launch::{
    NewSession, OpenAsk, OpenOutcome, OpenRequest, PersonStep, Refusal, explain, home_folder_text,
    is_home_folder, live_names, needs_bypass_accept, needs_trust, open, options, person_step,
    powershell_command, request, suggest_name, suggested_name,
};
pub use message::{
    MessageAnswer, MessageOutcome, MessageTyper, PtyTyper, SaysSent, Tone, TypeFuture,
};
pub use pty::{PtyAccepter, PtyTerminal, answer_in_terminal};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    Interactive,
    Background,
    Other(String),
}

impl From<&str> for Kind {
    fn from(raw: &str) -> Self {
        match raw {
            "interactive" => Self::Interactive,
            "background" => Self::Background,
            other => Self::Other(other.to_owned()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    Fresh,
    Working,
    Blocked,
    Done,
    Failed,
    Stopped,
    Other(String),
}

impl From<&str> for State {
    fn from(raw: &str) -> Self {
        match raw {
            "working" => Self::Working,
            "blocked" => Self::Blocked,
            "done" => Self::Done,
            "failed" => Self::Failed,
            "stopped" => Self::Stopped,
            other => Self::Other(other.to_owned()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Busy,
    Waiting,
    Idle,
    Other(String),
}

impl From<&str> for Status {
    fn from(raw: &str) -> Self {
        match raw {
            "busy" => Self::Busy,
            "waiting" => Self::Waiting,
            "idle" => Self::Idle,
            other => Self::Other(other.to_owned()),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Session {
    pub short_id: Option<String>,
    pub session_id: Option<String>,
    pub name: Option<String>,
    pub cwd: String,
    pub kind: Kind,
    pub state: Option<State>,
    pub pid: Option<i64>,
    pub status: Option<Status>,
    pub waiting_for: Option<String>,
    pub started_at_ms: Option<f64>,
}

impl Session {
    pub const fn is_alive(&self) -> bool {
        self.pid.is_some()
    }

    pub fn asks_permission(&self) -> bool {
        self.waiting_for
            .as_deref()
            .is_some_and(|what| what.contains("permission"))
    }

    fn has_ended(&self) -> bool {
        matches!(self.state, Some(State::Done | State::Stopped))
    }

    pub fn is_asleep(&self) -> bool {
        self.kind == Kind::Background
            && self.pid.is_none()
            && matches!(
                self.state,
                Some(State::Fresh | State::Working | State::Blocked | State::Done)
            )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SessionList {
    pub computer: Computer,
    pub sessions: Vec<Session>,
    pub problem: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Up {
    #[default]
    Running,
    NotYet,
    Failed,
    #[serde(other)]
    Unseen,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartedSession {
    pub short_id: String,
    pub session_id: Option<String>,
    pub name: Option<String>,
    pub note: Option<String>,
    pub copy: bool,
    pub without_reading: Option<String>,
    pub seen: Up,
}

impl StartedSession {
    pub const fn is_copy(&self) -> bool {
        self.copy
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Woken {
    Back(StartedSession),
    AlreadyRunning(Option<CopyStop>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WokenByHand {
    pub woken: Woken,
    pub left: Left,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyStop {
    pub short_id: String,
    pub problem: Option<SessionError>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionStart {
    pub name: String,
    pub folder: String,
    pub prompt: Option<String>,
    pub options: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionResume {
    pub session_id: String,
    pub folder: Option<String>,
    pub message: Option<String>,
    pub options: Vec<String>,
    pub name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionError {
    Invalid(String),
    ClaudeMissing,
    FolderMissing(String),
    StillRunning(String),
    NotFound(String),
    NotBack(String),
    TimedOut(String),
    MayHaveOpened(String),
    Failed(String),
}

impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(why) | Self::MayHaveOpened(why) | Self::Failed(why) => f.write_str(why),
            Self::ClaudeMissing => f.write_str(session_errors::claude_missing()),
            Self::NotBack(why) => f.write_str(&session_errors::not_back(why)),
            Self::FolderMissing(folder) => f.write_str(&session_errors::folder_missing(folder)),
            Self::StillRunning(id) => f.write_str(&session_errors::still_running(id)),
            Self::NotFound(id) => f.write_str(&session_errors::not_found(id)),
            Self::TimedOut(what) => f.write_str(&session_steps::timed_out(what)),
        }
    }
}

impl std::error::Error for SessionError {}

pub type AcceptFuture<'a> = Pin<Box<dyn Future<Output = bool> + Send + 'a>>;

pub trait WarningAccepter: Send + Sync {
    fn accept<'a>(&'a self, step: PersonStep, folder: &'a str) -> AcceptFuture<'a>;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct NoAccepter;

impl WarningAccepter for NoAccepter {
    fn accept<'a>(&'a self, _step: PersonStep, _folder: &'a str) -> AcceptFuture<'a> {
        Box::pin(std::future::ready(false))
    }
}

#[derive(Debug, Clone)]
pub struct SessionsConfig {
    pub list_timeout: Duration,
    pub start_timeout: Duration,
    pub stop_timeout: Duration,
    pub stop_all_timeout: Duration,
    pub came_back_wait: Duration,
    pub seen_within: Duration,
    pub settles_within: Duration,
    pub accepts: HashSet<PersonStep>,
}

impl Default for SessionsConfig {
    fn default() -> Self {
        Self {
            list_timeout: Duration::from_secs(15),
            start_timeout: Duration::from_secs(90),
            stop_timeout: Duration::from_secs(30),
            stop_all_timeout: Duration::from_secs(60),
            came_back_wait: Duration::from_secs(1),
            seen_within: Duration::from_secs(10),
            settles_within: Duration::from_secs(10),
            accepts: HashSet::new(),
        }
    }
}

const CAME_BACK_LOOKS: usize = 5;

enum NotUp {
    Seen(&'static str),
    Unread(String),
}

impl From<NotUp> for SessionError {
    fn from(why: NotUp) -> Self {
        Self::NotBack(match why {
            NotUp::Seen(why) => why.to_owned(),
            NotUp::Unread(why) => why,
        })
    }
}

type Opened<'a> = &'a (dyn Fn(&Session) -> bool + Send + Sync);

#[derive(Clone)]
pub struct Sessions {
    host: ClaudeHost,
    runner: Arc<dyn CommandRunner>,
    accepter: Arc<dyn WarningAccepter>,
    typer: Arc<dyn MessageTyper>,
    config: SessionsConfig,
    falls: Falls,
}

impl Sessions {
    pub fn new(host: ClaudeHost, runner: Arc<dyn CommandRunner>) -> Self {
        Self {
            host,
            runner,
            accepter: Arc::new(NoAccepter),
            typer: Arc::new(PtyTyper),
            config: SessionsConfig::default(),
            falls: Falls::default(),
        }
    }

    #[must_use]
    pub fn with_config(mut self, config: SessionsConfig) -> Self {
        self.config = config;
        self
    }

    #[must_use]
    pub fn with_accepter(mut self, accepter: Arc<dyn WarningAccepter>) -> Self {
        self.accepter = accepter;
        self
    }

    #[must_use]
    pub fn with_typer(mut self, typer: Arc<dyn MessageTyper>) -> Self {
        self.typer = typer;
        self
    }

    #[must_use]
    pub fn accepting(&self, steps: HashSet<PersonStep>) -> Self {
        let mut sessions = self.clone();
        sessions.config.accepts = steps;
        sessions
    }

    pub const fn computer(&self) -> Computer {
        self.host.computer
    }

    pub fn claude_program(&self) -> Option<&str> {
        self.host.claude.as_deref()
    }

    pub async fn list(&self) -> SessionList {
        let (sessions, problem) = match self.listed().await {
            Ok(sessions) => (sessions, None),
            Err(error) => (Vec::new(), Some(error.to_string())),
        };
        SessionList {
            computer: self.computer(),
            sessions,
            problem,
        }
    }

    async fn list_once_settled(&self, session_id: &str) -> SessionList {
        let within = self.config.settles_within;
        loop {
            let listed = self.list().await;
            let is_settling = listed.sessions.iter().any(|session| {
                session.session_id.as_deref() == Some(session_id)
                    && self.falls.is_settling(session, within)
            });
            if !is_settling {
                return listed;
            }
            tokio::time::sleep(self.config.came_back_wait).await;
        }
    }

    pub async fn listed(&self) -> Result<Vec<Session>, SessionError> {
        let result = self
            .claude(
                &["agents", "--json", "--all"],
                None,
                self.config.list_timeout,
                Lifetime::WithBridge,
            )
            .await;
        if let Some(error) = error_of(&result, session_steps::listing(), None) {
            return Err(error);
        }
        let sessions = checks::parse_list(&result.stdout).ok_or_else(|| {
            SessionError::Failed(session_steps::strange_list(self.computer().name()))
        })?;
        let home = self.host.home.as_deref();
        self.falls
            .remember(home.map(std::path::Path::new), &sessions);
        self.falls.watch(&sessions);
        Ok(fresh::marked(sessions, home))
    }

    pub(crate) async fn models(&self, timeout: Duration) -> Option<ModelList> {
        let arguments = models::ARGUMENTS.map(str::to_owned);
        let request = self.host.request(&arguments, None, timeout).ok()?;
        let result = self
            .runner
            .run(request.with_stdin(models::QUESTION).dying_with_the_bridge())
            .await;
        result
            .succeeded()
            .then(|| ModelList::answer_in(&result.stdout))
            .flatten()
    }

    pub async fn start(&self, request: &SessionStart) -> Result<StartedSession, SessionError> {
        let problem = checks::name_problem(&request.name)
            .or_else(|| checks::folder_problem(self.computer(), &request.folder))
            .or_else(|| request.prompt.as_deref().and_then(checks::prompt_problem))
            .or_else(|| checks::options_problem(&request.options));
        if let Some(problem) = problem {
            return Err(SessionError::Invalid(problem));
        }
        let mut arguments = vec!["--bg".to_owned(), "--name".to_owned(), request.name.clone()];
        arguments.extend(request.options.iter().cloned());
        arguments.extend(request.prompt.clone());
        let name = request.name.clone();
        let began = Instant::now();
        let started = self
            .launch(
                &arguments,
                &request.folder,
                session_steps::opening(),
                &move |session| {
                    session.name.as_deref() == Some(name.as_str()) && session.is_alive()
                },
            )
            .await?;
        let left = self.config.start_timeout.saturating_sub(began.elapsed());
        let seen = self
            .seen(&started.short_id, left.min(self.config.seen_within))
            .await;
        Ok(StartedSession { seen, ..started })
    }

    async fn seen(&self, short_id: &str, within: Duration) -> Up {
        let began = Instant::now();
        loop {
            let listed = self.list().await;
            let opened = listed
                .sessions
                .iter()
                .find(|session| session.short_id.as_deref() == Some(short_id));
            let seen = match opened {
                Some(session) if session.is_alive() => Up::Running,
                Some(session) => match session.state {
                    Some(State::Done | State::Stopped) => Up::Running,
                    Some(State::Failed) => Up::Failed,
                    _ => Up::NotYet,
                },
                None => Up::Unseen,
            };
            if matches!(seen, Up::Running | Up::Failed) || began.elapsed() >= within {
                return seen;
            }
            tokio::time::sleep(self.config.came_back_wait).await;
        }
    }

    pub async fn resume(&self, request: &SessionResume) -> Result<StartedSession, SessionError> {
        self.resume_saying(request, &|_| request.message.clone())
            .await
    }

    async fn resume_saying(
        &self,
        request: &SessionResume,
        says: &(dyn Fn(Option<&Session>) -> Option<String> + Sync),
    ) -> Result<StartedSession, SessionError> {
        if !checks::is_valid_session_id(&request.session_id) {
            return Err(SessionError::Invalid(session_errors::invalid_agent(
                &request.session_id,
            )));
        }
        let message = request.message.as_deref();
        let problem = message
            .and_then(checks::prompt_problem)
            .or_else(|| checks::options_problem(&request.options))
            .or_else(|| request.name.as_deref().and_then(checks::kept_name_problem));
        if let Some(problem) = problem {
            return Err(SessionError::Invalid(problem));
        }
        let listed = self.list_once_settled(&request.session_id).await;
        if let Some(problem) = listed.problem {
            return Err(SessionError::Failed(problem));
        }
        let known = listed
            .sessions
            .iter()
            .find(|session| session.session_id.as_deref() == Some(request.session_id.as_str()));
        if known.is_some_and(Session::is_alive) {
            return Err(SessionError::StillRunning(request.session_id.clone()));
        }
        let Some(folder) = request
            .folder
            .clone()
            .or_else(|| known.map(|session| session.cwd.clone()))
        else {
            return Err(SessionError::NotFound(request.session_id.clone()));
        };
        if let Some(problem) = checks::folder_problem(self.computer(), &folder) {
            return Err(SessionError::Invalid(problem));
        }
        let mut arguments = vec![
            "--resume".to_owned(),
            request.session_id.clone(),
            "--bg".to_owned(),
        ];
        if known.is_none() {
            if let Some(name) = &request.name {
                arguments.push("--name".to_owned());
                arguments.push(name.clone());
            }
            arguments.extend(request.options.iter().cloned());
        }
        arguments.extend(says(known));
        let before = known.map(|session| self.last_moment(session));
        let id = request.session_id.clone();
        let started = self
            .launch(
                &arguments,
                &folder,
                session_steps::resuming(),
                &move |session| {
                    session.session_id.as_deref() == Some(id.as_str()) && session.is_alive()
                },
            )
            .await?;
        let back = self.came_back(&request.session_id, started, before);
        Ok(back.await?)
    }

    pub async fn wake(&self, request: &SessionResume) -> Result<Woken, SessionError> {
        let resumed = self.resume(request).await;
        self.settled(resumed, &request.session_id).await
    }

    pub async fn wake_parked(
        &self,
        request: &SessionResume,
        left: Option<Left>,
    ) -> Result<WokenByHand, SessionError> {
        let parked = left.unwrap_or(Left::Unsure);
        let (resumed, left) = self.resume_unless_asking(request, parked).await;
        let woken = self.settled(resumed, &request.session_id).await?;
        Ok(WokenByHand { woken, left })
    }

    async fn settled(
        &self,
        resumed: Result<StartedSession, SessionError>,
        session_id: &str,
    ) -> Result<Woken, SessionError> {
        match resumed {
            Ok(started)
                if started.is_copy() && self.is_running(session_id).await.unwrap_or(false) =>
            {
                Ok(self.without_the_copy(started).await)
            }
            Ok(started) => Ok(Woken::Back(started)),
            Err(SessionError::StillRunning(_)) => Ok(Woken::AlreadyRunning(None)),
            Err(error) => Err(error),
        }
    }

    pub async fn wake_by_hand(&self, session_id: &str) -> Result<WokenByHand, SessionError> {
        let request = SessionResume {
            session_id: session_id.to_owned(),
            folder: None,
            message: Some(paused_agents::resume_message().to_owned()),
            options: Vec::new(),
            name: None,
        };
        let (resumed, left) = self.resume_unless_asking(&request, Left::Going).await;
        let woken = match resumed {
            Ok(started) if started.is_copy() => match self.is_running(session_id).await {
                Ok(true) => self.without_the_copy(started).await,
                Ok(false) => Woken::Back(started),
                Err(why) => {
                    return Err(SessionError::NotBack(session_errors::list_unchecked(
                        &why.to_string(),
                    )));
                }
            },
            Ok(started) => Woken::Back(started),
            Err(SessionError::StillRunning(_)) => Woken::AlreadyRunning(None),
            Err(error) => return Err(error),
        };
        Ok(WokenByHand { woken, left })
    }

    async fn resume_unless_asking(
        &self,
        request: &SessionResume,
        before: Left,
    ) -> (Result<StartedSession, SessionError>, Left) {
        let found = Mutex::new(before);
        let says = |known: Option<&Session>| {
            let left = match known {
                Some(session) if !session.has_ended() => self.what_it_left(session),
                _ => before,
            };
            *found.lock().unwrap_or_else(PoisonError::into_inner) = left;
            request.message.clone().filter(|_| left == Left::Going)
        };
        let resumed = self.resume_saying(request, &says).await;
        let left = *found.lock().unwrap_or_else(PoisonError::into_inner);
        (resumed, left)
    }

    pub fn left_when_parked(&self, session: &Session) -> Left {
        let listed = self.what_it_left(session);
        let saved = self.last_moment(session).map(|last| last.left());
        let is_waiting = session.status == Some(Status::Waiting) || session.waiting_for.is_some();
        if listed == Left::New || saved == Some(Left::New) {
            Left::New
        } else if is_waiting || listed == Left::Asking || saved == Some(Left::Asking) {
            Left::Asking
        } else {
            listed
        }
    }

    fn what_it_left(&self, session: &Session) -> Left {
        match session.state {
            Some(State::Blocked) => Left::Asking,
            Some(State::Fresh) => Left::New,
            Some(State::Failed) => self
                .saved_state(session)
                .map_or(Left::Unsure, |(home, id)| self.falls.left(home, id)),
            Some(State::Working | State::Done | State::Stopped) => Left::Going,
            Some(State::Other(_)) | None => Left::Unsure,
        }
    }

    fn last_moment(&self, session: &Session) -> Option<LastMoment> {
        let (home, short_id) = self.saved_state(session)?;
        LastMoment::read(home, short_id)
    }

    fn saved_state<'a>(&'a self, session: &'a Session) -> Option<(&'a std::path::Path, &'a str)> {
        let home = self.host.home.as_deref().map(std::path::Path::new)?;
        let short_id = session
            .short_id
            .as_deref()
            .filter(|id| crate::agents::is_attach_id(id))?;
        Some((home, short_id))
    }

    async fn without_the_copy(&self, copy: StartedSession) -> Woken {
        let problem = self.stop(&copy.short_id).await.err();
        Woken::AlreadyRunning(Some(CopyStop {
            short_id: copy.short_id,
            problem,
        }))
    }

    async fn is_running(&self, session_id: &str) -> Result<bool, SessionError> {
        let listed = self.listed().await?;
        Ok(listed
            .iter()
            .any(|session| session.session_id.as_deref() == Some(session_id) && session.is_alive()))
    }

    async fn came_back(
        &self,
        asked: &str,
        started: StartedSession,
        before: Option<Option<LastMoment>>,
    ) -> Result<StartedSession, NotUp> {
        let same = asked.starts_with(started.short_id.as_str());
        let mut looks = 0;
        loop {
            looks += 1;
            let listed = self.list().await;
            if let Some(problem) = listed.problem {
                return Err(NotUp::Unread(session_errors::list_unchecked(&problem)));
            }
            let opened = listed.sessions.into_iter().find(|session| {
                if same {
                    session.session_id.as_deref() == Some(asked)
                } else {
                    session.short_id.as_deref() == Some(started.short_id.as_str())
                }
            });
            let why = match opened {
                Some(session) if session.is_alive() => {
                    return Ok(StartedSession {
                        session_id: session.session_id,
                        copy: !same,
                        ..started
                    });
                }
                Some(session) if session.state == Some(State::Failed) => {
                    let why = session_errors::marked_failed();
                    let fell_now = |before: &Option<LastMoment>| {
                        let now = self.last_moment(&session);
                        now.is_some_and(|now| now.fell_since(before.as_ref()))
                    };
                    if !same || before.as_ref().is_none_or(fell_now) {
                        return Err(NotUp::Seen(why));
                    }
                    why
                }
                Some(_) => session_errors::not_up(),
                None => session_errors::not_listed(),
            };
            if looks >= CAME_BACK_LOOKS {
                return Err(NotUp::Seen(why));
            }
            tokio::time::sleep(self.config.came_back_wait).await;
        }
    }

    pub async fn stop(&self, id: &str) -> Result<(), SessionError> {
        if !checks::is_valid_short_id(id) {
            return Err(SessionError::Invalid(session_errors::invalid_agent(id)));
        }
        let result = self
            .claude(
                &["stop", id],
                None,
                self.config.stop_timeout,
                Lifetime::WithBridge,
            )
            .await;
        error_of(&result, session_steps::stopping(), None).map_or(Ok(()), Err)
    }

    pub fn kept_options(&self, session: &Session, instructions: &[String]) -> Option<Vec<String>> {
        let (home, short_id) = self.saved_state(session)?;
        kept::read(home, short_id, &session.cwd, instructions)
    }

    pub fn works_in_a_worktree(&self, session: &Session) -> bool {
        let home = self.host.home.as_deref().map(std::path::Path::new);
        let short_id = session.short_id.as_deref();
        short_id
            .filter(|id| crate::agents::is_attach_id(id))
            .is_none_or(|id| kept::works_in_a_worktree(home, id, &session.cwd))
    }

    pub async fn remove(&self, id: &str) -> Result<(), SessionError> {
        if !checks::is_valid_short_id(id) {
            return Err(SessionError::Invalid(session_errors::invalid_agent(id)));
        }
        let listed = self.list().await;
        if let Some(problem) = listed.problem {
            return Err(SessionError::Failed(problem));
        }
        let Some(known) = listed
            .sessions
            .iter()
            .find(|session| session.short_id.as_deref() == Some(id))
        else {
            return Err(SessionError::NotFound(id.to_owned()));
        };
        if known.is_alive() {
            return Err(SessionError::Invalid(
                session_errors_on_windows::stop_first(id),
            ));
        }
        if self.works_in_a_worktree(known) {
            return Err(SessionError::Failed(
                session_errors::in_worktree().to_owned(),
            ));
        }
        let result = self
            .claude(
                &["rm", id],
                None,
                self.config.stop_timeout,
                Lifetime::WithBridge,
            )
            .await;
        error_of(&result, "o claude", None).map_or(Ok(()), Err)
    }

    pub async fn stop_all(&self) -> Result<(), SessionError> {
        let result = self
            .claude(
                &["daemon", "stop", "--any"],
                None,
                self.config.stop_all_timeout,
                Lifetime::WithBridge,
            )
            .await;
        error_of(&result, session_steps::turning_off(), None).map_or(Ok(()), Err)
    }

    async fn launch(
        &self,
        arguments: &[String],
        folder: &str,
        what: &str,
        opened: Opened<'_>,
    ) -> Result<StartedSession, SessionError> {
        let (arguments, without_reading) = self.reading_checked(arguments).await;
        let arguments = arguments.as_slice();
        if self.computer() == Computer::Windows
            && windows_command_line(arguments).encode_utf16().count() > MAX_WINDOWS_COMMAND_LINE
        {
            return Err(SessionError::Invalid(
                session_errors::long_command().to_owned(),
            ));
        }
        let mut result = self.attempt(arguments, folder, what, opened).await;
        let mut tried = HashSet::new();
        while let Err(error) = &result {
            let Some(step) = person_step(error) else {
                break;
            };
            if !self.config.accepts.contains(&step)
                || !tried.insert(step)
                || !self.accepter.accept(step, folder).await
            {
                break;
            }
            result = self.attempt(arguments, folder, what, opened).await;
        }
        result.map(|started| StartedSession {
            without_reading,
            ..started
        })
    }

    pub async fn trust(&self, folder: &str) -> bool {
        checks::folder_problem(self.computer(), folder).is_none()
            && self.accepter.accept(PersonStep::TrustFolder, folder).await
    }

    async fn attempt(
        &self,
        arguments: &[String],
        folder: &str,
        what: &str,
        opened: Opened<'_>,
    ) -> Result<StartedSession, SessionError> {
        let borrowed: Vec<&str> = arguments.iter().map(String::as_str).collect();
        let result = self
            .claude(
                &borrowed,
                Some(folder),
                self.config.start_timeout,
                Lifetime::OnItsOwn,
            )
            .await;
        if result.timed_out {
            let listed = self.list().await;
            let found = listed.sessions.into_iter().find(|session| opened(session));
            return match found {
                Some(Session {
                    short_id: Some(short_id),
                    session_id,
                    name,
                    ..
                }) => Ok(StartedSession {
                    short_id,
                    session_id,
                    name,
                    note: None,
                    copy: false,
                    without_reading: None,
                    seen: Up::Running,
                }),
                _ => Err(SessionError::MayHaveOpened(
                    session_steps::timed_out_unseen(what),
                )),
            };
        }
        if let Some(error) = error_of(&result, what, Some(folder)) {
            return Err(error);
        }
        checks::parse_started(&result.stdout)
            .ok_or_else(|| SessionError::MayHaveOpened(session_steps::which_opened(what)))
    }

    async fn claude(
        &self,
        arguments: &[&str],
        folder: Option<&str>,
        timeout: Duration,
        lifetime: Lifetime,
    ) -> CommandResult {
        let owned: Vec<String> = arguments.iter().map(|text| (*text).to_owned()).collect();
        match self.host.request(&owned, folder, timeout) {
            Ok(request) => {
                let request = match lifetime {
                    Lifetime::WithBridge => request.dying_with_the_bridge(),
                    Lifetime::OnItsOwn => request,
                };
                let request = if arguments.first() == Some(&"agents") {
                    request.as_routine()
                } else if arguments.contains(&"--bg") {
                    request.hiding_its_output()
                } else {
                    request
                };
                self.runner.run(request).await
            }
            Err(refused) => refused,
        }
    }
}

#[derive(Clone, Copy)]
enum Lifetime {
    WithBridge,
    OnItsOwn,
}

fn error_of(result: &CommandResult, what: &str, folder: Option<&str>) -> Option<SessionError> {
    if result.timed_out {
        return Some(SessionError::TimedOut(what.to_owned()));
    }
    match result.exit_code {
        0 => None,
        CLAUDE_MISSING => Some(SessionError::ClaudeMissing),
        FOLDER_MISSING => Some(SessionError::FolderMissing(
            folder.unwrap_or("?").to_owned(),
        )),
        code => {
            let mut why = session_steps::failed(what, &code.to_string());
            if let Some(detail) =
                checks::first_line(&result.stderr).or_else(|| checks::first_line(&result.stdout))
            {
                why.push_str(": ");
                why.push_str(detail);
            }
            Some(SessionError::Failed(why))
        }
    }
}
