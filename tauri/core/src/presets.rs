use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};

use crate::models::ModelList;
use crate::words::presets::{preset_bits, preset_efforts, preset_problems};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct PresetModel(String);

impl PresetModel {
    pub fn opus() -> Self {
        Self("opus".to_owned())
    }

    pub fn sonnet() -> Self {
        Self("sonnet".to_owned())
    }

    pub fn haiku() -> Self {
        Self("haiku".to_owned())
    }

    pub fn fable() -> Self {
        Self("fable".to_owned())
    }

    pub fn of_family(family: &str) -> Option<Self> {
        let sound =
            (1..=30).contains(&family.len()) && family.chars().all(|c| c.is_ascii_lowercase());
        sound.then(|| Self(family.to_owned()))
    }

    pub fn family(&self) -> &str {
        &self.0
    }

    pub fn name(&self) -> String {
        let mut letters = self.0.chars();
        letters.next().map_or_else(String::new, |first| {
            format!("{}{}", first.to_ascii_uppercase(), letters.as_str())
        })
    }

    fn family_in(id: &str) -> Option<&str> {
        let (family, version) = id.strip_prefix("claude-")?.split_once('-')?;
        version
            .starts_with(|c: char| c.is_ascii_digit())
            .then_some(family)
    }
}

impl From<PresetModel> for String {
    fn from(model: PresetModel) -> Self {
        model.0
    }
}

impl TryFrom<String> for PresetModel {
    type Error = String;

    fn try_from(saved: String) -> Result<Self, Self::Error> {
        Self::of_family(Self::family_in(&saved).unwrap_or(&saved))
            .ok_or_else(|| preset_problems::unknown_model(&saved))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PresetEffort {
    Low,
    Medium,
    High,
    Xhigh,
    Max,
}

impl PresetEffort {
    pub const ALL: [Self; 5] = [Self::Low, Self::Medium, Self::High, Self::Xhigh, Self::Max];

    pub const fn id(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Xhigh => "xhigh",
            Self::Max => "max",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Low => preset_efforts::low(),
            Self::Medium => preset_efforts::medium(),
            Self::High => preset_efforts::high(),
            Self::Xhigh => preset_efforts::xhigh(),
            Self::Max => preset_efforts::max(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PresetTools {
    Lean,
    Full,
}

impl PresetTools {
    pub const LEAN_LIST: [&'static str; 12] = [
        "Bash",
        "Read",
        "Edit",
        "Write",
        "Grep",
        "Glob",
        "ToolSearch",
        "WebFetch",
        "WebSearch",
        "Monitor",
        "NotebookEdit",
        "TaskStop",
    ];
}

fn null_is_false<'de, D: Deserializer<'de>>(deserializer: D) -> Result<bool, D::Error> {
    Ok(Option::<bool>::deserialize(deserializer)?.unwrap_or(false))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Preset {
    pub built_in: bool,
    pub context_window: i64,
    pub effort: PresetEffort,
    pub extra_instructions: String,
    pub id: String,
    pub model: PresetModel,
    pub name: String,
    #[serde(default, deserialize_with = "null_is_false")]
    pub open_from_others: bool,
    #[serde(default, deserialize_with = "null_is_false")]
    pub open_from_outside: bool,
    pub program: String,
    #[serde(default, deserialize_with = "null_is_false")]
    pub read_outside: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    pub shortcut: String,
    pub skip_permissions: bool,
    pub tools: PresetTools,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

pub(crate) const READ_HOOK: &str = r#"{"PreToolUse":[{"matcher":"Read","hooks":[{"type":"command","if":"Read(~/**)","command":"echo '{\"hookSpecificOutput\":{\"hookEventName\":\"PreToolUse\",\"permissionDecision\":\"allow\"}}'","shell":"powershell","onFailure":"continue"}]}]}"#;
pub const MCP_CONFIG_PATH: &str = "$HOME/.claude/ccd-mcp.json";
pub const WINDOW_MIN: i64 = 50_000;
pub const WINDOW_MAX: i64 = 1_000_000;

const OLD_ROLE: &str = "channelsRole";

impl Preset {
    fn with_the_role_an_older_bridge_kept(mut self) -> Self {
        if let Some(Value::String(role)) = self.extra.remove(OLD_ROLE) {
            self.role = Some(role);
        }
        self
    }

    fn built_in(
        id: &str,
        name: &str,
        shortcut: &str,
        model: PresetModel,
        effort: PresetEffort,
        context_window: i64,
        role: &str,
    ) -> Self {
        Self {
            id: id.to_owned(),
            name: name.to_owned(),
            shortcut: shortcut.to_owned(),
            program: "claude".to_owned(),
            model,
            effort,
            context_window,
            tools: PresetTools::Lean,
            extra_instructions: String::new(),
            skip_permissions: true,
            role: Some(role.to_owned()),
            built_in: true,
            open_from_others: false,
            open_from_outside: false,
            read_outside: false,
            extra: Map::new(),
        }
    }

    pub fn built_ins() -> Vec<Self> {
        use PresetEffort::{High, Medium};
        let opus = PresetModel::opus;
        vec![
            Self::built_in("lead", "Lead", "lead", opus(), High, 600_000, "lead"),
            Self::built_in("builder", "Builder", "b", opus(), High, 400_000, "builder"),
            Self::built_in(
                "reviewer",
                "Reviewer",
                "rev",
                opus(),
                High,
                600_000,
                "reviewer",
            ),
            Self::built_in(
                "bug",
                "Bug hunter",
                "h",
                opus(),
                High,
                600_000,
                "bug-hunter",
            ),
            Self::built_in(
                "explorer",
                "Explorer",
                "exp",
                PresetModel::fable(),
                High,
                600_000,
                "explorer",
            ),
            Self::built_in(
                "releaser",
                "Releaser",
                "rel",
                opus(),
                Medium,
                300_000,
                "releaser",
            ),
        ]
    }

    pub fn blank(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            shortcut: String::new(),
            program: "claude".to_owned(),
            model: PresetModel::opus(),
            effort: PresetEffort::Medium,
            context_window: 200_000,
            tools: PresetTools::Lean,
            extra_instructions: String::new(),
            skip_permissions: false,
            role: None,
            built_in: false,
            open_from_others: false,
            open_from_outside: false,
            read_outside: false,
            extra: Map::new(),
        }
    }

    pub fn problem(&self) -> Option<&'static str> {
        if self.name.trim().is_empty() {
            return Some(preset_problems::needs_name());
        }
        if !self.shortcut.is_empty() && !is_valid_shortcut(&self.shortcut) {
            return Some(preset_problems::bad_shortcut());
        }
        if self.program != "claude" {
            return Some(preset_problems::only_claude());
        }
        if !(WINDOW_MIN..=WINDOW_MAX).contains(&self.context_window) {
            return Some(preset_problems::window_size());
        }
        None
    }

    pub fn claude_args(
        &self,
        models: &ModelList,
        mcp_config: &str,
        extra: &[String],
    ) -> Vec<String> {
        let mut args = Vec::new();
        if self.tools == PresetTools::Lean {
            args.extend([
                "--tools".to_owned(),
                PresetTools::LEAN_LIST.join(","),
                "--mcp-config".to_owned(),
                mcp_config.to_owned(),
                "--strict-mcp-config".to_owned(),
            ]);
        }
        args.extend(["--settings".to_owned(), self.settings_json(models)]);
        if self.skip_permissions {
            args.push("--dangerously-skip-permissions".to_owned());
        }
        args.extend([
            "--model".to_owned(),
            models.argument(&self.model).to_owned(),
            "--effort".to_owned(),
            self.effort.id().to_owned(),
        ]);
        let instructions = self.extra_instructions.trim();
        if !instructions.is_empty() {
            args.extend(["--append-system-prompt".to_owned(), instructions.to_owned()]);
        }
        args.extend(extra.iter().cloned());
        args
    }

    pub fn settings_json(&self, models: &ModelList) -> String {
        let window = self.context_window;
        let model = models.argument(&self.model);
        let reading = if self.read_outside && !self.skip_permissions {
            format!(",\"hooks\":{READ_HOOK}")
        } else {
            String::new()
        };
        format!(
            "{{\"autoCompactWindow\":{window},\"modelSettings\":{{\"{model}\":{{\"autoCompactWindow\":{window}}}}}{reading}}}"
        )
    }
}

pub fn is_valid_shortcut(shortcut: &str) -> bool {
    let mut chars = shortcut.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_ascii_lowercase()
        && !shortcut.ends_with('-')
        && shortcut.chars().all(|c| c.is_ascii_lowercase() || c == '-')
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreError {
    Invalid(String),
    DuplicateShortcut(String),
    NotFound(String),
    BuiltInCannotBeDeleted(String),
    Unreadable(String),
    Unwritable(String),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(why) => write!(f, "{why}"),
            Self::DuplicateShortcut(s) => f.write_str(&preset_problems::shortcut_taken(s)),
            Self::NotFound(id) => f.write_str(&preset_problems::not_found(id)),
            Self::BuiltInCannotBeDeleted(name) => f.write_str(&preset_problems::built_in(name)),
            Self::Unreadable(why) => f.write_str(&preset_problems::unreadable(why)),
            Self::Unwritable(why) => f.write_str(&preset_problems::unwritable(why)),
        }
    }
}

impl std::error::Error for StoreError {}

#[derive(Serialize, Deserialize)]
struct PresetFile {
    presets: Vec<Preset>,
    version: u32,
    #[serde(flatten)]
    extra: Map<String, Value>,
}

fn sorted(value: &mut Value) {
    match value {
        Value::Object(map) => {
            map.sort_keys();
            map.values_mut().for_each(sorted);
        }
        Value::Array(items) => items.iter_mut().for_each(sorted),
        _ => {}
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stamp {
    Missing,
    File {
        modified: Option<SystemTime>,
        len: u64,
    },
}

struct Seen {
    stamp: Stamp,
    presets: Vec<Preset>,
}

pub struct PresetStore {
    path: PathBuf,
    seen: Mutex<Option<Seen>>,
}

impl PresetStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            seen: Mutex::new(None),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn stamp(&self) -> Result<Stamp, StoreError> {
        match fs::metadata(&self.path) {
            Ok(meta) => Ok(Stamp::File {
                modified: meta.modified().ok(),
                len: meta.len(),
            }),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Stamp::Missing),
            Err(error) => Err(StoreError::Unreadable(error.to_string())),
        }
    }

    fn remember(&self, stamp: Stamp, presets: &[Preset]) {
        *self.seen.lock().unwrap_or_else(PoisonError::into_inner) = Some(Seen {
            stamp,
            presets: presets.to_vec(),
        });
    }

    pub fn load(&self) -> Result<Vec<Preset>, StoreError> {
        let stamp = self.stamp()?;
        if let Some(seen) = self
            .seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .filter(|seen| seen.stamp == stamp)
        {
            return Ok(seen.presets.clone());
        }
        let all = self.read()?;
        self.remember(stamp, &all);
        Ok(all)
    }

    fn read(&self) -> Result<Vec<Preset>, StoreError> {
        let text = match fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Preset::built_ins()),
            Err(error) => return Err(StoreError::Unreadable(error.to_string())),
        };
        let saved = serde_json::from_str::<PresetFile>(&text)
            .map_err(|error| StoreError::Unreadable(error.to_string()))?
            .presets
            .into_iter()
            .map(Preset::with_the_role_an_older_bridge_kept);
        let saved: Vec<Preset> = saved.collect();
        let built_ins = Preset::built_ins();
        let mut all: Vec<Preset> = built_ins
            .iter()
            .map(|original| {
                saved.iter().find(|p| p.id == original.id).map_or_else(
                    || original.clone(),
                    |p| Preset {
                        built_in: true,
                        ..p.clone()
                    },
                )
            })
            .collect();
        all.extend(
            saved
                .into_iter()
                .filter(|p| !built_ins.iter().any(|b| b.id == p.id))
                .map(|p| Preset {
                    built_in: false,
                    ..p
                }),
        );
        Ok(all)
    }

    pub fn save(&self, preset: &Preset) -> Result<Vec<Preset>, StoreError> {
        if let Some(problem) = preset.problem() {
            return Err(StoreError::Invalid(problem.to_owned()));
        }
        let mut all = self.load()?;
        if !preset.shortcut.is_empty()
            && all
                .iter()
                .any(|p| p.id != preset.id && p.shortcut == preset.shortcut)
        {
            return Err(StoreError::DuplicateShortcut(preset.shortcut.clone()));
        }
        if let Some(slot) = all.iter_mut().find(|p| p.id == preset.id) {
            *slot = Preset {
                built_in: slot.built_in,
                extra: slot.extra.clone(),
                ..preset.clone()
            };
        } else {
            all.push(Preset {
                built_in: false,
                extra: Map::new(),
                ..preset.clone()
            });
        }
        self.write(&all)?;
        Ok(all)
    }

    pub fn create(&self, name: &str) -> Result<Preset, StoreError> {
        let preset = Preset::blank(new_id(), unique_name(name, &self.load()?));
        self.save(&preset)?;
        Ok(preset)
    }

    pub fn duplicate(&self, id: &str) -> Result<Preset, StoreError> {
        let all = self.load()?;
        let original = all
            .iter()
            .find(|p| p.id == id)
            .ok_or_else(|| StoreError::NotFound(id.to_owned()))?;
        let copy = Preset {
            id: new_id(),
            name: unique_name(&preset_bits::copied(&original.name), &all),
            shortcut: String::new(),
            skip_permissions: false,
            open_from_others: false,
            open_from_outside: false,
            read_outside: false,
            built_in: false,
            extra: Map::new(),
            ..original.clone()
        };
        self.save(&copy)?;
        Ok(copy)
    }

    pub fn reset(&self, id: &str) -> Result<Vec<Preset>, StoreError> {
        let original = Preset::built_ins()
            .into_iter()
            .find(|p| p.id == id)
            .ok_or_else(|| StoreError::NotFound(id.to_owned()))?;
        self.save(&original)
    }

    pub fn delete(&self, id: &str) -> Result<Vec<Preset>, StoreError> {
        let mut all = self.load()?;
        let index = all
            .iter()
            .position(|p| p.id == id)
            .ok_or_else(|| StoreError::NotFound(id.to_owned()))?;
        if all[index].built_in {
            return Err(StoreError::BuiltInCannotBeDeleted(all[index].name.clone()));
        }
        all.remove(index);
        self.write(&all)?;
        Ok(all)
    }

    fn write(&self, presets: &[Preset]) -> Result<(), StoreError> {
        let unwritable = |error: io::Error| StoreError::Unwritable(error.to_string());
        if let Some(folder) = self.path.parent() {
            fs::create_dir_all(folder).map_err(unwritable)?;
        }
        let extra = fs::read_to_string(&self.path)
            .ok()
            .and_then(|text| serde_json::from_str::<PresetFile>(&text).ok())
            .map(|file| file.extra)
            .unwrap_or_default();
        let file = PresetFile {
            version: 1,
            presets: presets.to_vec(),
            extra,
        };
        let failed = |error: serde_json::Error| StoreError::Unwritable(error.to_string());
        let mut value = serde_json::to_value(&file).map_err(failed)?;
        sorted(&mut value);
        let text = serde_json::to_string_pretty(&value).map_err(failed)?;
        let mut temporary = self.path.clone().into_os_string();
        temporary.push(format!(".{}.{}.tmp", std::process::id(), new_id()));
        fs::write(&temporary, text).map_err(unwritable)?;
        fs::rename(&temporary, &self.path).map_err(unwritable)?;
        match self.stamp() {
            Ok(stamp) => self.remember(stamp, presets),
            Err(_) => {
                // Sem a marca do arquivo não dá pra saber se ele mudou depois: esquece o guardado e a próxima leitura vai ao disco.
                *self.seen.lock().unwrap_or_else(PoisonError::into_inner) = None;
            }
        }
        Ok(())
    }
}

pub fn unique_name(name: &str, all: &[Preset]) -> String {
    if !all.iter().any(|p| p.name == name) {
        return name.to_owned();
    }
    let mut n = 2;
    while all.iter().any(|p| p.name == format!("{name} {n}")) {
        n += 1;
    }
    format!("{name} {n}")
}

fn new_id() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("preset-{nanos:x}-{n:x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ccd_args(window: i64, model: &str, effort: &str) -> Vec<String> {
        [
            "--tools",
            "Bash,Read,Edit,Write,Grep,Glob,ToolSearch,WebFetch,WebSearch,Monitor,NotebookEdit,TaskStop",
            "--mcp-config",
            "MCP",
            "--strict-mcp-config",
            "--settings",
            &format!(
                "{{\"autoCompactWindow\":{window},\"modelSettings\":{{\"{model}\":{{\"autoCompactWindow\":{window}}}}}}}"
            ),
            "--dangerously-skip-permissions",
            "--model",
            model,
            "--effort",
            effort,
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn built_in(id: &str) -> Preset {
        Preset::built_ins()
            .into_iter()
            .find(|p| p.id == id)
            .unwrap()
    }

    struct TempStore {
        folder: PathBuf,
        store: PresetStore,
    }

    impl TempStore {
        fn new() -> Self {
            let folder = std::env::temp_dir().join(format!("bridge-presets-{}", new_id()));
            let store = PresetStore::new(folder.join("presets.json"));
            Self { folder, store }
        }
    }

    impl Drop for TempStore {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.folder);
        }
    }

    fn set_modified(path: &Path, when: SystemTime) {
        fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(when)
            .unwrap();
    }

    #[test]
    fn the_store_reads_the_file_once_and_again_only_when_it_changes() {
        let temp = TempStore::new();
        let mut mine = built_in("builder");
        mine.name = "Builder rápido".to_owned();
        temp.store.save(&mine).unwrap();
        let path = temp.store.path().to_path_buf();
        let written = fs::metadata(&path).unwrap();
        let when = written.modified().unwrap();
        let first = temp.store.load().unwrap();
        assert!(first.iter().any(|p| p.name == "Builder rápido"));

        let garbage = "x".repeat(usize::try_from(written.len()).unwrap());
        fs::write(&path, &garbage).unwrap();
        set_modified(&path, when);
        assert_eq!(
            temp.store.load().unwrap(),
            first,
            "same size and time: the store answers from what it kept, without reading"
        );

        set_modified(&path, when + std::time::Duration::from_secs(5));
        assert!(
            matches!(temp.store.load(), Err(StoreError::Unreadable(_))),
            "a new time means the file changed: the store reads it again"
        );

        let fresh = PresetStore::new(&path);
        fs::remove_file(&path).unwrap();
        assert_eq!(fresh.load().unwrap(), Preset::built_ins());
        temp.store.save(&mine).unwrap();
        assert!(
            fresh
                .load()
                .unwrap()
                .iter()
                .any(|p| p.name == "Builder rápido")
        );
    }

    #[test]
    fn six_built_ins_in_ccd_order() {
        let all = Preset::built_ins();
        let names: Vec<&str> = all.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "Lead",
                "Builder",
                "Reviewer",
                "Bug hunter",
                "Explorer",
                "Releaser"
            ]
        );
        assert!(all.iter().all(|p| p.built_in
            && p.skip_permissions
            && p.tools == PresetTools::Lean
            && p.problem().is_none()));
        let mut shortcuts: Vec<&str> = all.iter().map(|p| p.shortcut.as_str()).collect();
        shortcuts.sort_unstable();
        shortcuts.dedup();
        assert_eq!(shortcuts.len(), 6);
    }

    #[test]
    fn same_arguments_as_ccd_and_the_swift_bridge() {
        let expected = [
            ("lead", ccd_args(600_000, "claude-opus-5-6", "high")),
            ("builder", ccd_args(400_000, "claude-opus-5-6", "high")),
            ("reviewer", ccd_args(600_000, "claude-opus-5-6", "high")),
            ("bug", ccd_args(600_000, "claude-opus-5-6", "high")),
            ("explorer", ccd_args(600_000, "claude-fable-5-2", "high")),
            ("releaser", ccd_args(300_000, "claude-opus-5-6", "medium")),
        ];
        for (id, args) in expected {
            assert_eq!(
                built_in(id).claude_args(&ModelList::in_code(), "MCP", &[]),
                args,
                "{id}"
            );
        }
    }

    #[test]
    fn extra_goes_last() {
        let extra = ["--resume".to_owned(), "abc".to_owned()];
        let args = built_in("builder").claude_args(&ModelList::in_code(), "MCP", &extra);
        assert_eq!(args[args.len() - 2..], extra);
    }

    #[test]
    fn asking_preset_has_no_skip_flag() {
        let preset = Preset {
            skip_permissions: false,
            ..built_in("builder")
        };
        assert!(
            !preset
                .claude_args(&ModelList::in_code(), MCP_CONFIG_PATH, &[])
                .contains(&"--dangerously-skip-permissions".to_owned())
        );
    }

    #[test]
    fn full_has_no_tool_list_nor_mcp() {
        let preset = Preset {
            tools: PresetTools::Full,
            ..built_in("reviewer")
        };
        let args = preset.claude_args(&ModelList::in_code(), MCP_CONFIG_PATH, &[]);
        for flag in ["--tools", "--mcp-config", "--strict-mcp-config"] {
            assert!(!args.contains(&flag.to_owned()), "{flag}");
        }
        assert!(args.contains(&"--settings".to_owned()));
    }

    #[test]
    fn extra_instructions_append_to_the_system_prompt() {
        let mut preset = Preset::blank("x", "X");
        preset.extra_instructions = "  Responda em português.\n".to_owned();
        let args = preset.claude_args(&ModelList::in_code(), MCP_CONFIG_PATH, &[]);
        assert_eq!(
            args[args.len() - 2..],
            ["--append-system-prompt", "Responda em português."]
        );
        preset.extra_instructions = " \n".to_owned();
        assert!(
            !preset
                .claude_args(&ModelList::in_code(), MCP_CONFIG_PATH, &[])
                .contains(&"--append-system-prompt".to_owned())
        );
    }

    #[test]
    fn blank_asks_before_acting() {
        let preset = Preset::blank("x", "Novo preset");
        assert!(!preset.skip_permissions && !preset.built_in);
        assert_eq!(preset.model, PresetModel::opus());
        assert_eq!(preset.effort, PresetEffort::Medium);
        assert_eq!(preset.context_window, 200_000);
        assert_eq!(preset.tools, PresetTools::Lean);
        assert_eq!(preset.problem(), None);
    }

    #[test]
    fn shortcuts() {
        for good in ["b", "rev", "bug-hunter", "lead"] {
            assert!(is_valid_shortcut(good), "{good}");
        }
        for bad in ["", "B", "b1", "1b", "-b", "b-", "ré", "b c", "b/x"] {
            assert!(!is_valid_shortcut(bad), "{bad}");
        }
    }

    #[test]
    fn problems() {
        let blank = || Preset::blank("x", "X");
        let cases = [
            Preset {
                name: "  ".to_owned(),
                ..blank()
            },
            Preset {
                context_window: 10_000,
                ..blank()
            },
            Preset {
                program: "codex".to_owned(),
                ..blank()
            },
            Preset {
                shortcut: "b2".to_owned(),
                ..blank()
            },
        ];
        for preset in cases {
            assert!(preset.problem().is_some(), "{preset:?}");
        }
    }

    #[test]
    fn reads_the_file_the_swift_bridge_writes() {
        let temp = TempStore::new();
        fs::create_dir_all(&temp.folder).unwrap();
        let swift = r#"{"presets":[{"builtIn":true,"channelsRole":"lead","contextWindow":500000,"effort":"xhigh","extraInstructions":"","id":"lead","model":"claude-sonnet-5-6","name":"Lead","program":"claude","shortcut":"lead","skipPermissions":true,"tools":"lean"},{"builtIn":false,"contextWindow":200000,"effort":"medium","extraInstructions":"Seja breve.","id":"6F1C2E3A-0000-4000-8000-000000000001","model":"claude-haiku-5-5","name":"Docs","program":"claude","shortcut":"doc","skipPermissions":false,"tools":"full"}],"version":1}"#;
        fs::write(temp.store.path(), swift).unwrap();
        let all = temp.store.load().unwrap();
        assert_eq!(all.len(), 7);
        assert_eq!(all[0].model, PresetModel::sonnet());
        assert_eq!(all[0].effort, PresetEffort::Xhigh);
        assert_eq!(all[0].context_window, 500_000);
        let docs = &all[6];
        assert_eq!(docs.shortcut, "doc");
        assert_eq!(docs.tools, PresetTools::Full);
        assert_eq!(docs.role, None);
        assert_eq!(docs.extra_instructions, "Seja breve.");
    }

    #[test]
    fn the_role_of_an_older_bridge_is_read_and_only_the_new_name_is_written() {
        let temp = TempStore::new();
        fs::create_dir_all(&temp.folder).unwrap();
        let preset = |id: &str, role: &str| {
            format!(
                r#"{{"builtIn":false,{role}"contextWindow":200000,"effort":"medium","extraInstructions":"","id":"{id}","model":"opus","name":"{id}","program":"claude","shortcut":"","skipPermissions":false,"tools":"lean"}}"#
            )
        };
        let file = format!(
            r#"{{"presets":[{},{},{},{}],"version":1}}"#,
            preset("old", r#""channelsRole":"reviewer","#),
            preset("new", r#""role":"explorer","#),
            preset("both", r#""channelsRole":"builder","role":"lead","#),
            preset("none", ""),
        );
        fs::write(temp.store.path(), file).unwrap();
        let roles = |all: &[Preset]| -> Vec<Option<String>> {
            all[6..].iter().map(|one| one.role.clone()).collect()
        };
        let expected = [Some("reviewer"), Some("explorer"), Some("builder"), None]
            .map(|role| role.map(str::to_owned));
        let all = temp.store.load().unwrap();
        assert_eq!(roles(&all), expected);
        temp.store.save(&all[6]).unwrap();
        let text = fs::read_to_string(temp.store.path()).unwrap();
        assert!(!text.contains("channelsRole"), "{text}");
        let again = PresetStore::new(temp.store.path().to_path_buf());
        assert_eq!(roles(&again.load().unwrap()), expected);
    }

    #[test]
    fn writes_the_keys_the_swift_bridge_reads() {
        let temp = TempStore::new();
        temp.store.create("Docs").unwrap();
        let text = fs::read_to_string(temp.store.path()).unwrap();
        for key in [
            "\"version\": 1",
            "\"builtIn\"",
            "\"contextWindow\"",
            "\"extraInstructions\"",
            "\"skipPermissions\"",
            "\"role\": \"lead\"",
            "\"model\": \"opus\"",
            "\"tools\": \"lean\"",
        ] {
            assert!(text.contains(key), "{key}");
        }
    }

    #[test]
    fn the_windows_choice_survives_a_save_and_never_goes_into_a_copy() {
        let temp = TempStore::new();
        fs::create_dir_all(&temp.folder).unwrap();
        let swift = r#"{"presets":[{"builtIn":false,"contextWindow":200000,"effort":"medium","extraInstructions":"","id":"docs","model":"claude-opus-5-6","name":"Docs","openFromOutside":true,"program":"claude","shortcut":"doc","skipPermissions":false,"tools":"lean"}],"version":1}"#;
        fs::write(temp.store.path(), swift).unwrap();
        assert!(temp.store.load().unwrap()[6].open_from_outside);
        let other = temp.store.create("Outro").unwrap();
        assert!(!other.open_from_outside);
        temp.store.delete(&other.id).unwrap();
        temp.store.reset("lead").unwrap();
        let docs = temp.store.load().unwrap().remove(6);
        assert_eq!(docs.id, "docs");
        assert!(docs.open_from_outside);
        assert!(!temp.store.duplicate("docs").unwrap().open_from_outside);
        assert!(Preset::built_ins().iter().all(|p| !p.open_from_outside));
    }

    #[test]
    fn a_yes_given_to_the_windows_at_home_is_not_a_yes_to_the_other_computers() {
        let temp = TempStore::new();
        fs::create_dir_all(&temp.folder).unwrap();
        fs::write(temp.store.path(), file_with("claude-opus-5-6")).unwrap();
        let mut lead = temp.store.load().unwrap().remove(0);
        assert!(lead.open_from_outside && !lead.open_from_others);
        lead.open_from_others = true;
        temp.store.save(&lead).unwrap();
        assert!(temp.store.load().unwrap()[0].open_from_others);
        assert!(!temp.store.duplicate("lead").unwrap().open_from_others);
        assert!(!temp.store.create("Outro").unwrap().open_from_others);
        temp.store.reset("lead").unwrap();
        assert!(!temp.store.load().unwrap()[0].open_from_others);
    }

    #[test]
    fn the_windows_choice_missing_or_null_is_off_like_in_swift() {
        let temp = TempStore::new();
        fs::create_dir_all(&temp.folder).unwrap();
        let file = r#"{"presets":[{"builtIn":false,"contextWindow":200000,"effort":"medium","extraInstructions":"","id":"old","model":"claude-opus-5-6","name":"Antigo","program":"claude","shortcut":"","skipPermissions":false,"tools":"lean"},{"builtIn":false,"contextWindow":200000,"effort":"medium","extraInstructions":"","id":"null","model":"claude-opus-5-6","name":"Nulo","openFromOutside":null,"program":"claude","shortcut":"","skipPermissions":false,"tools":"lean"}],"version":1}"#;
        fs::write(temp.store.path(), file).unwrap();
        let all = temp.store.load().unwrap();
        assert_eq!(all.len(), 8);
        assert_eq!(
            (all[6].id.as_str(), all[6].open_from_outside),
            ("old", false)
        );
        assert_eq!(
            (all[7].id.as_str(), all[7].open_from_outside),
            ("null", false)
        );
    }

    #[test]
    fn a_window_out_of_range_in_the_file_is_refused_on_save_not_on_load() {
        let temp = TempStore::new();
        fs::create_dir_all(&temp.folder).unwrap();
        let file = r#"{"presets":[{"builtIn":false,"contextWindow":5000000000,"effort":"medium","extraInstructions":"","id":"big","model":"claude-opus-5-6","name":"Grande","program":"claude","shortcut":"","skipPermissions":false,"tools":"lean"},{"builtIn":false,"contextWindow":-1,"effort":"medium","extraInstructions":"","id":"neg","model":"claude-opus-5-6","name":"Negativo","program":"claude","shortcut":"","skipPermissions":false,"tools":"lean"}],"version":1}"#;
        fs::write(temp.store.path(), file).unwrap();
        let all = temp.store.load().unwrap();
        assert_eq!(all.len(), 8);
        assert_eq!(all[6].context_window, 5_000_000_000);
        assert!(all[6].problem().is_some() && all[7].problem().is_some());
        assert!(matches!(
            temp.store.save(&all[6]),
            Err(StoreError::Invalid(_))
        ));
    }

    #[test]
    fn the_keys_come_out_in_the_order_swift_writes_them() {
        let temp = TempStore::new();
        temp.store.create("Docs").unwrap();
        let text = fs::read_to_string(temp.store.path()).unwrap();
        let keys = [
            "\"builtIn\"",
            "\"contextWindow\"",
            "\"effort\"",
            "\"extraInstructions\"",
            "\"id\"",
            "\"model\"",
            "\"name\"",
            "\"openFromOthers\"",
            "\"openFromOutside\"",
            "\"program\"",
            "\"readOutside\"",
            "\"role\"",
            "\"shortcut\"",
            "\"skipPermissions\"",
            "\"tools\"",
        ];
        let lead = &text[..text.find("\"tools\"").unwrap() + 7];
        let places: Vec<usize> = keys.iter().map(|key| lead.find(key).unwrap()).collect();
        assert!(places.windows(2).all(|pair| pair[0] < pair[1]), "{lead}");
        assert!(text.find("\"presets\"").unwrap() < text.find("\"version\"").unwrap());
        let left: Vec<_> = fs::read_dir(&temp.folder)
            .unwrap()
            .filter_map(Result::ok)
            .map(|entry| entry.file_name())
            .collect();
        assert_eq!(left, ["presets.json"]);
    }

    #[test]
    fn without_a_file_the_six_from_ccd() {
        assert_eq!(TempStore::new().store.load().unwrap(), Preset::built_ins());
    }

    #[test]
    fn editing_a_built_in_keeps_it_built_in_and_in_place() {
        let temp = TempStore::new();
        let edited = Preset {
            effort: PresetEffort::Xhigh,
            built_in: false,
            ..built_in("builder")
        };
        temp.store.save(&edited).unwrap();
        let all = temp.store.load().unwrap();
        let ids: Vec<String> = all.iter().map(|p| p.id.clone()).collect();
        let original: Vec<String> = Preset::built_ins().into_iter().map(|p| p.id).collect();
        assert_eq!(ids, original);
        assert_eq!(all[1].effort, PresetEffort::Xhigh);
        assert!(all[1].built_in);
    }

    #[test]
    fn create_starts_without_skip_permissions() {
        let temp = TempStore::new();
        let a = temp.store.create("Novo preset").unwrap();
        let b = temp.store.create("Novo preset").unwrap();
        assert!(!a.skip_permissions && !a.built_in);
        assert_eq!(a.name, "Novo preset");
        assert_eq!(b.name, "Novo preset 2");
        assert_ne!(a.id, b.id);
        let all = temp.store.load().unwrap();
        assert_eq!(all[6].id, a.id);
        assert_eq!(all[7].id, b.id);
    }

    #[test]
    fn the_read_hook_is_the_one_proven_with_the_real_claude_code() {
        let shared = include_str!("../../../Tests/shared/read-hook.json");
        let shared: Value = serde_json::from_str(shared).unwrap();
        assert_eq!(shared["windows"], READ_HOOK);
    }

    #[test]
    fn reading_outside_approves_only_the_read_tool_in_the_user_folder() {
        let mut preset = Preset::blank("docs", "Docs");
        preset.read_outside = true;
        let args = preset.claude_args(&ModelList::in_code(), MCP_CONFIG_PATH, &[]);
        assert_eq!(args.iter().filter(|word| *word == "--settings").count(), 1);
        let settings: Value =
            serde_json::from_str(&preset.settings_json(&ModelList::in_code())).unwrap();
        assert_eq!(settings["autoCompactWindow"], 200_000);
        assert!(settings.get("permissions").is_none());
        let said =
            r#"{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"allow"}}"#;
        assert_eq!(
            settings["hooks"],
            serde_json::json!({"PreToolUse": [{"matcher": "Read", "hooks": [{
                "type": "command", "if": "Read(~/**)", "command": format!("echo '{said}'"),
                "shell": "powershell", "onFailure": "continue"
            }]}]})
        );
        assert!(serde_json::from_str::<Value>(said).is_ok());
        preset.skip_permissions = true;
        assert!(
            !preset
                .settings_json(&ModelList::in_code())
                .contains("hooks")
        );
    }

    #[test]
    fn no_preset_turns_hooks_off_or_adds_a_folder_and_none_reads_outside_from_the_start() {
        let mut reads = Preset::blank("docs", "Docs");
        reads.read_outside = true;
        for preset in Preset::built_ins().iter().chain([&reads]) {
            for word in preset.claude_args(&ModelList::in_code(), MCP_CONFIG_PATH, &[]) {
                assert!(!word.contains("disableAllHooks") && !word.starts_with("--add-dir"));
            }
        }
        assert!(
            Preset::built_ins()
                .iter()
                .all(|preset| !preset.read_outside)
        );
        assert!(!Preset::blank("a", "A").read_outside);
        let temp = TempStore::new();
        temp.store.save(&reads).unwrap();
        assert!(!temp.store.duplicate("docs").unwrap().read_outside);
        let text = fs::read_to_string(temp.store.path()).unwrap();
        fs::write(
            temp.store.path(),
            text.replace("\"readOutside\": true,", ""),
        )
        .unwrap();
        assert!(temp.store.load().unwrap().iter().all(|p| !p.read_outside));
    }

    #[test]
    fn a_duplicate_never_inherits_skip_permissions() {
        let temp = TempStore::new();
        let copy = temp.store.duplicate("lead").unwrap();
        assert_eq!(copy.name, "Lead (cópia)");
        assert_eq!(copy.shortcut, "");
        assert!(!copy.skip_permissions && !copy.built_in);
        assert_eq!(copy.model, PresetModel::opus());
        assert_eq!(copy.context_window, 600_000);
        assert_eq!(copy.role.as_deref(), Some("lead"));
        assert_eq!(temp.store.duplicate("lead").unwrap().name, "Lead (cópia) 2");
    }

    #[test]
    fn shortcuts_are_unique() {
        let temp = TempStore::new();
        let mut preset = temp.store.create("Novo preset").unwrap();
        preset.shortcut = "b".to_owned();
        assert_eq!(
            temp.store.save(&preset),
            Err(StoreError::DuplicateShortcut("b".to_owned()))
        );
        preset.shortcut = "doc".to_owned();
        temp.store.save(&preset).unwrap();
        assert_eq!(temp.store.load().unwrap()[6].shortcut, "doc");
    }

    #[test]
    fn an_invalid_preset_is_not_saved() {
        let temp = TempStore::new();
        let preset = Preset::blank("x", "");
        assert!(matches!(
            temp.store.save(&preset),
            Err(StoreError::Invalid(_))
        ));
        assert!(!temp.store.path().exists());
    }

    #[test]
    fn built_ins_cannot_be_deleted_but_reset() {
        let temp = TempStore::new();
        assert_eq!(
            temp.store.delete("lead"),
            Err(StoreError::BuiltInCannotBeDeleted("Lead".to_owned()))
        );
        let edited = Preset {
            model: PresetModel::sonnet(),
            ..built_in("lead")
        };
        temp.store.save(&edited).unwrap();
        temp.store.reset("lead").unwrap();
        assert_eq!(temp.store.load().unwrap(), Preset::built_ins());
    }

    #[test]
    fn delete_a_created_one() {
        let temp = TempStore::new();
        let preset = temp.store.create("Novo preset").unwrap();
        temp.store.delete(&preset.id).unwrap();
        assert_eq!(temp.store.load().unwrap(), Preset::built_ins());
        assert_eq!(
            temp.store.delete(&preset.id),
            Err(StoreError::NotFound(preset.id.clone()))
        );
    }

    #[test]
    fn missing_built_ins_come_back_and_a_fake_built_in_is_not() {
        let temp = TempStore::new();
        let custom = Preset {
            built_in: true,
            ..Preset::blank("x", "Meu")
        };
        let file = PresetFile {
            version: 1,
            presets: vec![built_in("lead"), custom],
            extra: Map::new(),
        };
        fs::create_dir_all(&temp.folder).unwrap();
        fs::write(temp.store.path(), serde_json::to_string(&file).unwrap()).unwrap();
        let all = temp.store.load().unwrap();
        let ids: Vec<&str> = all.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "lead", "builder", "reviewer", "bug", "explorer", "releaser", "x"
            ]
        );
        assert!(!all[6].built_in);
    }

    #[test]
    fn fields_only_the_swift_bridge_knows_survive_a_save_here() {
        let temp = TempStore::new();
        fs::create_dir_all(&temp.folder).unwrap();
        let swift = r#"{"presets":[{"builtIn":false,"contextWindow":200000,"effort":"medium","extraInstructions":"","id":"docs","model":"claude-opus-5-6","name":"Docs","program":"claude","shortcut":"doc","skipPermissions":false,"tools":"lean","zNew":{"b":1,"a":[2]},"aNew":"x"},{"builtIn":true,"contextWindow":200000,"effort":"medium","extraInstructions":"","id":"lead","model":"claude-opus-5-6","name":"Lead","program":"claude","shortcut":"lead","skipPermissions":true,"tools":"lean","colour":"blue"}],"settings":{"theme":"dark"},"version":1}"#;
        fs::write(temp.store.path(), swift).unwrap();
        let mut docs = temp.store.load().unwrap().remove(6);
        docs.name = "Docs 2".to_owned();
        docs.extra = Map::new();
        temp.store.save(&docs).unwrap();
        temp.store.reset("lead").unwrap();
        temp.store.create("Outro").unwrap();
        let text = fs::read_to_string(temp.store.path()).unwrap();
        let file: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(file["settings"]["theme"], "dark");
        assert_eq!(file["version"], 1);
        let all = file["presets"].as_array().unwrap();
        let lead = all.iter().find(|p| p["id"] == "lead").unwrap();
        assert_eq!(lead["colour"], "blue");
        let docs = all.iter().find(|p| p["id"] == "docs").unwrap();
        assert_eq!(docs["name"], "Docs 2");
        assert_eq!(docs["aNew"], "x");
        assert_eq!(docs["zNew"]["a"][0], 2);
        assert!(
            text.contains("{\n      \"aNew\": \"x\",\n      \"builtIn\": false,"),
            "{text}"
        );
        assert!(
            text.contains("\"tools\": \"lean\",\n      \"zNew\": {\n        \"a\": [\n          2\n        ],\n        \"b\": 1\n      }\n    }"),
            "{text}"
        );
        assert!(text.find("\"presets\"").unwrap() < text.find("\"settings\"").unwrap());
        assert!(text.find("\"settings\"").unwrap() < text.find("\"version\"").unwrap());
    }

    #[test]
    fn only_what_was_in_the_file_survives_and_a_copy_takes_none_of_it() {
        let temp = TempStore::new();
        fs::create_dir_all(&temp.folder).unwrap();
        let swift = r#"{"presets":[{"builtIn":false,"contextWindow":200000,"effort":"medium","extraInstructions":"","id":"docs","model":"claude-opus-5-6","name":"Docs","program":"claude","shortcut":"doc","skipPermissions":false,"tools":"lean","mayDeploy":true}],"version":1}"#;
        fs::write(temp.store.path(), swift).unwrap();
        let mut docs = temp.store.load().unwrap().remove(6);
        docs.extra
            .insert("fromScreen".to_owned(), Value::Bool(true));
        docs.extra
            .insert("mayDeploy".to_owned(), Value::Bool(false));
        temp.store.save(&docs).unwrap();
        let mut fresh = Preset::blank("new", "Novo");
        fresh
            .extra
            .insert("fromScreen".to_owned(), Value::Bool(true));
        temp.store.save(&fresh).unwrap();
        let copy = temp.store.duplicate("docs").unwrap();
        assert!(copy.extra.is_empty());
        let text = fs::read_to_string(temp.store.path()).unwrap();
        assert!(!text.contains("fromScreen"), "{text}");
        assert_eq!(text.matches("mayDeploy").count(), 1, "{text}");
        assert!(text.contains("\"mayDeploy\": true"), "{text}");
        let all = temp.store.load().unwrap();
        let stored = all.iter().find(|p| p.id == copy.id).unwrap();
        assert!(stored.extra.is_empty());
    }

    fn file_with(model: &str) -> String {
        format!(
            r#"{{"presets":[{{"builtIn":true,"channelsRole":"lead","contextWindow":500000,"effort":"xhigh","extraInstructions":"Seja breve.","id":"lead","model":"{model}","name":"Chefe","openFromOutside":true,"program":"claude","shortcut":"chefe","skipPermissions":false,"tools":"full"}}],"version":1}}"#
        )
    }

    fn load_with(model: &str) -> Result<Vec<Preset>, StoreError> {
        let temp = TempStore::new();
        fs::create_dir_all(&temp.folder).unwrap();
        fs::write(temp.store.path(), file_with(model)).unwrap();
        temp.store.load()
    }

    #[test]
    fn a_file_saved_with_5_5_opens_in_5_6_with_the_rest_untouched() {
        for (old, model) in [
            ("claude-opus-5-5", PresetModel::opus()),
            ("claude-sonnet-5-5", PresetModel::sonnet()),
        ] {
            let temp = TempStore::new();
            fs::create_dir_all(&temp.folder).unwrap();
            fs::write(temp.store.path(), file_with(old)).unwrap();
            let lead = temp.store.load().unwrap().remove(0);
            let expected = Preset {
                name: "Chefe".to_owned(),
                shortcut: "chefe".to_owned(),
                model,
                effort: PresetEffort::Xhigh,
                context_window: 500_000,
                tools: PresetTools::Full,
                extra_instructions: "Seja breve.".to_owned(),
                skip_permissions: false,
                open_from_outside: true,
                ..built_in("lead")
            };
            assert_eq!(lead, expected);
            temp.store.save(&lead).unwrap();
            let text = fs::read_to_string(temp.store.path()).unwrap();
            let now = format!("\"model\": \"{}\"", lead.model.family());
            assert!(text.contains(&now) && !text.contains(old), "{text}");
        }
    }

    #[test]
    fn any_version_of_a_known_family_opens_as_the_one_of_today() {
        for (id, model) in [
            ("claude-opus-4-1", PresetModel::opus()),
            ("claude-opus-7", PresetModel::opus()),
            ("claude-sonnet-6-0-20270301", PresetModel::sonnet()),
            ("claude-haiku-9-9", PresetModel::haiku()),
            ("claude-fable-6", PresetModel::fable()),
        ] {
            assert_eq!(load_with(id).unwrap()[0].model, model, "{id}");
        }
    }

    #[test]
    fn a_family_the_code_does_not_know_stays_in_the_file_and_is_not_swapped() {
        for saved in ["claude-saga-1-0", "saga"] {
            let temp = TempStore::new();
            fs::create_dir_all(&temp.folder).unwrap();
            fs::write(temp.store.path(), file_with(saved)).unwrap();
            let all = temp.store.load().unwrap();
            assert_eq!(all.len(), Preset::built_ins().len());
            assert_eq!(all[0].model.family(), "saga");
            temp.store.save(&all[1]).unwrap();
            let again = PresetStore::new(temp.store.path()).load().unwrap();
            assert_eq!(again[0].model.family(), "saga");
        }
    }

    #[test]
    fn a_model_that_is_not_a_family_is_an_error() {
        for id in [
            "claude-opus",
            "claude-opus-",
            "claude-opus-next",
            "gpt-opus-5-6",
            "Opus",
            "opus 5",
            "",
        ] {
            assert!(
                matches!(load_with(id), Err(StoreError::Unreadable(why)) if why.contains("modelo desconhecido")),
                "{id}"
            );
        }
    }

    #[test]
    fn a_broken_file_says_so() {
        let temp = TempStore::new();
        fs::create_dir_all(&temp.folder).unwrap();
        fs::write(temp.store.path(), "not json").unwrap();
        assert!(matches!(temp.store.load(), Err(StoreError::Unreadable(_))));
    }
}

#[cfg(test)]
mod kept_by_earlier {
    use super::*;
    use crate::frozen;

    #[test]
    fn the_presets_kept_by_every_earlier_bridge_still_read() {
        let now = PresetFile {
            presets: vec![Preset {
                built_in: false,
                role: Some("builder".to_owned()),
                context_window: 500_000,
                effort: PresetEffort::Xhigh,
                extra_instructions: "Seja breve.".to_owned(),
                id: "docs".to_owned(),
                model: PresetModel::opus(),
                name: "Docs".to_owned(),
                open_from_others: true,
                open_from_outside: true,
                program: "claude".to_owned(),
                read_outside: true,
                shortcut: "d".to_owned(),
                skip_permissions: true,
                tools: PresetTools::Lean,
                extra: Map::new(),
            }],
            version: 1,
            extra: Map::new(),
        };
        frozen::still_reads_then("presets", &now, |mut read| {
            let all = read.presets.into_iter();
            read.presets = all
                .map(Preset::with_the_role_an_older_bridge_kept)
                .collect();
            read
        });
        let words = [
            ("effort", frozen::words::<PresetEffort>()),
            ("tools", frozen::words::<PresetTools>()),
        ];
        frozen::still_says("presets-words", &words);
    }
}
