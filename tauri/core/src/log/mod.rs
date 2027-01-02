pub mod file;
pub mod place;
pub mod run;
pub mod text;

use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant, SystemTime};

use crate::command::{CommandFuture, CommandRequest, CommandResult, CommandRunner};
pub use file::{LogFile, Rotation};
pub(crate) use text::is_session_id;

const STUCK: &str = "O arquivo do log passou do limite e não deu pra girar: outro programa pode estar com ele aberto. A Bridge segue escrevendo nele e tenta de novo em 1 min.";
pub use run::{AppLog, AppRun, AppRunMarker, exit_reason};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Area {
    Sessoes,
    Ponte,
    Windows,
    Assentos,
    App,
    Elo,
}

impl Area {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Sessoes => "sessoes",
            Self::Ponte => "ponte",
            Self::Windows => "windows",
            Self::Assentos => "assentos",
            Self::App => "app",
            Self::Elo => "elo",
        }
    }

    pub fn for_command(executable: &str) -> Self {
        let name = text::program_name(executable);
        match name.strip_suffix(".exe").unwrap_or(name) {
            "ssh" | "scp" => Self::Windows,
            "kiwi" => Self::Assentos,
            "claude" => Self::Sessoes,
            "git" => Self::Ponte,
            _ => Self::App,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Debug,
    Info,
    Error,
}

impl Level {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Debug => "debug",
            Self::Info => "info",
            Self::Error => "error",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LogHint {
    pub area: Option<Area>,
    pub expected: Vec<i32>,
    pub routine: bool,
    pub hides_output: bool,
}

pub struct BridgeLog {
    file: Option<LogFile>,
    home: String,
}

impl BridgeLog {
    pub fn new(file: Option<LogFile>, home: impl Into<String>) -> Self {
        Self {
            file,
            home: home.into(),
        }
    }

    pub const fn file(&self) -> Option<&LogFile> {
        self.file.as_ref()
    }

    pub fn clean(&self, text: &str) -> String {
        text::scrub(text, &self.home).replace(['\n', '\r'], " ")
    }

    pub fn write(&self, level: Level, area: Area, text: &str) {
        let Some(file) = &self.file else {
            return;
        };
        let now = SystemTime::now();
        let clean = self.clean(text);
        let line = |level: Level, area: Area, text: &str| {
            format!(
                "{} {} {}: {text}",
                file::stamp(now),
                level.name(),
                area.name()
            )
        };
        if file.append(&line(level, area, &clean), now) == Rotation::Failed {
            file.append(&line(Level::Error, Area::App, STUCK), now);
        }
    }

    pub fn release(&self) {
        if let Some(file) = &self.file {
            file.release();
        }
    }

    pub fn reopen(&self) {
        if let Some(file) = &self.file {
            file.reopen();
        }
    }

    pub fn try_write(&self, level: Level, area: Area, text: &str) -> bool {
        let Some(file) = &self.file else {
            return false;
        };
        let now = SystemTime::now();
        let line = format!(
            "{} {} {}: {}",
            file::stamp(now),
            level.name(),
            area.name(),
            self.clean(text)
        );
        file.try_append(&line, now).is_some()
    }

    pub fn command(&self, ran: &Ran, result: &CommandResult, elapsed: Duration) {
        let area = ran
            .hint
            .area
            .unwrap_or_else(|| Area::for_command(&ran.executable));
        let line = text::command(&ran.executable, &ran.arguments, &self.home);
        let input = if ran.had_input { " (com entrada)" } else { "" };
        let time = text::duration(elapsed);
        if result.succeeded() {
            if !ran.hint.routine {
                self.write(Level::Debug, area, &format!("{line}{input} → 0 em {time}"));
            }
            return;
        }
        let reason = if ran.hint.hides_output {
            text::kind(&result.stderr).map(str::to_owned)
        } else {
            text::first_line(&result.stderr)
        };
        let why = reason.map_or_else(String::new, |line| format!(": {line}"));
        if !result.timed_out && ran.hint.expected.contains(&result.exit_code) {
            if !ran.hint.routine {
                let code = result.exit_code;
                self.write(
                    Level::Debug,
                    area,
                    &format!("{line}{input} → {code} em {time} (esperado){why}"),
                );
            }
            return;
        }
        let end = if result.timed_out {
            "passou do tempo".to_owned()
        } else {
            format!("saiu com {}", result.exit_code)
        };
        self.write(
            Level::Error,
            area,
            &format!("{line}{input} → {end} em {time}{why}"),
        );
    }
}

pub struct Ran {
    pub executable: String,
    pub arguments: Vec<String>,
    pub had_input: bool,
    pub hint: LogHint,
}

impl Ran {
    pub fn of(request: &CommandRequest) -> Self {
        Self {
            executable: request.executable.clone(),
            arguments: request.arguments.clone(),
            had_input: request.stdin.is_some() || request.stdin_file.is_some(),
            hint: request.log.clone(),
        }
    }
}

static ACTIVE: OnceLock<Arc<BridgeLog>> = OnceLock::new();

pub fn start(log: Arc<BridgeLog>) -> bool {
    ACTIVE.set(log).is_ok()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobTrouble {
    Create,
    Assign(u32),
}

pub fn job_trouble(trouble: JobTrouble, error: &str) -> (Level, String) {
    match trouble {
        JobTrouble::Create => (
            Level::Error,
            format!(
                "Não deu pra criar o Job Object dos comandos curtos: {error}. Até a Bridge reabrir, um comando que estiver rodando não morre junto se ela cair."
            ),
        ),
        JobTrouble::Assign(process_id) => (
            Level::Debug,
            format!(
                "Não deu pra pôr o processo {process_id} no Job Object: {error}. Ele pode já ter acabado; se não, não morre junto se a Bridge cair."
            ),
        ),
    }
}

pub fn active() -> Option<Arc<BridgeLog>> {
    ACTIVE.get().cloned()
}

pub type Note = Arc<dyn Fn(Level, &str) + Send + Sync>;

pub fn write(level: Level, area: Area, text: &str) {
    if let Some(log) = ACTIVE.get() {
        log.write(level, area, text);
    }
}

pub struct LoggingRunner<R> {
    inner: R,
    log: Arc<BridgeLog>,
}

impl<R: CommandRunner> LoggingRunner<R> {
    pub const fn new(inner: R, log: Arc<BridgeLog>) -> Self {
        Self { inner, log }
    }
}

impl<R: CommandRunner> CommandRunner for LoggingRunner<R> {
    fn run(&self, request: CommandRequest) -> CommandFuture<'_> {
        Box::pin(async move {
            let ran = Ran::of(&request);
            let started = Instant::now();
            let result = self.inner.run(request).await;
            self.log.command(&ran, &result, started.elapsed());
            result
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PageFont {
    Variable,
    Classic,
    System,
}

pub const fn page_font_line(font: PageFont) -> &'static str {
    match font {
        PageFont::Variable => "A página usa a fonte Segoe UI Variable Text.",
        PageFont::Classic => {
            "A página usa a Segoe UI antiga: a Segoe UI Variable não está neste Windows."
        }
        PageFont::System => {
            "A página usa a fonte do sistema: nem a Segoe UI Variable nem a Segoe UI estão aqui."
        }
    }
}

pub fn page_load_line(finished: bool, address: &str) -> String {
    if finished {
        format!("A página carregou ({address}).")
    } else {
        format!("A página começou a carregar ({address}).")
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use super::{Area, BridgeLog, JobTrouble, Level, LogFile, LoggingRunner, job_trouble};
    use crate::claude::ClaudeHost;
    use crate::command::{CommandRequest, CommandResult, CommandRunner, Secret};
    use crate::computer::Computer;
    use crate::fake::{Call, FakeRunner};
    use crate::sessions::{SessionStart, Sessions, SessionsConfig};

    const TOKEN: &str = "kst_9fQ2xLm7Zp4Rt8Vb3Nc6Hd1Ja5Ke0Wy";
    const INVITE: &str =
        "kiwi join mac-win-sync-code --token 3f9ac2e1b7d04a5e9c8f1b2a3d4e5f60 e siga o canal";
    const LONG: Duration = Duration::from_secs(30);

    static NEXT: AtomicUsize = AtomicUsize::new(0);

    struct Written {
        folder: PathBuf,
        log: Arc<BridgeLog>,
    }

    impl Written {
        fn new(home: &str) -> Self {
            let folder = std::env::temp_dir().join(format!(
                "kb-bridge-log-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::SeqCst)
            ));
            let log = Arc::new(BridgeLog::new(Some(LogFile::new(&folder, "bridge")), home));
            Self { folder, log }
        }

        fn runner(
            &self,
            answer: impl Fn(&Call) -> CommandResult + Send + Sync + 'static,
        ) -> Arc<LoggingRunner<FakeRunner>> {
            Arc::new(LoggingRunner::new(
                FakeRunner::new(answer),
                Arc::clone(&self.log),
            ))
        }

        fn lines(&self) -> Vec<String> {
            fs::read_to_string(self.folder.join("bridge.log"))
                .unwrap_or_default()
                .lines()
                .map(|line| {
                    line.split_once(' ')
                        .map_or(line, |(_, rest)| rest)
                        .to_owned()
                })
                .collect()
        }
    }

    impl Drop for Written {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.folder).ok();
        }
    }

    fn looking_once() -> SessionsConfig {
        SessionsConfig {
            seen_within: std::time::Duration::ZERO,
            ..SessionsConfig::default()
        }
    }

    fn start_with_invite(folder: &str) -> SessionStart {
        SessionStart {
            name: "side-project-b1".to_owned(),
            folder: folder.to_owned(),
            prompt: Some(INVITE.to_owned()),
            options: vec!["--model".to_owned(), "opus".to_owned()],
        }
    }

    fn no_secret_in(lines: &[String]) {
        let all = lines.join("\n");
        for secret in [
            TOKEN,
            INVITE,
            "3f9ac2e1b7d04a5e9c8f1b2a3d4e5f60",
            "kst_9fQ2",
            "siga o canal",
            "KIWI_SEAT_TOKEN",
        ] {
            assert!(!all.contains(secret), "{secret} chegou ao log:\n{all}");
        }
    }

    #[test]
    fn the_font_line_says_which_font_the_page_ended_up_with() {
        assert_eq!(
            super::page_font_line(super::PageFont::Variable),
            "A página usa a fonte Segoe UI Variable Text."
        );
        assert!(super::page_font_line(super::PageFont::Classic).contains("Segoe UI antiga"));
        assert!(super::page_font_line(super::PageFont::System).contains("fonte do sistema"));
    }

    #[test]
    fn the_page_can_only_say_one_of_the_three_fonts() {
        let said: Vec<super::PageFont> =
            serde_json::from_str(r#"["variable", "classic", "system"]"#).unwrap();
        assert_eq!(
            said,
            [
                super::PageFont::Variable,
                super::PageFont::Classic,
                super::PageFont::System
            ]
        );
        assert!(serde_json::from_str::<super::PageFont>(r#""Arial""#).is_err());
        assert!(serde_json::from_str::<super::PageFont>(r#""rm -rf /""#).is_err());
    }

    #[test]
    fn the_page_load_lines_say_the_stage_and_the_address() {
        assert_eq!(
            super::page_load_line(false, "http://tauri.localhost/"),
            "A página começou a carregar (http://tauri.localhost/)."
        );
        assert_eq!(
            super::page_load_line(true, "http://tauri.localhost/"),
            "A página carregou (http://tauri.localhost/)."
        );
    }

    #[test]
    fn a_line_has_the_time_the_level_the_area_and_the_clean_text() {
        let written = Written::new("/Users/dev");
        written.log.write(
            Level::Info,
            Area::App,
            "abriu em /Users/dev/code com o token 3f9ac2e1b7d04a5e9c8f1b2a3d4e5f60",
        );
        let raw = fs::read_to_string(written.folder.join("bridge.log")).unwrap();
        let (stamp, rest) = raw.trim_end().split_once(' ').unwrap();
        assert_eq!(stamp.len(), "2026-12-17T01:50:33.456Z".len());
        assert!(stamp.ends_with('Z'));
        assert_eq!(
            rest,
            "info app: abriu em ~/code com o token ‹32 caracteres›"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_file_that_cannot_turn_says_so_once_and_keeps_the_lines() {
        use std::os::unix::fs::PermissionsExt;
        use std::time::Duration;

        let folder = std::env::temp_dir().join(format!(
            "kb-bridge-log-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        let file = LogFile::new(&folder, "bridge").with_limits(60, 2, Duration::from_secs(3600));
        let log = BridgeLog::new(Some(file), "/Users/dev");
        log.write(Level::Info, Area::App, "primeira");
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o500)).unwrap();
        log.write(Level::Info, Area::App, "segunda, que já não cabe");
        log.write(Level::Info, Area::App, "terceira");
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o700)).unwrap();
        let text = fs::read_to_string(folder.join("bridge.log")).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 4, "{lines:?}");
        assert!(
            lines[1].ends_with("info app: segunda, que já não cabe"),
            "{lines:?}"
        );
        assert!(
            lines[2].contains(" error app: O arquivo do log passou do limite"),
            "{lines:?}"
        );
        assert!(lines[3].ends_with("info app: terceira"), "{lines:?}");
        fs::remove_dir_all(folder).ok();
    }

    #[test]
    fn a_job_that_cannot_be_made_is_an_error_and_a_process_that_does_not_enter_is_a_note() {
        let (level, line) = job_trouble(JobTrouble::Create, "Acesso negado. (os error 5)");
        assert_eq!(level, Level::Error);
        assert!(
            line.starts_with("Não deu pra criar o Job Object dos comandos curtos: Acesso negado."),
            "{line}"
        );
        let (level, line) = job_trouble(JobTrouble::Assign(4242), "Acesso negado. (os error 5)");
        assert_eq!(level, Level::Debug);
        assert!(line.contains("o processo 4242 no Job Object"), "{line}");
        assert!(line.contains("Ele pode já ter acabado"), "{line}");
    }

    #[test]
    fn a_text_with_line_breaks_stays_on_one_line_so_nobody_forges_a_line() {
        let written = Written::new("/Users/dev");
        written.log.write(
            Level::Error,
            Area::App,
            "pânico em src/main.rs:10:\nquebrou\r\n2026-12-17T00:00:00.000Z info app: linha falsa",
        );
        let lines = written.lines();
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(
            lines[0].starts_with("error app: pânico em src/main.rs:10: quebrou"),
            "{lines:?}"
        );
    }

    #[test]
    fn a_log_without_a_file_writes_nothing_and_breaks_nothing() {
        let log = BridgeLog::new(None, "/Users/dev");
        log.write(Level::Error, Area::App, "sem arquivo");
        assert!(log.file().is_none());
    }

    #[tokio::test]
    async fn the_invite_never_reaches_the_file_when_a_session_opens_on_the_mac_or_on_windows() {
        let started = "backgrounded · 7c5dcf5d · side-project-b1\n";
        let written = Written::new("/Users/dev");
        let host = ClaudeHost::new(Computer::Mac, Some("/opt/claude".to_owned()));
        let sessions = Sessions::new(
            host,
            written.runner(move |_| CommandResult::success(started)),
        )
        .with_config(looking_once());
        sessions
            .start(&start_with_invite("/Users/dev/code/side-project"))
            .await
            .unwrap();
        let host = ClaudeHost::new(
            Computer::Windows,
            Some("C:\\Users\\dev\\bin\\claude.exe".to_owned()),
        )
        .with_folder_check(|_| true);
        let sessions = Sessions::new(
            host,
            written.runner(move |_| CommandResult::success(started)),
        )
        .with_config(looking_once());
        sessions
            .start(&start_with_invite("C:\\Users\\dev\\code\\side-project"))
            .await
            .unwrap();
        let lines = written.lines();
        no_secret_in(&lines);
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(
            lines[0].starts_with("debug sessoes: zsh -l -c "),
            "{lines:?}"
        );
        assert!(
            lines[0].contains(" ~/code/side-project /opt/claude --bg --name "),
            "{lines:?}"
        );
        assert!(
            lines[1].starts_with("debug sessoes: claude.exe --bg --name "),
            "{lines:?}"
        );
        assert!(
            lines.iter().all(|line| line.contains(" → 0 em ")),
            "{lines:?}"
        );
    }

    #[tokio::test]
    async fn a_claude_error_that_repeats_the_message_never_reaches_the_file() {
        for said in [
            "error: unknown command 'segredo marcado da rodada'",
            "error: 'segredo'",
        ] {
            let written = Written::new("/Users/dev");
            for (computer, claude, folder) in [
                (Computer::Mac, "/opt/claude", "/Users/dev/code/x"),
                (
                    Computer::Windows,
                    "C:\\Users\\dev\\bin\\claude.exe",
                    "C:\\Users\\dev\\code\\x",
                ),
            ] {
                let host =
                    ClaudeHost::new(computer, Some(claude.to_owned())).with_folder_check(|_| true);
                let sessions = Sessions::new(
                    host,
                    written.runner(move |_| CommandResult::failure(1, said.to_owned())),
                );
                let start = SessionStart {
                    prompt: Some("segredo marcado da rodada".to_owned()),
                    ..start_with_invite(folder)
                };
                sessions.start(&start).await.unwrap_err();
            }
            let all = written.lines().join("\n");
            assert!(!all.contains("segredo"), "{all}");
            assert!(all.contains("‹motivo fora do log›"), "{all}");
        }
    }

    #[tokio::test]
    async fn a_token_in_the_input_in_the_environment_or_in_an_error_never_reaches_the_file() {
        let written = Written::new("/Users/dev");
        let runner = written.runner(|_| {
            CommandResult::failure(
                3,
                format!("recusado o token {TOKEN}.\nsegunda linha com {INVITE}"),
            )
        });
        let request = CommandRequest::new(
            "/opt/homebrew/bin/kiwi",
            [
                "seat",
                "hold",
                "--session",
                "4c86d518-b982-4015-a022-6f47f914e501",
            ],
            LONG,
        )
        .with_stdin(TOKEN.as_bytes())
        .with_env("KIWI_SEAT_TOKEN", Secret::new(TOKEN));
        runner.run(request).await;
        let lines = written.lines();
        no_secret_in(&lines);
        assert_eq!(lines.len(), 1);
        assert!(
            lines[0].starts_with(
                "error assentos: kiwi seat hold --session 4c86d518-b982-4015-a022-6f47f914e501 (com entrada) → saiu com 3 em "
            ),
            "{lines:?}"
        );
        assert!(
            lines[0].ends_with(": recusado o token ‹36 caracteres›"),
            "{lines:?}"
        );
    }

    #[tokio::test]
    async fn routine_that_works_stays_out_and_routine_that_fails_is_an_error() {
        let written = Written::new("/Users/dev");
        let host = ClaudeHost::new(Computer::Mac, Some("/opt/claude".to_owned()));
        let sessions = Sessions::new(host, written.runner(|_| CommandResult::success("[]")));
        sessions.list().await;
        assert_eq!(written.lines(), Vec::<String>::new());

        let host = ClaudeHost::new(Computer::Mac, Some("/opt/claude".to_owned()));
        let sessions = Sessions::new(
            host,
            written.runner(|_| CommandResult::failure(2, "error: supervisor did not respond")),
        );
        sessions.list().await;
        let lines = written.lines();
        assert_eq!(lines.len(), 1);
        assert!(lines[0].starts_with("error sessoes: "), "{lines:?}");
        assert!(
            lines[0].ends_with(": error: supervisor did not respond"),
            "{lines:?}"
        );
    }

    #[tokio::test]
    async fn a_probe_that_ends_with_the_expected_code_is_not_an_error_and_a_timeout_always_is() {
        let written = Written::new("/Users/dev");
        let probe = || {
            CommandRequest::new("/usr/bin/git", ["rev-parse", "--verify", "T1-x"], LONG)
                .expecting([1, 128])
        };
        written
            .runner(|_| CommandResult::failure(128, "fatal: Needed a single revision"))
            .run(probe())
            .await;
        written
            .runner(|_| CommandResult::failure(2, ""))
            .run(probe())
            .await;
        let timed_out = CommandResult {
            exit_code: 128,
            stdout: String::new(),
            stderr: String::new(),
            timed_out: true,
        };
        written
            .runner(move |_| timed_out.clone())
            .run(probe())
            .await;
        let lines = written.lines();
        assert_eq!(lines.len(), 3, "{lines:?}");
        assert!(
            lines[0].starts_with("debug ponte: git rev-parse --verify ‹4› → 128 em "),
            "{lines:?}"
        );
        assert!(
            lines[0].ends_with(" (esperado): fatal: Needed a single revision"),
            "{lines:?}"
        );
        assert!(
            lines[1].starts_with("error ponte: ") && lines[1].contains(" → saiu com 2 em "),
            "{lines:?}"
        );
        assert!(
            lines[2].starts_with("error ponte: ") && lines[2].contains(" → passou do tempo em "),
            "{lines:?}"
        );
    }

    #[test]
    fn each_program_falls_in_its_area() {
        for (program, area) in [
            ("/usr/bin/ssh", Area::Windows),
            ("scp", Area::Windows),
            ("C:\\Users\\dev\\bin\\kiwi.exe", Area::Assentos),
            ("/opt/claude", Area::Sessoes),
            ("claude.exe", Area::Sessoes),
            ("git", Area::Ponte),
            ("powershell", Area::App),
        ] {
            assert_eq!(Area::for_command(program), area, "{program}");
        }
    }
}
