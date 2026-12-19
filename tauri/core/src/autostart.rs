use std::sync::Arc;
use std::time::Duration;

use crate::command::{CommandRequest, CommandResult, CommandRunner};
use crate::computer::Computer;
use crate::log::{Area, text};

use tokio::sync::watch;

pub const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
pub const RUN_VALUE: &str = "Bridge";
pub const TRAY_FLAG: &str = "--na-bandeja";

const TIMEOUT: Duration = Duration::from_secs(10);

pub const FIRST_REPORT_LIMIT: Duration = Duration::from_secs(60);
pub const NO_REPORT_LINE: &str = "A página não disse em 60 s se a janela está à vista; o cartão da demonstração vem mesmo assim.";

pub struct PageReport(watch::Sender<bool>);

impl Default for PageReport {
    fn default() -> Self {
        Self(watch::Sender::new(false))
    }
}

impl PageReport {
    pub fn heard(&self) {
        self.0.send_replace(true);
    }

    pub fn waiter(&self) -> PageWaiter {
        PageWaiter(self.0.subscribe())
    }
}

pub struct PageWaiter(watch::Receiver<bool>);

impl PageWaiter {
    pub async fn heard_within(mut self, limit: Duration) -> bool {
        self.heard_by(limit).await
    }

    pub async fn heard_by(&mut self, limit: Duration) -> bool {
        matches!(
            tokio::time::timeout(limit, self.0.wait_for(|heard| *heard)).await,
            Ok(Ok(_))
        )
    }
}

pub fn starts_in_the_tray<A: AsRef<str>>(arguments: impl IntoIterator<Item = A>) -> bool {
    arguments
        .into_iter()
        .any(|argument| argument.as_ref() == TRAY_FLAG)
}

pub const fn page_line(hidden: bool) -> &'static str {
    if hidden {
        "A página parou: a janela não está à vista."
    } else {
        "A página voltou: a janela está à vista."
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseAction {
    Hide,
    Quit,
}

pub const fn wants_tray(computer: Computer, demo: bool, starts_in_the_tray: bool) -> bool {
    matches!(computer, Computer::Windows) && (!demo || starts_in_the_tray)
}

pub const fn on_window_close(computer: Computer, has_tray: bool) -> CloseAction {
    match (computer, has_tray) {
        (Computer::Windows, true) => CloseAction::Hide,
        _ => CloseAction::Quit,
    }
}

pub fn run_data(executable: &str) -> Result<String, String> {
    if executable.is_empty() {
        return Err("Não achei o caminho do programa da Bridge.".to_owned());
    }
    if executable.contains('"') {
        return Err("O caminho do programa da Bridge tem aspas: não dá pra registrar.".to_owned());
    }
    Ok(format!("\"{executable}\" {TRAY_FLAG}"))
}

fn reg(system_root: Option<&str>, arguments: &[&str]) -> CommandRequest {
    let root = system_root
        .map(|root| root.trim_end_matches('\\'))
        .filter(|root| !root.is_empty())
        .unwrap_or(r"C:\Windows");
    CommandRequest::new(
        format!(r"{root}\System32\reg.exe"),
        arguments.iter().copied(),
        TIMEOUT,
    )
    .dying_with_the_bridge()
    .in_area(Area::App)
}

pub fn enable_request(
    executable: &str,
    system_root: Option<&str>,
) -> Result<CommandRequest, String> {
    enable_request_in(RUN_KEY, executable, system_root)
}

fn enable_request_in(
    key: &str,
    executable: &str,
    system_root: Option<&str>,
) -> Result<CommandRequest, String> {
    let data = run_data(executable)?;
    Ok(reg(
        system_root,
        &[
            "add", key, "/v", RUN_VALUE, "/t", "REG_SZ", "/d", &data, "/f",
        ],
    ))
}

pub fn disable_request(system_root: Option<&str>) -> CommandRequest {
    reg(system_root, &["delete", RUN_KEY, "/v", RUN_VALUE, "/f"]).expecting([1])
}

pub fn query_request(system_root: Option<&str>) -> CommandRequest {
    reg(system_root, &["query", RUN_KEY, "/v", RUN_VALUE]).expecting([1])
}

fn refusal(what: &str, result: &CommandResult) -> String {
    let said = text::first_line(&result.stderr);
    let said = said.as_deref().unwrap_or("sem mensagem de erro");
    format!("{what}: {said}")
}

pub struct Autostart {
    computer: Computer,
    runner: Option<Arc<dyn CommandRunner>>,
    executable: String,
    system_root: Option<String>,
}

impl Autostart {
    pub fn new(
        computer: Computer,
        runner: Arc<dyn CommandRunner>,
        executable: impl Into<String>,
        system_root: Option<String>,
    ) -> Self {
        Self {
            computer,
            runner: Some(runner),
            executable: executable.into(),
            system_root,
        }
    }

    pub const fn for_demo(computer: Computer) -> Self {
        Self {
            computer,
            runner: None,
            executable: String::new(),
            system_root: None,
        }
    }

    pub const fn available(&self) -> bool {
        matches!(self.computer, Computer::Windows)
    }

    pub async fn set(&self, on: bool) -> Result<(), String> {
        if !self.available() {
            return Err("Abrir com o sistema só existe na Bridge do Windows.".to_owned());
        }
        let Some(runner) = &self.runner else {
            return Ok(());
        };
        let root = self.system_root.as_deref();
        if on {
            let result = runner.run(enable_request(&self.executable, root)?).await;
            return if result.succeeded() {
                Ok(())
            } else {
                Err(refusal(
                    "Não deu pra registrar a Bridge pra abrir com o Windows",
                    &result,
                ))
            };
        }
        let removed = runner.run(disable_request(root)).await;
        if removed.succeeded() {
            return Ok(());
        }
        let still = runner.run(query_request(root)).await;
        if still.succeeded() || still.timed_out || still.exit_code < 0 {
            return Err(refusal(
                "Não deu pra tirar a Bridge do abrir com o Windows",
                &removed,
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    #[tokio::test(start_paused = true)]
    async fn the_demo_card_waits_for_the_first_word_of_the_page_however_late_it_comes() {
        let report = Arc::new(PageReport::default());
        let waiting = tokio::spawn(report.waiter().heard_within(FIRST_REPORT_LIMIT));
        tokio::time::sleep(Duration::from_secs(10)).await;
        assert!(!waiting.is_finished());
        let started = tokio::time::Instant::now();
        report.heard();
        assert_eq!(waiting.await.ok(), Some(true));
        assert_eq!(started.elapsed(), Duration::ZERO);
    }

    #[tokio::test(start_paused = true)]
    async fn a_page_that_spoke_before_the_wait_lets_the_card_through_at_once() {
        let report = PageReport::default();
        report.heard();
        let started = tokio::time::Instant::now();
        assert!(report.waiter().heard_within(FIRST_REPORT_LIMIT).await);
        assert_eq!(started.elapsed(), Duration::ZERO);
    }

    #[tokio::test(start_paused = true)]
    async fn a_page_that_never_speaks_lets_the_card_through_at_the_limit() {
        let report = PageReport::default();
        let started = tokio::time::Instant::now();
        assert!(!report.waiter().heard_within(FIRST_REPORT_LIMIT).await);
        assert_eq!(started.elapsed(), FIRST_REPORT_LIMIT);
        let gone = PageReport::default().waiter();
        assert!(!gone.heard_within(FIRST_REPORT_LIMIT).await);
    }
    use crate::fake::{Call, FakeRunner};

    const EXE: &str = r"C:\Users\dev\AppData\Local\Bridge\bridge.exe";
    const REG: &str = r"C:\Windows\System32\reg.exe";

    fn windows(
        answer: impl Fn(&Call) -> CommandResult + Send + Sync + 'static,
    ) -> (Autostart, Arc<FakeRunner>) {
        let runner = Arc::new(FakeRunner::new(answer));
        let autostart = Autostart::new(Computer::Windows, runner.clone(), EXE, None);
        (autostart, runner)
    }

    fn verbs(runner: &FakeRunner) -> Vec<String> {
        runner
            .calls()
            .iter()
            .map(|call| call.arguments.first().cloned().unwrap_or_default())
            .collect()
    }

    #[tokio::test]
    async fn turning_it_on_writes_the_bridge_under_the_run_key_of_the_person_only() {
        let (autostart, runner) = windows(|_| CommandResult::success(""));
        assert_eq!(autostart.set(true).await, Ok(()));
        let calls = runner.calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].executable, REG);
        assert_eq!(
            calls[0].arguments,
            [
                "add",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                "/v",
                "Bridge",
                "/t",
                "REG_SZ",
                "/d",
                r#""C:\Users\dev\AppData\Local\Bridge\bridge.exe" --na-bandeja"#,
                "/f",
            ]
        );
        assert!(calls[0].dies_with_bridge);
    }

    #[test]
    fn every_request_stays_in_the_persons_own_hive_and_never_the_machines() {
        let requests = [
            enable_request(EXE, Some(r"D:\Windows\")).unwrap(),
            disable_request(Some(r"D:\Windows")),
            query_request(None),
        ];
        for request in &requests {
            assert!(request.executable.ends_with(r"\System32\reg.exe"));
            assert!(
                request.arguments[1].starts_with(r"HKCU\"),
                "{:?}",
                request.arguments
            );
            assert!(
                !request.arguments.iter().any(|argument| {
                    let upper = argument.to_uppercase();
                    upper.starts_with("HKLM") || upper.starts_with("HKEY_LOCAL_MACHINE")
                }),
                "{:?}",
                request.arguments
            );
        }
        assert_eq!(requests[0].executable, r"D:\Windows\System32\reg.exe");
        assert_eq!(requests[2].executable, REG);
    }

    #[tokio::test]
    async fn turning_it_off_deletes_the_value() {
        let (autostart, runner) = windows(|_| CommandResult::success(""));
        assert_eq!(autostart.set(false).await, Ok(()));
        let calls = runner.calls();
        assert_eq!(
            calls[0].arguments,
            ["delete", RUN_KEY, "/v", RUN_VALUE, "/f"]
        );
        assert_eq!(verbs(&runner), ["delete"]);
    }

    #[tokio::test]
    async fn turning_off_what_was_never_on_is_fine_because_the_value_is_not_there() {
        let (autostart, runner) = windows(|_| CommandResult::failure(1, "ERROR: not found"));
        assert_eq!(autostart.set(false).await, Ok(()));
        assert_eq!(verbs(&runner), ["delete", "query"]);
    }

    #[tokio::test]
    async fn a_value_that_stays_after_the_delete_is_an_error() {
        let (autostart, _) = windows(|call| {
            if call.arguments.first().map(String::as_str) == Some("query") {
                CommandResult::success("Bridge    REG_SZ    ...")
            } else {
                CommandResult::failure(1, "ERROR: Access is denied.\n")
            }
        });
        assert_eq!(
            autostart.set(false).await,
            Err(
                "Não deu pra tirar a Bridge do abrir com o Windows: ERROR: Access is denied."
                    .to_owned()
            )
        );
    }

    #[tokio::test]
    async fn a_refused_write_is_said_with_what_the_system_answered() {
        let (autostart, _) = windows(|_| CommandResult::failure(1, "ERROR: Access is denied.\n"));
        assert_eq!(
            autostart.set(true).await,
            Err(
                "Não deu pra registrar a Bridge pra abrir com o Windows: ERROR: Access is denied."
                    .to_owned()
            )
        );
    }

    #[tokio::test]
    async fn the_demo_and_the_mac_never_touch_the_registry() {
        let demo = Autostart::for_demo(Computer::Windows);
        assert_eq!(demo.set(true).await, Ok(()));
        assert_eq!(demo.set(false).await, Ok(()));
        let runner = Arc::new(FakeRunner::new(|_| CommandResult::success("")));
        let mac = Autostart::new(
            Computer::Mac,
            runner.clone(),
            "/Applications/Bridge.app",
            None,
        );
        assert!(!mac.available());
        assert!(mac.set(true).await.is_err());
        assert!(runner.calls().is_empty());
    }

    #[tokio::test]
    async fn a_folder_with_a_space_goes_inside_quotes_so_windows_opens_the_whole_path() {
        let spaced = r"C:\Users\Dev Test\AppData\Local\Bridge\bridge.exe";
        let runner = Arc::new(FakeRunner::new(|_| CommandResult::success("")));
        let autostart = Autostart::new(Computer::Windows, runner.clone(), spaced, None);
        assert_eq!(autostart.set(true).await, Ok(()));
        let calls = runner.calls();
        let data = calls[0].arguments.get(7).map(String::as_str);
        assert_eq!(
            data,
            Some(r#""C:\Users\Dev Test\AppData\Local\Bridge\bridge.exe" --na-bandeja"#)
        );
        assert_eq!(calls[0].arguments.get(6).map(String::as_str), Some("/d"));
    }

    #[test]
    fn a_path_with_quotes_or_no_path_is_refused_before_anything_runs() {
        assert!(run_data(r#"C:\Users\dev" /d calc.exe"#).is_err());
        assert!(run_data("").is_err());
        assert!(enable_request(r#"C:\a"b\bridge.exe"#, None).is_err());
    }

    #[test]
    fn closing_the_window_hides_it_only_where_there_is_a_tray_to_bring_it_back() {
        assert_eq!(on_window_close(Computer::Windows, true), CloseAction::Hide);
        assert_eq!(on_window_close(Computer::Windows, false), CloseAction::Quit);
        assert_eq!(on_window_close(Computer::Mac, true), CloseAction::Quit);
        assert_eq!(on_window_close(Computer::Mac, false), CloseAction::Quit);
    }

    #[test]
    fn only_the_tray_flag_starts_without_a_window() {
        assert!(starts_in_the_tray(["bridge.exe", "--na-bandeja"]));
        assert!(!starts_in_the_tray(["bridge.exe"]));
        assert!(!starts_in_the_tray([
            "bridge.exe",
            "--demo",
            "--na-bandeja-x"
        ]));
    }

    #[test]
    fn the_tray_is_for_the_real_windows_bridge_and_for_a_demonstration_asked_to_start_in_it() {
        assert!(wants_tray(Computer::Windows, false, false));
        assert!(wants_tray(Computer::Windows, false, true));
        assert!(!wants_tray(Computer::Windows, true, false));
        assert!(wants_tray(Computer::Windows, true, true));
        assert!(!wants_tray(Computer::Mac, false, false));
        assert!(!wants_tray(Computer::Mac, false, true));
        assert!(!wants_tray(Computer::Mac, true, true));
    }

    #[tokio::test]
    async fn a_demonstration_with_a_tray_still_writes_nothing_to_the_registry() {
        let autostart = Autostart::for_demo(Computer::Windows);
        assert!(wants_tray(Computer::Windows, true, true));
        assert_eq!(autostart.set(true).await, Ok(()));
        assert_eq!(autostart.set(false).await, Ok(()));
        assert!(autostart.runner.is_none());
    }

    #[test]
    fn the_log_says_when_the_page_stops_and_when_it_is_back() {
        assert_eq!(
            page_line(true),
            "A página parou: a janela não está à vista."
        );
        assert_eq!(page_line(false), "A página voltou: a janela está à vista.");
        assert!(page_line(true).contains("parou: a janela"));
        assert!(page_line(false).contains("voltou: a janela"));
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn on_windows_the_registry_keeps_the_quoted_path_exactly_as_written() {
        use crate::command::ProcessRunner;

        let key = format!(r"HKCU\Software\KiwiBridgeTest-{}", std::process::id());
        let root = std::env::var("SystemRoot").ok();
        let root = root.as_deref();
        let spaced = r"C:\Users\Dev Test\AppData\Local\Bridge\bridge.exe";
        let request = enable_request_in(&key, spaced, root).unwrap();
        assert!(!request.arguments.iter().any(|argument| argument == RUN_KEY));
        let added = ProcessRunner.run(request).await;
        let read = ProcessRunner
            .run(reg(root, &["query", &key, "/v", RUN_VALUE]))
            .await;
        let removed = ProcessRunner.run(reg(root, &["delete", &key, "/f"])).await;
        let gone = ProcessRunner.run(reg(root, &["query", &key])).await;
        assert!(added.succeeded(), "{}", added.stderr);
        assert!(read.succeeded(), "{}", read.stderr);
        let data = read.stdout.lines().find_map(|line| {
            line.split_once("REG_SZ")
                .map(|(_, data)| data.trim().to_owned())
        });
        assert_eq!(
            data.as_deref(),
            Some(r#""C:\Users\Dev Test\AppData\Local\Bridge\bridge.exe" --na-bandeja"#)
        );
        assert!(removed.succeeded(), "{}", removed.stderr);
        assert!(!gone.succeeded());
    }
}
