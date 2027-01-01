use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::claude::ClaudeHost;
use crate::command::{CommandFuture, CommandRequest, CommandResult, CommandRunner};
use crate::computer::Computer;
use crate::game_mode::{GameMode, ModeTiming, OldSeats};
use crate::history::{
    GameModeAgent, GameModeSession, HistoryAgent, HistoryError, HistoryStore, ReturnState,
};
use crate::mac_view::{
    MacBuild, MacFuture, MacPreset, MacReading, MacSeat, MacSeats, MacSession, MacSessions,
    MacSettings, MacSource, MacStatus, MacStuckCrossing, MacTask, ProjectFolder, WindowsHello,
};
use crate::parked::ParkedStore;
use crate::presets::PresetStore;
use crate::sessions::{SaysSent, Sessions};
use crate::stamp::Stamp;
use crate::terminal_window::{Desktop, Process, TopWindow};

pub const DEMO_FLAG: &str = "--demo";
pub const DEMO_CLAUDE: &str = "claude";
pub const DEMO_KIWI: &str = "kiwi";
const DEMO_TOKEN: &str = "demo-seat-token-0123456789";

pub const DEMO_ASK_FLAG: &str = "--demo-ask";
pub const DEMO_START_FLAG: &str = "--demo-start";
pub const DEMO_APPROVAL_FLAG: &str = "--demo-approval";
pub const DEMO_APPROVAL_MESSAGE_FLAG: &str = "--demo-approval-message";
pub const DEMO_APPROVAL_AGENT_FLAG: &str = "--demo-approval-agent";
pub const DEMO_STUCK_FLAG: &str = "--demo-stuck";

pub fn wants_demo_stuck<S: AsRef<str>>(arguments: impl IntoIterator<Item = S>) -> bool {
    arguments
        .into_iter()
        .any(|argument| argument.as_ref() == DEMO_STUCK_FLAG)
}

pub fn wants_demo_approval<S: AsRef<str>>(arguments: impl IntoIterator<Item = S>) -> bool {
    arguments
        .into_iter()
        .any(|argument| argument.as_ref() == DEMO_APPROVAL_FLAG)
}

pub fn wants_demo_approval_message<S: AsRef<str>>(arguments: impl IntoIterator<Item = S>) -> bool {
    arguments
        .into_iter()
        .any(|argument| argument.as_ref() == DEMO_APPROVAL_MESSAGE_FLAG)
}

pub fn wants_demo_approval_agent<S: AsRef<str>>(arguments: impl IntoIterator<Item = S>) -> bool {
    arguments
        .into_iter()
        .any(|argument| argument.as_ref() == DEMO_APPROVAL_AGENT_FLAG)
}

pub fn wants_demo_ask<S: AsRef<str>>(arguments: impl IntoIterator<Item = S>) -> bool {
    arguments
        .into_iter()
        .any(|argument| argument.as_ref() == DEMO_ASK_FLAG)
}

pub fn wants_demo_start<S: AsRef<str>>(arguments: impl IntoIterator<Item = S>) -> bool {
    let arguments: Vec<S> = arguments.into_iter().collect();
    wants_demo(arguments.iter().map(AsRef::as_ref))
        && arguments
            .iter()
            .any(|argument| argument.as_ref() == DEMO_START_FLAG)
}

pub const DEMO_TRAY_ASK_FLAG: &str = "--demo-tray-ask";

pub fn wants_demo_tray_ask<S: AsRef<str>>(arguments: impl IntoIterator<Item = S>) -> bool {
    let words: Vec<S> = arguments.into_iter().collect();
    wants_demo(words.iter().map(AsRef::as_ref))
        && words
            .iter()
            .any(|argument| argument.as_ref() == DEMO_TRAY_ASK_FLAG)
}

pub const DEMO_SHEET_FLAG: &str = "--demo-new-session";
pub const DEMO_BUILD_ALERT_FLAG: &str = "--demo-build-alert";

pub fn wants_demo_build_alert<S: AsRef<str>>(arguments: impl IntoIterator<Item = S>) -> bool {
    let words: Vec<S> = arguments.into_iter().collect();
    wants_demo(words.iter().map(AsRef::as_ref))
        && words
            .iter()
            .any(|argument| argument.as_ref() == DEMO_BUILD_ALERT_FLAG)
}

pub const DEMO_TUNNEL_FLAG: &str = "--demo-tunnel";

pub fn wants_demo_tunnel<S: AsRef<str>>(arguments: impl IntoIterator<Item = S>) -> bool {
    let words: Vec<S> = arguments.into_iter().collect();
    wants_demo(words.iter().map(AsRef::as_ref))
        && words
            .iter()
            .any(|argument| argument.as_ref() == DEMO_TUNNEL_FLAG)
}

pub fn wants_demo_sheet<S: AsRef<str>>(arguments: impl IntoIterator<Item = S>) -> bool {
    let words: Vec<S> = arguments.into_iter().collect();
    wants_demo(words.iter().map(AsRef::as_ref))
        && words
            .iter()
            .any(|argument| argument.as_ref() == DEMO_SHEET_FLAG)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DemoTheme {
    Light,
    Dark,
}

pub fn demo_theme<S: AsRef<str>>(arguments: impl IntoIterator<Item = S>) -> Option<DemoTheme> {
    let words: Vec<S> = arguments.into_iter().collect();
    if !wants_demo(words.iter().map(AsRef::as_ref)) {
        return None;
    }
    let has = |flag: &str| words.iter().any(|word| word.as_ref() == flag);
    if has("--demo-dark") {
        Some(DemoTheme::Dark)
    } else if has("--demo-light") {
        Some(DemoTheme::Light)
    } else {
        None
    }
}

pub const DEMO_GLASS_FLAG: &str = "--demo-glass";

pub fn demo_glass<S: AsRef<str>>(
    arguments: impl IntoIterator<Item = S>,
) -> Option<crate::glass::Glass> {
    let words: Vec<S> = arguments.into_iter().collect();
    if !wants_demo(words.iter().map(AsRef::as_ref)) {
        return None;
    }
    words
        .iter()
        .position(|word| word.as_ref() == DEMO_GLASS_FLAG)
        .and_then(|at| words.get(at + 1))
        .and_then(|word| crate::glass::Glass::from_word(word.as_ref()))
}

pub const DEMO_PALETTE_FLAG: &str = "--demo-palette";

pub fn demo_palette<S: AsRef<str>>(arguments: impl IntoIterator<Item = S>) -> Option<String> {
    let words: Vec<S> = arguments.into_iter().collect();
    if !wants_demo(words.iter().map(AsRef::as_ref)) {
        return None;
    }
    words
        .iter()
        .position(|word| word.as_ref() == DEMO_PALETTE_FLAG)
        .and_then(|at| words.get(at + 1))
        .map(|word| word.as_ref().to_owned())
        .filter(|id| crate::themes::is_theme_id(id))
}

pub const DEMO_TEXT_SIZE_FLAG: &str = "--demo-text-size";
pub const DEMO_MOTION_FLAG: &str = "--demo-motion";

fn demo_word<S: AsRef<str>>(arguments: impl IntoIterator<Item = S>, flag: &str) -> Option<String> {
    let words: Vec<S> = arguments.into_iter().collect();
    if !wants_demo(words.iter().map(AsRef::as_ref)) {
        return None;
    }
    words
        .iter()
        .position(|word| word.as_ref() == flag)
        .and_then(|at| words.get(at + 1))
        .map(|word| word.as_ref().to_owned())
}

pub fn demo_text_size<S: AsRef<str>>(
    arguments: impl IntoIterator<Item = S>,
) -> Option<crate::text_size::TextSize> {
    demo_word(arguments, DEMO_TEXT_SIZE_FLAG)
        .and_then(|word| crate::text_size::TextSize::from_word(&word))
}

pub fn demo_motion<S: AsRef<str>>(
    arguments: impl IntoIterator<Item = S>,
) -> Option<crate::text_size::Motion> {
    demo_word(arguments, DEMO_MOTION_FLAG)
        .and_then(|word| crate::text_size::Motion::from_word(&word))
}

pub const DEMO_SCROLL_TO_FLAG: &str = "--demo-scroll-to";

pub fn demo_scroll_to<S: AsRef<str>>(arguments: impl IntoIterator<Item = S>) -> Option<String> {
    demo_word(arguments, DEMO_SCROLL_TO_FLAG).filter(|id| {
        !id.is_empty()
            && id.len() <= 40
            && id
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    })
}

pub const DEMO_COMPUTER_FLAG: &str = "--demo-computer";
pub const DEMO_COMPUTER_WORDS: [&str; 44] = [
    "list",
    "moving",
    "orders",
    "open",
    "bring",
    "send",
    "hub",
    "hubOther",
    "hubFull",
    "hubForget",
    "hubOne",
    "hubAway",
    "hubCut",
    "hubForgot",
    "hubStuck",
    "hubStuckAll",
    "hubBig",
    "hubSeat",
    "hubNoClaude",
    "hubHomeForget",
    "hubHomeOff",
    "startAgain",
    "startAgainAll",
    "join",
    "joinNumbers",
    "joinConfirm",
    "joinTheirs",
    "joinDone",
    "joinWrong",
    "joinUnsure",
    "joinVouch",
    "vouch",
    "vouchWrong",
    "profile",
    "profileMarked",
    "profileElsewhere",
    "profileBlocked",
    "profileDelete",
    "profileRemoved",
    "profileSwitch",
    "profilePhoto",
    "enter",
    "enterOther",
    "enterSwitched",
];

pub fn demo_computer<S: AsRef<str>>(arguments: impl IntoIterator<Item = S>) -> Option<String> {
    demo_word(arguments, DEMO_COMPUTER_FLAG)
        .filter(|word| DEMO_COMPUTER_WORDS.contains(&word.as_str()))
}

pub const DEMO_FIRST_OPEN_FLAG: &str = "--demo-first-open";
pub const DEMO_FIRST_OPEN_AT_FLAG: &str = "--demo-first-open-at";
pub const DEMO_FIRST_OPEN_60_FLAG: &str = "--demo-first-open-60";
pub const DEMO_FIRST_OPEN_MEASURE_FLAG: &str = "--demo-first-open-measure";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FirstOpenPart {
    Login,
    Film,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FirstOpen {
    pub part: FirstOpenPart,
    pub at: Option<f64>,
    pub frames_per_second: u8,
    pub measured: bool,
}

pub fn demo_first_open<S: AsRef<str>>(arguments: impl IntoIterator<Item = S>) -> Option<FirstOpen> {
    let words: Vec<S> = arguments.into_iter().collect();
    let words: Vec<&str> = words.iter().map(AsRef::as_ref).collect();
    let part = match demo_word(words.iter(), DEMO_FIRST_OPEN_FLAG)?.as_str() {
        "login" => FirstOpenPart::Login,
        "film" => FirstOpenPart::Film,
        _ => return None,
    };
    let at = demo_word(words.iter(), DEMO_FIRST_OPEN_AT_FLAG)
        .and_then(|word| word.parse::<f64>().ok())
        .filter(|at| (0.0..=600.0).contains(at));
    let frames_per_second = if words.contains(&DEMO_FIRST_OPEN_60_FLAG) {
        60
    } else {
        30
    };
    Some(FirstOpen {
        part,
        at,
        frames_per_second,
        measured: words.contains(&DEMO_FIRST_OPEN_MEASURE_FLAG),
    })
}

pub const DEMO_MENU_FLAG: &str = "--demo-menu";

pub fn wants_demo_menu<S: AsRef<str>>(arguments: impl IntoIterator<Item = S>) -> bool {
    let words: Vec<S> = arguments.into_iter().collect();
    wants_demo(words.iter().map(AsRef::as_ref))
        && words
            .iter()
            .any(|argument| argument.as_ref() == DEMO_MENU_FLAG)
}

pub fn wants_demo<S: AsRef<str>>(arguments: impl IntoIterator<Item = S>) -> bool {
    arguments
        .into_iter()
        .any(|argument| argument.as_ref() == DEMO_FLAG)
}

pub const SECTION_FLAG: &str = "--section";

pub const SECTIONS: [&str; 6] = [
    "agents", "bridge", "presets", "requests", "history", "settings",
];

pub fn section_of<S: AsRef<str>>(
    arguments: impl IntoIterator<Item = S>,
) -> Result<Option<String>, String> {
    let mut words = arguments.into_iter();
    while let Some(word) = words.next() {
        if word.as_ref() == SECTION_FLAG {
            let name = words.next();
            let name = name.as_ref().map_or("", AsRef::as_ref);
            return if SECTIONS.contains(&name) {
                Ok(Some(name.to_owned()))
            } else {
                Err(format!(
                    "--section {name:?} não é uma aba. As abas são: {}.",
                    SECTIONS.join(", ")
                ))
            };
        }
    }
    Ok(None)
}

pub const DEMO_SESSIONS_FLAG: &str = "--demo-sessions";

pub const DEMO_SESSIONS_DEFAULT: usize = 4;

pub const DEMO_SESSIONS_MAX: usize = 5;

pub fn demo_session_count<S: AsRef<str>>(
    arguments: impl IntoIterator<Item = S>,
) -> Result<usize, String> {
    let mut words = arguments.into_iter();
    while let Some(word) = words.next() {
        if word.as_ref() == DEMO_SESSIONS_FLAG {
            let count = words.next();
            let count = count.as_ref().map_or("", AsRef::as_ref);
            return match count.parse::<usize>() {
                Ok(n) if n <= DEMO_SESSIONS_MAX && count.bytes().all(|b| b.is_ascii_digit()) => {
                    Ok(n)
                }
                _ => Err(format!(
                    "{DEMO_SESSIONS_FLAG} {count:?} não é um número de 0 a {DEMO_SESSIONS_MAX}."
                )),
            };
        }
    }
    Ok(DEMO_SESSIONS_DEFAULT)
}

pub fn demo_data_dir() -> PathBuf {
    std::env::temp_dir().join(format!("bridge-demo-{}", std::process::id()))
}

/// What the demo found in its folder before it opened.
#[derive(Debug, PartialEq, Eq)]
pub enum LeftFolder {
    Fresh,
    Cleared,
    Kept(ErrorKind),
}

/// A demo keeps its files in `%TEMP%\bridge-demo-<pid>`. That folder exists before this process
/// writes anything only when a dead process had the same PID and was killed before it could clear
/// it (Windows reuses PIDs). Its settings would make this demo skip the first-open question, so it
/// goes. Only this process's own path, never a name pattern.
pub fn clear_left_demo_data() -> LeftFolder {
    clear_left_demo_data_at(&demo_data_dir())
}

fn clear_left_demo_data_at(folder: &Path) -> LeftFolder {
    if !folder.exists() {
        return LeftFolder::Fresh;
    }
    match forget_demo_data(folder) {
        Ok(()) => LeftFolder::Cleared,
        Err(why) => LeftFolder::Kept(why.kind()),
    }
}

/// The log only names the folder, never its full path (it carries the person's user name), and
/// says the kind of error in a fixed word, never the system's message.
pub fn left_folder_line(left: &LeftFolder, folder: &Path) -> Option<String> {
    let name = folder
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    match left {
        LeftFolder::Fresh => None,
        LeftFolder::Cleared => Some(format!(
            "A pasta da demonstração {name} já existia, de um processo morto com o mesmo PID; apaguei antes de abrir."
        )),
        LeftFolder::Kept(kind) => Some(format!(
            "A pasta da demonstração {name} já existia, de um processo morto com o mesmo PID, e não consegui apagar (erro {kind:?}); a demonstração abre com o que ficou nela."
        )),
    }
}

pub fn demo_webview_dir() -> PathBuf {
    demo_data_dir().join("WebView2")
}

pub const FORGET_TRIES: u32 = 15;
pub const FORGET_WAIT: Duration = Duration::from_millis(200);

pub const WEBVIEW_PATIENCE: Duration = Duration::from_secs(5);

fn wait_for_the_webview() {
    #[cfg(windows)]
    match bridge_win_sys::wait_for_children("msedgewebview2.exe", WEBVIEW_PATIENCE) {
        Ok(alive) if alive.is_empty() => {}
        Ok(alive) => eprintln!("o WebView2 ainda está de pé (pid {alive:?})"),
        Err(why) => eprintln!("não deu pra esperar o WebView2 sair: {why}"),
    }
}

pub fn forget_demo_data(folder: &Path) -> std::io::Result<()> {
    wait_for_the_webview();
    forget_demo_data_with(
        folder,
        |path| std::fs::remove_dir_all(path),
        std::thread::sleep,
    )
}

pub fn forget_demo_data_with(
    folder: &Path,
    mut remove: impl FnMut(&Path) -> std::io::Result<()>,
    mut wait: impl FnMut(Duration),
) -> std::io::Result<()> {
    let mut last = Ok(());
    for tries in 1..=FORGET_TRIES {
        match remove(folder) {
            Ok(()) => return Ok(()),
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
            Err(error) => {
                last = Err(error);
                if tries < FORGET_TRIES {
                    wait(FORGET_WAIT);
                }
            }
        }
    }
    last
}

pub const DEMO_TIMING: ModeTiming = ModeTiming {
    turn_wait: Duration::from_secs(4),
    poll_every: Duration::from_secs(1),
};

pub const DEMO_NO_CHANNELS_FLAG: &str = "--demo-no-channels";

pub fn demo_kiwi<S: AsRef<str>>(arguments: impl IntoIterator<Item = S>) -> Option<String> {
    (!wants_no_channels(arguments)).then(|| DEMO_KIWI.to_owned())
}

pub fn wants_no_channels<S: AsRef<str>>(arguments: impl IntoIterator<Item = S>) -> bool {
    arguments
        .into_iter()
        .any(|argument| argument.as_ref() == DEMO_NO_CHANNELS_FLAG)
}

pub const DEMO_FREE_FLAG: &str = "--demo-free";

pub const DEMO_FREE_TIMING: ModeTiming = ModeTiming {
    turn_wait: Duration::from_secs(60),
    poll_every: Duration::from_secs(1),
};

pub fn wants_demo_free<S: AsRef<str>>(arguments: impl IntoIterator<Item = S>) -> bool {
    let words: Vec<S> = arguments.into_iter().collect();
    wants_demo(words.iter().map(AsRef::as_ref))
        && words
            .iter()
            .any(|argument| argument.as_ref() == DEMO_FREE_FLAG)
}

pub const DEMO_FAILED_FLAG: &str = "--demo-failed";

pub fn wants_demo_failed<S: AsRef<str>>(arguments: impl IntoIterator<Item = S>) -> bool {
    let words: Vec<S> = arguments.into_iter().collect();
    wants_demo(words.iter().map(AsRef::as_ref))
        && words
            .iter()
            .any(|argument| argument.as_ref() == DEMO_FAILED_FLAG)
}

pub const DEMO_READY_FLAG: &str = "--demo-ready";
pub const DEMO_NAMES_FLAG: &str = "--demo-names";
const ALIKE_NAME: &str = "loja-de-bicicletas-painel-novo-b";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DemoTale {
    Usual,
    Failed,
    Ready,
    Names,
}

pub fn demo_tale<S: AsRef<str>>(arguments: impl IntoIterator<Item = S>) -> DemoTale {
    let words: Vec<S> = arguments.into_iter().collect();
    let has = |flag: &str| words.iter().any(|argument| argument.as_ref() == flag);
    if wants_demo_failed(words.iter().map(AsRef::as_ref)) {
        DemoTale::Failed
    } else if wants_demo(words.iter().map(AsRef::as_ref)) && has(DEMO_READY_FLAG) {
        DemoTale::Ready
    } else if wants_demo(words.iter().map(AsRef::as_ref)) && has(DEMO_NAMES_FLAG) {
        DemoTale::Names
    } else {
        DemoTale::Usual
    }
}

pub fn demo_runner(computer: Computer, count: usize, tale: DemoTale) -> Arc<dyn CommandRunner> {
    let runner = DemoRunner::with_sessions(computer, count);
    Arc::new(match tale {
        DemoTale::Usual => runner,
        DemoTale::Failed => runner.with_failed(),
        DemoTale::Ready => runner.with_ready(),
        DemoTale::Names => runner.with_alike_names(),
    })
}

fn demo_job_home() -> PathBuf {
    demo_data_dir().join("home")
}

pub fn write_demo_ready(home: &Path) -> std::io::Result<()> {
    for told in demo_story().windows {
        let Some(short) = told.short.filter(|_| told.state == "blocked") else {
            continue;
        };
        let job = home.join(".claude").join("jobs").join(short);
        std::fs::create_dir_all(&job)?;
        std::fs::write(
            job.join("state.json"),
            r#"{"needs":"send a prompt to start"}"#,
        )?;
    }
    Ok(())
}

pub fn prepare_demo_ready() -> std::io::Result<()> {
    write_demo_ready(&demo_job_home())
}

pub fn projects_here(computer: Computer) -> [(&'static str, String); 2] {
    let home = demo_home(computer);
    let slash = match computer {
        Computer::Windows => '\\',
        Computer::Mac => '/',
    };
    ["side-project", "web-server"]
        .map(|project| (project, format!("{home}{slash}code{slash}{project}")))
}

pub const fn demo_home(computer: Computer) -> &'static str {
    match computer {
        Computer::Windows => "C:\\Users\\dev",
        Computer::Mac => "/Users/dev",
    }
}

pub fn demo_sessions(computer: Computer, runner: Arc<dyn CommandRunner>) -> Sessions {
    demo_sessions_at(computer, runner, &demo_job_home())
}

fn demo_sessions_at(computer: Computer, runner: Arc<dyn CommandRunner>, home: &Path) -> Sessions {
    let mut host =
        ClaudeHost::new(computer, Some(DEMO_CLAUDE.to_owned())).with_folder_check(|_| true);
    if home.is_dir() {
        host.home = home.to_str().map(str::to_owned);
    }
    Sessions::new(host, runner).with_typer(Arc::new(SaysSent))
}

pub fn demo_game_mode(
    computer: Computer,
    runner: Arc<dyn CommandRunner>,
    data_dir: &Path,
) -> GameMode {
    GameMode::new(
        demo_sessions(computer, runner.clone()),
        OldSeats::new(runner, None),
        PresetStore::new(data_dir.join("KiwiBridge").join("presets.json")),
        ParkedStore::windows_in(data_dir),
        Some(HistoryStore::in_data_dir(data_dir)),
    )
    .with_timing(DEMO_TIMING)
}

const DEMO_STORY: &str = include_str!("../../../Resources/demo-story.json");

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DemoStory {
    pub mac: Vec<StorySession>,
    pub windows: Vec<StorySession>,
    #[serde(default)]
    pub history: Vec<StoryFreeing>,
    #[serde(default)]
    pub requests: Option<StoryRequests>,
    #[serde(default, rename = "macSettings")]
    pub mac_settings: Option<StoryMacSettings>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct StoryMacSettings {
    pub live_crossing: bool,
    pub stay_here: Vec<String>,
    pub project_folders: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct StoryFreeing {
    pub id: String,
    pub started_minutes: i64,
    #[serde(default)]
    pub ended_minutes: Option<i64>,
    #[serde(default)]
    pub gave_up: bool,
    pub agents: Vec<StoryReturn>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoryReturn {
    pub name: String,
    pub project: String,
    pub short: String,
    pub state: ReturnState,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoryRequests {
    pub serving: Vec<String>,
    pub pending: StoryBuild,
    pub done: Vec<StoryBuild>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct StoryBuild {
    #[serde(default)]
    pub request: Option<String>,
    pub seq: u64,
    pub from: String,
    pub repo: String,
    pub command: String,
    pub task: String,
    pub commit: String,
    #[serde(default)]
    pub branch: Option<String>,
    #[serde(default)]
    pub subject: Option<String>,
    #[serde(default)]
    pub argv: Vec<String>,
    #[serde(default)]
    pub wait_seconds: Option<i64>,
    #[serde(default)]
    pub minutes_ago: Option<i64>,
    #[serde(default)]
    pub exit_code: Option<i32>,
    #[serde(default)]
    pub seconds: Option<u64>,
    #[serde(default)]
    pub log: Vec<String>,
    #[serde(default)]
    pub refused: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StorySession {
    #[serde(default)]
    pub short: Option<String>,
    pub session: String,
    pub name: String,
    pub project: String,
    pub kind: StoryKind,
    pub state: String,
    #[serde(default)]
    pub pid: Option<i64>,
    pub minutes: u64,
    #[serde(default)]
    pub seat: Option<StorySeat>,
    #[serde(default)]
    pub more: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StoryKind {
    Background,
    Interactive,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StorySeat {
    pub handle: String,
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub state: Option<String>,
    #[serde(default)]
    pub task: Option<StoryTask>,
    #[serde(default)]
    pub gate: Option<StoryGate>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoryTask {
    pub id: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoryGate {
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask: Option<u64>,
}

pub fn demo_story() -> DemoStory {
    serde_json::from_str(DEMO_STORY).unwrap_or_default()
}

fn shown_on_mac(session: &StorySession) -> &str {
    let alive = session.pid.is_some();
    match session.state.as_str() {
        "failed" | "stopped" => session.state.as_str(),
        "working" if alive => "working",
        "blocked" if alive => "needsYou",
        "done" if alive => "waiting",
        "working" | "blocked" | "done" => "asleep",
        _ => "unknown",
    }
}

#[derive(Serialize)]
struct SeatLine<'a> {
    channel: &'a str,
    handle: &'a str,
    folder: String,
    pid: i64,
    session: &'a str,
    running: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    role: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    state: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    task: Option<&'a StoryTask>,
    #[serde(skip_serializing_if = "Option::is_none")]
    gate: Option<&'a StoryGate>,
}

struct DemoSession {
    short_id: String,
    session_id: String,
    name: String,
    project: String,
    folder: Option<String>,
    background: bool,
    pid: Option<i64>,
    state: String,
    started_ago_ms: u64,
    seat: Option<StorySeat>,
    listed: bool,
}

impl DemoSession {
    fn told(session: StorySession) -> Self {
        Self {
            short_id: session.short.unwrap_or_default(),
            session_id: session.session,
            name: session.name,
            project: session.project,
            folder: None,
            background: session.kind == StoryKind::Background,
            pid: session.pid,
            state: session.state,
            started_ago_ms: session.minutes.saturating_mul(60_000),
            seat: session.seat,
            listed: true,
        }
    }
}

fn demo_now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

impl DemoSession {
    fn entry(&self, home: &str, separator: char, now_ms: u64) -> String {
        let cwd = self
            .folder
            .clone()
            .unwrap_or_else(|| format!("{home}{separator}code{separator}{}", self.project))
            .replace('\\', "\\\\");
        let pid = self
            .pid
            .map(|pid| format!(r#""pid":{pid},"#))
            .unwrap_or_default();
        let kind = if self.background {
            "background"
        } else {
            "interactive"
        };
        let id = if self.background {
            format!(r#""id":"{}","#, self.short_id)
        } else {
            String::new()
        };
        let status = match (self.pid, self.state.as_str()) {
            (None, _) => String::new(),
            (Some(_), "working") => r#""status":"busy","#.to_owned(),
            (Some(_), _) => r#""status":"idle","#.to_owned(),
        };
        format!(
            r#"{{{pid}{id}"cwd":"{cwd}","kind":"{kind}","startedAt":{},"sessionId":"{}","name":"{}",{status}"state":"{}"}}"#,
            now_ms.saturating_sub(self.started_ago_ms),
            self.session_id,
            self.name,
            self.state
        )
    }

    fn seat(&self, home: &str, separator: char) -> Option<String> {
        let seat = self.seat.as_ref()?;
        let pid = self.pid?;
        serde_json::to_string(&SeatLine {
            channel: &self.project,
            handle: &seat.handle,
            folder: format!("{home}{separator}code{separator}{}", self.project),
            pid,
            session: &self.session_id,
            running: true,
            role: seat.role.as_deref(),
            state: seat.state.as_deref(),
            task: seat.task.as_ref(),
            gate: seat.gate.as_ref(),
        })
        .ok()
    }
}

#[derive(Debug, Clone, Default)]
pub struct DemoAnswered(Arc<AtomicBool>);

impl DemoAnswered {
    pub fn answer(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub fn answered(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

#[derive(Default)]
pub struct DemoMac {
    pub stuck: bool,
    pub no_channels: bool,
    pub answered: DemoAnswered,
}

impl DemoMac {
    pub fn stuck_crossing() -> MacStuckCrossing {
        MacStuckCrossing {
            agent: "b2".to_owned(),
            session: "e2674301-0000-4000-8000-000000000000".to_owned(),
            last_step: Some("Retomando no Mac".to_owned()),
            partly_undone: true,
            seconds: 600,
        }
    }

    pub fn reading(&self) -> MacReading {
        let story = demo_story();
        let now = Stamp::now().unix();
        let sessions = story
            .mac
            .iter()
            .map(|session| MacSession {
                session: Some(session.session.clone()),
                short_id: session.short.clone(),
                name: Some(session.name.clone()),
                folder: session.project.clone(),
                kind: match session.kind {
                    StoryKind::Background => "background",
                    StoryKind::Interactive => "terminal",
                }
                .to_owned(),
                state: shown_on_mac(session).to_owned(),
                started_at: Stamp::from_unix(now.saturating_sub(
                    i64::try_from(session.minutes.saturating_mul(60)).unwrap_or(i64::MAX),
                )),
            })
            .collect();
        let seats = story
            .mac
            .iter()
            .filter(|_| !self.no_channels)
            .filter_map(|session| {
                let seat = session.seat.as_ref()?;
                Some(MacSeat {
                    channel: session.project.clone(),
                    handle: seat.handle.clone(),
                    role: seat.role.clone(),
                    state: seat.state.clone(),
                    task: seat.task.as_ref().map(|task| MacTask {
                        id: task.id.clone(),
                        title: task.title.clone(),
                    }),
                    needs_person: seat.state.as_deref() == Some("waiting")
                        && seat
                            .gate
                            .as_ref()
                            .is_some_and(|gate| gate.kind == "decision"),
                    session: Some(session.session.clone()),
                    running: session.pid.is_some(),
                })
            })
            .collect();
        MacReading {
            status: MacStatus {
                bridge: "0.1.0".to_owned(),
                on_power: Some(true),
                lid_open: Some(true),
                external_display: Some(false),
                memory_used_bytes: 9_663_676_416,
                memory_total_bytes: 17_179_869_184,
                available_bytes: 7_516_192_768,
                park_wait_seconds: Some(180),
            },
            sessions: MacSessions {
                sessions,
                problem: None,
            },
            seats: MacSeats {
                channels: !self.no_channels,
                seats,
            },
            settings: story.mac_settings.map(|told| MacSettings {
                live_crossing: told.live_crossing,
                stay_here: Some(told.stay_here),
                project_folders: told
                    .project_folders
                    .into_iter()
                    .map(|(project, folder)| ProjectFolder { project, folder })
                    .collect(),
                default_folder: Some("Bridge".to_owned()),
                windows_hello: Some(WindowsHello {
                    registered: false,
                    sha256: None,
                }),
            }),
            builds: story
                .requests
                .filter(|_| !self.no_channels)
                .map(|requests| {
                    let pending = requests.pending;
                    if self.answered.answered() {
                        return Vec::new();
                    }
                    vec![MacBuild {
                        request: pending.request.unwrap_or_else(|| DEMO_BUILD.to_owned()),
                        channel: pending.repo.clone(),
                        repo: pending.repo,
                        commit: pending.commit,
                        command: pending.command,
                        from: pending.from,
                        task: Some(pending.task),
                        until: Stamp::from_unix(now + pending.wait_seconds.unwrap_or(100)),
                        run: (!pending.argv.is_empty()).then(|| pending.argv.join(" ")),
                        branch: pending.branch,
                        subject: pending.subject,
                        asked: Some(Stamp::from_unix(now - 60)),
                    }]
                }),
            presets: Some(vec![
                MacPreset {
                    id: "builder".to_owned(),
                    name: "Builder".to_owned(),
                    shortcut: "b".to_owned(),
                    model: "claude-opus-5-6".to_owned(),
                    effort: "high".to_owned(),
                    channels_role: Some("builder".to_owned()),
                    open_from_outside: true,
                },
                MacPreset {
                    id: "plan".to_owned(),
                    name: "Planner".to_owned(),
                    shortcut: "p".to_owned(),
                    model: "claude-opus-5-6".to_owned(),
                    effort: "high".to_owned(),
                    channels_role: None,
                    open_from_outside: false,
                },
            ]),
            computer: None,
            stuck: Some(if self.stuck {
                vec![Self::stuck_crossing()]
            } else {
                Vec::new()
            }),
        }
    }
}

pub const DEMO_BUILD: &str = "demo-build-1";

impl MacSource for DemoMac {
    fn read(&self) -> MacFuture<'_> {
        Box::pin(std::future::ready(Ok(self.reading())))
    }
}

pub struct DemoRunner {
    computer: Computer,
    sessions: Mutex<Vec<DemoSession>>,
}

impl DemoRunner {
    pub fn new(computer: Computer) -> Self {
        Self::with_sessions(computer, DEMO_SESSIONS_DEFAULT)
    }

    pub fn with_sessions(computer: Computer, count: usize) -> Self {
        let mut sessions = Self::every_session();
        sessions.truncate(count);
        Self {
            computer,
            sessions: Mutex::new(sessions),
        }
    }

    #[must_use]
    pub fn with_failed(self) -> Self {
        let mut sessions = self
            .sessions
            .into_inner()
            .unwrap_or_else(PoisonError::into_inner);
        for session in sessions.iter_mut().filter(|session| session.pid.is_none()) {
            "failed".clone_into(&mut session.state);
        }
        Self {
            computer: self.computer,
            sessions: Mutex::new(sessions),
        }
    }

    #[must_use]
    pub fn with_ready(self) -> Self {
        let mut sessions = self
            .sessions
            .into_inner()
            .unwrap_or_else(PoisonError::into_inner);
        for session in sessions
            .iter_mut()
            .filter(|session| session.state == "blocked")
        {
            session.seat = None;
        }
        Self {
            computer: self.computer,
            sessions: Mutex::new(sessions),
        }
    }

    #[must_use]
    pub fn with_alike_names(self) -> Self {
        let mut sessions = self
            .sessions
            .into_inner()
            .unwrap_or_else(PoisonError::into_inner);
        for (index, session) in sessions.iter_mut().enumerate() {
            session.name = format!("{ALIKE_NAME}{}", index + 1);
        }
        Self {
            computer: self.computer,
            sessions: Mutex::new(sessions),
        }
    }

    fn every_session() -> Vec<DemoSession> {
        demo_story()
            .windows
            .into_iter()
            .map(DemoSession::told)
            .collect()
    }

    const fn home(&self) -> (&'static str, char) {
        match self.computer {
            Computer::Mac => ("/Users/dev", '/'),
            Computer::Windows => ("C:\\Users\\dev", '\\'),
        }
    }

    fn answer(&self, request: &CommandRequest) -> CommandResult {
        let words: Vec<&str> = if request.executable == crate::claude::LOGIN_SHELL {
            request
                .arguments
                .iter()
                .skip_while(|word| word.as_str() != DEMO_CLAUDE)
                .skip(1)
                .map(String::as_str)
                .collect()
        } else {
            request.arguments.iter().map(String::as_str).collect()
        };
        let program = if request.executable == DEMO_KIWI {
            DEMO_KIWI
        } else {
            DEMO_CLAUDE
        };
        let (home, separator) = self.home();
        let mut sessions = self.sessions.lock().unwrap_or_else(PoisonError::into_inner);
        match (program, words.as_slice()) {
            (DEMO_CLAUDE, ["agents", ..]) => {
                let now_ms = demo_now_ms();
                let listed: Vec<String> = sessions
                    .iter()
                    .filter(|session| session.listed)
                    .map(|session| session.entry(home, separator, now_ms))
                    .collect();
                CommandResult::success(format!("[{}]", listed.join(",")))
            }
            (DEMO_CLAUDE, ["stop", id]) => {
                if let Some(session) = sessions.iter_mut().find(|session| session.short_id == *id) {
                    session.pid = None;
                    "stopped".clone_into(&mut session.state);
                }
                CommandResult::success("")
            }
            (DEMO_CLAUDE, ["daemon", "stop", "--any"]) => {
                for session in sessions.iter_mut().filter(|session| session.background) {
                    session.pid = None;
                    "stopped".clone_into(&mut session.state);
                }
                CommandResult::success("")
            }
            (DEMO_CLAUDE, ["rm", id]) => {
                if let Some(session) = sessions.iter_mut().find(|session| session.short_id == *id) {
                    session.listed = false;
                }
                CommandResult::success("")
            }
            (DEMO_CLAUDE, ["--bg", "--name", name, ..]) => {
                let number = sessions.len() + 1;
                let short_id = format!("dd{number:06}");
                let pid = 4200 + i64::try_from(number).unwrap_or_default();
                sessions.push(DemoSession {
                    session_id: format!("{short_id}-0000-4000-8000-{number:012}"),
                    short_id: short_id.clone(),
                    name: (*name).to_owned(),
                    project: String::new(),
                    folder: request.folder.clone(),
                    background: true,
                    pid: Some(pid),
                    state: "working".to_owned(),
                    started_ago_ms: 15 * 60_000,
                    seat: None,
                    listed: true,
                });
                CommandResult::success(format!("backgrounded · {short_id} · {name}\n"))
            }
            (DEMO_CLAUDE, ["--resume", session_id, ..]) => {
                match sessions
                    .iter_mut()
                    .find(|session| session.session_id == *session_id)
                {
                    Some(session) => {
                        session.pid = Some(4199);
                        "working".clone_into(&mut session.state);
                        CommandResult::success(format!(
                            "backgrounded · {} · {}\n",
                            session.short_id, session.name
                        ))
                    }
                    None => CommandResult::failure(1, "No session matching"),
                }
            }
            (DEMO_KIWI, ["seat", "list", ..]) => {
                let seats: Vec<String> = sessions
                    .iter()
                    .filter_map(|session| session.seat(home, separator))
                    .collect();
                CommandResult::success(format!(r#"{{"version":1,"seats":[{}]}}"#, seats.join(",")))
            }
            (DEMO_KIWI, ["-c", _, "--as", _, "seat", "hold"]) => {
                CommandResult::success(format!("{DEMO_TOKEN}\n"))
            }
            (DEMO_KIWI, ["-c", _, "--as", _, "seat", "release" | "bind", ..]) => {
                CommandResult::success("")
            }
            _ => CommandResult::failure(1, "a demonstração não conhece esse comando"),
        }
    }
}

impl CommandRunner for DemoRunner {
    fn run(&self, request: CommandRequest) -> CommandFuture<'_> {
        let result = self.answer(&request);
        Box::pin(std::future::ready(result))
    }
}

fn demo_agent(name: &str, project: &str, short: &str, state: ReturnState) -> GameModeAgent {
    GameModeAgent {
        agent: HistoryAgent {
            args: String::new(),
            block: format!("windows-bg:{short}"),
            claude_session_id: format!("{short}-1111-4222-8333-444455556666"),
            cwd: format!("C:\\Users\\dev\\code\\{project}"),
            pid: 0,
            running_seconds: None,
            session_name: Some(name.to_owned()),
            source: Some("claude --bg".to_owned()),
            extra: serde_json::Map::new(),
        },
        state,
        extra: serde_json::Map::new(),
    }
}

fn demo_entry(
    id: &str,
    started: Stamp,
    ended: Option<Stamp>,
    agents: Vec<GameModeAgent>,
) -> GameModeSession {
    GameModeSession {
        agents,
        ended_at: ended,
        ended_without_restore: false,
        id: id.to_owned(),
        started_at: started,
        extra: serde_json::Map::new(),
    }
}

pub fn demo_history(data_dir: &Path, now: Stamp) -> Result<HistoryStore, HistoryError> {
    let store = HistoryStore::in_data_dir(data_dir);
    if !store.load().is_empty() {
        return Ok(store);
    }
    let at = |minutes_ago: i64| Stamp::from_unix(now.unix() - minutes_ago * 60);
    let entries: Vec<GameModeSession> = demo_story()
        .history
        .into_iter()
        .map(|freeing| {
            let mut entry = demo_entry(
                &freeing.id,
                at(freeing.started_minutes),
                freeing.ended_minutes.map(at),
                freeing
                    .agents
                    .iter()
                    .map(|agent| demo_agent(&agent.name, &agent.project, &agent.short, agent.state))
                    .collect(),
            );
            entry.ended_without_restore = freeing.gave_up;
            entry
        })
        .collect();
    store.save(&entries)?;
    Ok(store)
}

const DEMO_SHELL: u32 = 1001;
const DEMO_CONSOLE: isize = 1;

pub struct DemoDesktop;

impl Desktop for DemoDesktop {
    fn processes(&self) -> Result<Vec<Process>, String> {
        let shell = Process {
            id: DEMO_SHELL,
            parent: 1000,
            name: "cmd.exe".to_owned(),
        };
        let sessions = (4100..4300).map(|id| Process {
            id,
            parent: DEMO_SHELL,
            name: "claude.exe".to_owned(),
        });
        Ok(std::iter::once(shell).chain(sessions).collect())
    }

    fn windows(&self) -> Result<Vec<TopWindow>, String> {
        Ok(vec![TopWindow {
            handle: DEMO_CONSOLE,
            process_id: DEMO_SHELL,
            class: "ConsoleWindowClass".to_owned(),
            visible: true,
            owner: 0,
        }])
    }

    fn started(&self, process_id: u32) -> Option<u64> {
        Some(u64::from(process_id))
    }

    fn bring(&self, _window: isize) -> Result<bool, String> {
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicBool;

    use super::*;
    use crate::agents::{Shown, listed, view};
    use crate::game_mode::ModeTarget;
    use crate::session_end::{self, EndState, Kiwi};
    use crate::sessions::{SessionResume, SessionStart, Sessions};

    fn demo(computer: Computer) -> (Sessions, Kiwi) {
        let runner = demo_runner(computer, DEMO_SESSIONS_DEFAULT, DemoTale::Usual);
        (
            demo_sessions(computer, runner.clone()),
            Kiwi::new(Some(DEMO_KIWI.to_owned()), runner),
        )
    }

    #[test]
    fn the_demo_history_has_every_kind_of_entry_and_is_written_once()
    -> Result<(), Box<dyn std::error::Error>> {
        let folder =
            std::env::temp_dir().join(format!("kiwibridge-demo-history-{}", std::process::id()));
        let now = Stamp::from_unix(1_800_000_000);
        let store = demo_history(&folder, now)?;
        let shown = crate::read_history(&store, None, now);
        let removed = fs_cleanup(&folder);

        assert_eq!(shown.sessions.len(), 4);
        assert!(shown.sessions.first().is_some_and(|card| card.open));
        let states: Vec<ReturnState> = shown
            .sessions
            .iter()
            .flat_map(|card| card.agents.iter().map(|line| line.state))
            .collect();
        for state in [
            ReturnState::Pending,
            ReturnState::Returned,
            ReturnState::NotSeen,
        ] {
            assert!(states.contains(&state));
        }
        assert!(
            shown
                .sessions
                .iter()
                .any(|card| !card.open && card.ended_at.is_none())
        );
        assert!(shown.sessions.iter().any(|card| card.agents.is_empty()));
        removed?;
        Ok(())
    }

    #[test]
    fn a_demo_history_already_there_is_kept() -> Result<(), Box<dyn std::error::Error>> {
        let folder = std::env::temp_dir().join(format!(
            "kiwibridge-demo-history-kept-{}",
            std::process::id()
        ));
        let first = demo_history(&folder, Stamp::from_unix(1_800_000_000))?.load();
        let second = demo_history(&folder, Stamp::from_unix(1_900_000_000))?.load();
        let removed = fs_cleanup(&folder);
        assert_eq!(first, second);
        removed?;
        Ok(())
    }

    fn fs_cleanup(folder: &Path) -> std::io::Result<()> {
        std::fs::remove_dir_all(folder)
    }

    #[test]
    fn the_first_opening_only_shows_in_the_demo_and_only_with_a_known_part() {
        let login = FirstOpen {
            part: FirstOpenPart::Login,
            at: None,
            frames_per_second: 30,
            measured: false,
        };
        assert_eq!(demo_first_open(["bridge"]), None);
        assert_eq!(demo_first_open(["bridge", "--demo"]), None);
        assert_eq!(
            demo_first_open(["bridge", "--demo-first-open", "login"]),
            None
        );
        assert_eq!(
            demo_first_open(["bridge", "--demo", "--demo-first-open", "other"]),
            None
        );
        assert_eq!(
            demo_first_open(["bridge", "--demo", "--demo-first-open", "login"]),
            Some(login)
        );
        assert_eq!(
            demo_first_open([
                "bridge",
                "--demo",
                "--demo-first-open",
                "film",
                "--demo-first-open-at",
                "17.5",
                "--demo-first-open-60",
                "--demo-first-open-measure",
            ]),
            Some(FirstOpen {
                part: FirstOpenPart::Film,
                at: Some(17.5),
                frames_per_second: 60,
                measured: true,
            })
        );
        for odd in ["-1", "NaN", "inf", "601", "soon"] {
            assert_eq!(
                demo_first_open([
                    "bridge",
                    "--demo",
                    "--demo-first-open",
                    "login",
                    "--demo-first-open-at",
                    odd,
                ]),
                Some(login)
            );
        }
    }

    #[test]
    fn the_page_reads_the_first_opening_as_it_expects() -> Result<(), serde_json::Error> {
        let asked = FirstOpen {
            part: FirstOpenPart::Film,
            at: Some(2.5),
            frames_per_second: 60,
            measured: false,
        };
        assert_eq!(
            serde_json::to_string(&asked)?,
            r#"{"part":"film","at":2.5,"framesPerSecond":60,"measured":false}"#
        );
        Ok(())
    }

    #[test]
    fn only_the_demo_flag_turns_it_on() {
        assert!(wants_demo(["bridge", "--demo"]));
        assert!(!wants_demo(["bridge"]));
        assert!(!wants_demo(["bridge", "--demonstration"]));
        assert!(wants_demo_ask(["bridge", "--demo", "--demo-ask"]));
        assert!(!wants_demo_ask(["bridge", "--demo"]));
        assert!(wants_demo_sheet([
            "bridge",
            "--demo",
            "--section",
            "agents",
            "--demo-new-session"
        ]));
        assert!(!wants_demo_sheet(["bridge", "--demo-new-session"]));
        assert!(!wants_demo_sheet(["bridge", "--demo"]));
        assert!(wants_demo_menu([
            "bridge",
            "--demo",
            "--section",
            "agents",
            "--demo-menu"
        ]));
        assert!(!wants_demo_menu(["bridge", "--demo-menu"]));
        assert!(!wants_demo_menu(["bridge", "--demo", "--demo-new-session"]));
        assert!(wants_demo_approval(["bridge", "--demo", "--demo-approval"]));
        assert!(!wants_demo_approval(["bridge", "--demo", "--demo-ask"]));
        assert!(super::wants_demo_approval_message([
            "bridge",
            "--demo",
            "--demo-approval-message"
        ]));
        assert!(!wants_demo_approval([
            "bridge",
            "--demo",
            "--demo-approval-message"
        ]));
        assert!(wants_demo_start(["bridge", "--demo", "--demo-start"]));
        assert!(wants_demo_free(["bridge", "--demo", "--demo-free"]));
        assert!(!wants_demo_free(["bridge", "--demo-free"]));
        assert!(!wants_demo_free(["bridge", "--demo"]));
        assert!(!wants_demo_start(["bridge", "--demo-start"]));
        assert!(!wants_demo_start(["bridge", "--demo", "--demo-ask"]));
        assert_eq!(
            demo_theme(["bridge", "--demo", "--demo-dark"]),
            Some(DemoTheme::Dark)
        );
        assert_eq!(
            demo_theme(["bridge", "--demo", "--demo-light"]),
            Some(DemoTheme::Light)
        );
        assert_eq!(
            demo_theme(["bridge", "--demo-light", "--demo", "--demo-dark"]),
            Some(DemoTheme::Dark)
        );
        assert_eq!(demo_theme(["bridge", "--demo"]), None);
        assert_eq!(
            demo_glass(["bridge", "--demo", "--demo-glass", "mica"]),
            Some(crate::glass::Glass::Mica)
        );
        assert_eq!(demo_glass(["bridge", "--demo-glass", "mica"]), None);
        assert_eq!(
            demo_glass(["bridge", "--demo", "--demo-glass", "blur"]),
            None
        );
        assert_eq!(demo_glass(["bridge", "--demo", "--demo-glass"]), None);
        assert_eq!(
            demo_palette(["bridge", "--demo", "--demo-palette", "channels-dark"]).as_deref(),
            Some("channels-dark")
        );
        assert_eq!(
            demo_palette(["bridge", "--demo-palette", "channels-dark"]),
            None
        );
        assert_eq!(
            demo_palette(["bridge", "--demo", "--demo-palette", "../x"]),
            None
        );
        assert_eq!(demo_palette(["bridge", "--demo", "--demo-palette"]), None);
        assert_eq!(
            demo_scroll_to(["bridge", "--demo", "--demo-scroll-to", "appearance-dark"]),
            Some("appearance-dark".to_owned())
        );
        assert_eq!(
            demo_scroll_to(["bridge", "--demo-scroll-to", "appearance-dark"]),
            None
        );
        for odd in ["", "Appearance", "a b", "../x", "#id", &"a".repeat(41)] {
            assert_eq!(
                demo_scroll_to(["bridge", "--demo", "--demo-scroll-to", odd]),
                None
            );
        }
        assert_eq!(
            demo_scroll_to(["bridge", "--demo", "--demo-scroll-to"]),
            None
        );
        assert_eq!(
            demo_text_size(["bridge", "--demo", "--demo-text-size", "maximo"]),
            Some(crate::text_size::TextSize::Maximo)
        );
        assert_eq!(
            demo_text_size(["bridge", "--demo-text-size", "maximo"]),
            None
        );
        for odd in ["Maximo", "1.45", "máximo", ""] {
            assert_eq!(
                demo_text_size(["bridge", "--demo", "--demo-text-size", odd]),
                None
            );
        }
        assert_eq!(
            demo_text_size(["bridge", "--demo", "--demo-text-size"]),
            None
        );
        assert_eq!(
            demo_motion(["bridge", "--demo", "--demo-motion", "reduzido"]),
            Some(crate::text_size::Motion::Reduzido)
        );
        assert_eq!(demo_motion(["bridge", "--demo-motion", "reduzido"]), None);
        assert_eq!(
            demo_motion(["bridge", "--demo", "--demo-motion", "reduced"]),
            None
        );
        assert_eq!(demo_theme(["bridge", "--demo-dark"]), None);
        assert!(wants_demo_build_alert([
            "bridge",
            "--demo",
            "--demo-build-alert"
        ]));
        assert!(!wants_demo_build_alert(["bridge", "--demo-build-alert"]));
        assert!(!wants_demo_build_alert(["bridge", "--demo"]));
        assert!(wants_demo_tunnel(["bridge", "--demo", "--demo-tunnel"]));
        for word in DEMO_COMPUTER_WORDS {
            assert_eq!(
                demo_computer(["bridge", "--demo", DEMO_COMPUTER_FLAG, word]).as_deref(),
                Some(word)
            );
        }
        for refused in [
            &["bridge", DEMO_COMPUTER_FLAG, "list"][..],
            &["bridge", "--demo", DEMO_COMPUTER_FLAG, "other"],
            &["bridge", "--demo"],
        ] {
            assert_eq!(demo_computer(refused.iter().copied()), None);
        }
        assert!(!wants_demo_tunnel(["bridge", "--demo-tunnel"]));
        assert!(wants_demo_tray_ask(["bridge", "--demo", "--demo-tray-ask"]));
        assert!(!wants_demo_tray_ask(["bridge", "--demo-tray-ask"]));
        assert!(!wants_demo_tray_ask([
            "bridge",
            "--demo",
            "--demo-approval"
        ]));
    }

    #[test]
    fn the_section_is_one_of_the_six_tabs_and_anything_else_is_an_error() {
        for tab in SECTIONS {
            assert_eq!(
                section_of(["bridge", "--demo", "--section", tab]),
                Ok(Some(tab.to_owned()))
            );
        }
        assert_eq!(section_of(["bridge", "--demo"]), Ok(None));
        assert_eq!(
            section_of(["bridge", "--section", "ponte"]),
            Err(
                "--section \"ponte\" não é uma aba. As abas são: agents, bridge, presets, requests, history, settings."
                    .to_owned()
            )
        );
        for wrong in ["", "../x", "Presets", "a b"] {
            assert!(
                section_of(["bridge", "--section", wrong]).is_err(),
                "{wrong}"
            );
        }
        assert!(section_of(["bridge", "--section"]).is_err());
    }

    #[test]
    fn the_demo_session_count_is_four_by_default_and_from_zero_to_five_by_the_flag() {
        assert_eq!(demo_session_count(["bridge", "--demo"]), Ok(4));
        assert_eq!(
            demo_session_count(["bridge", "--demo", "--demo-sessions", "0"]),
            Ok(0)
        );
        assert_eq!(
            demo_session_count(["bridge", "--demo-sessions", "5"]),
            Ok(5)
        );
        for wrong in ["6", "-1", "+3", "cinco", ""] {
            let said = demo_session_count(["bridge", "--demo-sessions", wrong]);
            assert!(said.is_err_and(|why| why.contains("de 0 a 5")), "{wrong:?}");
        }
        assert!(demo_session_count(["bridge", "--demo-sessions"]).is_err());
    }

    #[test]
    fn the_demo_mac_settings_come_from_the_story_both_bridges_read() {
        let told = demo_story()
            .mac_settings
            .expect("the story tells the Mac settings");
        let settings = DemoMac::default()
            .reading()
            .settings
            .expect("the demo Mac sends its settings");
        assert_eq!(settings.live_crossing, told.live_crossing);
        assert_eq!(settings.stay_here, Some(told.stay_here.clone()));
        assert_eq!(told.stay_here, vec!["notas-pessoais".to_owned()]);
        let folders: Vec<(String, String)> = settings
            .project_folders
            .into_iter()
            .map(|kept| (kept.project, kept.folder))
            .collect();
        assert_eq!(
            folders,
            told.project_folders.into_iter().collect::<Vec<_>>()
        );
        assert!(!folders.is_empty());
    }

    #[tokio::test]
    async fn the_demo_sessions_started_a_while_ago_counted_from_now() {
        let (sessions, _) = demo(Computer::Windows);
        let before = demo_now_ms();
        let shown = view(&sessions.list().await);
        let after = demo_now_ms();
        let ago = |line: &crate::agents::AgentLine, since: u64| {
            line.running_since_ms.map(|start| {
                let start = start as u64;
                (since.saturating_sub(start), start)
            })
        };
        let b1 = ago(&shown.background[0], before).expect("b1 is running");
        let b1_upper = ago(&shown.background[0], after).expect("b1 is running");
        assert!(
            b1.0 <= 42 * 60_000 && b1_upper.0 >= 42 * 60_000,
            "{b1:?} {b1_upper:?}"
        );
        let b2 = ago(&shown.background[1], after).expect("b2 is running");
        assert!(b2.0 >= (2 * 60 + 5) * 60_000 && b2.0 < (2 * 60 + 6) * 60_000);
        assert_eq!(shown.background[2].running_since_ms, None);
    }

    #[test]
    fn the_names_flag_gives_the_agents_names_that_only_differ_at_the_end() {
        assert_eq!(
            demo_tale(["bridge", "--demo", "--demo-names"]),
            DemoTale::Names
        );
        assert_eq!(demo_tale(["bridge", "--demo-names"]), DemoTale::Usual);
        let runner = DemoRunner::with_sessions(Computer::Windows, DEMO_SESSIONS_DEFAULT);
        let sessions = runner
            .with_alike_names()
            .sessions
            .into_inner()
            .unwrap_or_else(PoisonError::into_inner);
        for (index, session) in sessions.iter().enumerate() {
            assert_eq!(
                session.name,
                format!("loja-de-bicicletas-painel-novo-b{}", index + 1)
            );
        }
        assert!(sessions.len() >= 3);
    }

    #[test]
    fn the_demo_has_the_channels_unless_the_flag_takes_it_away() {
        assert_eq!(demo_kiwi(["bridge", "--demo"]).as_deref(), Some(DEMO_KIWI));
        assert_eq!(demo_kiwi(["bridge", "--demo", "--demo-no-channels"]), None);
    }

    #[tokio::test]
    async fn the_ready_flag_shows_an_agent_waiting_for_its_first_message() {
        assert_eq!(
            demo_tale(["bridge", "--demo", "--demo-ready"]),
            DemoTale::Ready
        );
        assert_eq!(demo_tale(["bridge", "--demo-ready"]), DemoTale::Usual);
        assert_eq!(
            demo_tale(["bridge", "--demo", "--demo-failed"]),
            DemoTale::Failed
        );
        let home = std::env::temp_dir().join(format!("kb-demo-ready-{}", std::process::id()));
        write_demo_ready(&home).unwrap();
        let runner = demo_runner(Computer::Windows, DEMO_SESSIONS_DEFAULT, DemoTale::Ready);
        let shown = view(
            &demo_sessions_at(Computer::Windows, runner, &home)
                .list()
                .await,
        );
        let states: Vec<Shown> = shown.background.iter().map(|line| line.shown).collect();
        assert_eq!(states, [Shown::Working, Shown::Ready, Shown::Asleep]);
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[tokio::test]
    async fn only_the_failed_flag_turns_the_sleeping_session_into_a_failed_one() {
        assert!(wants_demo_failed(["bridge", "--demo", "--demo-failed"]));
        assert!(!wants_demo_failed(["bridge", "--demo-failed"]));
        assert!(!wants_demo_failed(["bridge", "--demo"]));
        for (tale, third) in [
            (DemoTale::Usual, Shown::Asleep),
            (DemoTale::Failed, Shown::Failed),
        ] {
            let runner = demo_runner(Computer::Windows, DEMO_SESSIONS_DEFAULT, tale);
            let shown = view(&demo_sessions(Computer::Windows, runner).list().await);
            let states: Vec<Shown> = shown.background.iter().map(|line| line.shown).collect();
            assert_eq!(states, [Shown::Working, Shown::NeedsYou, third]);
        }
    }

    #[tokio::test]
    async fn the_demo_lists_as_many_sessions_as_asked() {
        for count in 0..=DEMO_SESSIONS_MAX {
            let runner = demo_runner(Computer::Mac, count, DemoTale::Usual);
            let shown = view(&demo_sessions(Computer::Mac, runner).list().await);
            assert_eq!(shown.problem, None, "{count}");
            assert_eq!(
                shown.background.len() + shown.in_terminal.len(),
                count,
                "{count}"
            );
        }
    }

    #[test]
    fn the_demo_keeps_its_files_in_a_folder_of_its_own() {
        let folder = demo_data_dir();
        assert!(folder.starts_with(std::env::temp_dir()));
        assert!(folder.ends_with(format!("bridge-demo-{}", std::process::id())));
    }

    #[test]
    fn a_folder_left_by_a_dead_process_with_the_same_pid_goes_and_only_it() -> std::io::Result<()> {
        let base =
            std::env::temp_dir().join(format!("bridge-demo-test-{}-left", std::process::id()));
        let folder = base.join(format!("bridge-demo-{}", std::process::id()));
        let longer = base.join(format!("bridge-demo-{}0", std::process::id()));
        let suffixed = base.join(format!("bridge-demo-{}-x", std::process::id()));
        for kept in [&longer, &suffixed] {
            std::fs::create_dir_all(kept)?;
        }
        assert_eq!(clear_left_demo_data_at(&folder), LeftFolder::Fresh);
        std::fs::create_dir_all(folder.join("Logs"))?;
        std::fs::write(folder.join("settings.json"), "{}")?;
        assert_eq!(clear_left_demo_data_at(&folder), LeftFolder::Cleared);
        assert!(!folder.exists());
        assert!(longer.exists() && suffixed.exists());
        std::fs::remove_dir_all(&base)?;
        Ok(())
    }

    #[test]
    fn the_demo_clears_only_its_own_folder_in_the_temp() {
        let folder = demo_data_dir();
        assert_eq!(folder.parent(), Some(std::env::temp_dir().as_path()));
        assert_eq!(
            folder.file_name().and_then(|name| name.to_str()),
            Some(format!("bridge-demo-{}", std::process::id()).as_str())
        );
    }

    #[test]
    fn the_log_says_when_it_cleared_or_kept_a_left_folder_without_the_path() {
        let folder = std::env::temp_dir().join("bridge-demo-7");
        assert_eq!(left_folder_line(&LeftFolder::Fresh, &folder), None);
        let cleared = left_folder_line(&LeftFolder::Cleared, &folder).unwrap_or_default();
        assert!(cleared.contains("bridge-demo-7 já existia") && cleared.contains("apaguei"));
        let kept = left_folder_line(&LeftFolder::Kept(ErrorKind::PermissionDenied), &folder)
            .unwrap_or_default();
        assert!(kept.contains("não consegui apagar (erro PermissionDenied)"));
        for line in [cleared, kept] {
            assert!(!line.contains(['\\', ':', '/']), "{line}");
        }
    }

    #[test]
    fn closing_the_demo_takes_its_folder_with_it() -> std::io::Result<()> {
        let folder =
            std::env::temp_dir().join(format!("bridge-demo-test-{}-forget", std::process::id()));
        std::fs::create_dir_all(folder.join("inner"))?;
        std::fs::write(folder.join("inner").join("presets.json"), "[]")?;
        forget_demo_data(&folder)?;
        assert!(!folder.exists());
        forget_demo_data(&folder)?;
        Ok(())
    }

    #[test]
    fn the_demo_webview_profile_lives_in_the_demo_folder() {
        assert!(demo_webview_dir().starts_with(demo_data_dir()));
        assert_ne!(demo_webview_dir(), demo_data_dir());
    }

    fn held(times: u32) -> impl FnMut(&Path) -> std::io::Result<()> {
        let mut left = times;
        move |_| {
            if left == 0 {
                return Ok(());
            }
            left = left.saturating_sub(1);
            Err(std::io::Error::new(
                ErrorKind::PermissionDenied,
                "o WebView2 ainda segura um arquivo",
            ))
        }
    }

    #[test]
    fn a_folder_held_for_a_moment_goes_on_a_later_try() {
        let mut waited = Vec::new();
        let forgot = forget_demo_data_with(Path::new("demo"), held(3), |wait| waited.push(wait));
        assert!(forgot.is_ok());
        assert_eq!(waited, vec![FORGET_WAIT; 3]);
    }

    #[test]
    fn a_folder_held_for_too_long_gives_the_error_after_all_the_tries() {
        let mut waited = Vec::new();
        let forgot = forget_demo_data_with(Path::new("demo"), held(u32::MAX), |wait| {
            waited.push(wait);
        });
        assert_eq!(
            forgot.map_err(|error| error.kind()),
            Err(ErrorKind::PermissionDenied)
        );
        assert_eq!(waited.len(), 14);
        assert_eq!(FORGET_TRIES, 15);
    }

    #[test]
    fn a_folder_already_gone_is_fine_without_waiting() {
        let mut waited = 0;
        let forgot = forget_demo_data_with(
            Path::new("demo"),
            |_| Err(std::io::Error::from(ErrorKind::NotFound)),
            |_| waited += 1,
        );
        assert!(forgot.is_ok());
        assert_eq!(waited, 0);
    }

    #[tokio::test]
    async fn the_demo_sessions_show_their_channels_seat() {
        for computer in [Computer::Mac, Computer::Windows] {
            let (sessions, kiwi) = demo(computer);
            let shown = listed(&sessions, &kiwi).await;
            let seats: Vec<(&str, Option<&str>, Option<&str>, bool)> = shown
                .background
                .iter()
                .map(|line| {
                    let seat = line.seat.as_ref();
                    (
                        line.label.as_str(),
                        seat.map(|seat| seat.handle.as_str()),
                        seat.and_then(|seat| seat.task.as_ref())
                            .map(|task| task.title.as_str()),
                        seat.is_some_and(|seat| seat.needs_person),
                    )
                })
                .collect();
            assert_eq!(
                seats,
                [
                    (
                        "side-project-b1",
                        Some("b1"),
                        Some("Lista de agentes"),
                        false
                    ),
                    ("side-project-b2", Some("b2"), Some("Escolher o nome"), true),
                    ("web-server-rev", None, None, false),
                ],
                "{computer:?}"
            );
            assert_eq!(
                shown.background[1]
                    .seat
                    .as_ref()
                    .and_then(|seat| seat.waiting.as_deref()),
                Some("Espera uma resposta sua no canal side-project (pergunta #31).")
            );
        }
    }

    #[tokio::test]
    async fn a_session_opened_in_the_demo_shows_up_in_the_list_in_its_folder() {
        let (sessions, _) = demo(Computer::Windows);
        let folder = "C:\\Users\\dev\\code\\work\\web-server";
        let started = sessions
            .start(&SessionStart {
                name: "b-web-server".to_owned(),
                folder: folder.to_owned(),
                prompt: Some("kiwi join abc".to_owned()),
                options: vec!["--model".to_owned(), "claude-opus-5-6".to_owned()],
            })
            .await
            .unwrap();
        assert_eq!(started.name.as_deref(), Some("b-web-server"));
        let listed = sessions.list().await;
        let opened = listed
            .sessions
            .iter()
            .find(|session| session.name.as_deref() == Some("b-web-server"))
            .unwrap();
        assert_eq!(opened.cwd, folder);
        assert!(opened.is_alive());
        assert_eq!(opened.short_id.as_deref(), Some(started.short_id.as_str()));
        let again = sessions
            .start(&SessionStart {
                name: "b-web-server-2".to_owned(),
                folder: folder.to_owned(),
                prompt: Some("kiwi join abc".to_owned()),
                options: Vec::new(),
            })
            .await
            .unwrap();
        assert_ne!(again.short_id, started.short_id);
    }

    #[tokio::test]
    async fn the_demo_fills_both_blocks_on_both_computers() {
        for computer in [Computer::Mac, Computer::Windows] {
            let (sessions, _) = demo(computer);
            let shown = view(&sessions.list().await);
            assert_eq!(shown.problem, None, "{computer:?}");
            let names: Vec<&str> = shown
                .background
                .iter()
                .map(|line| line.label.as_str())
                .collect();
            assert_eq!(
                names,
                ["side-project-b1", "side-project-b2", "web-server-rev"]
            );
            let states: Vec<Shown> = shown.background.iter().map(|line| line.shown).collect();
            assert_eq!(states, [Shown::Working, Shown::NeedsYou, Shown::Asleep]);
            assert_eq!(shown.in_terminal.len(), 1);
            assert!(shown.background[2].can_resume);
        }
        let (sessions, _) = demo(Computer::Windows);
        let shown = view(&sessions.list().await);
        assert_eq!(
            shown.background[0].folder,
            "C:\\Users\\dev\\code\\side-project"
        );
    }

    #[tokio::test]
    async fn going_to_the_terminal_in_the_demo_answers_without_touching_a_window() {
        let runner = demo_runner(Computer::Windows, DEMO_SESSIONS_DEFAULT, DemoTale::Usual);
        let sessions = demo_sessions(Computer::Windows, runner);
        let list = sessions.list().await;
        let shown = view(&list);
        for open in &shown.in_terminal {
            assert!(open.goes_to_terminal);
            let session_id = open.session_id.clone().unwrap_or_default();
            let ask = crate::terminal_window::WindowAsk {
                computer: Computer::Windows,
                list: &list,
                session_id: &session_id,
            };
            assert_eq!(
                crate::terminal_window::go_to_terminal(&ask, &DemoDesktop),
                Ok(format!("Trouxe o terminal de {}.", open.label))
            );
        }
        assert!(!shown.in_terminal.is_empty());
    }

    #[tokio::test]
    async fn stopping_in_the_demo_goes_through_the_seat_and_takes_the_line_off() {
        let (sessions, kiwi) = demo(Computer::Mac);
        let listed = sessions.list().await;
        let b1 = session_end::find(&listed, "aa11bb22")
            .cloned()
            .expect("b1 is in the demo");
        let seat = session_end::seat_of(&kiwi, &b1)
            .await
            .expect("the demo has seats");
        assert_eq!(seat.map(|seat| seat.handle).as_deref(), Some("b1"));
        let outcome = session_end::end(&sessions, &kiwi, &b1).await;
        assert_eq!(outcome.state, EndState::Removed);
        assert_eq!(outcome.freed_seat.as_deref(), Some("b1"));
        let after = view(&sessions.list().await);
        assert_eq!(after.background.len(), 2);
    }

    #[tokio::test]
    async fn resuming_in_the_demo_wakes_the_sleeping_one() {
        let (sessions, _) = demo(Computer::Windows);
        let request = SessionResume {
            session_id: "ee55ff66-0000-4000-8000-00000000b003".to_owned(),
            folder: None,
            message: Some(crate::agents::RESUME_MESSAGE.to_owned()),
            options: Vec::new(),
            name: None,
        };
        assert!(sessions.resume(&request).await.is_ok());
        let after = view(&sessions.list().await);
        assert_eq!(after.background[2].shown, Shown::Working);
    }

    struct Watched {
        demo: DemoRunner,
        refused: Mutex<Vec<String>>,
    }

    impl CommandRunner for Watched {
        fn run(&self, request: CommandRequest) -> CommandFuture<'_> {
            let line = format!("{} {}", request.executable, request.arguments.join(" "));
            let result = self.demo.answer(&request);
            if !result.succeeded() {
                self.refused
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(line);
            }
            Box::pin(std::future::ready(result))
        }
    }

    fn files_in(folder: &Path) -> Vec<PathBuf> {
        let mut found = Vec::new();
        let mut open = vec![folder.to_path_buf()];
        while let Some(next) = open.pop() {
            for entry in std::fs::read_dir(&next).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    open.push(path);
                } else {
                    found.push(path);
                }
            }
        }
        found.sort();
        found
    }

    #[tokio::test]
    async fn the_demo_game_mode_frees_and_wakes_the_windows_only_inside_the_demo()
    -> Result<(), Box<dyn std::error::Error>> {
        let folder = std::env::temp_dir().join(format!(
            "bridge-demo-game-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let watched = Arc::new(Watched {
            demo: DemoRunner::new(Computer::Windows),
            refused: Mutex::new(Vec::new()),
        });
        let runner: Arc<dyn CommandRunner> = watched.clone();
        let game = demo_game_mode(Computer::Windows, runner.clone(), &folder);
        let sessions = demo_sessions(Computer::Windows, runner);
        let cancel = AtomicBool::new(false);

        assert!(
            game.switch(ModeTarget::Game { now: true }, &cancel, &|_| {})
                .await
        );
        assert!(game.store().path().starts_with(&folder));
        let parked: Vec<String> = game
            .store()
            .load()?
            .map(|parked| parked.sessions)
            .unwrap_or_default()
            .into_iter()
            .map(|session| session.session_id)
            .collect();
        assert_eq!(parked.len(), 3);
        assert_eq!(
            files_in(&folder),
            [
                folder.join("KiwiBridge").join("game-history.json"),
                folder
                    .join("KiwiBridge")
                    .join("game-mode")
                    .join("windows-parked.json"),
            ]
        );
        let running = sessions.list().await.sessions;
        assert!(
            running
                .iter()
                .filter(|session| session.short_id.is_some())
                .all(|session| session.pid.is_none())
        );

        assert!(game.switch(ModeTarget::Code, &cancel, &|_| {}).await);
        assert_eq!(game.store().load()?, None);
        let woken = sessions.list().await.sessions;
        for id in &parked {
            assert!(
                woken
                    .iter()
                    .any(|session| session.session_id.as_deref() == Some(id.as_str())
                        && session.pid.is_some()),
                "{id}"
            );
        }
        assert_eq!(
            *watched
                .refused
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
            Vec::<String>::new()
        );
        std::fs::remove_dir_all(&folder)?;
        Ok(())
    }

    #[test]
    fn the_story_file_is_the_one_both_bridges_read() -> Result<(), serde_json::Error> {
        let story: DemoStory = serde_json::from_str(DEMO_STORY)?;
        assert_eq!(story, demo_story());
        let names: Vec<&str> = story
            .windows
            .iter()
            .map(|session| session.name.as_str())
            .collect();
        assert_eq!(
            names,
            [
                "side-project-b1",
                "side-project-b2",
                "web-server-rev",
                "web-server-exp",
                "docs-b3"
            ]
        );
        let told = story.windows.iter().filter(|session| !session.more).count();
        assert_eq!(told, DEMO_SESSIONS_DEFAULT);
        let mac: Vec<&str> = story.mac.iter().map(shown_on_mac).collect();
        assert_eq!(mac, ["waiting", "working"]);
        let freeings: Vec<(&str, bool)> = story
            .history
            .iter()
            .map(|freeing| (freeing.id.as_str(), freeing.gave_up))
            .collect();
        assert_eq!(
            freeings,
            [
                ("parked-demo-1", false),
                ("parked-demo-2", false),
                ("parked-demo-3", true),
                ("parked-demo-4", false)
            ]
        );
        let requests = story.requests.ok_or_else(|| {
            <serde_json::Error as serde::de::Error>::custom("a história não tem pedidos")
        })?;
        assert_eq!(requests.pending.repo, "web-server");
        assert_eq!(requests.serving, ["side-project", "web-server"]);
        assert_eq!(requests.done.len(), 3);
        Ok(())
    }

    #[tokio::test]
    async fn the_demo_mac_shows_the_explorer_that_the_mac_card_always_showed() {
        let watch = crate::mac_view::MacWatch::default();
        let now = crate::mac_view::Moment::now();
        watch.refresh(&DemoMac::default(), now).await;
        let view = watch.view(now);
        assert_eq!(view.link, crate::mac_view::Link::Live);
        assert_eq!(view.background.len(), 1);
        assert_eq!(view.in_terminal.len(), 1);
        let names: Vec<&str> = view
            .agents
            .iter()
            .map(|agent| agent.name.as_str())
            .collect();
        assert_eq!(names, ["@exp"]);
        assert_eq!(view.agents[0].role, Some(crate::roles::AgentRole::Explorer));
        assert_eq!(view.agents[0].mood, crate::mac_view::Mood::Resting);
    }
}
