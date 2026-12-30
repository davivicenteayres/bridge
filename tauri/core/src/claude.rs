use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use crate::command::{CommandRequest, CommandResult};
use crate::computer::Computer;
use crate::log::Area;

pub const FOLDER_MISSING: i32 = 126;
pub const CLAUDE_MISSING: i32 = 127;
pub const MAX_WINDOWS_COMMAND_LINE: usize = 30_000;

pub(crate) const LOGIN_SHELL: &str = if cfg!(target_os = "linux") {
    "/bin/sh"
} else {
    "/bin/zsh"
};
const MAC_SCRIPT: &str = "dir=$1; shift\n[ \"$dir\" = \"~\" ] && dir=$HOME\ncd -- \"$dir\" 2>/dev/null || exit 126\nexec \"$@\"";

const KEPT_SCRIPT: &str = "dir=$1; shift\n[ \"$dir\" = \"~\" ] && dir=$HOME\ncd -- \"$dir\" 2>/dev/null || exit 126\nPATH=\"${1%/*}:$PATH\"; export PATH\nexec \"$@\"";

type Finder = Arc<dyn Fn() -> Option<PathBuf> + Send + Sync>;
type FolderCheck = Arc<dyn Fn(&str) -> bool + Send + Sync>;

#[derive(Clone)]
pub struct ClaudeHost {
    pub computer: Computer,
    pub claude: Option<String>,
    pub home: Option<String>,
    folder_exists: FolderCheck,
    finder: Option<Finder>,
}

impl ClaudeHost {
    pub fn new(computer: Computer, claude: Option<String>) -> Self {
        Self {
            computer,
            claude,
            home: None,
            folder_exists: Arc::new(|folder| Path::new(folder).is_dir()),
            finder: None,
        }
    }

    pub fn detect() -> Self {
        let computer = Computer::current();
        let home = home_folder(computer);
        let claude = find_claude(computer, home.as_deref());
        let mut host = Self::new(computer, claude);
        host.home = home;
        host
    }

    #[must_use]
    pub fn or_from(mut self, finds: impl Fn() -> Option<PathBuf> + Send + Sync + 'static) -> Self {
        self.finder = Some(Arc::new(finds));
        self
    }

    pub fn is_found(&self) -> bool {
        self.claude.is_some() || self.finder.as_ref().is_some_and(|finds| finds().is_some())
    }

    #[must_use]
    pub fn with_folder_check(
        mut self,
        exists: impl Fn(&str) -> bool + Send + Sync + 'static,
    ) -> Self {
        self.folder_exists = Arc::new(exists);
        self
    }

    pub fn request(
        &self,
        arguments: &[String],
        folder: Option<&str>,
        timeout: Duration,
    ) -> Result<CommandRequest, CommandResult> {
        match self.computer {
            Computer::Mac => {
                let found = match (&self.claude, &self.finder) {
                    (None, Some(finds)) => finds(),
                    _ => None,
                };
                let found = found.and_then(|path| Some(path.to_str()?.to_owned()));
                let script = if found.is_some() {
                    KEPT_SCRIPT
                } else {
                    MAC_SCRIPT
                };
                let claude = found.or_else(|| self.claude.clone());
                let mut all = vec![
                    "-l".to_owned(),
                    "-c".to_owned(),
                    script.to_owned(),
                    "kb-claude".to_owned(),
                    folder.unwrap_or("~").to_owned(),
                    claude.unwrap_or_else(|| "claude".to_owned()),
                ];
                all.extend(arguments.iter().cloned());
                Ok(CommandRequest::new(LOGIN_SHELL, all, timeout).in_area(Area::Sessoes))
            }
            Computer::Windows => {
                let Some(claude) = self.claude.as_deref() else {
                    return Err(CommandResult::failure(
                        CLAUDE_MISSING,
                        "claude.exe não encontrado",
                    ));
                };
                if let Some(folder) = folder
                    && !(self.folder_exists)(folder)
                {
                    return Err(CommandResult::failure(FOLDER_MISSING, "pasta não existe"));
                }
                let request = CommandRequest::new(claude, arguments.iter().cloned(), timeout);
                Ok(match folder.or(self.home.as_deref()) {
                    Some(folder) => request.in_folder(folder),
                    None => request,
                })
            }
        }
    }
}

pub(crate) fn home_folder(computer: Computer) -> Option<String> {
    let name = match computer {
        Computer::Mac => "HOME",
        Computer::Windows => "USERPROFILE",
    };
    std::env::var(name).ok().filter(|home| !home.is_empty())
}

pub fn find_claude(computer: Computer, home: Option<&str>) -> Option<String> {
    let candidates: Vec<PathBuf> = match computer {
        Computer::Mac => home
            .map(|home| Path::new(home).join(".local/bin/claude"))
            .into_iter()
            .chain([
                PathBuf::from("/opt/homebrew/bin/claude"),
                PathBuf::from("/usr/local/bin/claude"),
            ])
            .collect(),
        Computer::Windows => std::env::var_os("PATH")
            .map(|path| {
                std::env::split_paths(&path)
                    .map(|folder| folder.join("claude.exe"))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
            .into_iter()
            .chain(home.map(|home| {
                Path::new(home)
                    .join(".local")
                    .join("bin")
                    .join("claude.exe")
            }))
            .collect(),
    };
    candidates
        .into_iter()
        .find(|path| path.is_absolute() && path.is_file())
        .map(|path| path.to_string_lossy().into_owned())
}

pub fn windows_command_line(arguments: &[String]) -> String {
    arguments
        .iter()
        .map(|argument| windows_quote(argument))
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn windows_quote(argument: &str) -> String {
    let special = [' ', '\t', '\n', '\u{0B}', '"'];
    if !argument.is_empty() && !argument.contains(special) {
        return argument.to_owned();
    }
    let mut quoted = String::from("\"");
    let mut backslashes = 0;
    for character in argument.chars() {
        if character == '\\' {
            backslashes += 1;
            continue;
        }
        if character == '"' {
            quoted.push_str(&"\\".repeat(backslashes * 2 + 1));
            quoted.push('"');
        } else {
            quoted.push_str(&"\\".repeat(backslashes));
            quoted.push(character);
        }
        backslashes = 0;
    }
    quoted.push_str(&"\\".repeat(backslashes * 2));
    quoted.push('"');
    quoted
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{CLAUDE_MISSING, ClaudeHost, FOLDER_MISSING, windows_command_line, windows_quote};
    use crate::computer::Computer;

    const SHORT: Duration = Duration::from_secs(1);

    fn arguments(list: &[&str]) -> Vec<String> {
        list.iter().map(|text| (*text).to_owned()).collect()
    }

    fn windows_argv(command_line: &str) -> Vec<String> {
        let characters: Vec<char> = command_line.chars().collect();
        let mut args = Vec::new();
        let mut current = String::new();
        let mut in_quotes = false;
        let mut has_arg = false;
        let mut at = 0;
        while at < characters.len() {
            let character = characters[at];
            if character == '\\' {
                let mut count = 0;
                while at < characters.len() && characters[at] == '\\' {
                    count += 1;
                    at += 1;
                }
                if at < characters.len() && characters[at] == '"' {
                    current.push_str(&"\\".repeat(count / 2));
                    if count % 2 == 1 {
                        current.push('"');
                        at += 1;
                    }
                } else {
                    current.push_str(&"\\".repeat(count));
                }
                has_arg = true;
                continue;
            }
            at += 1;
            if character == '"' {
                in_quotes = !in_quotes;
                has_arg = true;
            } else if (character == ' ' || character == '\t') && !in_quotes {
                if has_arg {
                    args.push(std::mem::take(&mut current));
                }
                has_arg = false;
            } else {
                current.push(character);
                has_arg = true;
            }
        }
        if has_arg {
            args.push(current);
        }
        args
    }

    #[test]
    fn on_the_mac_claude_runs_in_the_folder_through_a_login_shell() {
        let host = ClaudeHost::new(Computer::Mac, Some("/opt/claude".to_owned()));
        let request = host
            .request(
                &arguments(&["agents", "--json"]),
                Some("/Users/dev/code/side-project"),
                SHORT,
            )
            .unwrap();
        assert_eq!(request.executable, super::LOGIN_SHELL);
        assert_eq!(request.arguments[..2], ["-l", "-c"]);
        assert!(request.arguments[2].contains("exit 126"));
        assert_eq!(
            request.arguments[3..],
            [
                "kb-claude",
                "/Users/dev/code/side-project",
                "/opt/claude",
                "agents",
                "--json"
            ]
        );
        assert_eq!(request.stdin, None);
        assert_eq!(request.folder, None);
    }

    #[test]
    fn on_the_mac_no_folder_means_the_home_folder() {
        let host = ClaudeHost::new(Computer::Mac, None);
        let request = host
            .request(&arguments(&["stop", "abc"]), None, SHORT)
            .unwrap();
        assert_eq!(
            request.arguments[3..],
            ["kb-claude", "~", "claude", "stop", "abc"]
        );
    }

    #[test]
    fn on_windows_claude_runs_directly_in_the_folder() {
        let host = ClaudeHost::new(Computer::Windows, Some("C:\\bin\\claude.exe".to_owned()))
            .with_folder_check(|folder| folder == "C:\\Users\\dev\\code\\side-project");
        let request = host
            .request(
                &arguments(&["--bg", "oi \"você\""]),
                Some("C:\\Users\\dev\\code\\side-project"),
                SHORT,
            )
            .unwrap();
        assert_eq!(request.executable, "C:\\bin\\claude.exe");
        assert_eq!(request.arguments, ["--bg", "oi \"você\""]);
        assert_eq!(
            request.folder.as_deref(),
            Some("C:\\Users\\dev\\code\\side-project")
        );
        assert_eq!(request.stdin, None);
    }

    #[test]
    fn on_windows_no_folder_means_the_home_folder() {
        let mut host = ClaudeHost::new(Computer::Windows, Some("claude.exe".to_owned()));
        host.home = Some("C:\\Users\\dev".to_owned());
        let request = host.request(&arguments(&["agents"]), None, SHORT).unwrap();
        assert_eq!(request.folder.as_deref(), Some("C:\\Users\\dev"));
    }

    #[test]
    fn on_windows_a_missing_folder_or_claude_never_starts_a_process() {
        let host = ClaudeHost::new(Computer::Windows, Some("claude.exe".to_owned()))
            .with_folder_check(|_| false);
        let missing = host
            .request(&arguments(&["--bg"]), Some("C:\\nada"), SHORT)
            .err()
            .unwrap();
        assert_eq!(missing.exit_code, FOLDER_MISSING);
        let host = ClaudeHost::new(Computer::Windows, None);
        let missing = host
            .request(&arguments(&["agents"]), None, SHORT)
            .err()
            .unwrap();
        assert_eq!(missing.exit_code, CLAUDE_MISSING);
    }

    #[test]
    fn windows_arguments_survive_the_command_line() {
        let hard = arguments(&[
            "--bg",
            "",
            "a b",
            "tab\taqui",
            "aspas \"no meio\"",
            "barra\\",
            "barra final com espaco \\",
            "C:\\Users\\dev\\code",
            "\\\\\"",
            "linha\nnova",
            "ação",
        ]);
        assert_eq!(windows_argv(&windows_command_line(&hard)), hard);
        assert_eq!(windows_quote("simples"), "simples");
        assert_eq!(windows_quote(""), "\"\"");
    }
}
