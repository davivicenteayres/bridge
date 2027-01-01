use std::io::{Read, Write};
use std::num::NonZeroU16;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};

use super::accept::{Outcome, PromptTerminal, Timing, answer_prompt};
use super::{AcceptFuture, PersonStep, WarningAccepter, checks};
use crate::claude::ClaudeHost;
use crate::command::{CommandRequest, tie_to_bridge};
use crate::words::opening::session_errors_on_windows;

const ROWS: NonZeroU16 = NonZeroU16::MIN.saturating_add(39);
const COLUMNS: NonZeroU16 = NonZeroU16::MIN.saturating_add(119);
const MAX_HEARD: usize = 64 * 1024;
const STOP: &[u8] = b"\x03";
const CURSOR_QUERY: &[u8] = b"\x1b[6n";
const SETTINGS: &str = r#"{"disableAllHooks":true}"#;

type SharedWriter = Arc<Mutex<Box<dyn Write + Send>>>;

pub struct PtyTerminal {
    screen: Arc<Mutex<vt100::Parser>>,
    heard: Arc<Mutex<Vec<u8>>>,
    writer: SharedWriter,
    child: Box<dyn Child + Send + Sync>,
    _master: Box<dyn MasterPty + Send>,
}

impl PtyTerminal {
    pub fn open(request: &CommandRequest) -> Result<Self, String> {
        let pair = native_pty_system()
            .openpty(PtySize {
                rows: ROWS.get(),
                cols: COLUMNS.get(),
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|error| session_errors_on_windows::no_terminal(&error.to_string()))?;
        let mut command = CommandBuilder::new(&request.executable);
        command.args(&request.arguments);
        command.env("TERM", "xterm-256color");
        if let Some(folder) = &request.folder {
            command.cwd(folder);
        }
        let child = pair.slave.spawn_command(command).map_err(|error| {
            session_errors_on_windows::not_run(&request.executable, &error.to_string())
        })?;
        drop(pair.slave);
        if request.dies_with_bridge {
            tie_to_bridge(child.process_id());
        }
        let mut reader = pair
            .master
            .try_clone_reader()
            .map_err(|error| session_errors_on_windows::terminal_unread(&error.to_string()))?;
        let writer = pair
            .master
            .take_writer()
            .map_err(|error| session_errors_on_windows::terminal_unwritten(&error.to_string()))?;
        let writer: SharedWriter = Arc::new(Mutex::new(writer));
        let screen = Arc::new(Mutex::new(vt100::Parser::new(ROWS, COLUMNS, 0)));
        let shared = Arc::clone(&screen);
        let heard = Arc::new(Mutex::new(Vec::new()));
        let hearing = Arc::clone(&heard);
        let answers = Arc::clone(&writer);
        std::thread::spawn(move || {
            let mut chunk = [0_u8; 4096];
            let mut tail: Vec<u8> = Vec::new();
            while let Ok(read) = reader.read(&mut chunk) {
                let Some(bytes) = chunk.get(..read).filter(|bytes| !bytes.is_empty()) else {
                    break;
                };
                keep_heard(&hearing, bytes);
                let (row, column) = {
                    let mut parser = shared.lock().unwrap_or_else(PoisonError::into_inner);
                    parser.process(bytes);
                    parser.screen().cursor_position()
                };
                for _ in 0..cursor_queries(&mut tail, bytes) {
                    write_keys(
                        &answers,
                        format!("\x1b[{};{}R", row + 1, column + 1).as_bytes(),
                    );
                }
            }
        });
        Ok(Self {
            screen,
            heard,
            writer,
            child,
            _master: pair.master,
        })
    }

    pub fn heard(&self) -> Vec<u8> {
        self.heard
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn is_running(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    pub async fn finish(&mut self) {
        for _ in 0..2 {
            if !self.is_running() {
                return;
            }
            self.send(STOP);
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        for _ in 0..15 {
            if !self.is_running() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        self.child.kill().ok();
    }
}

impl PromptTerminal for PtyTerminal {
    fn screen(&mut self) -> Option<String> {
        if !self.is_running() {
            return None;
        }
        Some(
            self.screen
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .screen()
                .contents(),
        )
    }

    fn send(&mut self, keys: &[u8]) {
        write_keys(&self.writer, keys);
    }
}

fn write_keys(writer: &SharedWriter, keys: &[u8]) {
    let mut writer = writer.lock().unwrap_or_else(PoisonError::into_inner);
    if writer.write_all(keys).is_ok() {
        writer.flush().ok();
    }
}

fn keep_heard(heard: &Mutex<Vec<u8>>, bytes: &[u8]) {
    let mut heard = heard.lock().unwrap_or_else(PoisonError::into_inner);
    let room = MAX_HEARD.saturating_sub(heard.len());
    heard.extend(bytes.iter().take(room));
}

fn cursor_queries(tail: &mut Vec<u8>, bytes: &[u8]) -> usize {
    tail.extend_from_slice(bytes);
    let found = tail
        .windows(CURSOR_QUERY.len())
        .filter(|window| *window == CURSOR_QUERY)
        .count();
    let keep = tail.len().min(CURSOR_QUERY.len() - 1);
    *tail = tail.split_off(tail.len() - keep);
    found
}

impl Drop for PtyTerminal {
    fn drop(&mut self) {
        if self.is_running() {
            self.child.kill().ok();
        }
    }
}

#[derive(Clone)]
pub struct PtyAccepter {
    host: ClaudeHost,
    pub timing: Timing,
    pub timeout: Duration,
}

impl PtyAccepter {
    pub fn new(host: ClaudeHost) -> Self {
        Self {
            host,
            timing: Timing::default(),
            timeout: Duration::from_secs(90),
        }
    }

    pub fn request(&self, step: PersonStep, folder: &str) -> Option<CommandRequest> {
        if checks::folder_problem(self.host.computer, folder).is_some() {
            return None;
        }
        let arguments: Vec<String> = step
            .claude_arguments()
            .iter()
            .copied()
            .chain(["--settings", SETTINGS])
            .map(str::to_owned)
            .collect();
        self.host
            .request(&arguments, Some(folder), self.timeout)
            .ok()
            .map(CommandRequest::dying_with_the_bridge)
    }

    pub async fn outcome(&self, step: PersonStep, folder: &str) -> Outcome {
        let Some(request) = self.request(step, folder) else {
            return Outcome::Invalid;
        };
        answer_in_terminal(&request, step.yes_text(), self.timing, self.timeout).await
    }
}

pub async fn answer_in_terminal(
    request: &CommandRequest,
    yes: &str,
    timing: Timing,
    timeout: Duration,
) -> Outcome {
    let Ok(mut terminal) = PtyTerminal::open(request) else {
        return Outcome::Failed;
    };
    let outcome = tokio::time::timeout(timeout, answer_prompt(&mut terminal, yes, timing))
        .await
        .unwrap_or(Outcome::Failed);
    terminal.finish().await;
    outcome
}

impl WarningAccepter for PtyAccepter {
    fn accept<'a>(&'a self, step: PersonStep, folder: &'a str) -> AcceptFuture<'a> {
        Box::pin(async move { self.outcome(step, folder).await == Outcome::Accepted })
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use super::{PtyAccepter, PtyTerminal, SETTINGS, answer_in_terminal, cursor_queries};
    use crate::claude::ClaudeHost;
    use crate::command::CommandRequest;
    use crate::computer::Computer;
    use crate::sessions::accept::{Outcome, PromptTerminal, Timing, answer_prompt};
    use crate::sessions::{PersonStep, WarningAccepter};

    static RUN: AtomicUsize = AtomicUsize::new(0);

    fn fake_prompt(mode: &str, yes: &str, marker: &Path) -> CommandRequest {
        let data = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests-data");
        let marker = marker.to_string_lossy().into_owned();
        let timeout = Duration::from_secs(60);
        if cfg!(windows) {
            let script = data.join("fake-prompt.ps1").to_string_lossy().into_owned();
            CommandRequest::new(
                "powershell",
                [
                    "-NoProfile",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-File",
                    script.as_str(),
                    marker.as_str(),
                    mode,
                    yes,
                ],
                timeout,
            )
        } else {
            let script = data.join("fake-prompt.zsh").to_string_lossy().into_owned();
            CommandRequest::new(
                "/bin/zsh",
                ["-f", script.as_str(), marker.as_str(), mode, yes],
                timeout,
            )
        }
    }

    const SLOW_RUNNER: u32 = 240;

    async fn run(step: PersonStep, mode: &str, yes: &str, want: (Outcome, bool)) {
        let marker = std::env::temp_dir().join(format!(
            "kb-accept-{}-{}",
            std::process::id(),
            RUN.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::remove_file(&marker).ok();
        let timing = Timing {
            settle: Duration::from_millis(600),
            move_tries: if mode == "stuck" { 3 } else { SLOW_RUNNER },
            prompt_tries: SLOW_RUNNER,
            close_tries: SLOW_RUNNER,
            ..Timing::default()
        };
        let mut terminal = PtyTerminal::open(&fake_prompt(mode, yes, &marker)).unwrap();
        let answered = answer_prompt(&mut terminal, step.yes_text(), timing);
        let outcome = tokio::time::timeout(Duration::from_secs(300), answered)
            .await
            .unwrap_or(Outcome::Failed);
        let seen = terminal.screen();
        terminal.finish().await;
        let marked = marker.exists();
        std::fs::remove_file(&marker).ok();
        assert_eq!(
            (outcome, marked),
            want,
            "o que o terminal mostrava: {seen:?}"
        );
    }

    #[tokio::test]
    async fn in_a_real_terminal_yes_is_confirmed_even_when_the_prompt_jumps_back_once() {
        run(
            PersonStep::TrustFolder,
            "once",
            "Yes, I trust this folder",
            (Outcome::Accepted, true),
        )
        .await;
    }

    #[tokio::test]
    async fn in_a_real_terminal_a_slow_prompt_never_gets_a_second_arrow_before_the_first_lands() {
        run(
            PersonStep::TrustFolder,
            "lag",
            "Yes, I trust this folder",
            (Outcome::Accepted, true),
        )
        .await;
    }

    #[tokio::test]
    async fn in_a_real_terminal_a_mark_that_never_moves_confirms_nothing() {
        run(
            PersonStep::TrustFolder,
            "stuck",
            "Yes, I trust this folder",
            (Outcome::NotAccepted, false),
        )
        .await;
    }

    #[tokio::test]
    async fn in_a_real_terminal_numbered_options_are_read_right() {
        run(
            PersonStep::TrustFolder,
            "numbered",
            "Yes, I trust this folder",
            (Outcome::Accepted, true),
        )
        .await;
    }

    #[tokio::test]
    async fn in_a_real_terminal_the_warning_is_accepted_when_the_folder_question_comes_right_after()
    {
        run(
            PersonStep::AcceptBypass,
            "chain",
            "Yes, I accept",
            (Outcome::Accepted, true),
        )
        .await;
    }

    #[test]
    fn a_cursor_question_is_counted_once_even_when_it_arrives_in_pieces() {
        let mut tail = Vec::new();
        assert_eq!(cursor_queries(&mut tail, b"oi\x1b[6n"), 1);
        assert_eq!(cursor_queries(&mut tail, b"mais texto"), 0);
        assert_eq!(cursor_queries(&mut tail, b"\x1b[6n\x1b[2J\x1b[6n"), 2);
        assert_eq!(cursor_queries(&mut tail, b"fim \x1b["), 0);
        assert_eq!(cursor_queries(&mut tail, b"6"), 0);
        assert_eq!(cursor_queries(&mut tail, b"n e segue"), 1);
        assert_eq!(cursor_queries(&mut tail, b"[6n sem o escape"), 0);
        assert_eq!(cursor_queries(&mut tail, b""), 0);
    }

    #[tokio::test]
    async fn a_program_that_does_not_exist_fails_without_a_terminal() {
        let request =
            CommandRequest::new("nao-existe-este-programa", ["x"], Duration::from_secs(5));
        let outcome = answer_in_terminal(
            &request,
            "Yes, I trust",
            Timing::default(),
            Duration::from_secs(5),
        )
        .await;
        assert_eq!(outcome, Outcome::Failed);
    }

    #[tokio::test]
    async fn the_accept_runs_claude_in_the_folder_with_hooks_off_and_only_the_step_option() {
        let host = ClaudeHost::new(Computer::Mac, Some("/opt/claude".to_owned()));
        let accepter = PtyAccepter::new(host);
        let trust = accepter
            .request(PersonStep::TrustFolder, "/Users/dev/code/side-project")
            .unwrap();
        assert_eq!(trust.executable, crate::claude::LOGIN_SHELL);
        assert_eq!(
            trust.arguments[4..],
            [
                "/Users/dev/code/side-project",
                "/opt/claude",
                "--settings",
                SETTINGS
            ]
        );
        let bypass = accepter
            .request(PersonStep::AcceptBypass, "/Users/dev/code/side-project")
            .unwrap();
        assert_eq!(
            bypass.arguments[5..],
            [
                "/opt/claude",
                "--dangerously-skip-permissions",
                "--settings",
                SETTINGS
            ]
        );
        let host = ClaudeHost::new(Computer::Windows, Some("C:\\bin\\claude.exe".to_owned()))
            .with_folder_check(|_| true);
        let windows = PtyAccepter::new(host)
            .request(PersonStep::TrustFolder, "C:\\Users\\dev\\code")
            .unwrap();
        assert_eq!(windows.executable, "C:\\bin\\claude.exe");
        assert_eq!(windows.arguments, ["--settings", SETTINGS]);
        assert_eq!(windows.folder.as_deref(), Some("C:\\Users\\dev\\code"));
        assert!(trust.dies_with_bridge && bypass.dies_with_bridge && windows.dies_with_bridge);
    }

    #[tokio::test]
    async fn a_folder_the_bridge_would_not_open_never_reaches_the_terminal() {
        let host = ClaudeHost::new(Computer::Mac, Some("/opt/claude".to_owned()));
        let accepter = PtyAccepter::new(host);
        for folder in ["", "relativa/x", "/tmp/../etc", "/tmp/x\u{7}"] {
            assert!(
                accepter.request(PersonStep::TrustFolder, folder).is_none(),
                "{folder}"
            );
            assert_eq!(
                accepter.outcome(PersonStep::TrustFolder, folder).await,
                Outcome::Invalid
            );
            assert!(!accepter.accept(PersonStep::TrustFolder, folder).await);
        }
    }
}
