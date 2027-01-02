use std::collections::HashMap;
use std::pin::Pin;
use std::sync::{Arc, LazyLock, Mutex, PoisonError, Weak};
use std::time::Duration;

use serde::Serialize;

use super::pty::PtyTerminal;
use super::{
    Kind, Lifetime, MAX_WINDOWS_COMMAND_LINE, NotUp, Session, SessionError, Sessions, Status,
    checks, error_of,
};
use crate::claude::windows_command_line;
use crate::command::CommandRequest;
use crate::computer::Computer;
use crate::elo::message_problem;
use crate::words::agents::{
    message_answers, message_failures, message_failures_on_windows, message_reasons,
};

const TYPE_TIMEOUT: Duration = Duration::from_secs(20);
const LOOK_EVERY: Duration = Duration::from_millis(50);
const LAST_WORDS: Duration = Duration::from_millis(400);
const SENT: &str = "Sent your prompt to the background session";
const NOT_SENT: &str = "prompt was not sent to it";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MessageOutcome {
    Delivered,
    Queued,
    QueuedBehindPermission,
    QueuedBehindPermissionOnTheMac,
    NeedsAnswer,
    NotDelivered(String),
    Unsure(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageAnswer {
    pub says: String,
    pub tone: Tone,
    pub keeps_text: bool,
    pub needs_answer: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Tone {
    Good,
    Waiting,
    Bad,
}

impl MessageOutcome {
    pub fn answer(&self) -> MessageAnswer {
        let (tone, says) = match self {
            Self::Delivered => (Tone::Good, message_answers::delivered().to_owned()),
            Self::Queued => (Tone::Waiting, message_answers::queued().to_owned()),
            Self::QueuedBehindPermission => (
                Tone::Waiting,
                message_answers::queued_behind_permission().to_owned(),
            ),
            Self::QueuedBehindPermissionOnTheMac => (
                Tone::Waiting,
                message_answers::queued_on_the_mac().to_owned(),
            ),
            Self::NeedsAnswer => (Tone::Waiting, message_answers::needs_answer().to_owned()),
            Self::NotDelivered(why) => (Tone::Bad, message_answers::not_delivered(why)),
            Self::Unsure(why) => (Tone::Waiting, message_answers::unsure(why)),
        };
        MessageAnswer {
            says,
            tone,
            keeps_text: !matches!(
                self,
                Self::Delivered
                    | Self::Queued
                    | Self::QueuedBehindPermission
                    | Self::QueuedBehindPermissionOnTheMac
            ),
            needs_answer: matches!(self, Self::NeedsAnswer | Self::QueuedBehindPermission),
        }
    }
}

pub struct SaysSent;

impl MessageTyper for SaysSent {
    fn type_in(&self, _: CommandRequest, confirmation: String) -> TypeFuture<'_> {
        Box::pin(async { Ok(confirmation) })
    }
}

pub type TypeFuture<'a> = Pin<Box<dyn Future<Output = Result<String, String>> + Send + 'a>>;

pub trait MessageTyper: Send + Sync {
    fn type_in(&self, request: CommandRequest, confirmation: String) -> TypeFuture<'_>;
}

pub struct PtyTyper;

impl MessageTyper for PtyTyper {
    fn type_in(&self, request: CommandRequest, confirmation: String) -> TypeFuture<'_> {
        Box::pin(async move { hear(&request, &confirmation).await })
    }
}

fn confirmation(session_id: &str) -> String {
    let short: String = session_id.chars().take(8).collect();
    format!("{SENT} ({})", short.to_ascii_lowercase())
}

async fn hear(request: &CommandRequest, confirmation: &str) -> Result<String, String> {
    let mut terminal = PtyTerminal::open(request)?;
    let started = tokio::time::Instant::now();
    loop {
        let said = plain(&terminal.heard());
        if said.contains(confirmation) {
            return Ok(said);
        }
        if !terminal.is_running() {
            tokio::time::sleep(LAST_WORDS).await;
            return Ok(plain(&terminal.heard()));
        }
        if started.elapsed() >= request.timeout {
            return Ok(said);
        }
        tokio::time::sleep(LOOK_EVERY).await;
    }
}

pub fn plain(heard: &[u8]) -> String {
    let text = String::from_utf8_lossy(heard);
    let mut words = String::with_capacity(text.len());
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        if character != '\x1b' {
            words.push(if character.is_control() {
                ' '
            } else {
                character
            });
            continue;
        }
        match characters.next() {
            Some('[') => {
                let end = characters.find(|c| ('\x40'..='\x7e').contains(c));
                if matches!(end, Some('C' | 'G' | 'H' | 'f')) {
                    words.push(' ');
                }
            }
            Some(']') => {
                while let Some(inside) = characters.next() {
                    if inside == '\x07' {
                        break;
                    }
                    if inside == '\x1b' {
                        characters.next_if_eq(&'\\');
                        break;
                    }
                }
            }
            Some('(' | ')') => {
                characters.next();
            }
            _ => {}
        }
    }
    words.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn outcome(said: &str, session_id: &str, busy: bool) -> MessageOutcome {
    if said.contains(&confirmation(session_id)) {
        return if busy {
            MessageOutcome::Queued
        } else {
            MessageOutcome::Delivered
        };
    }
    if said.contains(NOT_SENT) {
        if said.contains("waiting on your answer") {
            return MessageOutcome::NeedsAnswer;
        }
        return not_delivered(if said.contains("would run as a command") {
            message_reasons::as_command()
        } else {
            message_reasons::claude_refused()
        });
    }
    if said.contains("No conversation found") {
        return not_delivered(message_reasons::no_conversation());
    }
    MessageOutcome::Unsure(message_reasons::not_confirmed().to_owned())
}

fn not_delivered(why: &str) -> MessageOutcome {
    MessageOutcome::NotDelivered(why.to_owned())
}

type Turn = tokio::sync::Mutex<()>;

static TURNS: LazyLock<Mutex<HashMap<String, Weak<Turn>>>> = LazyLock::new(Mutex::default);

fn turn_of(session_id: &str) -> Arc<Turn> {
    let mut turns = TURNS.lock().unwrap_or_else(PoisonError::into_inner);
    turns.retain(|_, turn| turn.strong_count() > 0);
    let key = session_id.to_ascii_lowercase();
    if let Some(turn) = turns.get(&key).and_then(Weak::upgrade) {
        return turn;
    }
    let turn = Arc::new(Turn::default());
    turns.insert(key, Arc::downgrade(&turn));
    turn
}

impl Sessions {
    pub async fn send(&self, text: &str, session_id: &str) -> MessageOutcome {
        self.send_when(text, session_id, true).await
    }

    pub async fn send_asleep(&self, text: &str, session_id: &str) -> MessageOutcome {
        self.send_when(text, session_id, false).await
    }

    async fn send_when(&self, text: &str, session_id: &str, types: bool) -> MessageOutcome {
        if !checks::is_valid_session_id(session_id) {
            return not_delivered(message_failures::bad_agent());
        }
        if let Some(problem) = message_problem(text) {
            return MessageOutcome::NotDelivered(problem);
        }
        let turn = turn_of(session_id);
        let _mine = turn.lock().await;
        let listed = self.list_once_settled(session_id).await;
        if let Some(problem) = listed.problem {
            return MessageOutcome::NotDelivered(problem);
        }
        let Some(session) = listed.sessions.into_iter().find(|session| {
            session
                .session_id
                .as_deref()
                .is_some_and(|id| id.eq_ignore_ascii_case(session_id))
        }) else {
            return not_delivered(message_reasons::agent_gone());
        };
        if session.kind != Kind::Background {
            return not_delivered(message_reasons::in_terminal());
        }
        if let Some(problem) = checks::folder_problem(self.computer(), &session.cwd) {
            return MessageOutcome::NotDelivered(problem);
        }
        if session.is_alive() && !types {
            return not_delivered(message_failures_on_windows::ran_again());
        }
        if session.is_alive() {
            self.type_to(&session, session_id, text).await
        } else {
            self.wake_with(&session, session_id, text).await
        }
    }

    async fn type_to(&self, session: &Session, session_id: &str, text: &str) -> MessageOutcome {
        let arguments = ["--resume", session_id, "--", text].map(str::to_owned);
        if self.too_long(&arguments) {
            return not_delivered(message_failures::too_big());
        }
        let request = match self
            .host
            .request(&arguments, Some(&session.cwd), TYPE_TIMEOUT)
        {
            Ok(request) => request.dying_with_the_bridge(),
            Err(refused) => {
                return MessageOutcome::NotDelivered(
                    error_of(
                        &refused,
                        message_failures_on_windows::sending(),
                        Some(&session.cwd),
                    )
                    .map_or_else(
                        || message_failures_on_windows::no_claude().to_owned(),
                        |error| error.to_string(),
                    ),
                );
            }
        };
        match self.typer.type_in(request, confirmation(session_id)).await {
            Ok(said) => match outcome(&said, session_id, session.status != Some(Status::Idle)) {
                MessageOutcome::Queued if session.asks_permission() => {
                    MessageOutcome::QueuedBehindPermission
                }
                outcome => outcome,
            },
            Err(_) => not_delivered(message_reasons::no_terminal()),
        }
    }

    async fn wake_with(&self, session: &Session, session_id: &str, text: &str) -> MessageOutcome {
        let arguments = ["--resume", session_id, "--bg", "--", text];
        if self.too_long(&arguments.map(str::to_owned)) {
            return not_delivered(message_failures::too_big());
        }
        let before = Some(self.last_moment(session));
        let result = self
            .claude(
                &arguments,
                Some(&session.cwd),
                self.config.start_timeout,
                Lifetime::OnItsOwn,
            )
            .await;
        match error_of(&result, message_failures::waking(), Some(&session.cwd)) {
            None => {}
            Some(SessionError::TimedOut(_)) => {
                return MessageOutcome::Unsure(message_reasons::timed_out().to_owned());
            }
            Some(SessionError::Failed(_)) => {
                return MessageOutcome::NotDelivered(message_failures::not_woken(
                    &result.exit_code.to_string(),
                ));
            }
            Some(error) => return MessageOutcome::NotDelivered(error.to_string()),
        }
        let Some(started) = checks::parse_started(&result.stdout) else {
            return MessageOutcome::Unsure(message_reasons::who_woke().to_owned());
        };
        if session_id
            .to_ascii_lowercase()
            .starts_with(&started.short_id.to_ascii_lowercase())
        {
            let id = session.session_id.as_deref().unwrap_or(session_id);
            return match self.came_back(id, started, before).await {
                Ok(_) => MessageOutcome::Delivered,
                Err(NotUp::Seen(why)) => not_delivered(why),
                Err(NotUp::Unread(why)) => MessageOutcome::Unsure(why),
            };
        }
        MessageOutcome::NotDelivered(match self.stop(&started.short_id).await {
            Ok(()) => message_reasons::copy_stopped().to_owned(),
            Err(error) => message_failures::copy_stayed(&started.short_id, &error.to_string()),
        })
    }

    fn too_long(&self, arguments: &[String]) -> bool {
        self.computer() == Computer::Windows
            && windows_command_line(arguments).encode_utf16().count() > MAX_WINDOWS_COMMAND_LINE
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use super::{MessageOutcome, MessageTyper, TypeFuture, confirmation, hear, outcome, plain};
    use crate::claude::ClaudeHost;
    use crate::command::{CommandRequest, CommandResult};
    use crate::computer::Computer;
    use crate::fake::{Call, FakeRunner};
    use crate::sessions::Sessions;

    const ID: &str = "4c86d518-b982-4015-a022-6f47f914e501";
    const SAID: &str = "Sent your prompt to the background session (4c86d518); opening it…";

    fn listed(pid: Option<u32>, status: &str, kind: &str) -> CommandResult {
        let alive = pid.map_or_else(String::new, |pid| {
            format!(r#""pid":{pid},"status":"{status}","#)
        });
        CommandResult::success(format!(
            r#"[{{{alive}"id":"4c86d518","cwd":"C:\\Users\\dev\\code","kind":"{kind}","startedAt":1797261269617,"sessionId":"{ID}","state":"done"}}]"#
        ))
    }

    struct FakeTyper {
        says: &'static str,
        typed: Mutex<Vec<CommandRequest>>,
    }

    impl MessageTyper for FakeTyper {
        fn type_in(&self, request: CommandRequest, _: String) -> TypeFuture<'_> {
            self.typed.lock().unwrap().push(request);
            Box::pin(async { Ok(self.says.to_owned()) })
        }
    }

    fn agent(
        says: &'static str,
        answer: impl Fn(&Call) -> CommandResult + Send + Sync + 'static,
    ) -> (Sessions, Arc<FakeRunner>, Arc<FakeTyper>) {
        let runner = Arc::new(FakeRunner::new(answer));
        let typer = Arc::new(FakeTyper {
            says,
            typed: Mutex::default(),
        });
        let host = ClaudeHost::new(Computer::Windows, Some("C:\\bin\\claude.exe".to_owned()))
            .with_folder_check(|_| true);
        let sessions = Sessions::new(host, runner.clone()).with_typer(typer.clone());
        (sessions, runner, typer)
    }

    fn is_list(call: &Call) -> bool {
        call.arguments.iter().any(|argument| argument == "--json")
    }

    #[tokio::test]
    async fn an_awake_agent_gets_the_exact_text_and_says_if_it_reads_now_or_later() {
        for (status, want) in [
            ("idle", MessageOutcome::Delivered),
            ("busy", MessageOutcome::Queued),
            ("waiting", MessageOutcome::Queued),
        ] {
            let (sessions, runner, typer) =
                agent(SAID, move |_| listed(Some(13196), status, "background"));
            let text = "um \"dois\"\n$HOME `ls` ção 🙂\n";
            assert_eq!(sessions.send(text, ID).await, want);
            let typed = typer.typed.lock().unwrap();
            assert_eq!(typed[0].arguments, ["--resume", ID, "--", text]);
            assert_eq!(typed[0].folder.as_deref(), Some("C:\\Users\\dev\\code"));
            assert!(typed[0].dies_with_bridge);
            assert!(runner.calls().iter().all(is_list));
        }
    }

    #[tokio::test]
    async fn only_a_permission_prompt_says_the_agent_waits_for_leave() {
        for (waiting, want) in [
            ("permission prompt", MessageOutcome::QueuedBehindPermission),
            ("input needed", MessageOutcome::Queued),
        ] {
            let (sessions, runner, typer) = agent(SAID, move |_| {
                let mut listed = listed(Some(13196), "waiting", "background");
                listed.stdout = listed.stdout.replace(
                    r#""status""#,
                    &format!(r#""waitingFor":"{waiting}","status""#),
                );
                listed
            });
            assert_eq!(sessions.send("sim", ID).await, want);
            assert_eq!(
                typer.typed.lock().unwrap()[0].arguments,
                ["--resume", ID, "--", "sim"]
            );
            assert_eq!(typer.typed.lock().unwrap().len(), 1);
            assert!(runner.calls().iter().all(is_list));
        }
        let answer = MessageOutcome::QueuedBehindPermission.answer();
        assert!(answer.says.contains("pedido de permissão"));
        assert!(answer.needs_answer && !answer.keeps_text);
    }

    #[tokio::test]
    async fn without_the_confirmation_it_is_not_delivered_nor_sent_again() {
        let (sessions, _, typer) = agent("oi oi!", |_| listed(Some(13196), "idle", "background"));
        assert_eq!(
            sessions.send("oi", ID).await,
            MessageOutcome::Unsure("o Claude Code não confirmou.".to_owned())
        );
        assert_eq!(typer.typed.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn a_sleeping_agent_wakes_and_a_copy_is_stopped() {
        let awake = AtomicBool::new(false);
        let (sessions, runner, typer) = agent(SAID, move |call| {
            if is_list(call) {
                listed(awake.load(Ordering::SeqCst).then_some(7), "", "background")
            } else {
                awake.store(true, Ordering::SeqCst);
                CommandResult::success("backgrounded · 4c86d518 · side-project-rev\n")
            }
        });
        assert_eq!(sessions.send("oi", ID).await, MessageOutcome::Delivered);
        let calls = runner.calls();
        let sent: Vec<_> = calls.iter().filter(|call| !is_list(call)).collect();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].arguments, ["--resume", ID, "--bg", "--", "oi"]);
        assert!(typer.typed.lock().unwrap().is_empty());

        let (sessions, runner, _) = agent(SAID, |call| {
            if is_list(call) {
                listed(None, "", "background")
            } else {
                CommandResult::success("backgrounded · c9f0f45b · side-project-rev\n")
            }
        });
        assert!(matches!(
            sessions.send("oi", ID).await,
            MessageOutcome::NotDelivered(why) if why.contains("Parei a cópia")
        ));
        assert_eq!(
            runner.calls().last().unwrap().arguments,
            ["stop", "c9f0f45b"]
        );
    }

    #[tokio::test]
    async fn a_message_to_a_sleeping_agent_arrived_only_if_the_agent_stands() {
        let asleep = || listed(None, "", "background");
        let unread = || CommandResult::failure(1, "supervisor did not respond");
        for (after, arrived) in [
            (listed(Some(7), "busy", "background"), Some(true)),
            (asleep(), Some(false)),
            (CommandResult::success("[]"), Some(false)),
            (unread(), None),
        ] {
            let woken = AtomicBool::new(false);
            let (sessions, runner, _) = agent(SAID, move |call| {
                if !is_list(call) {
                    woken.store(true, Ordering::SeqCst);
                    return CommandResult::success("backgrounded · 4c86d518\n");
                }
                if woken.load(Ordering::SeqCst) {
                    after.clone()
                } else {
                    asleep()
                }
            });
            let outcome = sessions.send("oi", ID).await;
            let found = match &outcome {
                MessageOutcome::Delivered => Some(true),
                MessageOutcome::NotDelivered(_) => Some(false),
                _ => None,
            };
            assert_eq!(found, arrived, "{outcome:?}");
            assert_eq!(outcome.answer().keeps_text, arrived != Some(true));
            let woke = runner.calls().iter().filter(|call| !is_list(call)).count();
            assert_eq!(woke, 1);
        }
    }

    #[tokio::test]
    async fn what_cannot_go_is_refused_and_an_error_does_not_repeat_the_text() {
        let (sessions, runner, _) = agent(SAID, |_| listed(Some(1), "idle", "background"));
        for text in ["", " \n", "/compact", "  !dir", "a\x1b[2J"] {
            assert!(matches!(
                sessions.send(text, ID).await,
                MessageOutcome::NotDelivered(_)
            ));
        }
        assert!(runner.calls().is_empty());

        let (sessions, _, typer) = agent(SAID, |_| listed(Some(1), "idle", "interactive"));
        assert!(matches!(
            sessions.send("oi", ID).await,
            MessageOutcome::NotDelivered(_)
        ));
        assert!(typer.typed.lock().unwrap().is_empty());

        let (sessions, _, _) = agent(SAID, |call| {
            if is_list(call) {
                listed(None, "", "background")
            } else {
                CommandResult::failure(1, "could not send zq71")
            }
        });
        assert!(matches!(
            sessions.send("zq71", ID).await,
            MessageOutcome::NotDelivered(why) if !why.contains("zq71")
        ));
    }

    #[tokio::test]
    async fn two_messages_to_a_sleeping_agent_wake_it_once() {
        let awake = Arc::new(AtomicBool::new(false));
        let (sessions, runner, typer) = agent(SAID, move |call| {
            if !is_list(call) {
                awake.store(true, Ordering::SeqCst);
                return CommandResult::success("backgrounded · 4c86d518\n");
            }
            listed(
                awake.load(Ordering::SeqCst).then_some(7),
                "busy",
                "background",
            )
        });
        let upper = ID.to_ascii_uppercase();
        let both = tokio::join!(sessions.send("um", ID), sessions.send("dois", &upper));
        assert_eq!(both, (MessageOutcome::Delivered, MessageOutcome::Queued));
        let woke = runner.calls().iter().filter(|call| !is_list(call)).count();
        assert_eq!((woke, typer.typed.lock().unwrap().len()), (1, 1));
    }

    #[test]
    fn the_words_are_read_through_the_cursor_moves() {
        let said = plain(
            "\x1b]0;claude\x07\x1b[2J\x1b[1;1HYour\x1b[1Cprompt\x1b[1Cwas\x1b[1Cnot\x1b[31m sent\x1b[m to\r\nit: it is waiting on your answer to a\x1b[2;1Hquestion."
                .as_bytes(),
        );
        assert_eq!(
            said,
            "Your prompt was not sent to it: it is waiting on your answer to a question."
        );
        assert_eq!(outcome(&said, ID, false), MessageOutcome::NeedsAnswer);
    }

    fn fake_claude(mode: &str, text: &str, got: &std::path::Path) -> CommandRequest {
        let data = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests-data");
        let got = got.to_string_lossy().into_owned();
        let timeout = Duration::from_secs(if matches!(mode, "hang" | "other") {
            8
        } else {
            60
        });
        if cfg!(windows) {
            let script = data.join("fake-message.ps1").to_string_lossy().into_owned();
            CommandRequest::new(
                "powershell",
                [
                    "-NoProfile",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-File",
                    script.as_str(),
                    got.as_str(),
                    mode,
                    text,
                ],
                timeout,
            )
        } else {
            let script = data.join("fake-message.zsh").to_string_lossy().into_owned();
            CommandRequest::new(
                "/bin/zsh",
                ["-f", script.as_str(), got.as_str(), mode, text],
                timeout,
            )
        }
    }

    #[tokio::test]
    async fn in_a_real_terminal_the_text_arrives_whole_and_the_answer_is_read() {
        let text = "um \"dois\" 'três'\n$HOME `ls` ção 🙂 \\ fim";
        for (mode, want) in [
            ("sent", MessageOutcome::Delivered),
            ("question", MessageOutcome::NeedsAnswer),
            (
                "other",
                MessageOutcome::Unsure("o Claude Code não confirmou.".to_owned()),
            ),
            (
                "hang",
                MessageOutcome::Unsure("o Claude Code não confirmou.".to_owned()),
            ),
        ] {
            let got =
                std::env::temp_dir().join(format!("kb-message-{}-{mode}", std::process::id()));
            let said = hear(&fake_claude(mode, text, &got), &confirmation(ID))
                .await
                .unwrap();
            let arrived = std::fs::read_to_string(&got).unwrap_or_default();
            std::fs::remove_file(&got).ok();
            assert_eq!(
                outcome(&said, ID, false),
                want,
                "o terminal disse: {said:?}"
            );
            assert_eq!(arrived, text);
        }
    }
}
