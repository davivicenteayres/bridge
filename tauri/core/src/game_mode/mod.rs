use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::Serialize;

use crate::command::{CommandRequest, CommandResult, CommandRunner, Secret};
use crate::history::HistoryStore;
use crate::parked::{ParkedSeat, ParkedSession, ParkedSessions, ParkedStore};
use crate::presets::PresetStore;
use crate::sessions::checks::{
    first_line, folder_problem, is_valid_session_id, is_valid_short_id, kept_name_problem,
};
use crate::sessions::{
    CopyStop, Kind, Session, SessionError, SessionResume, Sessions, State, Woken,
};
use crate::stamp::Stamp;

mod day_end;
mod old_kiwi;
mod still_working;

pub use day_end::{
    Asks, DayEnd, DayEndAgain, DayEndAsk, DayEndReach, DayEndStep, MacPart, MacSide, end_the_day,
    still_working_in,
};
pub use old_kiwi::find_kiwi;
pub use still_working::{StillWorking, TurnsRule, Why};
use still_working::{Turns, follow};

const CANCELLED: &str = "Cancelado: nenhum agente foi parado";
const SEAT_TOKEN: &str = "KIWI_SEAT_TOKEN";
pub const RESUME_OPENING: &str = "O Windows voltou ao trabalho.";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModeTarget {
    Code,
    Game(TurnsRule),
}

impl ModeTarget {
    pub fn parse(text: &str, knowing: Vec<String>) -> Option<Self> {
        match text {
            "code" => Some(Self::Code),
            "free" => Some(Self::Game(TurnsRule::Wait)),
            "freeNow" => Some(Self::Game(TurnsRule::Now)),
            "stopAnyway" => Some(Self::Game(TurnsRule::StopAnyway { knowing })),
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
    StopSessions,
    StopSupervisor,
    ResumeSessions,
}

impl ModeStep {
    pub const fn title(self) -> &'static str {
        match self {
            Self::ListSessions => "Ver os agentes abertos",
            Self::WaitTurns => "Esperar os turnos acabarem",
            Self::StopSessions => "Parar os agentes",
            Self::StopSupervisor => "Liberar a memória do Windows",
            Self::ResumeSessions => "Retomar os agentes",
        }
    }

    pub fn plan(target: &ModeTarget) -> Vec<Self> {
        match target {
            ModeTarget::Code => vec![Self::ResumeSessions],
            ModeTarget::Game(_) => vec![
                Self::ListSessions,
                Self::WaitTurns,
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
    Plan {
        steps: Vec<ModeStep>,
    },
    Step {
        step: ModeStep,
        state: StepState,
    },
    Output {
        step: ModeStep,
        text: String,
    },
    Waiting {
        step: ModeStep,
        text: String,
    },
    #[serde(rename_all = "camelCase")]
    StillWorking {
        text: String,
        session_ids: Vec<String>,
    },
    Finished {
        ok: bool,
        message: String,
    },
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
pub struct OldSeats {
    runner: Arc<dyn CommandRunner>,
    kiwi: Option<String>,
    timeout: Duration,
}

impl OldSeats {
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

    pub async fn bind(
        &self,
        seat: &ParkedSeat,
        session_id: &str,
        folder: &str,
    ) -> Result<(), SessionError> {
        let Some(kiwi) = &self.kiwi else {
            return Ok(());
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
    old_seats: OldSeats,
    presets: PresetStore,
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

fn name_of(session: &Session) -> String {
    let name = session.name.as_deref().or(session.short_id.as_deref());
    name.unwrap_or("um agente").to_owned()
}

fn names<'a>(sessions: impl Iterator<Item = &'a Session>) -> String {
    sessions.map(name_of).collect::<Vec<_>>().join(", ")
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
        old_seats: OldSeats,
        presets: PresetStore,
        store: ParkedStore,
        history: Option<HistoryStore>,
    ) -> Self {
        Self {
            sessions,
            old_seats,
            presets,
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
            steps: ModeStep::plan(&target),
        });
        let (ok, message) = match target {
            ModeTarget::Code => self.to_code(cancel, emit).await,
            ModeTarget::Game(rule) => self.to_game(&rule, cancel, emit).await,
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

    async fn to_game(
        &self,
        rule: &TurnsRule,
        cancel: &AtomicBool,
        emit: Emit<'_>,
    ) -> (bool, String) {
        emit(ModeEvent::Step {
            step: ModeStep::ListSessions,
            state: StepState::Running,
        });
        let list = self.sessions.list().await;
        if let Some(problem) = list.problem {
            return Self::fail(emit, ModeStep::ListSessions, problem);
        }
        let found: Vec<Session> = list.sessions.into_iter().filter(is_open).collect();
        let alive = found.iter().filter(|s| s.is_alive()).count();
        emit(ModeEvent::Step {
            step: ModeStep::ListSessions,
            state: StepState::Done(Some(format!(
                "{} rodando, {} dormindo",
                alive,
                found.len() - alive
            ))),
        });

        let earlier = match self.store.load() {
            Ok(earlier) => earlier,
            Err(error) => return Self::fail(emit, ModeStep::ListSessions, error.to_string()),
        };
        let open = match self.wait_turns(found, rule, cancel, emit).await {
            Turns::Over(open) => open,
            Turns::Cancelled => return (false, CANCELLED.to_owned()),
            Turns::Still(who) => {
                let text = who.words(crate::Computer::Windows);
                emit(ModeEvent::StillWorking {
                    text: text.clone(),
                    session_ids: who.session_ids,
                });
                return (false, text);
            }
        };
        let mut parked = earlier.unwrap_or_else(|| ParkedSessions::new(Stamp::now(), Vec::new()));
        let instructions = self.instructions();
        for session in &open {
            let Some(session_id) = &session.session_id else {
                continue;
            };
            parked.keep(ParkedSession {
                session_id: session_id.clone(),
                short_id: session.short_id.clone(),
                name: session.name.clone(),
                cwd: session.cwd.clone(),
                seat: None,
                options: self.sessions.kept_options(session, &instructions),
            });
        }
        if cancel.load(Ordering::SeqCst) {
            return (false, CANCELLED.to_owned());
        }
        if let Err(error) = self.store.save(&parked) {
            return Self::fail(emit, ModeStep::ListSessions, error.to_string());
        }

        self.stop_everyone(&open, &parked, emit).await;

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
        let awake = match self.listed_among(&open).await {
            Ok(listed) => names(listed.iter().filter(|session| session.is_alive())),
            Err(why) => {
                let why = format!(
                    "Parei os agentes, mas não consegui conferir se ficaram parados: {why}"
                );
                return (false, why);
            }
        };
        if !awake.is_empty() {
            let why = format!("O Windows não ficou livre: outro programa voltou a ligar {awake}");
            return (false, why);
        }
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

    fn instructions(&self) -> Vec<String> {
        let presets = self.presets.load().unwrap_or_default();
        presets
            .into_iter()
            .map(|preset| preset.extra_instructions)
            .filter(|text| !text.trim().is_empty())
            .collect()
    }

    async fn stop_everyone(&self, open: &[Session], parked: &ParkedSessions, emit: Emit<'_>) {
        let state = |state| {
            emit(ModeEvent::Step {
                step: ModeStep::StopSessions,
                state,
            });
        };
        if open.is_empty() {
            state(StepState::Skipped("Nenhum agente aberto".to_owned()));
            return;
        }
        state(StepState::Running);
        let mut problems = self.stop_and_take_off(open, parked).await;
        if let Ok(listed) = self.listed_among(open).await {
            let woken: Vec<Session> = listed.into_iter().filter(Session::is_alive).collect();
            if !woken.is_empty() {
                problems = self.stop_and_take_off(&woken, parked).await;
            }
        }
        let still_listed = self.listed_among(open).await.unwrap_or_default();
        if !still_listed.is_empty() {
            problems.push(format!(
                "{} na lista do Claude: outro programa ainda pode acordar",
                names(still_listed.iter())
            ));
        }
        state(if problems.is_empty() {
            StepState::Done(Some(format!("{} parados", open.len())))
        } else {
            StepState::Warning(problems.join("; "))
        });
    }

    async fn stop_and_take_off(&self, who: &[Session], parked: &ParkedSessions) -> Vec<String> {
        let mut problems = Vec::new();
        for session in who {
            let Some(short_id) = &session.short_id else {
                continue;
            };
            if session.is_alive()
                && let Err(error) = self.sessions.stop(short_id).await
            {
                problems.push(format!("{}: {error}", name_of(session)));
                continue;
            }
            let comes_back_whole = parked.sessions.iter().any(|kept| {
                Some(&kept.session_id) == session.session_id.as_ref() && kept.options.is_some()
            });
            if comes_back_whole {
                // Whoever stays on the list is named by the caller, which reads the list again.
                drop(self.sessions.remove(short_id).await);
            }
        }
        problems
    }

    async fn listed_among(&self, open: &[Session]) -> Result<Vec<Session>, String> {
        let list = self.sessions.list().await;
        if let Some(problem) = list.problem {
            return Err(problem);
        }
        let listed = list.sessions.into_iter();
        Ok(listed
            .filter(|now| open.iter().any(|was| was.session_id == now.session_id))
            .collect())
    }

    async fn wait_turns(
        &self,
        open: Vec<Session>,
        rule: &TurnsRule,
        cancel: &AtomicBool,
        emit: Emit<'_>,
    ) -> Turns {
        let state = |state| {
            emit(ModeEvent::Step {
                step: ModeStep::WaitTurns,
                state,
            });
        };
        let waits = *rule == TurnsRule::Wait;
        if !waits {
            state(StepState::Skipped(
                "Desligando agora, sem esperar".to_owned(),
            ));
        } else if open.iter().any(Session::is_alive) {
            state(StepState::Running);
        } else {
            state(StepState::Skipped("Nenhum agente rodando".to_owned()));
            return Turns::Over(open);
        }
        let on_busy = |busy: &[&Session], waited: Duration| {
            let names: Vec<String> = busy.iter().map(|one| name_of(one)).collect();
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            emit(ModeEvent::Waiting {
                step: ModeStep::WaitTurns,
                text: still_working(&names, waited),
            });
        };
        let turns = follow(&self.sessions, self.timing, open, rule, cancel, on_busy).await;
        match &turns {
            Turns::Over(_) if waits => state(StepState::Done(None)),
            Turns::Over(_) => {}
            Turns::Still(_) | Turns::Cancelled => {
                state(StepState::Skipped("Ninguém foi parado".to_owned()));
            }
        }
        turns
    }

    async fn give_old_seats_back(&self, back: &[ParkedSession]) -> Vec<ParkedSession> {
        let mut left = Vec::new();
        for session in back {
            if let Some(seat) = session.seat.as_ref().filter(|seat| seat.token.is_some())
                && self
                    .old_seats
                    .bind(seat, &session.session_id, &session.cwd)
                    .await
                    .is_err()
            {
                left.push(session.clone());
            }
        }
        left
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
                state: StepState::Skipped(nothing),
            });
            if let Err(error) = self.store.clear() {
                return Self::fail(emit, ModeStep::ResumeSessions, error.to_string());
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
        let listed = self.sessions.list().await.sessions;
        for session in &parked.sessions {
            if cancel.load(Ordering::SeqCst) {
                left.push(session.clone());
                continue;
            }
            let request = SessionResume {
                session_id: session.session_id.clone(),
                folder: Some(session.cwd.clone()),
                message: Some(ParkedSession::resume_message(RESUME_OPENING)),
                options: session.options.clone().unwrap_or_default(),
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
                    let was_listed = listed
                        .iter()
                        .any(|one| one.session_id.as_deref() == Some(session.session_id.as_str()));
                    if session.options.is_none() && !was_listed {
                        problems.push(format!(
                            "{} voltou sem as opções dele: confira o modelo e as permissões",
                            session.label()
                        ));
                    }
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

        let still_held = self.give_old_seats_back(&back).await;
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
