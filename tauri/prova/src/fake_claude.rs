mod talks;

use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use talks::conversation_folder;

const HOME: &str = "KB_FAKE_CLAUDE_HOME";
const VERSION: &str = "KB_FAKE_CLAUDE_VERSION";
const ONLY_MODE: &str = "KB_FAKE_CLAUDE_ONLY_MODE";
const LIVES: &str = "KB_FAKE_CLAUDE_LIVES";
const MAY_TURN_OFF: &str = "KB_FAKE_CLAUDE_MAY_TURN_OFF";
const SHOWN_HOME: &str = "KB_FAKE_CLAUDE_SHOWN_HOME";
const FIRST_NEED: &str = "send a prompt to start";
const TAKES_A_VALUE: [&str; 11] = [
    "--name",
    "--settings",
    "--model",
    "--effort",
    "--tools",
    "--mcp-config",
    "--append-system-prompt",
    "--allowedTools",
    "--setting-sources",
    "--permission-mode",
    "--worktree",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Agent {
    id: String,
    session: String,
    name: String,
    cwd: String,
    settings: Option<String>,
    mode: String,
    pid: Option<u32>,
    state: String,
    status: String,
    waiting_for: Option<String>,
    started_at: u64,
    #[serde(default)]
    flags: Vec<String>,
    #[serde(default)]
    worktree: Option<String>,
    #[serde(default)]
    in_terminal: bool,
}

struct Refusal(String);

impl<E: std::error::Error> From<E> for Refusal {
    fn from(error: E) -> Self {
        Self(error.to_string())
    }
}

type Answer = Result<String, Refusal>;

fn refuse<T>(why: impl Into<String>) -> Result<T, Refusal> {
    Err(Refusal(why.into()))
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let Some(home) = std::env::var_os(HOME).filter(|home| !home.is_empty()) else {
        eprintln!("fake-claude: falta {HOME}; sem ela não toco em pasta nenhuma.");
        return ExitCode::from(64);
    };
    match (Fake {
        home: PathBuf::from(home),
    })
    .answer(&arguments)
    {
        Ok(said) => {
            let mut out = std::io::stdout();
            let said = out.write_all(said.as_bytes()).and_then(|()| out.flush());
            ExitCode::from(u8::from(said.is_err()))
        }
        Err(Refusal(why)) => {
            eprintln!("{why}");
            ExitCode::from(1)
        }
    }
}

struct Fake {
    home: PathBuf,
}

struct Asked {
    values: BTreeMap<String, String>,
    flags: Vec<String>,
    text: Option<String>,
}

fn asked(arguments: &[String]) -> Asked {
    let mut values = BTreeMap::new();
    let mut flags = Vec::new();
    let mut text = None;
    let mut left = arguments.iter();
    while let Some(word) = left.next() {
        if word == "--" {
            text = left.next().cloned();
            break;
        }
        if TAKES_A_VALUE.contains(&word.as_str()) {
            let value = left.next().cloned().unwrap_or_default();
            flags.extend([word.clone(), value.clone()]);
            values.insert(word.clone(), value);
        } else if !word.starts_with("--") {
            text = Some(word.clone());
        } else if word != "--bg" {
            flags.push(word.clone());
        }
    }
    Asked {
        values,
        flags,
        text,
    }
}

fn marks(text: &str) -> Vec<(&str, &str)> {
    text.split("[kb:")
        .skip(1)
        .filter_map(|rest| rest.split_once(']'))
        .map(|(mark, _)| mark.split_once(' ').unwrap_or((mark, "")))
        .collect()
}

impl Fake {
    fn answer(&self, arguments: &[String]) -> Answer {
        let words: Vec<&str> = arguments.iter().map(String::as_str).collect();
        match words.as_slice() {
            [] => self.sit(),
            ["--version"] => {
                let version = std::env::var(VERSION).unwrap_or_else(|_| "2.1.358".to_owned());
                Ok(format!("{version} (Claude Code)\n"))
            }
            ["auth", "status"] => Ok("{}\n".to_owned()),
            ["agents", "--json", ..] => self.list(),
            ["stop", id] => self.stop(id),
            ["rm", id] => self.remove(id),
            ["daemon", "stop", "--any"] if std::env::var_os(MAY_TURN_OFF).is_some() => {
                self.turn_off()
            }
            ["daemon", ..] => refuse("fake-claude: o serviço do Claude não se desliga numa prova."),
            ["--resume", session, "--bg", ..] => self.wake(session, &arguments[3..]),
            ["--resume", session, "--", text] => self.say(session, text),
            ["--works", id, text] => self.work_slowly(id, text),
            ["--lives", id] => self.live(id),
            ["--bg", ..] => self.open(&arguments[1..]),
            ["--settings", _] => self.ask_for_trust(),
            _ => refuse("fake-claude: não conheço esse comando."),
        }
    }

    fn shown(&self, folder: &str) -> String {
        let home = self.home.to_string_lossy();
        match (std::env::var(SHOWN_HOME), folder.strip_prefix(&*home)) {
            (Ok(shown), Some(rest)) => format!("{shown}{}", rest.replace('/', "\\")),
            _ => folder.to_owned(),
        }
    }

    fn line(&self, file: &Path, agent: &Agent, who: &str, text: &str) -> Result<(), Refusal> {
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let mut open = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(file)?;
        let entry = json!({
            "type": who, "sessionId": agent.session, "cwd": self.shown(&agent.cwd),
            "message": { "role": who, "content": text },
        });
        Ok(writeln!(open, "{entry}")?)
    }

    fn jobs(&self) -> PathBuf {
        self.home.join(".claude").join("jobs")
    }

    fn agents(&self) -> Vec<Agent> {
        let Ok(folders) = std::fs::read_dir(self.jobs()) else {
            return Vec::new();
        };
        let mut agents: Vec<Agent> = folders
            .flatten()
            .filter_map(|folder| std::fs::read(folder.path().join("fake.json")).ok())
            .filter_map(|text| serde_json::from_slice(&text).ok())
            .collect();
        agents.sort_by_key(|agent| agent.started_at);
        agents
    }

    fn keep(&self, agent: &Agent) -> Result<(), Refusal> {
        let folder = self.jobs().join(&agent.id);
        std::fs::create_dir_all(&folder)?;
        let half = folder.join("fake.json.half");
        std::fs::write(&half, serde_json::to_vec(agent)?)?;
        std::fs::rename(half, folder.join("fake.json"))?;
        let needs = (agent.state == "blocked" && agent.waiting_for.is_none()).then_some(FIRST_NEED);
        let mut state = json!({
            "respawnFlags": agent.flags,
            "needs": needs,
            "tempo": if agent.status == "busy" { "active" } else { "idle" },
            "inFlight": { "tasks": 0, "queued": 0, "kinds": [], "drainableMonitors": 0 },
        });
        if agent.state == "working"
            && agent.status == "idle"
            && let Some(left) = state["inFlight"].as_object_mut()
        {
            left.remove("drainableMonitors");
        }
        if let Some(path) = &agent.worktree {
            state["worktreePath"] = json!(path);
        }
        std::fs::write(folder.join("state.json"), serde_json::to_vec(&state)?)?;
        Ok(())
    }

    fn list(&self) -> Answer {
        let listed: Vec<Value> = self
            .agents()
            .into_iter()
            .map(|agent| {
                let mut entry = json!({
                    "id": agent.id, "sessionId": agent.session, "name": agent.name, "cwd": self.shown(&agent.cwd),
                    "kind": if agent.in_terminal { "interactive" } else { "background" }, "state": agent.state, "startedAt": agent.started_at,
                });
                if let Some(pid) = agent.pid {
                    entry["pid"] = json!(pid);
                    entry["status"] = json!(agent.status);
                }
                if let Some(waiting) = agent.waiting_for {
                    entry["waitingFor"] = json!(waiting);
                }
                entry
            })
            .collect();
        Ok(format!("{}\n", serde_json::to_string(&listed)?))
    }

    fn by_id(&self, id: &str) -> Result<Agent, Refusal> {
        self.agents()
            .into_iter()
            .find(|agent| agent.id == id)
            .ok_or_else(|| Refusal(format!("No job matching '{id}'")))
    }

    fn stop(&self, id: &str) -> Answer {
        let mut agent = self.by_id(id)?;
        agent.pid = None;
        agent.waiting_for = None;
        "stopped".clone_into(&mut agent.state);
        self.keep(&agent)?;
        Ok(format!("stopped {id}\n"))
    }

    fn turn_off(&self) -> Answer {
        for agent in self.agents() {
            if agent.pid.is_some() && !agent.in_terminal {
                self.stop(&agent.id)?;
            }
        }
        Ok("daemon stopped\n".to_owned())
    }

    fn remove(&self, id: &str) -> Answer {
        let agent = self.by_id(id)?;
        if let Some(path) = &agent.worktree {
            git(path, &["worktree", "remove", "--force", path])?;
        }
        std::fs::remove_dir_all(self.jobs().join(&agent.id))?;
        Ok(format!("removed {id}\n"))
    }

    fn trust(&self, folder: &str) -> PathBuf {
        let name = conversation_folder(folder).to_lowercase();
        self.home.join(".claude").join("fake-trust").join(name)
    }

    fn ask_for_trust(&self) -> Answer {
        let mark = self.trust(&here()?);
        let mut out = std::io::stdout();
        write!(
            out,
            "Do you trust the files in this folder?\r\n\r\n   1. No, exit\r\n ❯ 2. Yes, I trust this folder\r\n"
        )?;
        out.flush()?;
        std::io::stdin().read_line(&mut String::new())?;
        if let Some(folder) = mark.parent() {
            std::fs::create_dir_all(folder)?;
        }
        std::fs::write(mark, "")?;
        write!(out, "\x1b[2J\x1b[H> ")?;
        out.flush()?;
        std::io::stdin().read_line(&mut String::new())?;
        Ok(String::new())
    }

    fn open(&self, arguments: &[String]) -> Answer {
        if !self.trust(&here()?).is_file() {
            return refuse("This folder is not trusted yet. Run claude in it once.");
        }
        let asked = asked(arguments);
        let started = SystemTime::now().duration_since(UNIX_EPOCH)?;
        let id = format!(
            "{:08x}",
            (started.as_nanos() as u64 ^ u64::from(std::process::id()) << 7) & 0xffff_ffff
        );
        let worktree = match asked.values.get("--worktree") {
            Some(name) => Some(add_worktree(&here()?, name)?),
            None => None,
        };
        let agent = Agent {
            session: format!("{id}-0000-4000-8000-{:012x}", started.as_millis()),
            name: asked.values.get("--name").cloned().unwrap_or_default(),
            cwd: worktree.clone().map_or_else(here, Ok)?,
            worktree,
            in_terminal: false,
            settings: asked.values.get("--settings").cloned(),
            mode: self.mode(&asked),
            pid: Some(process_of(&id)?),
            state: "blocked".to_owned(),
            status: "idle".to_owned(),
            waiting_for: None,
            started_at: started.as_millis() as u64,
            flags: asked.flags,
            id,
        };
        self.first(agent, asked.text)
    }

    fn sit(&self) -> Answer {
        let started = SystemTime::now().duration_since(UNIX_EPOCH)?;
        let id = format!("{:08x}", started.as_nanos() as u64 & 0xffff_ffff);
        let agent = Agent {
            session: format!("{id}-0000-4000-8000-{:012x}", started.as_millis()),
            name: format!("terminal-{id}"),
            cwd: here()?,
            worktree: None,
            in_terminal: true,
            settings: None,
            mode: "manual".to_owned(),
            pid: Some(std::process::id()),
            state: "done".to_owned(),
            status: "idle".to_owned(),
            waiting_for: None,
            started_at: started.as_millis() as u64,
            flags: Vec::new(),
            id,
        };
        self.keep(&agent)?;
        let talk = self.conversation(&agent);
        for said in std::io::stdin().lines() {
            self.line(&talk, &agent, "user", &said?)?;
        }
        self.remove(&agent.id)
    }

    fn mode(&self, asked: &Asked) -> String {
        std::env::var(ONLY_MODE)
            .ok()
            .or_else(|| asked.values.get("--permission-mode").cloned())
            .or_else(|| {
                let kept = std::fs::read(self.home.join(".claude").join("settings.json")).ok()?;
                let kept: Value = serde_json::from_slice(&kept).ok()?;
                kept["permissions"]["defaultMode"]
                    .as_str()
                    .map(str::to_owned)
            })
            .unwrap_or_else(|| "manual".to_owned())
    }

    fn first(&self, mut agent: Agent, text: Option<String>) -> Answer {
        let idle = if let Some(text) = text {
            self.work(&mut agent, &text)?;
            String::new()
        } else {
            self.keep(&agent)?;
            format!(" (idle — {FIRST_NEED})")
        };
        Ok(format!(
            "backgrounded · {} · {}{idle}\n",
            agent.id, agent.name
        ))
    }

    fn conversation(&self, agent: &Agent) -> PathBuf {
        self.home
            .join(".claude")
            .join("projects")
            .join(conversation_folder(&self.shown(&agent.cwd)))
            .join(format!("{}.jsonl", agent.session))
    }

    fn wake(&self, session: &str, arguments: &[String]) -> Answer {
        let asked = asked(arguments);
        let known = self
            .agents()
            .into_iter()
            .find(|agent| agent.session == session);
        let mut agent = match known {
            Some(agent) if agent.pid.is_some() => {
                return refuse(format!("{} is still running", agent.id));
            }
            Some(agent) => agent,
            None => Agent {
                worktree: None,
                in_terminal: false,
                id: session.chars().take(8).collect(),
                session: session.to_owned(),
                name: asked.values.get("--name").cloned().unwrap_or_default(),
                cwd: here()?,
                settings: asked.values.get("--settings").cloned(),
                mode: self.mode(&asked),
                pid: None,
                state: "stopped".to_owned(),
                status: "idle".to_owned(),
                waiting_for: None,
                started_at: SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis() as u64,
                flags: asked.flags,
            },
        };
        if !self.conversation(&agent).is_file() {
            return refuse(format!("No conversation found with session ID: {session}"));
        }
        agent.pid = Some(process_of(&agent.id)?);
        "working".clone_into(&mut agent.state);
        "idle".clone_into(&mut agent.status);
        self.first(agent, asked.text)
    }

    fn say(&self, session: &str, text: &str) -> Answer {
        let Some(mut agent) = self
            .agents()
            .into_iter()
            .find(|agent| agent.session == session && agent.pid.is_some())
        else {
            return refuse(format!("No conversation found with session ID: {session}"));
        };
        if text.starts_with('/') {
            return Ok(
                "It would run as a command, so your prompt was not sent to it\r\n".to_owned(),
            );
        }
        if agent.waiting_for.is_some() {
            self.line(&self.conversation(&agent), &agent, "queue-operation", text)?;
        } else if marks(text).iter().any(|(mark, _)| *mark == "subagente") {
            "busy".clone_into(&mut agent.status);
            "working".clone_into(&mut agent.state);
            self.keep(&agent)?;
            spawn_to_last(&["--works", &agent.id, text])?;
        } else {
            let read_in_the_same_turn = agent.status == "busy";
            self.work(&mut agent, text)?;
            if read_in_the_same_turn && agent.status == "idle" {
                "working".clone_into(&mut agent.state);
                self.keep(&agent)?;
            }
        }
        Ok(format!(
            "Sent your prompt to the background session ({})\r\n",
            agent.id
        ))
    }

    fn live(&self, id: &str) -> Answer {
        let us = Some(std::process::id());
        let mut is_known = false;
        for turn in 0_u32.. {
            let is_ours = self.by_id(id).is_ok_and(|agent| agent.pid == us);
            if !is_ours && (is_known || turn > 100) {
                break;
            }
            is_known |= is_ours;
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        Ok(String::new())
    }

    fn work_slowly(&self, id: &str, text: &str) -> Answer {
        let agent = self.by_id(id)?;
        for _ in 0..100 {
            std::thread::sleep(std::time::Duration::from_millis(20));
            self.line(
                &self.conversation(&agent),
                &agent,
                "assistant",
                "a trabalhar",
            )?;
        }
        let mut agent = self.by_id(id)?;
        if agent.pid.is_some() {
            self.work(&mut agent, text)?;
        }
        Ok(String::new())
    }

    fn work(&self, agent: &mut Agent, text: &str) -> Result<(), Refusal> {
        let file = self.conversation(agent);
        let side = file.with_extension("");
        self.line(&file, agent, "user", text)?;
        agent.waiting_for = None;
        let mut said = String::from("feito");
        for (mark, value) in marks(text) {
            match mark {
                "diz" => value.clone_into(&mut said),
                "lembra" => said = remembers(&file)?,
                "subagente" => {
                    self.line(
                        &side.join("subagents").join(format!("agent-{value}.jsonl")),
                        agent,
                        "assistant",
                        "feito pelo subagente",
                    )?;
                }
                "guarda" => {
                    let (name, size) = value.split_once(' ').unwrap_or((value, "0"));
                    let folder = side.join("tool-results");
                    std::fs::create_dir_all(&folder)?;
                    std::fs::write(folder.join(name), big(name, size.parse()?))?;
                }
                "escreve" => {
                    let (name, content) = value.split_once(' ').unwrap_or((value, ""));
                    std::fs::write(Path::new(&agent.cwd).join(name), format!("{content}\n"))?;
                }
                "ocupado" => {
                    self.line(&file, agent, "assistant", "a trabalhar")?;
                    "busy".clone_into(&mut agent.status);
                    "working".clone_into(&mut agent.state);
                    return self.keep(agent);
                }
                "le" if self.may_read(agent, value)? => {
                    std::fs::read_to_string(value)?.trim().clone_into(&mut said);
                }
                "le" => {
                    agent.waiting_for = Some("permission prompt".to_owned());
                    "waiting".clone_into(&mut agent.status);
                    "blocked".clone_into(&mut agent.state);
                    return self.keep(agent);
                }
                _ => return refuse(format!("fake-claude: não conheço a marca {mark}.")),
            }
        }
        self.line(&file, agent, "assistant", &said)?;
        "idle".clone_into(&mut agent.status);
        "done".clone_into(&mut agent.state);
        self.keep(agent)
    }

    fn may_read(&self, agent: &Agent, path: &str) -> Result<bool, Refusal> {
        if Path::new(path).starts_with(&agent.cwd) {
            return Ok(true);
        }
        if !Path::new(path).starts_with(&self.home) {
            return Ok(false);
        }
        if agent.mode == "auto" {
            return Ok(true);
        }
        let Some(settings) = &agent.settings else {
            return Ok(false);
        };
        let settings: Value = serde_json::from_str(settings)?;
        let hooks = settings["hooks"]["PreToolUse"].as_array();
        for group in hooks.into_iter().flatten() {
            if group["matcher"] != "Read" {
                continue;
            }
            for hook in group["hooks"].as_array().into_iter().flatten() {
                if self.covers(hook, path) && self.allows(agent, hook, path) {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    fn covers(&self, hook: &Value, path: &str) -> bool {
        hook["if"]
            .as_str()
            .and_then(|rule| rule.strip_prefix("Read(~/")?.strip_suffix("**)"))
            .is_some_and(|inside| Path::new(path).starts_with(self.home.join(inside)))
    }

    fn allows(&self, agent: &Agent, hook: &Value, path: &str) -> bool {
        let Some(command) = hook["command"].as_str() else {
            return false;
        };
        let (shell, first) = if hook["shell"] == "powershell" {
            (
                "powershell.exe",
                &["-NoProfile", "-NonInteractive", "-Command"][..],
            )
        } else {
            ("/bin/sh", &["-c"][..])
        };
        let ran = Command::new(shell)
            .args(first)
            .arg(command)
            .current_dir(&agent.cwd)
            .env("KB_FAKE_TOOL_PATH", path)
            .stdin(Stdio::null())
            .output();
        ran.ok()
            .filter(|ran| ran.status.success())
            .and_then(|ran| serde_json::from_slice::<Value>(&ran.stdout).ok())
            .is_some_and(|said| said["hookSpecificOutput"]["permissionDecision"] == "allow")
    }
}

#[cfg(unix)]
fn spawn_to_last(arguments: &[&str]) -> Result<u32, Refusal> {
    let mut apart = Command::new(std::env::current_exe()?);
    apart
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    std::os::unix::process::CommandExt::process_group(&mut apart, 0);
    Ok(apart.spawn()?.id())
}

#[cfg(windows)]
fn spawn_to_last(arguments: &[&str]) -> Result<u32, Refusal> {
    let us = std::env::current_exe()?;
    let words: Vec<String> = arguments
        .iter()
        .map(|word| {
            let word = word.replace('"', "\\\"").replace('\'', "''");
            format!("'\"{word}\"'")
        })
        .collect();
    let line = format!(
        "(Start-Process -FilePath '{}' -ArgumentList {} -WindowStyle Hidden -PassThru).Id",
        us.display(),
        words.join(",")
    );
    let ran = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &line])
        .stdin(Stdio::null())
        .output()?;
    Ok(String::from_utf8_lossy(&ran.stdout).trim().parse()?)
}

fn process_of(id: &str) -> Result<u32, Refusal> {
    match std::env::var_os(LIVES) {
        Some(_) => spawn_to_last(&["--lives", id]),
        None => Ok(std::process::id()),
    }
}

fn git(folder: &str, arguments: &[&str]) -> Result<(), Refusal> {
    let ran = Command::new("git")
        .args(["-C", folder])
        .args(arguments)
        .output()?;
    if ran.status.success() {
        return Ok(());
    }
    refuse(String::from_utf8_lossy(&ran.stderr))
}

fn add_worktree(folder: &str, name: &str) -> Result<String, Refusal> {
    let path = format!("{folder}/.claude/worktrees/{name}");
    let branch = format!("worktree-{name}");
    git(folder, &["worktree", "add", "-q", "-b", &branch, &path])?;
    Ok(path)
}

fn here() -> Result<String, Refusal> {
    Ok(std::env::current_dir()?.to_string_lossy().into_owned())
}

fn remembers(conversation: &Path) -> Result<String, Refusal> {
    let all = std::fs::read_to_string(conversation)?;
    let word = |before: &str, line: &Value| {
        let text = line["message"]["content"].as_str()?;
        let (_, rest) = text.split_once(before)?;
        rest.split([' ', ']', '`']).next().map(str::to_owned)
    };
    let lines = all
        .lines()
        .rev()
        .filter_map(|line| serde_json::from_str(line).ok());
    let asked: Vec<Value> = lines
        .filter(|line: &Value| line["type"] == "user")
        .collect();
    let last = |before| asked.iter().find_map(|line| word(before, line));
    match (last("`cat "), last("[kb:diz ")) {
        (Some(file), Some(step)) => Ok(format!("{file} {step}")),
        _ => refuse("fake-claude: não achei na conversa o que fazia."),
    }
}

fn big(name: &str, size: usize) -> Vec<u8> {
    let mut seed = name.bytes().fold(0x9e37_79b9_u32, |seed, byte| {
        seed.wrapping_mul(31).wrapping_add(u32::from(byte))
    });
    (0..size)
        .map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed.to_le_bytes()[0]
        })
        .collect()
}
