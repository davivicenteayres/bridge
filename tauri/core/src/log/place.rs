use std::path::Path;
use std::time::Duration;

use super::{Area, Level, LogFile, text, write};
use crate::command::{CommandRequest, CommandResult};
use crate::computer::Computer;
use crate::words::settings::settings_windows;

const OPEN_TIMEOUT: Duration = Duration::from_secs(10);

pub fn shown_folder(
    computer: Computer,
    folder: &Path,
    local_app_data: Option<&str>,
    home: &str,
) -> String {
    let folder = folder.to_string_lossy();
    let base = local_app_data
        .map(|base| base.trim_end_matches('\\'))
        .filter(|base| !base.is_empty() && computer == Computer::Windows);
    if let Some(base) = base
        && let Some(start) = folder.get(..base.len())
        && start.eq_ignore_ascii_case(base)
        && let Some(rest) = folder.get(base.len()..)
        && (rest.is_empty() || rest.starts_with('\\'))
    {
        return format!("%LOCALAPPDATA%{rest}");
    }
    text::home_relative(&folder, home)
}

pub fn open_request(
    computer: Computer,
    file: &LogFile,
    system_root: Option<&str>,
) -> Result<CommandRequest, String> {
    let folder = file.folder().to_string_lossy().into_owned();
    let request = match computer {
        Computer::Mac => {
            let path = file.path();
            let arguments = if path.exists() {
                vec!["-R".to_owned(), path.to_string_lossy().into_owned()]
            } else {
                vec![folder]
            };
            CommandRequest::new("/usr/bin/open", arguments, OPEN_TIMEOUT)
        }
        Computer::Windows => {
            let root = system_root
                .map(|root| root.trim_end_matches('\\'))
                .filter(|root| !root.is_empty())
                .unwrap_or(r"C:\Windows");
            if folder.contains('"') {
                write(
                    Level::Error,
                    Area::App,
                    "A pasta do log tem aspas no caminho.",
                );
                return Err(settings_windows::log_not_opened().to_owned());
            }
            let folder = match folder.trim_end_matches('\\') {
                trimmed if trimmed.ends_with(':') => folder.as_str(),
                trimmed => trimmed,
            };
            let nothing: [&str; 0] = [];
            CommandRequest::new(format!(r"{root}\explorer.exe"), nothing, OPEN_TIMEOUT)
                .with_raw_argument(format!("\"{folder}\""))
                .expecting([1])
        }
    };
    Ok(request.in_area(Area::App))
}

pub fn open_outcome(computer: Computer, result: &CommandResult) -> Result<(), String> {
    let opened = match computer {
        Computer::Mac => result.succeeded(),
        Computer::Windows => !result.timed_out && result.exit_code >= 0,
    };
    if opened {
        return Ok(());
    }
    let why = text::first_line(&result.stderr);
    let why = why.as_deref().unwrap_or("sem mensagem de erro");
    let line = format!("Não deu pra abrir a pasta do log: {why}");
    write(Level::Error, Area::App, &line);
    Err(settings_windows::log_not_opened().to_owned())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;
    use std::time::SystemTime;

    use super::{open_outcome, open_request, shown_folder};
    use crate::command::CommandResult;
    use crate::computer::Computer;
    use crate::log::{Area, LogFile};
    use crate::words::settings::settings_windows;

    #[test]
    fn the_folder_is_shown_the_way_a_person_can_paste_it() {
        assert_eq!(
            shown_folder(
                Computer::Windows,
                Path::new(r"C:\Users\dev\AppData\Local\Bridge\Logs"),
                Some(r"c:\users\dev\appdata\local\"),
                r"C:\Users\dev",
            ),
            r"%LOCALAPPDATA%\Bridge\Logs"
        );
        assert_eq!(
            shown_folder(
                Computer::Windows,
                Path::new(r"C:\Users\dev\AppData\LocalLow\Bridge"),
                Some(r"C:\Users\dev\AppData\Local"),
                r"C:\Users\dev",
            ),
            r"~\AppData\LocalLow\Bridge"
        );
        assert_eq!(
            shown_folder(
                Computer::Mac,
                Path::new("/Users/dev/Library/Logs/Bridge"),
                Some("/Users/dev/Library"),
                "/Users/dev",
            ),
            "~/Library/Logs/Bridge"
        );
        assert_eq!(
            shown_folder(
                Computer::Mac,
                Path::new("/tmp/bridge-demo-1/Logs"),
                None,
                "/Users/dev"
            ),
            "/tmp/bridge-demo-1/Logs"
        );
    }

    #[test]
    fn on_the_mac_the_file_is_shown_in_the_finder_and_the_folder_when_there_is_no_file_yet() {
        let folder = std::env::temp_dir().join(format!("kb-place-{}", std::process::id()));
        let file = LogFile::new(&folder, "bridge-tauri");
        let empty = open_request(Computer::Mac, &file, None).unwrap();
        assert_eq!(empty.executable, "/usr/bin/open");
        assert_eq!(empty.arguments, [folder.to_string_lossy()]);
        file.append("uma linha", SystemTime::now());
        let written = open_request(Computer::Mac, &file, None).unwrap();
        assert_eq!(
            written.arguments,
            ["-R".into(), file.path().to_string_lossy()]
        );
        assert_eq!(written.log.area, Some(Area::App));
        assert_eq!(written.raw_argument, None);
        fs::remove_dir_all(folder).ok();
    }

    #[test]
    fn on_windows_the_folder_opens_in_the_explorer_of_the_system_folder() {
        let file = LogFile::new(r"C:\Users\dev\AppData\Local\Bridge\Logs", "bridge");
        let request = open_request(Computer::Windows, &file, Some(r"D:\Windows\")).unwrap();
        assert_eq!(request.executable, r"D:\Windows\explorer.exe");
        assert!(request.arguments.is_empty());
        assert_eq!(
            request.raw_argument.as_deref(),
            Some(r#""C:\Users\dev\AppData\Local\Bridge\Logs""#)
        );
        assert_eq!(request.log.expected, [1]);
        for missing in [None, Some("")] {
            assert_eq!(
                open_request(Computer::Windows, &file, missing)
                    .unwrap()
                    .executable,
                r"C:\Windows\explorer.exe"
            );
        }
    }

    #[test]
    fn a_comma_or_a_space_in_the_folder_goes_inside_quotes_so_the_explorer_reads_one_folder() {
        let raw = |folder: &str| {
            open_request(Computer::Windows, &LogFile::new(folder, "bridge"), None)
                .map(|request| request.raw_argument.unwrap_or_default())
        };
        assert_eq!(
            raw(r"C:\Users\Dev, Test\AppData\Local\Bridge\Logs"),
            Ok(r#""C:\Users\Dev, Test\AppData\Local\Bridge\Logs""#.to_owned())
        );
        assert_eq!(
            raw(r"C:\Users\dev\Logs\"),
            Ok(r#""C:\Users\dev\Logs""#.to_owned())
        );
        assert_eq!(raw(r"D:\"), Ok(r#""D:\""#.to_owned()));
        assert_eq!(
            raw(r#"C:\Users\dev" /select,C:\Windows"#),
            Err(settings_windows::log_not_opened().to_owned())
        );
    }

    #[test]
    fn the_explorer_answers_one_even_when_it_opens_and_only_not_starting_is_an_error() {
        let windows = |result: &CommandResult| open_outcome(Computer::Windows, result);
        assert_eq!(windows(&CommandResult::success("")), Ok(()));
        assert_eq!(windows(&CommandResult::failure(1, "")), Ok(()));
        assert_eq!(
            windows(&CommandResult::failure(
                -1,
                "não consegui rodar explorer.exe: não achei\nmais"
            )),
            Err(settings_windows::log_not_opened().to_owned())
        );
        assert_eq!(
            open_outcome(Computer::Mac, &CommandResult::success("")),
            Ok(())
        );
        assert_eq!(
            open_outcome(Computer::Mac, &CommandResult::failure(1, "")),
            Err(settings_windows::log_not_opened().to_owned())
        );
    }
}
