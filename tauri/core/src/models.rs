use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

use crate::presets::{PresetEffort, PresetModel};
use crate::sessions::Sessions;

pub const FRESH_FOR: Duration = Duration::from_secs(3600);
const TIMEOUT: Duration = Duration::from_secs(15);

pub const QUESTION: &str = "{\"type\":\"control_request\",\"request_id\":\"kiwibridge-models\",\"request\":{\"subtype\":\"initialize\"}}\n";
const REQUEST_ID: &str = "kiwibridge-models";
pub const ARGUMENTS: [&str; 10] = [
    "-p",
    "--input-format",
    "stream-json",
    "--output-format",
    "stream-json",
    "--verbose",
    "--strict-mcp-config",
    "--setting-sources",
    "",
    "--no-session-persistence",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClaudeModel {
    pub family: PresetModel,
    pub id: String,
    pub label: String,
    pub efforts: Vec<PresetEffort>,
}

impl ClaudeModel {
    fn in_code(family: PresetModel, id: &str, label: &str) -> Self {
        Self {
            family,
            id: id.to_owned(),
            label: label.to_owned(),
            efforts: PresetEffort::ALL.to_vec(),
        }
    }

    fn is_sound(&self) -> bool {
        self.id.len() <= 100
            && self.id.starts_with(|c: char| c.is_ascii_alphanumeric())
            && self
                .id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "._:[]-".contains(c))
            && !self.label.is_empty()
            && self.label.chars().count() <= 40
            && !self.label.chars().any(char::is_control)
    }

    fn version(&self) -> Vec<u64> {
        self.id
            .split(|c: char| !c.is_ascii_digit())
            .filter_map(|part| part.parse().ok())
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelList(Vec<ClaudeModel>);

#[derive(Deserialize)]
struct Line<'a> {
    #[serde(rename = "type")]
    kind: String,
    #[serde(borrow)]
    response: Option<&'a RawValue>,
}

#[derive(Deserialize)]
struct Response {
    subtype: String,
    request_id: String,
    response: Models,
}

#[derive(Deserialize)]
struct Models {
    models: Vec<Box<RawValue>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    value: String,
    resolved_model: String,
    display_name: String,
    #[serde(default)]
    overflow: Option<bool>,
    #[serde(default)]
    supported_effort_levels: Option<Vec<String>>,
}

impl ModelList {
    pub fn in_code() -> Self {
        Self(vec![
            ClaudeModel::in_code(PresetModel::opus(), "claude-opus-5-6", "Opus 5.6"),
            ClaudeModel::in_code(PresetModel::sonnet(), "claude-sonnet-5-6", "Sonnet 5.6"),
            ClaudeModel::in_code(PresetModel::haiku(), "claude-haiku-5-5", "Haiku 5.5"),
            ClaudeModel::in_code(PresetModel::fable(), "claude-fable-5-2", "Fable 5.2"),
        ])
    }

    pub fn models(&self) -> &[ClaudeModel] {
        &self.0
    }

    pub fn current(&self, family: &PresetModel) -> Option<&ClaudeModel> {
        self.0.iter().find(|model| model.family == *family)
    }

    pub fn argument<'a>(&'a self, family: &'a PresetModel) -> &'a str {
        self.current(family)
            .map_or_else(|| family.family(), |model| &model.id)
    }

    pub fn problem(&self, family: &PresetModel) -> Option<String> {
        self.current(family).is_none().then(|| {
            format!(
                "O modelo {} não está na lista do Claude Code deste computador. Escolha outro modelo no preset.",
                family.name()
            )
        })
    }

    fn never_below(self, floor: &Self) -> Self {
        Self(
            self.0
                .into_iter()
                .map(|saved| match floor.current(&saved.family) {
                    Some(ours) if saved.version() < ours.version() => ours.clone(),
                    _ => saved,
                })
                .collect(),
        )
    }

    pub fn answer_in(stdout: &str) -> Option<Self> {
        let response = stdout.lines().find_map(|text| {
            let line = serde_json::from_str::<Line<'_>>(text).ok()?;
            if line.kind != "control_response" {
                return None;
            }
            let response = serde_json::from_str::<Response>(line.response?.get()).ok()?;
            (response.subtype == "success" && response.request_id == REQUEST_ID).then_some(response)
        })?;
        let mut models: Vec<ClaudeModel> = Vec::new();
        for raw in response.response.models {
            let Ok(entry) = serde_json::from_str::<Entry>(raw.get()) else {
                continue;
            };
            if entry.overflow == Some(true) || entry.value == "default" {
                continue;
            }
            let Some(family) = PresetModel::of_family(&entry.value) else {
                continue;
            };
            let model = ClaudeModel {
                family,
                id: entry.resolved_model,
                label: entry.display_name,
                efforts: PresetEffort::ALL
                    .into_iter()
                    .filter(|effort| {
                        entry
                            .supported_effort_levels
                            .iter()
                            .flatten()
                            .any(|level| level == effort.id())
                    })
                    .collect(),
            };
            if model.is_sound() && !models.iter().any(|known| known.family == model.family) {
                models.push(model);
            }
        }
        (!models.is_empty()).then_some(Self(models))
    }
}

#[derive(Serialize, Deserialize)]
struct ModelsFile {
    version: u32,
    models: Vec<ClaudeModel>,
}

struct State {
    list: ModelList,
    answered: Option<Instant>,
    asking: bool,
}

pub struct ClaudeModels {
    path: PathBuf,
    state: Mutex<State>,
}

impl ClaudeModels {
    pub fn at(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let list = fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str::<ModelsFile>(&text).ok())
            .map(|file| {
                file.models
                    .into_iter()
                    .filter(ClaudeModel::is_sound)
                    .collect::<Vec<_>>()
            })
            .filter(|models| !models.is_empty())
            .map_or_else(ModelList::in_code, |models| {
                ModelList(models).never_below(&ModelList::in_code())
            });
        Self {
            path,
            state: Mutex::new(State {
                list,
                answered: None,
                asking: false,
            }),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn list(&self) -> ModelList {
        self.state().list.clone()
    }

    pub async fn refresh(&self, sessions: &Sessions, now: Instant) -> ModelList {
        {
            let mut state = self.state();
            let fresh = state
                .answered
                .is_some_and(|answered| now.saturating_duration_since(answered) < FRESH_FOR);
            if state.asking || fresh {
                return state.list.clone();
            }
            state.asking = true;
        }
        let asking = Asking(self);
        let answer = sessions.models(TIMEOUT).await;
        drop(asking);
        if let Some(list) = answer {
            let mut state = self.state();
            state.list = list.clone();
            state.answered = Some(now);
            drop(state);
            self.save(list);
        }
        self.list()
    }

    fn save(&self, list: ModelList) {
        let file = ModelsFile {
            version: 1,
            models: list.0,
        };
        let Ok(text) = serde_json::to_string_pretty(&file) else {
            return;
        };
        if let Some(folder) = self.path.parent()
            && fs::create_dir_all(folder).is_err()
        {
            return;
        }
        let temporary = self
            .path
            .with_extension(format!("json.{}.tmp", std::process::id()));
        if fs::write(&temporary, text).is_ok() && fs::rename(&temporary, &self.path).is_err() {
            drop(fs::remove_file(&temporary));
        }
    }
}

struct Asking<'a>(&'a ClaudeModels);

impl Drop for Asking<'_> {
    fn drop(&mut self) {
        self.0.state().asking = false;
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    use super::{ARGUMENTS, ClaudeModels, ModelList, QUESTION};
    use crate::claude::ClaudeHost;
    use crate::command::{CommandResult, CommandRunner};
    use crate::computer::Computer;
    use crate::fake::FakeRunner;
    use crate::log::{BridgeLog, LogFile, LoggingRunner};
    use crate::preset_choices::PresetChoices;
    use crate::presets::{Preset, PresetEffort, PresetModel};
    use crate::sessions::Sessions;

    const SECRET: &str = "pessoa@example.com";
    static NEXT: AtomicUsize = AtomicUsize::new(0);

    struct Folder(PathBuf);

    impl Folder {
        fn new() -> Self {
            Self(std::env::temp_dir().join(format!(
                "bridge-models-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::SeqCst)
            )))
        }

        fn file(&self) -> PathBuf {
            self.0.join("models.json")
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            drop(fs::remove_dir_all(&self.0));
        }
    }

    fn entry(value: &str, id: &str, name: &str, overflow: bool) -> String {
        format!(
            r#"{{"value":"{value}","resolvedModel":"{id}","displayName":"{name}","overflow":{overflow},"supportedEffortLevels":["low","medium","high","novo"]}}"#
        )
    }

    fn reply_as(entries: &[String], id: &str, subtype: &str) -> String {
        format!(
            "{{\"type\":\"system\",\"subtype\":\"init\"}}\n{{\"type\":\"control_response\",\"response\":{{\"subtype\":\"{subtype}\",\"request_id\":\"{id}\",\"response\":{{\"account\":{{\"email\":\"{SECRET}\"}},\"models\":[{}]}}}}}}\n",
            entries.join(",")
        )
    }

    fn reply(entries: &[String]) -> String {
        reply_as(entries, "kiwibridge-models", "success")
    }

    fn newer() -> String {
        reply(&[
            entry("default", "claude-opus-6-0", "Default (recommended)", false),
            entry("opus", "claude-opus-6-0", "Opus 6", false),
            entry("saga", "claude-saga-1-0", "Saga 1", false),
            entry("claude-opus-5-6", "claude-opus-5-6", "Opus 5.6", true),
        ])
    }

    fn answering(exit_code: i32, stdout: String) -> Arc<FakeRunner> {
        Arc::new(FakeRunner::new(move |_| CommandResult {
            exit_code,
            stdout: stdout.clone(),
            stderr: String::new(),
            timed_out: false,
        }))
    }

    fn on_windows(runner: Arc<dyn CommandRunner>) -> Sessions {
        let mut host = ClaudeHost::new(Computer::Windows, Some("claude.exe".to_owned()));
        host.home = Some("C:\\Users\\dev".to_owned());
        Sessions::new(host, runner)
    }

    fn ids(list: &ModelList) -> Vec<&str> {
        list.models().iter().map(|m| m.id.as_str()).collect()
    }

    #[tokio::test]
    async fn a_version_and_a_family_the_code_does_not_know_reach_the_picker_and_the_session() {
        let folder = Folder::new();
        let runner = answering(0, newer());
        let list = ClaudeModels::at(folder.file())
            .refresh(&on_windows(runner.clone()), Instant::now())
            .await;
        let choices = PresetChoices::with(&list);
        let shown: Vec<(&str, &str)> = choices
            .models
            .iter()
            .map(|m| (m.id.as_str(), m.label.as_str()))
            .collect();
        assert_eq!(shown, [("opus", "Opus 6"), ("saga", "Saga 1")]);
        assert_eq!(choices.models[0].efforts, ["low", "medium", "high"]);
        let opus = Preset::blank("x", "X");
        assert!(
            opus.claude_args(&list, "MCP", &[])
                .contains(&"claude-opus-6-0".to_owned())
        );
        assert!(
            opus.settings_json(&list)
                .contains("\"modelSettings\":{\"claude-opus-6-0\"")
        );
        let saga = Preset {
            model: PresetModel::of_family("saga").unwrap(),
            ..opus
        };
        assert!(
            saga.claude_args(&list, "MCP", &[])
                .contains(&"claude-saga-1-0".to_owned())
        );
        let calls = runner.calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].arguments, ARGUMENTS);
        assert_eq!(calls[0].stdin.as_deref(), Some(QUESTION.as_bytes()));
        assert_eq!(calls[0].folder.as_deref(), Some("C:\\Users\\dev"));
        assert!(calls[0].dies_with_bridge);
    }

    #[test]
    fn a_full_id_next_to_its_family_never_takes_the_familys_place() {
        let old = [
            entry("claude-opus-5-5", "claude-opus-5-5", "Opus 5.5", false),
            entry(
                "claude-sonnet-5-5",
                "claude-sonnet-5-5",
                "Sonnet 5.5",
                false,
            ),
        ];
        let short = [
            entry("opus", "claude-opus-5-6", "Opus 5.6", false),
            entry("sonnet", "claude-sonnet-5-6", "Sonnet 5.6", false),
        ];
        for entries in [
            [&old[..], &short[..]].concat(),
            [&short[..], &old[..]].concat(),
        ] {
            let list = ModelList::answer_in(&reply(&entries)).unwrap();
            assert_eq!(ids(&list), ["claude-opus-5-6", "claude-sonnet-5-6"]);
        }
        assert_eq!(ModelList::answer_in(&reply(&old)), None);
    }

    #[test]
    fn a_family_out_of_the_list_has_a_problem_and_goes_by_its_name() {
        let list = ModelList::answer_in(&newer()).unwrap();
        assert_eq!(list.problem(&PresetModel::opus()), None);
        assert!(
            list.problem(&PresetModel::sonnet())
                .unwrap()
                .contains("Sonnet")
        );
        assert_eq!(list.argument(&PresetModel::sonnet()), "sonnet");
    }

    #[tokio::test]
    async fn a_strange_answer_keeps_what_was_there() {
        let good = entry("opus", "claude-opus-6-0", "Opus 6", false);
        for out in [
            String::new(),
            "not json".to_owned(),
            r#"{"type":"control_response"}"#.to_owned(),
            reply(&[]),
            reply_as(std::slice::from_ref(&good), "outro", "success"),
            reply_as(std::slice::from_ref(&good), "kiwibridge-models", "error"),
            reply(&[entry("opus", "--flag x", "Opus 6", false)]),
            reply(&[entry("opus", "claude-opus-6-0", "", false)]),
            reply(&[r#"{"value":"opus"}"#.to_owned()]),
        ] {
            let folder = Folder::new();
            let list = ClaudeModels::at(folder.file())
                .refresh(&on_windows(answering(0, out.clone())), Instant::now())
                .await;
            assert_eq!(list, ModelList::in_code(), "{out}");
            assert!(!folder.file().exists(), "{out}");
        }
    }

    #[tokio::test]
    async fn it_asks_once_an_hour_and_a_failure_keeps_the_last_good_list() {
        let folder = Folder::new();
        let models = ClaudeModels::at(folder.file());
        let start = Instant::now();
        let good = models
            .refresh(&on_windows(answering(0, newer())), start)
            .await;
        let broken = answering(1, newer());
        let sessions = on_windows(broken.clone());
        models
            .refresh(&sessions, start + Duration::from_secs(3599))
            .await;
        assert!(broken.calls().is_empty());
        for second in [3600, 3601] {
            let now = start + Duration::from_secs(second);
            assert_eq!(models.refresh(&sessions, now).await, good);
        }
        assert_eq!(broken.calls().len(), 2);
    }

    #[tokio::test]
    async fn the_saved_list_comes_back_without_going_below_the_code() {
        let folder = Folder::new();
        let answer = reply(&[
            entry("opus", "claude-opus-5-5", "Opus 5.5", false),
            entry("sonnet", "claude-sonnet-5-10", "Sonnet 5.10", false),
        ]);
        let live = ClaudeModels::at(folder.file())
            .refresh(&on_windows(answering(0, answer)), Instant::now())
            .await;
        assert_eq!(ids(&live), ["claude-opus-5-5", "claude-sonnet-5-10"]);
        let next = ClaudeModels::at(folder.file()).list();
        assert_eq!(ids(&next), ["claude-opus-5-6", "claude-sonnet-5-10"]);
        assert_eq!(next.models()[0].efforts, PresetEffort::ALL);
        fs::write(folder.file(), "lixo").unwrap();
        assert_eq!(ClaudeModels::at(folder.file()).list(), ModelList::in_code());
    }

    #[tokio::test]
    async fn the_account_never_reaches_the_log_nor_the_disk() {
        for exit_code in [0, 1] {
            let folder = Folder::new();
            let log = Arc::new(BridgeLog::new(
                Some(LogFile::new(&folder.0, "bridge")),
                "/home/dev",
            ));
            let fake = FakeRunner::new(move |_| CommandResult {
                exit_code,
                stdout: newer(),
                stderr: String::new(),
                timed_out: false,
            });
            ClaudeModels::at(folder.file())
                .refresh(
                    &on_windows(Arc::new(LoggingRunner::new(fake, log))),
                    Instant::now(),
                )
                .await;
            let written: String = fs::read_dir(&folder.0)
                .unwrap()
                .filter_map(Result::ok)
                .map(|file| fs::read_to_string(file.path()).unwrap_or_default())
                .collect();
            assert!(written.contains("--no-session-persistence"), "{written}");
            assert_eq!(written.contains("Saga 1"), exit_code == 0);
            assert!(!written.contains(SECRET) && !written.contains("account"));
        }
    }
}
