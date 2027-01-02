use std::fmt;
use std::fs::File;
use std::future::Future;
use std::io::{self, Seek, SeekFrom};
use std::path::PathBuf;
use std::pin::Pin;
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
use tokio::process::{ChildStdin, Command};

use crate::log::{self, Area, Level, LogHint};
use crate::words::opening::{own_failures, session_errors};

#[cfg(windows)]
pub(crate) const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandResult {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
    pub timed_out: bool,
}

impl CommandResult {
    pub fn success(stdout: impl Into<String>) -> Self {
        Self {
            exit_code: 0,
            stdout: stdout.into(),
            stderr: String::new(),
            timed_out: false,
        }
    }

    pub fn failure(exit_code: i32, stderr: impl Into<String>) -> Self {
        Self {
            exit_code,
            stdout: String::new(),
            stderr: stderr.into(),
            timed_out: false,
        }
    }

    pub const fn succeeded(&self) -> bool {
        self.exit_code == 0 && !self.timed_out
    }
}

pub type LineSink = Arc<dyn Fn(&str) + Send + Sync>;

#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn reveal(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("***")
    }
}

#[derive(Clone)]
pub struct CommandRequest {
    pub executable: String,
    pub arguments: Vec<String>,
    pub env: Vec<(String, Secret)>,
    pub stdin: Option<Vec<u8>>,
    pub stdin_file: Option<(PathBuf, u64)>,
    pub folder: Option<String>,
    pub timeout: Duration,
    pub on_line: Option<LineSink>,
    pub dies_with_bridge: bool,
    pub log: LogHint,
    pub raw_argument: Option<String>,
}

impl CommandRequest {
    pub fn new<A: Into<String>>(
        executable: impl Into<String>,
        arguments: impl IntoIterator<Item = A>,
        timeout: Duration,
    ) -> Self {
        Self {
            executable: executable.into(),
            arguments: arguments.into_iter().map(Into::into).collect(),
            env: Vec::new(),
            stdin: None,
            stdin_file: None,
            folder: None,
            timeout,
            on_line: None,
            dies_with_bridge: false,
            log: LogHint::default(),
            raw_argument: None,
        }
    }

    #[must_use]
    pub fn in_folder(mut self, folder: impl Into<String>) -> Self {
        self.folder = Some(folder.into());
        self
    }

    #[must_use]
    pub fn with_env(mut self, name: impl Into<String>, value: Secret) -> Self {
        self.env.push((name.into(), value));
        self
    }

    #[must_use]
    pub fn with_stdin(mut self, bytes: impl Into<Vec<u8>>) -> Self {
        self.stdin = Some(bytes.into());
        self
    }

    #[must_use]
    pub fn with_stdin_from(mut self, file: impl Into<PathBuf>, skipping: u64) -> Self {
        self.stdin_file = Some((file.into(), skipping));
        self
    }

    #[must_use]
    pub fn with_raw_argument(mut self, text: impl Into<String>) -> Self {
        self.raw_argument = Some(text.into());
        self
    }

    #[must_use]
    pub const fn dying_with_the_bridge(mut self) -> Self {
        self.dies_with_bridge = true;
        self
    }

    #[must_use]
    pub const fn in_area(mut self, area: Area) -> Self {
        self.log.area = Some(area);
        self
    }

    #[must_use]
    pub fn expecting(mut self, codes: impl IntoIterator<Item = i32>) -> Self {
        self.log.expected = codes.into_iter().collect();
        self
    }

    #[must_use]
    pub const fn hiding_its_output(mut self) -> Self {
        self.log.hides_output = true;
        self
    }

    #[must_use]
    pub const fn as_routine(mut self) -> Self {
        self.log.routine = true;
        self
    }

    #[must_use]
    pub fn with_lines(mut self, sink: impl Fn(&str) + Send + Sync + 'static) -> Self {
        self.on_line = Some(Arc::new(sink));
        self
    }
}

pub type CommandFuture<'a> = Pin<Box<dyn Future<Output = CommandResult> + Send + 'a>>;

pub trait CommandRunner: Send + Sync {
    fn run(&self, request: CommandRequest) -> CommandFuture<'_>;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ProcessRunner;

impl CommandRunner for ProcessRunner {
    fn run(&self, request: CommandRequest) -> CommandFuture<'_> {
        Box::pin(run_process(request))
    }
}

#[cfg(windows)]
pub(crate) fn tie_to_bridge(process_id: Option<u32>) {
    use crate::log::{self, JobTrouble};

    static JOB: std::sync::OnceLock<Option<bridge_win_sys::Job>> = std::sync::OnceLock::new();
    let say = |trouble: JobTrouble, error: &std::io::Error| {
        let (level, line) = log::job_trouble(trouble, &error.to_string());
        log::write(level, Area::App, &line);
    };
    let job = JOB.get_or_init(|| match bridge_win_sys::Job::new() {
        Ok(job) => Some(job),
        Err(error) => {
            say(JobTrouble::Create, &error);
            None
        }
    });
    if let (Some(job), Some(process_id)) = (job, process_id)
        && let Err(error) = job.assign(process_id)
    {
        say(JobTrouble::Assign(process_id), &error);
    }
}

#[cfg(not(windows))]
pub(crate) const fn tie_to_bridge(_process_id: Option<u32>) {}

fn given(file: &(PathBuf, u64)) -> io::Result<Stdio> {
    let mut open = File::open(&file.0)?;
    open.seek(SeekFrom::Start(file.1))?;
    Ok(Stdio::from(open))
}

async fn run_process(request: CommandRequest) -> CommandResult {
    let given = match request.stdin_file.as_ref().map(given).transpose() {
        Ok(given) => given,
        Err(error) => {
            let why = format!(
                "não consegui ler a entrada de {}: {error}",
                request.executable
            );
            log::write(Level::Error, Area::App, &why);
            return CommandResult::failure(-1, own_failures::input_unread());
        }
    };
    let mut command = Command::new(&request.executable);
    command
        .args(&request.arguments)
        .stdin(match given {
            Some(given) => given,
            None if request.stdin.is_some() => Stdio::piped(),
            None => Stdio::null(),
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    if let Some(folder) = &request.folder {
        command.current_dir(folder);
    }
    command.envs(
        request
            .env
            .iter()
            .map(|(name, value)| (name.as_str(), value.reveal())),
    );
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);
    #[cfg(windows)]
    if let Some(raw) = &request.raw_argument {
        command.raw_arg(raw);
    }

    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            let why = format!("não consegui rodar {}: {error}", request.executable);
            log::write(Level::Error, Area::App, &why);
            if let Some(folder) = &request.folder
                && !std::path::Path::new(folder).is_dir()
            {
                return CommandResult::failure(-1, session_errors::folder_missing(folder));
            }
            let program = request.executable.rsplit(['/', '\\']).next();
            let program = program.unwrap_or(&request.executable);
            return CommandResult::failure(-1, own_failures::not_opened(program));
        }
    };
    if request.dies_with_bridge {
        tie_to_bridge(child.id());
    }
    let input = child.stdin.take().zip(request.stdin);
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let sink = request.on_line.as_ref();
    let mut out = Vec::new();
    let mut err = Vec::new();

    let finished = {
        let work = async {
            let ((), (), (), status) = tokio::join!(
                feed(input),
                drain(stdout, &mut out, sink),
                drain(stderr, &mut err, sink),
                child.wait(),
            );
            status
        };
        tokio::time::timeout(request.timeout, work).await
    };
    let (exit_code, timed_out) = match finished {
        Ok(Ok(status)) => (status.code().unwrap_or(-1), false),
        Ok(Err(_)) => (-1, false),
        Err(_) => {
            child.kill().await.ok();
            (-1, true)
        }
    };
    CommandResult {
        exit_code,
        stdout: String::from_utf8_lossy(&out).into_owned(),
        stderr: String::from_utf8_lossy(&err).into_owned(),
        timed_out,
    }
}

async fn feed(input: Option<(ChildStdin, Vec<u8>)>) {
    if let Some((mut pipe, bytes)) = input
        && pipe.write_all(&bytes).await.is_ok()
    {
        pipe.shutdown().await.ok();
    }
}

async fn drain<R: AsyncRead + Unpin>(
    reader: Option<R>,
    all: &mut Vec<u8>,
    sink: Option<&LineSink>,
) {
    let Some(mut reader) = reader else {
        return;
    };
    let mut pending = Vec::new();
    let mut chunk = [0_u8; 8192];
    loop {
        let read = match reader.read(&mut chunk).await {
            Ok(0) | Err(_) => break,
            Ok(read) => read,
        };
        let Some(bytes) = chunk.get(..read) else {
            break;
        };
        all.extend_from_slice(bytes);
        let Some(sink) = sink else {
            continue;
        };
        pending.extend_from_slice(bytes);
        while let Some(end) = pending.iter().position(|byte| *byte == b'\n') {
            let line: Vec<u8> = pending.drain(..=end).collect();
            sink(&clean_line(&line));
        }
    }
    if let Some(sink) = sink
        && !pending.is_empty()
    {
        sink(&clean_line(&pending));
    }
}

fn clean_line(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    let text = text.strip_suffix('\n').unwrap_or(&text);
    text.strip_suffix('\r').unwrap_or(text).to_owned()
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use super::{CommandRequest, CommandResult, CommandRunner, ProcessRunner, Secret, clean_line};

    const LONG: Duration = Duration::from_secs(30);

    fn echo(text: &str) -> CommandRequest {
        if cfg!(windows) {
            CommandRequest::new("cmd", ["/c", &format!("echo {text}")], LONG)
        } else {
            CommandRequest::new("/bin/echo", [text], LONG)
        }
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn on_windows_a_raw_argument_reaches_the_program_exactly_as_written() {
        let quoted = r#""C:\Users\Dev, Test\AppData\Local\Bridge\Logs""#;
        let request =
            CommandRequest::new("cmd", ["/d", "/c", "echo"], LONG).with_raw_argument(quoted);
        let result = ProcessRunner.run(request).await;
        assert!(result.succeeded(), "{}", result.stderr);
        assert_eq!(result.stdout.trim(), quoted);
    }

    fn shell(script: &str) -> CommandRequest {
        if cfg!(windows) {
            CommandRequest::new("cmd", ["/c", script], LONG)
        } else {
            CommandRequest::new("/bin/sh", ["-c", script], LONG)
        }
    }

    #[tokio::test]
    async fn a_command_tied_to_the_bridge_runs_like_any_other() {
        let request = echo("amarrado").dying_with_the_bridge();
        assert!(request.dies_with_bridge);
        assert!(!echo("solto").dies_with_bridge);
        let result = ProcessRunner.run(request).await;
        assert!(result.succeeded());
        assert_eq!(result.stdout.trim(), "amarrado");
    }

    fn copy_stdin() -> CommandRequest {
        if cfg!(windows) {
            CommandRequest::new("findstr", ["^"], LONG)
        } else {
            CommandRequest::new("/bin/cat", Vec::<String>::new(), LONG)
        }
    }

    fn sleep_ten_seconds() -> CommandRequest {
        if cfg!(windows) {
            CommandRequest::new(
                "powershell",
                ["-NoProfile", "-Command", "Start-Sleep -Seconds 10"],
                LONG,
            )
        } else {
            CommandRequest::new("/bin/sleep", ["10"], LONG)
        }
    }

    #[tokio::test]
    async fn a_command_that_works_gives_its_output_and_exit_zero() {
        let result = ProcessRunner.run(echo("ponte")).await;
        assert!(result.succeeded(), "{result:?}");
        assert_eq!(result.stdout.trim_end(), "ponte");
        assert_eq!(result.stderr, "");
    }

    #[tokio::test]
    async fn a_command_that_fails_keeps_its_exit_code_and_stderr() {
        let result = ProcessRunner.run(shell("echo falhou 1>&2&& exit 7")).await;
        assert!(!result.succeeded());
        assert_eq!(result.exit_code, 7);
        assert_eq!(result.stderr.trim_end(), "falhou");
        assert!(!result.timed_out);
    }

    #[tokio::test]
    async fn a_program_that_does_not_exist_is_a_failure_that_says_so() {
        let request = CommandRequest::new("nao-existe-este-programa", ["x"], LONG);
        let result = ProcessRunner.run(request).await;
        assert_eq!(result.exit_code, -1);
        assert!(
            result
                .stderr
                .starts_with("a Bridge não conseguiu abrir o nao-existe-este-programa."),
            "{result:?}"
        );
        assert!(!result.timed_out);
    }

    #[tokio::test]
    async fn a_secret_reaches_the_command_in_its_environment_and_the_path_stays() {
        let script = if cfg!(windows) {
            "echo %KB_TEST_SECRET% & where cmd"
        } else {
            "echo \"$KB_TEST_SECRET\"; command -v sh"
        };
        let result = ProcessRunner
            .run(shell(script).with_env("KB_TEST_SECRET", Secret::new("s3cr3t-value")))
            .await;
        assert!(result.succeeded(), "{result:?}");
        let mut lines = result.stdout.lines();
        assert_eq!(lines.next().map(str::trim), Some("s3cr3t-value"));
        assert!(lines.next().is_some_and(|line| !line.trim().is_empty()));
    }

    #[test]
    fn a_secret_never_shows_in_debug_output() {
        let request = shell("true").with_env(
            "KIWI_SEAT_TOKEN",
            Secret::new("tok_abcdefghijklmnopqrstuvwxyz"),
        );
        let shown = format!("{:?}", request.env);
        assert!(!shown.contains("tok_abc"), "{shown}");
        assert!(shown.contains("***"));
    }

    #[tokio::test]
    async fn a_file_reaches_the_command_from_where_it_is_told() {
        let file = std::env::temp_dir().join(format!("bridge-core-stdin-{}", std::process::id()));
        std::fs::write(&file, "salta\numa linha\n").unwrap();
        let result = ProcessRunner
            .run(copy_stdin().with_stdin_from(&file, 6))
            .await;
        std::fs::remove_file(&file).unwrap();
        assert!(result.succeeded(), "{result:?}");
        assert_eq!(result.stdout.trim_end(), "uma linha");
        let none = ProcessRunner
            .run(copy_stdin().with_stdin_from(&file, 0))
            .await;
        assert!(!none.succeeded());
    }

    #[tokio::test]
    async fn stdin_reaches_the_command() {
        let result = ProcessRunner
            .run(copy_stdin().with_stdin("uma linha\noutra linha\n"))
            .await;
        assert!(result.succeeded(), "{result:?}");
        let lines: Vec<&str> = result.stdout.lines().collect();
        assert_eq!(lines, ["uma linha", "outra linha"]);
    }

    #[tokio::test]
    async fn a_command_slower_than_the_timeout_is_killed() {
        let mut request = sleep_ten_seconds();
        request.timeout = Duration::from_millis(300);
        let started = Instant::now();
        let result = ProcessRunner.run(request).await;
        assert!(result.timed_out, "{result:?}");
        assert!(!result.succeeded());
        assert!(started.elapsed() < Duration::from_secs(8));
    }

    #[tokio::test]
    async fn each_line_is_handed_over_without_the_line_ending() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&seen);
        let request = shell("echo um&& echo dois").with_lines(move |line| {
            sink.lock().unwrap().push(line.to_owned());
        });
        let result = ProcessRunner.run(request).await;
        assert!(result.succeeded(), "{result:?}");
        assert_eq!(*seen.lock().unwrap(), ["um", "dois"]);
        assert_eq!(result.stdout.lines().collect::<Vec<_>>(), ["um", "dois"]);
    }

    #[tokio::test]
    async fn the_command_runs_in_the_folder_it_was_given() {
        let folder = std::env::temp_dir();
        let name = folder.file_name().unwrap().to_string_lossy().into_owned();
        let request = shell(if cfg!(windows) { "cd" } else { "pwd" })
            .in_folder(folder.to_string_lossy().into_owned());
        let result = ProcessRunner.run(request).await;
        assert!(result.succeeded(), "{result:?}");
        assert!(result.stdout.trim_end().ends_with(&name), "{result:?}");
    }

    #[tokio::test]
    async fn a_folder_that_does_not_exist_is_a_failure_that_says_so() {
        let request = echo("ponte").in_folder("/nao/existe/esta/pasta");
        let result = ProcessRunner.run(request).await;
        assert_eq!(result.exit_code, -1);
        assert!(
            result.stderr.contains("/nao/existe/esta/pasta"),
            "{result:?}"
        );
    }

    #[test]
    fn a_line_loses_only_its_ending() {
        assert_eq!(clean_line(b"texto\r\n"), "texto");
        assert_eq!(clean_line(b"texto\n"), "texto");
        assert_eq!(clean_line(b"texto"), "texto");
        assert_eq!(clean_line(b" com espaco \n"), " com espaco ");
    }

    #[test]
    fn success_needs_exit_zero_and_no_timeout() {
        assert!(CommandResult::success("ok").succeeded());
        assert!(!CommandResult::failure(1, "erro").succeeded());
        let mut late = CommandResult::success("");
        late.timed_out = true;
        assert!(!late.succeeded());
    }
}
