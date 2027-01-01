use std::collections::VecDeque;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use crate::command::{CommandFuture, CommandRequest, CommandResult, CommandRunner, Secret};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    pub executable: String,
    pub arguments: Vec<String>,
    pub env: Vec<(String, Secret)>,
    pub stdin: Option<Vec<u8>>,
    pub folder: Option<String>,
    pub dies_with_bridge: bool,
}

type Answer = Box<dyn Fn(&Call) -> CommandResult + Send + Sync>;

pub struct FakeRunner {
    answer: Answer,
    calls: Mutex<Vec<Call>>,
    slow: Mutex<Option<(&'static str, Duration)>>,
}

impl FakeRunner {
    pub fn new(answer: impl Fn(&Call) -> CommandResult + Send + Sync + 'static) -> Self {
        Self {
            answer: Box::new(answer),
            calls: Mutex::new(Vec::new()),
            slow: Mutex::new(None),
        }
    }

    pub fn is_slow_to(&self, word: &'static str, takes: Duration) {
        *self.slow.lock().unwrap_or_else(PoisonError::into_inner) = Some((word, takes));
    }

    fn takes(&self, call: &Call) -> Option<Duration> {
        let slow = *self.slow.lock().unwrap_or_else(PoisonError::into_inner);
        let (word, takes) = slow?;
        call.arguments.iter().any(|it| it == word).then_some(takes)
    }

    pub fn in_order(results: impl IntoIterator<Item = CommandResult>) -> Self {
        let left = Mutex::new(results.into_iter().collect::<VecDeque<_>>());
        Self::new(move |call| {
            left.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .pop_front()
                .unwrap_or_else(|| {
                    CommandResult::failure(
                        -1,
                        format!(
                            "o teste não combinou resposta pra: {} {}",
                            call.executable,
                            call.arguments.join(" ")
                        ),
                    )
                })
        })
    }

    pub fn calls(&self) -> Vec<Call> {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl CommandRunner for FakeRunner {
    fn run(&self, request: CommandRequest) -> CommandFuture<'_> {
        let from_file = request.stdin_file.and_then(|(file, skipping)| {
            let bytes = std::fs::read(file).ok()?;
            bytes
                .get(usize::try_from(skipping).ok()?..)
                .map(<[u8]>::to_vec)
        });
        let call = Call {
            executable: request.executable,
            arguments: request.arguments,
            env: request.env,
            stdin: request.stdin.or(from_file),
            folder: request.folder,
            dies_with_bridge: request.dies_with_bridge,
        };
        let calls = || self.calls.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(takes) = self.takes(&call) {
            calls().push(call.clone());
            return Box::pin(async move {
                tokio::time::sleep(takes).await;
                (self.answer)(&call)
            });
        }
        let result = (self.answer)(&call);
        calls().push(call);
        if let Some(sink) = request.on_line {
            for line in result.stdout.lines().chain(result.stderr.lines()) {
                sink(line);
            }
        }
        Box::pin(std::future::ready(result))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use super::{Call, FakeRunner};
    use crate::command::{CommandRequest, CommandResult, CommandRunner};

    const SHORT: Duration = Duration::from_secs(1);

    async fn version_of(runner: &dyn CommandRunner) -> Option<String> {
        let result = runner
            .run(CommandRequest::new("kiwi", ["--version"], SHORT))
            .await;
        result.succeeded().then(|| result.stdout.trim().to_owned())
    }

    #[tokio::test]
    async fn code_that_takes_a_runner_never_starts_a_process_in_a_test() {
        let runner = FakeRunner::in_order([CommandResult::success("2026.12.10\n")]);
        assert_eq!(version_of(&runner).await.as_deref(), Some("2026.12.10"));
        assert_eq!(
            runner.calls(),
            [Call {
                executable: "kiwi".to_owned(),
                arguments: vec!["--version".to_owned()],
                env: Vec::new(),
                stdin: None,
                folder: None,
                dies_with_bridge: false,
            }]
        );
    }

    #[tokio::test]
    async fn answers_come_in_the_order_given_and_then_run_out() {
        let runner = FakeRunner::in_order([
            CommandResult::success("um"),
            CommandResult::failure(3, "dois"),
        ]);
        let request = || CommandRequest::new("ssh", ["windows", "ver"], SHORT);
        assert_eq!(runner.run(request()).await.stdout, "um");
        assert_eq!(runner.run(request()).await.exit_code, 3);
        let third = runner.run(request()).await;
        assert_eq!(third.exit_code, -1);
        assert_eq!(
            third.stderr,
            "o teste não combinou resposta pra: ssh windows ver"
        );
        assert_eq!(runner.calls().len(), 3);
    }

    #[tokio::test]
    async fn the_answer_can_depend_on_the_call() {
        let runner = FakeRunner::new(|call| {
            if call.executable == "claude" {
                CommandResult::success("[]")
            } else {
                CommandResult::failure(127, "")
            }
        });
        let claude = CommandRequest::new("claude", ["agents", "--json"], SHORT);
        let other = CommandRequest::new("outro", Vec::<String>::new(), SHORT);
        assert!(runner.run(claude).await.succeeded());
        assert_eq!(runner.run(other).await.exit_code, 127);
    }

    #[tokio::test]
    async fn stdin_is_recorded_and_lines_are_handed_over() {
        let runner = FakeRunner::in_order([CommandResult::success("a\nb\n")]);
        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&seen);
        let request = CommandRequest::new("powershell", ["-Command", "-"], SHORT)
            .with_stdin("Get-Date")
            .with_lines(move |line| sink.lock().unwrap().push(line.to_owned()));
        runner.run(request).await;
        assert_eq!(*seen.lock().unwrap(), ["a", "b"]);
        assert_eq!(
            runner.calls().first().and_then(|call| call.stdin.clone()),
            Some(b"Get-Date".to_vec())
        );
    }
}
