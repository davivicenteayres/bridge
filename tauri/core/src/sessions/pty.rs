use std::io::{Read, Write};
use std::num::NonZeroU16;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};

use super::accept::{Outcome, PromptTerminal, Timing, answer_prompt};
use super::{AcceptFuture, PersonStep, WarningAccepter, checks};
use crate::claude::ClaudeHost;
use crate::command::CommandRequest;

const ROWS: NonZeroU16 = NonZeroU16::MIN.saturating_add(39);
const COLUMNS: NonZeroU16 = NonZeroU16::MIN.saturating_add(119);
const STOP: &[u8] = b"\x03";
const SETTINGS: &str = r#"{"disableAllHooks":true}"#;

pub struct PtyTerminal {
    screen: Arc<Mutex<vt100::Parser>>,
    writer: Box<dyn Write + Send>,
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
            .map_err(|error| format!("não consegui abrir um terminal: {error}"))?;
        let mut command = CommandBuilder::new(&request.executable);
        command.args(&request.arguments);
        command.env("TERM", "xterm-256color");
        if let Some(folder) = &request.folder {
            command.cwd(folder);
        }
        let child = pair
            .slave
            .spawn_command(command)
            .map_err(|error| format!("não consegui rodar {}: {error}", request.executable))?;
        drop(pair.slave);
        let mut reader = pair
            .master
            .try_clone_reader()
            .map_err(|error| format!("não consegui ler o terminal: {error}"))?;
        let writer = pair
            .master
            .take_writer()
            .map_err(|error| format!("não consegui escrever no terminal: {error}"))?;
        let screen = Arc::new(Mutex::new(vt100::Parser::new(ROWS, COLUMNS, 0)));
        let shared = Arc::clone(&screen);
        std::thread::spawn(move || {
            let mut chunk = [0_u8; 4096];
            while let Ok(read) = reader.read(&mut chunk) {
                let Some(bytes) = chunk.get(..read).filter(|bytes| !bytes.is_empty()) else {
                    break;
                };
                shared
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .process(bytes);
            }
        });
        Ok(Self {
            screen,
            writer,
            child,
            _master: pair.master,
        })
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
        if self.writer.write_all(keys).is_ok() {
            self.writer.flush().ok();
        }
    }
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

    use super::{PtyAccepter, SETTINGS, answer_in_terminal};
    use crate::claude::ClaudeHost;
    use crate::command::CommandRequest;
    use crate::computer::Computer;
    use crate::sessions::accept::{Outcome, Timing};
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

    async fn run(step: PersonStep, mode: &str, yes: &str) -> (Outcome, bool) {
        let marker = std::env::temp_dir().join(format!(
            "kb-accept-{}-{}",
            std::process::id(),
            RUN.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::remove_file(&marker).ok();
        let timing = Timing {
            settle: Duration::from_millis(600),
            ..Timing::default()
        };
        let request = fake_prompt(mode, yes, &marker);
        let outcome =
            answer_in_terminal(&request, step.yes_text(), timing, Duration::from_secs(60)).await;
        let marked = marker.exists();
        std::fs::remove_file(&marker).ok();
        (outcome, marked)
    }

    #[tokio::test]
    async fn in_a_real_terminal_yes_is_confirmed_even_when_the_prompt_jumps_back_once() {
        let ran = run(PersonStep::TrustFolder, "once", "Yes, I trust this folder").await;
        assert_eq!(ran, (Outcome::Accepted, true));
    }

    #[tokio::test]
    async fn in_a_real_terminal_a_mark_that_never_moves_confirms_nothing() {
        let ran = run(PersonStep::TrustFolder, "stuck", "Yes, I trust this folder").await;
        assert_eq!(ran, (Outcome::NotAccepted, false));
    }

    #[tokio::test]
    async fn in_a_real_terminal_numbered_options_are_read_right() {
        let ran = run(
            PersonStep::TrustFolder,
            "numbered",
            "Yes, I trust this folder",
        )
        .await;
        assert_eq!(ran, (Outcome::Accepted, true));
    }

    #[tokio::test]
    async fn in_a_real_terminal_the_warning_is_accepted_when_the_folder_question_comes_right_after()
    {
        let ran = run(PersonStep::AcceptBypass, "chain", "Yes, I accept").await;
        assert_eq!(ran, (Outcome::Accepted, true));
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
        assert_eq!(trust.executable, "/bin/zsh");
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
