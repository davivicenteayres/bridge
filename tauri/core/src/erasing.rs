use std::path::Path;
use std::time::Duration;

use crate::log::Area;
use crate::tunnel::PROGRAM;
use crate::{CommandRequest, CommandRunner};

const LIMIT: Duration = Duration::from_secs(90);
const WITH_A_NOTE: i32 = 6;
const STAYED: i32 = 7;
const REST: [&str; 2] = ["KiwiBridge.a-conferir", "KiwiBridge.apagando-"];
pub const NOT_OPENED: &str = "Não consegui abrir o programa que apaga os dados. Nada foi apagado.";
pub const CLOSES: &str = "A Bridge fecha agora.";
const NOT_SURE: &str =
    "Não sei se os dados foram todos apagados. Feche a Bridge, abra de novo e confira.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Told {
    Erased(Vec<String>),
    Stayed(Vec<String>),
}

pub async fn erase(runner: &dyn CommandRunner, folder: &Path) -> Told {
    let program = folder.join(PROGRAM);
    let request = CommandRequest::new(program.to_string_lossy(), ["erase", "--yes"], LIMIT);
    let result = runner.run(request.in_area(Area::App)).await;
    let lines = result.stdout.lines().map(str::trim);
    let lines: Vec<String> = lines
        .filter(|it| !it.is_empty())
        .map(str::to_owned)
        .collect();
    match result.exit_code {
        _ if result.timed_out => Told::Stayed(vec![NOT_SURE.to_owned()]),
        0 | WITH_A_NOTE if !lines.is_empty() => Told::Erased(lines),
        STAYED if !lines.is_empty() => Told::Stayed(lines),
        _ => Told::Stayed(vec![NOT_OPENED.to_owned()]),
    }
}

pub fn has_a_rest(data: &Path) -> bool {
    let inside = std::fs::read_dir(data).into_iter().flatten().flatten();
    inside.into_iter().any(|one| {
        let name = one.file_name();
        let name = name.to_string_lossy();
        REST.iter().any(|it| name.starts_with(it))
    })
}

pub async fn end_the_rest(runner: &dyn CommandRunner, folder: &Path) {
    let program = folder.join(PROGRAM);
    let request = CommandRequest::new(program.to_string_lossy(), ["erase", "--rest"], LIMIT);
    drop(runner.run(request.in_area(Area::App)).await);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CommandResult, FakeRunner};

    fn said(exit_code: i32, stdout: &str) -> CommandResult {
        CommandResult {
            exit_code,
            ..CommandResult::success(stdout)
        }
    }

    #[tokio::test]
    async fn only_a_known_answer_with_its_lines_counts_as_erased() {
        let lines = || vec!["Uma.".to_owned(), "Outra.".to_owned()];
        let late = CommandResult {
            timed_out: true,
            ..said(0, "Uma.")
        };
        for (answer, told) in [
            (said(0, "Uma.\r\n\r\nOutra.\r\n"), Told::Erased(lines())),
            (said(6, "Uma.\nOutra.\n"), Told::Erased(lines())),
            (said(7, "Uma.\nOutra.\n"), Told::Stayed(lines())),
            (said(0, ""), Told::Stayed(vec![NOT_OPENED.to_owned()])),
            (said(3, ""), Told::Stayed(vec![NOT_OPENED.to_owned()])),
            (said(-1, "Uma."), Told::Stayed(vec![NOT_OPENED.to_owned()])),
            (late, Told::Stayed(vec![NOT_SURE.to_owned()])),
        ] {
            let runner = FakeRunner::in_order([answer.clone()]);
            assert_eq!(erase(&runner, Path::new("app")).await, told, "{answer:?}");
            assert_eq!(runner.calls()[0].arguments, ["erase", "--yes"]);
        }
    }

    #[test]
    fn what_it_says_is_what_the_mac_says() {
        let shared = include_str!("../../../Tests/shared/erasing.json");
        let shared: serde_json::Value = serde_json::from_str(shared).unwrap();
        assert_eq!(shared["failed"], NOT_OPENED);
        assert_eq!(shared["closes"], CLOSES);
    }

    #[test]
    fn a_rest_is_seen_by_its_name_and_the_folder_in_use_is_not_one() {
        let data = std::env::temp_dir().join(format!("kb-rest-{}", std::process::id()));
        for (name, is_rest) in [
            ("KiwiBridge", false),
            ("KiwiBridge.de-lado-1", false),
            ("KiwiBridge.apagando-1", true),
            ("KiwiBridge.a-conferir", true),
        ] {
            std::fs::create_dir_all(data.join(name)).unwrap();
            assert_eq!(has_a_rest(&data), is_rest, "{name}");
            std::fs::remove_dir_all(&data).unwrap();
        }
        assert!(!has_a_rest(&data));
    }
}
