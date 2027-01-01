use std::path::Path;
use std::time::Duration;

use serde::Deserialize;

use crate::tunnel::PROGRAM;
use crate::{CommandRequest, CommandRunner};

const LIMIT: Duration = Duration::from_secs(30);
const ALL: [&str; 2] = ["github", "google"];

#[derive(Deserialize)]
struct Told {
    logins: Vec<String>,
}

pub fn read(line: &str) -> Option<Vec<&'static str>> {
    let told: Told = serde_json::from_str(line).ok()?;
    let known: Vec<_> = ALL
        .into_iter()
        .filter(|one| told.logins.iter().any(|it| it == one))
        .collect();
    (!known.is_empty()).then_some(known)
}

pub async fn ask(
    runner: &dyn CommandRunner,
    folder: &Path,
    says: impl Fn(Vec<&'static str>) + Send + Sync + 'static,
) {
    let program = folder.join(PROGRAM);
    let request = CommandRequest::new(program.to_string_lossy(), ["--logins"], LIMIT);
    let request = request.with_lines(move |line| {
        if let Some(logins) = read(line) {
            says(logins);
        }
    });
    drop(runner.run(request).await);
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::{ask, read};
    use crate::{CommandResult, FakeRunner};

    #[derive(serde::Deserialize)]
    struct Case {
        body: String,
        means: Option<Vec<String>>,
    }

    #[derive(serde::Deserialize)]
    struct Shared {
        logins: Vec<Case>,
    }

    #[test]
    fn only_a_line_with_a_known_login_is_read() -> Result<(), serde_json::Error> {
        let shared = include_str!("../../../Tests/shared/accounts/cases.json");
        let shared: Shared = serde_json::from_str(shared)?;
        assert!(shared.logins.len() > 5);
        for case in shared.logins {
            let means = read(&case.body).map(|it| it.iter().map(ToString::to_string).collect());
            assert_eq!(means, case.means, "{}", case.body);
        }
        assert_eq!(read("bridge-host: argumento desconhecido."), None);
        Ok(())
    }

    #[tokio::test]
    async fn what_was_kept_and_what_changed_both_reach_the_screen() {
        let told = "{\"logins\":[\"github\"]}\n{\"logins\":[\"github\",\"google\"]}\n";
        let runner = FakeRunner::new(move |_| CommandResult::success(told));
        let heard = Arc::new(Mutex::new(Vec::new()));
        let hears = Arc::clone(&heard);
        ask(&runner, std::path::Path::new("beside"), move |it| {
            hears.lock().unwrap().push(it);
        })
        .await;
        assert_eq!(
            *heard.lock().unwrap(),
            [vec!["github"], vec!["github", "google"]]
        );
        let [call] = &runner.calls()[..] else {
            panic!("one program")
        };
        assert_eq!(call.arguments, ["--logins"]);
    }
}
