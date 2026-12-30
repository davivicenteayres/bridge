use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::command::{CommandRequest, CommandResult, CommandRunner, Secret};
use crate::history::HistoryStore;
use crate::parked::{ParkedSeat, ParkedSession, ParkedSessions, ParkedStore};
use crate::seats::{ChannelSeat, ChannelSeats, SEATS_ARGUMENTS};
use crate::session_end::SEAT_TOKEN;
use crate::sessions::checks::{
    first_line, folder_problem, is_valid_session_id, is_valid_short_id, kept_name_problem,
};
use crate::sessions::{
    CopyStop, Kind, Session, SessionError, SessionResume, Sessions, State, Status, Woken,
};
use crate::stamp::Stamp;

mod day_end;

pub use day_end::{DayEnd, DayEndAsk, DayEndStep, MacSide, end_the_day};

pub const RESUME_OPENING: &str = "O Windows voltou ao trabalho.";
pub const NO_KIWI: &str = "Sem kiwi no Windows: nada acorda os agentes parados.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModeTarget {
    Code,
    Game { now: bool },
}

impl ModeTarget {
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "code" => Some(Self::Code),
            "free" => Some(Self::Game { now: false }),
            "freeNow" => Some(Self::Game { now: true }),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowsMode {
    pub free: bool,
    pub parked: usize,
    pub problem: Option<String>,
    pub turn_wait_minutes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ModeStep {
    ListSessions,
    WaitTurns,
    HoldSeats,
    StopSessions,
    StopSupervisor,
    ResumeSessions,
    ReleaseSeats,
}

impl ModeStep {
    pub const fn title(self) -> &'static str {
        match self {
            Self::ListSessions => "Ver os agentes abertos",
            Self::WaitTurns => "Esperar os turnos acabarem",
            Self::HoldSeats => "Impedir que acordem sozinhos",
            Self::StopSessions => "Parar os agentes",
            Self::StopSupervisor => "Liberar a memória do Windows",
            Self::ResumeSessions => "Retomar os agentes",
            Self::ReleaseSeats => "Soltar os agentes segurados",
        }
    }

    pub fn plan(target: ModeTarget) -> Vec<Self> {
        match target {
            ModeTarget::Code => vec![Self::ResumeSessions, Self::ReleaseSeats],
            ModeTarget::Game { .. } => vec![
                Self::ListSessions,
                Self::WaitTurns,
                Self::HoldSeats,
                Self::StopSessions,
                Self::StopSupervisor,
            ],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "is", content = "text")]
pub enum StepState {
    Running,
    Done(Option<String>),
    Skipped(String),
    Warning(String),
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum ModeEvent {
    Plan { steps: Vec<ModeStep> },
    Step { step: ModeStep, state: StepState },
    Output { step: ModeStep, text: String },
    Waiting { step: ModeStep, text: String },
    Finished { ok: bool, message: String },
}

pub fn waited_words(waited: Duration) -> String {
    let seconds = waited.as_secs();
    match (seconds / 60, seconds % 60) {
        (0, seconds) => format!("{seconds} s"),
        (minutes, 0) => format!("{minutes} min"),
        (minutes, seconds) => format!("{minutes} min {seconds} s"),
    }
}

pub fn still_working(names: &[&str], waited: Duration) -> String {
    format!(
        "ainda trabalhando: {} · esperando há {}",
        names.join(", "),
        waited_words(waited)
    )
}

#[derive(Clone)]
pub struct SeatKeeper {
    runner: Arc<dyn CommandRunner>,
    kiwi: Option<String>,
    timeout: Duration,
}

impl SeatKeeper {
    pub fn new(runner: Arc<dyn CommandRunner>, kiwi: Option<String>) -> Self {
        Self {
            runner,
            kiwi,
            timeout: Duration::from_secs(30),
        }
    }

    fn seat_problem(seat: &ParkedSeat) -> Option<String> {
        (!is_valid_short_id(&seat.channel) || !is_valid_short_id(&seat.handle))
            .then(|| format!("Assento inválido: {} @{}", seat.channel, seat.handle))
    }

    fn failure(what: &str, result: &CommandResult) -> Option<SessionError> {
        if result.timed_out {
            return Some(SessionError::TimedOut(what.to_owned()));
        }
        if result.exit_code == 0 {
            return None;
        }
        let mut why = format!("{what} saiu com erro {}", result.exit_code);
        if let Some(detail) = first_line(&result.stderr).or_else(|| first_line(&result.stdout)) {
            why.push_str(": ");
            why.push_str(detail);
        }
        Some(SessionError::Failed(why))
    }

    pub async fn seats(&self) -> Result<Option<Vec<ChannelSeat>>, SessionError> {
        let Some(kiwi) = &self.kiwi else {
            return Ok(None);
        };
        let result = self
            .runner
            .run(CommandRequest::new(kiwi, SEATS_ARGUMENTS, self.timeout))
            .await;
        if let Some(error) = Self::failure("A lista de assentos", &result) {
            return Err(error);
        }
        ChannelSeats::parse(&result)
            .map(|seats| Some(seats.seats))
            .ok_or_else(|| {
                SessionError::Failed(
                    "O kiwi do Windows respondeu num formato que não conheço.".to_owned(),
                )
            })
    }

    pub async fn hold(&self, seat: &ParkedSeat, folder: &str) -> Result<String, SessionError> {
        let Some(kiwi) = &self.kiwi else {
            return Err(SessionError::Failed(NO_KIWI.to_owned()));
        };
        if let Some(problem) =
            Self::seat_problem(seat).or_else(|| folder_problem(crate::Computer::Windows, folder))
        {
            return Err(SessionError::Invalid(problem));
        }
        let arguments = ["-c", &seat.channel, "--as", &seat.handle, "seat", "hold"];
        let result = self
            .runner
            .run(CommandRequest::new(kiwi, arguments, self.timeout).in_folder(folder))
            .await;
        let what = format!("Segurar o assento de @{}", seat.handle);
        if let Some(error) = Self::failure(&what, &result) {
            return Err(error);
        }
        let token = result
            .stdout
            .lines()
            .map(str::trim)
            .rfind(|line| !line.is_empty())
            .unwrap_or_default();
        if is_token(token) && token.chars().count() >= 20 {
            Ok(token.to_owned())
        } else {
            Err(SessionError::Failed(format!(
                "O kiwi não devolveu o token do assento de @{}.",
                seat.handle
            )))
        }
    }

    pub async fn bind(
        &self,
        seat: &ParkedSeat,
        session_id: &str,
        folder: &str,
    ) -> Result<(), SessionError> {
        let Some(kiwi) = &self.kiwi else {
            return Err(SessionError::Failed(NO_KIWI.to_owned()));
        };
        let Some(token) = seat.token.as_deref().filter(|token| is_token(token)) else {
            return Err(SessionError::Invalid(format!(
                "Assento de @{} sem token.",
                seat.handle
            )));
        };
        if let Some(problem) =
            Self::seat_problem(seat).or_else(|| folder_problem(crate::Computer::Windows, folder))
        {
            return Err(SessionError::Invalid(problem));
        }
        if !is_valid_session_id(session_id) {
            return Err(SessionError::Invalid(format!(
                "Agente inválido: {session_id}"
            )));
        }
        let arguments = [
            "-c",
            &seat.channel,
            "--as",
            &seat.handle,
            "seat",
            "bind",
            "--harness",
            "claude",
            "--session",
            session_id,
        ];
        let request = CommandRequest::new(kiwi, arguments, self.timeout)
            .in_folder(folder)
            .with_env(SEAT_TOKEN, Secret::new(token));
        let result = self.runner.run(request).await;
        let what = format!("Devolver o assento de @{}", seat.handle);
        Self::failure(&what, &result).map_or(Ok(()), Err)
    }
}

pub fn is_token(text: &str) -> bool {
    !text.is_empty()
        && text.chars().count() <= 200
        && !text.starts_with('-')
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

#[derive(Debug, Clone, Copy)]
pub struct ModeTiming {
    pub turn_wait: Duration,
    pub poll_every: Duration,
}

impl ModeTiming {
    pub const fn turn_wait_minutes(&self) -> u64 {
        self.turn_wait.as_secs().div_ceil(60)
    }
}

impl Default for ModeTiming {
    fn default() -> Self {
        Self {
            turn_wait: Duration::from_secs(180),
            poll_every: Duration::from_secs(5),
        }
    }
}

pub struct GameMode {
    sessions: Sessions,
    seats: SeatKeeper,
    store: ParkedStore,
    history: Option<HistoryStore>,
    timing: ModeTiming,
}

type Emit<'a> = &'a (dyn Fn(ModeEvent) + Send + Sync);

fn is_open(session: &Session) -> bool {
    session.kind == Kind::Background
        && session.session_id.is_some()
        && !matches!(session.state, Some(State::Failed | State::Stopped))
}

fn plural(count: usize, one: &str, many: &str) -> String {
    if count == 1 {
        format!("1 {one}")
    } else {
        format!("{count} {many}")
    }
}

impl GameMode {
    pub fn new(
        sessions: Sessions,
        seats: SeatKeeper,
        store: ParkedStore,
        history: Option<HistoryStore>,
    ) -> Self {
        Self {
            sessions,
            seats,
            store,
            history,
            timing: ModeTiming::default(),
        }
    }

    #[must_use]
    pub const fn with_timing(mut self, timing: ModeTiming) -> Self {
        self.timing = timing;
        self
    }

    pub const fn store(&self) -> &ParkedStore {
        &self.store
    }

    pub fn mode(&self) -> WindowsMode {
        let turn_wait_minutes = self.timing.turn_wait_minutes();
        match self.store.load() {
            Ok(Some(parked)) => WindowsMode {
                free: true,
                parked: parked.sessions.len(),
                problem: None,
                turn_wait_minutes,
            },
            Ok(None) => WindowsMode {
                free: false,
                parked: 0,
                problem: None,
                turn_wait_minutes,
            },
            Err(error) => WindowsMode {
                free: self.store.exists(),
                parked: 0,
                problem: Some(error.to_string()),
                turn_wait_minutes,
            },
        }
    }

    pub async fn switch(&self, target: ModeTarget, cancel: &AtomicBool, emit: Emit<'_>) -> bool {
        emit(ModeEvent::Plan {
            steps: ModeStep::plan(target),
        });
        let (ok, message) = match target {
            ModeTarget::Code => self.to_code(cancel, emit).await,
            ModeTarget::Game { now } => self.to_game(now, cancel, emit).await,
        };
        emit(ModeEvent::Finished { ok, message });
        ok
    }

    fn fail(emit: Emit<'_>, step: ModeStep, message: String) -> (bool, String) {
        emit(ModeEvent::Step {
            step,
            state: StepState::Failed(message.clone()),
        });
        (false, message)
    }

    fn record(
        &self,
        emit: Emit<'_>,
        write: impl FnOnce(&HistoryStore) -> Result<(), crate::HistoryError>,
    ) {
        let Some(history) = &self.history else {
            return;
        };
        if let Err(error) = write(history) {
            emit(ModeEvent::Output {
                step: ModeStep::StopSupervisor,
                text: format!("não gravei o histórico: {error}"),
            });
        }
    }

    async fn to_game(&self, now: bool, cancel: &AtomicBool, emit: Emit<'_>) -> (bool, String) {
        emit(ModeEvent::Step {
            step: ModeStep::ListSessions,
            state: StepState::Running,
        });
        let list = self.sessions.list().await;
        if let Some(problem) = list.problem {
            return Self::fail(emit, ModeStep::ListSessions, problem);
        }
        let open: Vec<Session> = list.sessions.into_iter().filter(is_open).collect();
        let alive: Vec<&Session> = open.iter().filter(|s| s.is_alive()).collect();
        emit(ModeEvent::Step {
            step: ModeStep::ListSessions,
            state: StepState::Done(Some(format!(
                "{} rodando, {} dormindo",
                alive.len(),
                open.len() - alive.len()
            ))),
        });

        let earlier = match self.store.load() {
            Ok(earlier) => earlier,
            Err(error) => return Self::fail(emit, ModeStep::ListSessions, error.to_string()),
        };
        let mut parked = earlier
            .clone()
            .unwrap_or_else(|| ParkedSessions::new(Stamp::now(), Vec::new()));
        for session in &open {
            let Some(session_id) = &session.session_id else {
                continue;
            };
            if parked.contains(session_id) {
                continue;
            }
            parked.sessions.push(ParkedSession {
                session_id: session_id.clone(),
                short_id: session.short_id.clone(),
                name: session.name.clone(),
                cwd: session.cwd.clone(),
                seat: None,
            });
        }
        if let Err(error) = self.store.save(&parked) {
            return Self::fail(emit, ModeStep::ListSessions, error.to_string());
        }

        self.wait_turns(&alive, now, cancel, emit).await;
        if cancel.load(Ordering::SeqCst) {
            return self.undo_park(&parked, earlier.as_ref(), emit).await;
        }

        parked = self.hold_seats(&open, parked, emit).await;
        if cancel.load(Ordering::SeqCst) {
            return self.undo_park(&parked, earlier.as_ref(), emit).await;
        }

        if alive.is_empty() {
            emit(ModeEvent::Step {
                step: ModeStep::StopSessions,
                state: StepState::Skipped("Nenhum agente rodando".to_owned()),
            });
        } else {
            emit(ModeEvent::Step {
                step: ModeStep::StopSessions,
                state: StepState::Running,
            });
            let mut problems = Vec::new();
            for session in &alive {
                let Some(short_id) = &session.short_id else {
                    continue;
                };
                if let Err(error) = self.sessions.stop(short_id).await {
                    let label = session.name.as_deref().unwrap_or(short_id);
                    problems.push(format!("{label}: {error}"));
                }
            }
            emit(ModeEvent::Step {
                step: ModeStep::StopSessions,
                state: if problems.is_empty() {
                    StepState::Done(Some(format!("{} parados", alive.len())))
                } else {
                    StepState::Warning(problems.join("; "))
                },
            });
        }

        let entries: Vec<_> = parked.sessions.iter().map(ParkedSession::entry).collect();
        self.record(emit, |history| {
            history.record_park(parked.parked_at, &entries)
        });

        emit(ModeEvent::Step {
            step: ModeStep::StopSupervisor,
            state: StepState::Running,
        });
        if let Err(error) = self.sessions.stop_all().await {
            return Self::fail(emit, ModeStep::StopSupervisor, error.to_string());
        }
        emit(ModeEvent::Step {
            step: ModeStep::StopSupervisor,
            state: StepState::Done(None),
        });
        (
            true,
            format!(
                "O Windows está livre · {}",
                plural(
                    parked.sessions.len(),
                    "agente guardado",
                    "agentes guardados"
                )
            ),
        )
    }

    async fn wait_turns(&self, alive: &[&Session], now: bool, cancel: &AtomicBool, emit: Emit<'_>) {
        if now {
            emit(ModeEvent::Step {
                step: ModeStep::WaitTurns,
                state: StepState::Skipped("Desligando agora, sem esperar".to_owned()),
            });
            return;
        }
        let watched: Vec<&str> = alive
            .iter()
            .filter_map(|session| session.session_id.as_deref())
            .collect();
        if watched.is_empty() {
            emit(ModeEvent::Step {
                step: ModeStep::WaitTurns,
                state: StepState::Skipped("Nenhum agente rodando".to_owned()),
            });
            return;
        }
        emit(ModeEvent::Step {
            step: ModeStep::WaitTurns,
            state: StepState::Running,
        });
        let began = Instant::now();
        let deadline = began + self.timing.turn_wait;
        let mut busy: Vec<Session>;
        loop {
            busy = self
                .sessions
                .list()
                .await
                .sessions
                .into_iter()
                .filter(|session| {
                    session.status == Some(Status::Busy)
                        && session
                            .session_id
                            .as_deref()
                            .is_some_and(|id| watched.contains(&id))
                })
                .collect();
            if busy.is_empty() || cancel.load(Ordering::SeqCst) {
                break;
            }
            let names: Vec<&str> = busy
                .iter()
                .map(|s| s.name.as_deref().or(s.short_id.as_deref()).unwrap_or("?"))
                .collect();
            emit(ModeEvent::Waiting {
                step: ModeStep::WaitTurns,
                text: still_working(&names, began.elapsed()),
            });
            if Instant::now() >= deadline {
                break;
            }
            tokio::time::sleep(self.timing.poll_every).await;
            if Instant::now() >= deadline {
                break;
            }
        }
        if busy.is_empty() {
            emit(ModeEvent::Step {
                step: ModeStep::WaitTurns,
                state: StepState::Done(None),
            });
        } else {
            let minutes = self.timing.turn_wait_minutes();
            emit(ModeEvent::Step {
                step: ModeStep::WaitTurns,
                state: StepState::Warning(format!(
                    "{} ainda trabalhando depois de {minutes} min: parando assim mesmo",
                    busy.len()
                )),
            });
        }
    }

    async fn hold_seats(
        &self,
        open: &[Session],
        start: ParkedSessions,
        emit: Emit<'_>,
    ) -> ParkedSessions {
        let mut parked = start;
        if open.is_empty() {
            emit(ModeEvent::Step {
                step: ModeStep::HoldSeats,
                state: StepState::Skipped("Nenhum agente aberto".to_owned()),
            });
            return parked;
        }
        emit(ModeEvent::Step {
            step: ModeStep::HoldSeats,
            state: StepState::Running,
        });
        let seats = match self.seats.seats().await {
            Ok(Some(seats)) => seats,
            Ok(None) | Err(SessionError::ClaudeMissing) => {
                emit(ModeEvent::Step {
                    step: ModeStep::HoldSeats,
                    state: StepState::Skipped(NO_KIWI.to_owned()),
                });
                return parked;
            }
            Err(error) => {
                emit(ModeEvent::Step {
                    step: ModeStep::HoldSeats,
                    state: StepState::Warning(format!(
                        "Não li os assentos ({error}): o canal pode acordar os agentes parados."
                    )),
                });
                return parked;
            }
        };
        let mut held = 0;
        let mut problems = Vec::new();
        for index in 0..parked.sessions.len() {
            let session = parked.sessions[index].clone();
            if session.has_held_seat()
                || !open
                    .iter()
                    .any(|s| s.session_id.as_deref() == Some(session.session_id.as_str()))
            {
                continue;
            }
            let Some(seat) = seats
                .iter()
                .find(|seat| seat.session.as_deref() == Some(session.session_id.as_str()))
            else {
                continue;
            };
            let mut parked_seat = ParkedSeat::new(seat.channel.clone(), seat.handle.clone());
            match self.seats.hold(&parked_seat, &session.cwd).await {
                Ok(token) => {
                    parked_seat.token = Some(token);
                    parked.sessions[index].seat = Some(parked_seat);
                    if let Err(error) = self.store.save(&parked) {
                        problems.push(error.to_string());
                    }
                    held += 1;
                }
                Err(error) => problems.push(format!("@{}: {error}", seat.handle)),
            }
        }
        let state = if !problems.is_empty() {
            StepState::Warning(format!(
                "{} (o canal pode acordar esses agentes)",
                problems.join("; ")
            ))
        } else if held == 0 {
            StepState::Skipped("Nada acorda os agentes parados.".to_owned())
        } else {
            StepState::Done(Some(format!("{held} segurados")))
        };
        emit(ModeEvent::Step {
            step: ModeStep::HoldSeats,
            state,
        });
        parked
    }

    async fn release_seats(&self, seated: &[ParkedSession]) -> (Vec<ParkedSession>, Vec<String>) {
        let mut failed = Vec::new();
        let mut problems = Vec::new();
        for session in seated {
            let Some(seat) = &session.seat else {
                continue;
            };
            if let Err(error) = self
                .seats
                .bind(seat, &session.session_id, &session.cwd)
                .await
            {
                problems.push(format!("@{}: {error}", seat.handle));
                failed.push(session.clone());
            }
        }
        (failed, problems)
    }

    async fn undo_park(
        &self,
        parked: &ParkedSessions,
        earlier: Option<&ParkedSessions>,
        emit: Emit<'_>,
    ) -> (bool, String) {
        let keep: Vec<&str> = earlier
            .map(|e| e.sessions.iter().map(|s| s.session_id.as_str()).collect())
            .unwrap_or_default();
        let held_now: Vec<ParkedSession> = parked
            .sessions
            .iter()
            .filter(|s| !keep.contains(&s.session_id.as_str()) && s.has_held_seat())
            .cloned()
            .collect();
        let (failed, problems) = self.release_seats(&held_now).await;
        for session in &held_now {
            if !failed.iter().any(|f| f.session_id == session.session_id) {
                let handle = session
                    .seat
                    .as_ref()
                    .map_or(session.label(), |s| s.handle.as_str());
                emit(ModeEvent::Output {
                    step: ModeStep::HoldSeats,
                    text: format!("devolvido: @{handle}"),
                });
            }
        }
        let mut restored: Vec<ParkedSession> =
            earlier.map(|e| e.sessions.clone()).unwrap_or_default();
        restored.extend(failed.iter().cloned());
        let saved = if restored.is_empty() && earlier.is_none() {
            self.store.clear()
        } else {
            let at = earlier.map_or(parked.parked_at, |e| e.parked_at);
            self.store.save(&ParkedSessions::new(at, restored))
        };
        if let Err(error) = saved {
            return (
                false,
                format!("Cancelado, mas não regravei o diário de quem está estacionado: {error}"),
            );
        }
        if !problems.is_empty() {
            emit(ModeEvent::Step {
                step: ModeStep::HoldSeats,
                state: StepState::Warning(problems.join("; ")),
            });
            return (
                false,
                format!(
                    "Cancelado, mas {} assento(s) ficaram segurados: religar o Windows devolve",
                    failed.len()
                ),
            );
        }
        (false, "Cancelado: nenhum agente foi parado".to_owned())
    }

    async fn to_code(&self, cancel: &AtomicBool, emit: Emit<'_>) -> (bool, String) {
        let loaded = match self.store.load() {
            Ok(loaded) => loaded,
            Err(error) => return Self::fail(emit, ModeStep::ResumeSessions, error.to_string()),
        };
        let Some(parked) = loaded.filter(|p| !p.sessions.is_empty()) else {
            let nothing = "Nenhum agente estava estacionado".to_owned();
            emit(ModeEvent::Step {
                step: ModeStep::ResumeSessions,
                state: StepState::Skipped(nothing.clone()),
            });
            emit(ModeEvent::Step {
                step: ModeStep::ReleaseSeats,
                state: StepState::Skipped(nothing),
            });
            if let Err(error) = self.store.clear() {
                return Self::fail(emit, ModeStep::ReleaseSeats, error.to_string());
            }
            self.record(emit, |history| history.close_open(Stamp::now()));
            return (true, "O Windows voltou ao trabalho".to_owned());
        };

        emit(ModeEvent::Step {
            step: ModeStep::ResumeSessions,
            state: StepState::Running,
        });
        let mut back = Vec::new();
        let mut back_ids = Vec::new();
        let mut left = Vec::new();
        let mut problems = Vec::new();
        for session in &parked.sessions {
            if cancel.load(Ordering::SeqCst) {
                left.push(session.clone());
                continue;
            }
            let request = SessionResume {
                session_id: session.session_id.clone(),
                folder: Some(session.cwd.clone()),
                message: Some(session.resume_message(RESUME_OPENING)),
                options: Vec::new(),
                name: session
                    .name
                    .clone()
                    .filter(|name| kept_name_problem(name).is_none()),
            };
            match self.sessions.wake(&request).await {
                Ok(Woken::AlreadyRunning(copy)) => {
                    let about = match copy {
                        None => String::new(),
                        Some(CopyStop {
                            short_id,
                            problem: None,
                        }) => format!(" (a cópia {short_id} foi parada)"),
                        Some(CopyStop {
                            short_id,
                            problem: Some(error),
                        }) => format!(" (a cópia {short_id} não parou: {error})"),
                    };
                    emit(ModeEvent::Output {
                        step: ModeStep::ResumeSessions,
                        text: format!("já estava rodando: {}{about}", session.label()),
                    });
                    back_ids.push(session.session_id.clone());
                    back.push(session.clone());
                }
                Ok(Woken::Back(started)) => {
                    emit(ModeEvent::Output {
                        step: ModeStep::ResumeSessions,
                        text: format!("retomado: {}", session.label()),
                    });
                    back_ids.push(session.session_id.clone());
                    let mut returned = session.clone();
                    if let Some(id) = started.session_id {
                        returned.session_id = id;
                    }
                    back.push(returned);
                }
                Err(SessionError::NotBack(why)) => {
                    emit(ModeEvent::Output {
                        step: ModeStep::ResumeSessions,
                        text: format!("não voltou: {}: {why}", session.label()),
                    });
                    problems.push(format!("{} não voltou: {why}", session.label()));
                    left.push(session.clone());
                }
                Err(error) => {
                    problems.push(format!("{}: {error}", session.label()));
                    left.push(session.clone());
                }
            }
        }
        let resumed = format!("{} de {}", back.len(), parked.sessions.len());
        emit(ModeEvent::Step {
            step: ModeStep::ResumeSessions,
            state: if problems.is_empty() {
                StepState::Done(Some(resumed))
            } else {
                StepState::Warning(format!("{resumed} retomados; {}", problems.join("; ")))
            },
        });

        let seated: Vec<ParkedSession> =
            back.iter().filter(|s| s.has_held_seat()).cloned().collect();
        let mut still_held = Vec::new();
        if seated.is_empty() {
            emit(ModeEvent::Step {
                step: ModeStep::ReleaseSeats,
                state: StepState::Skipped("Nenhum agente segurado".to_owned()),
            });
        } else {
            emit(ModeEvent::Step {
                step: ModeStep::ReleaseSeats,
                state: StepState::Running,
            });
            let (failed, seat_problems) = self.release_seats(&seated).await;
            still_held = failed;
            emit(ModeEvent::Step {
                step: ModeStep::ReleaseSeats,
                state: if seat_problems.is_empty() {
                    StepState::Done(None)
                } else {
                    StepState::Warning(seat_problems.join("; "))
                },
            });
        }

        let everyone_back = left.is_empty();
        self.record(emit, |history| {
            history.record_return(parked.parked_at, &back_ids, everyone_back, Stamp::now())
        });
        let mut remaining = left.clone();
        remaining.extend(still_held);
        let saved = if remaining.is_empty() {
            self.store.clear()
        } else {
            self.store
                .save(&ParkedSessions::new(parked.parked_at, remaining))
        };
        if let Err(error) = saved {
            return (false, error.to_string());
        }
        if cancel.load(Ordering::SeqCst) {
            return (false, "Cancelado".to_owned());
        }
        if !left.is_empty() {
            return (
                false,
                format!(
                    "{} de {} retomados; {}",
                    back.len(),
                    parked.sessions.len(),
                    plural(
                        left.len(),
                        "agente não voltou e fica guardado pra tentar de novo",
                        "agentes não voltaram e ficam guardados pra tentar de novo",
                    )
                ),
            );
        }
        (
            true,
            format!(
                "O Windows voltou ao trabalho: {}",
                plural(back.len(), "agente retomado", "agentes retomados")
            ),
        )
    }
}

#[cfg(test)]
mod tests;
