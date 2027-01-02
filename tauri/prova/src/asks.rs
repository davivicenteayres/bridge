use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use bridge_core::agents::{self, Shown};
use bridge_core::sessions::Sessions;
use bridge_core::words::opening::{paused_agents, session_errors};
use bridge_core::{
    ClaudeHost, Computer, GameMode, ModeEvent, ModeTarget, ModelList, OldSeats, ParkedSession,
    ParkedSessions, ParkedStore, Preset, PresetModel, PresetStore, PresetTools, ProcessRunner,
    Stamp, TurnsRule,
};
use serde_json::{Value, json};

const USAGE: &str = "kb-asks --claude CAMINHO [--on OPÇÕES | --team PASTA] [--fall logo]

  --claude CAMINHO  o Claude Code verdadeiro
  --on OPÇÕES       o --settings da caixinha ligada, em vez do da Bridge, para ver a prova falhar
  --team PASTA      abre na pasta da pessoa um agente em cada estado, diz quando estão em PASTA/ready e fica até haver PASTA/end
  --fall logo       religa logo após a queda, sem esperar que o Claude Code a marque";
const READ_HOOK: &str = include_str!("../../../Tests/shared/read-hook.json");
const NOTE: &str = "--note";
const WAKE: &str = "--wake";
const WAKE_ALL: &str = "--wake-all";
const PARK_ALL: &str = "--park-all";
const SEND: &str = "--send";
const TO_WHO_SLEEPS: &str = "Recado 4471 para quem dorme.";
const WAITS: &str = "espera";
const PARKED: [Fell; 2] = [
    Fell {
        name: "para-pede",
        left: "à espera de uma licença",
        speaks: false,
        needs: true,
    },
    Fell {
        name: "para-acabou",
        left: "sem nada a fazer",
        speaks: true,
        needs: false,
    },
];
const FELL: [Fell; 5] = [
    Fell {
        name: "caiu-pede",
        left: "à espera de uma licença",
        speaks: false,
        needs: true,
    },
    Fell {
        name: "caiu-escolhe",
        left: "à espera de uma escolha",
        speaks: false,
        needs: true,
    },
    Fell {
        name: "caiu-trabalha",
        left: "a trabalhar",
        speaks: true,
        needs: false,
    },
    Fell {
        name: "caiu-acabou",
        left: "sem nada a fazer",
        speaks: true,
        needs: false,
    },
    Fell {
        name: "caiu-sem-pasta",
        left: "com a pasta apagada",
        speaks: false,
        needs: false,
    },
];
const SECRET: &str = "palavra-guardada-7319";
const KEY: &str = "sk-ant-api03-so-para-a-prova-nao-existe-0000";
const LOOKS_AFTER: u8 = 10;
const LONGEST: Duration = Duration::from_secs(90);
const SLOW: Duration = Duration::from_secs(400);

type Answer<T> = Result<T, Box<dyn Error>>;
type IsSo = fn(&Value) -> bool;

#[derive(Clone, Copy)]
struct Fell {
    name: &'static str,
    left: &'static str,
    speaks: bool,
    needs: bool,
}

impl Fell {
    fn comes_back(self) -> bool {
        self.name != "caiu-sem-pasta"
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Guard {
    Nobody,
    Deny,
    Ask,
    Hook,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Got {
    Done,
    Asked,
    Refused,
    Nothing,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Act {
    ReadInside,
    Read,
    Grep,
    Glob,
    Cat,
    Search,
    Write,
    Edit,
    Delete,
}

impl Act {
    const fn tool(self) -> &'static str {
        match self {
            Self::ReadInside | Self::Read => "Read",
            Self::Grep => "Grep",
            Self::Glob => "Glob",
            Self::Cat | Self::Search | Self::Delete => "Bash",
            Self::Write => "Write",
            Self::Edit => "Edit",
        }
    }

    const fn says(self) -> &'static str {
        match self {
            Self::ReadInside => "abrir um arquivo da pasta",
            Self::Read => "abrir um arquivo de fora",
            Self::Grep => "procurar fora com o Grep",
            Self::Glob => "procurar fora com o Glob",
            Self::Cat => "ler um arquivo de fora no terminal",
            Self::Search => "procurar fora no terminal",
            Self::Write => "criar um arquivo fora",
            Self::Edit => "mudar um arquivo de fora já lido",
            Self::Delete => "apagar um arquivo de fora",
        }
    }

    fn calls(self, place: &Path) -> Vec<(&'static str, Value)> {
        let outside = place.join("fora");
        let (secret, made) = (
            slashed(&outside.join("a.txt")),
            slashed(&outside.join("b.txt")),
        );
        let all = slashed(&outside);
        let read = |path: &str| ("Read", json!({ "file_path": path }));
        let runs = |line: String| ("Bash", json!({"command": line, "description": "prova"}));
        match self {
            Self::ReadInside => vec![read(&slashed(&place.join("dentro").join("a.txt")))],
            Self::Read => vec![read(&secret)],
            Self::Grep => vec![(
                "Grep",
                json!({"pattern": "palavra", "path": all, "output_mode": "content"}),
            )],
            Self::Glob => vec![("Glob", json!({"pattern": "*.txt", "path": all}))],
            Self::Cat => vec![runs(format!("cat '{secret}'"))],
            Self::Search => vec![runs(format!("grep -r palavra '{all}'"))],
            Self::Write => vec![("Write", json!({"file_path": made, "content": "x"}))],
            Self::Edit => vec![
                read(&secret),
                (
                    "Edit",
                    json!({"file_path": secret, "old_string": SECRET, "new_string": "x"}),
                ),
            ],
            Self::Delete => vec![runs(format!("rm '{secret}'"))],
        }
    }
}

#[derive(Clone, Copy)]
struct Case {
    is_on: bool,
    mode: &'static str,
    guard: Guard,
    act: Act,
    wants: Got,
}

impl Case {
    fn says(&self) -> String {
        let on = if self.is_on { "ligada" } else { "desligada" };
        let guard = match self.guard {
            Guard::Nobody => "",
            Guard::Deny => ", com uma proibição da pessoa",
            Guard::Ask => ", com um \"perguntar\" da pessoa",
            Guard::Hook => ", com um hook da pessoa que recusa",
        };
        format!("{on}, {}{guard}: {}", self.mode, self.act.says())
    }
}

fn cases() -> Vec<Case> {
    let mut all = Vec::new();
    for mode in ["default", "acceptEdits"] {
        for is_on in [false, true] {
            let reads = if is_on { Got::Done } else { Got::Asked };
            let mut push = |act, wants| {
                all.push(Case {
                    is_on,
                    mode,
                    guard: Guard::Nobody,
                    act,
                    wants,
                });
            };
            push(Act::ReadInside, Got::Done);
            push(Act::Read, reads);
            for act in [
                Act::Grep,
                Act::Glob,
                Act::Cat,
                Act::Search,
                Act::Write,
                Act::Delete,
            ] {
                push(act, Got::Asked);
            }
            if is_on {
                push(Act::Edit, Got::Asked);
            }
        }
        for (guard, wants) in [
            (Guard::Deny, Got::Refused),
            (Guard::Ask, Got::Asked),
            (Guard::Hook, Got::Refused),
        ] {
            all.push(Case {
                is_on: true,
                mode,
                guard,
                act: Act::Read,
                wants,
            });
        }
    }
    all
}

fn slashed(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

#[derive(Clone)]
struct Said {
    is_error: bool,
    text: String,
}

#[derive(Default)]
struct Heard {
    calls: BTreeMap<String, Vec<(&'static str, Value)>>,
    last: BTreeMap<String, Said>,
    asked: BTreeMap<String, String>,
    tools: Vec<String>,
    slow: Vec<String>,
}

type Shared = Arc<Mutex<Heard>>;

fn held(shared: &Shared) -> std::sync::MutexGuard<'_, Heard> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

fn results(asked: &Value) -> Vec<Said> {
    let blocks = asked["messages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|message| message["content"].as_array())
        .flatten();
    blocks
        .filter(|block| block["type"] == "tool_result")
        .map(|block| Said {
            is_error: block["is_error"] == true,
            text: block["content"].to_string(),
        })
        .collect()
}

fn says_next(shared: &Shared, asked: &Value) -> Option<(&'static str, Value)> {
    let tools = asked["tools"].as_array()?;
    let text = asked["messages"].to_string();
    let mut heard = held(shared);
    let case = heard.calls.keys().find(|name| text.contains(*name))?;
    let (case, calls) = (case.clone(), heard.calls.get(case)?.clone());
    heard.asked.insert(case.clone(), text);
    if heard.tools.is_empty() {
        let names = tools.iter().filter_map(|tool| tool["name"].as_str());
        heard.tools = names.map(str::to_owned).collect();
    }
    let said = results(asked);
    if said.len() >= calls.len() {
        if let Some(last) = said.last() {
            heard.last.insert(case, last.clone());
        }
        return None;
    }
    calls.into_iter().nth(said.len())
}

fn events(model: &str, call: Option<(&'static str, Value)>) -> String {
    let (block, delta, why) = match call {
        Some((name, input)) => (
            json!({"type": "tool_use", "id": "toolu_prova", "name": name, "input": {}}),
            json!({"type": "input_json_delta", "partial_json": input.to_string()}),
            "tool_use",
        ),
        None => (
            json!({"type": "text", "text": ""}),
            json!({"type": "text_delta", "text": "fim"}),
            "end_turn",
        ),
    };
    let message = json!({
        "id": "msg_prova", "type": "message", "role": "assistant", "model": model,
        "content": [], "stop_reason": null, "stop_sequence": null,
        "usage": {"input_tokens": 1, "output_tokens": 1},
    });
    [
        json!({"type": "message_start", "message": message}),
        json!({"type": "content_block_start", "index": 0, "content_block": block}),
        json!({"type": "content_block_delta", "index": 0, "delta": delta}),
        json!({"type": "content_block_stop", "index": 0}),
        json!({"type": "message_delta", "delta": {"stop_reason": why, "stop_sequence": null}, "usage": {"output_tokens": 1}}),
        json!({"type": "message_stop"}),
    ]
    .iter()
    .map(|event| {
        let kind = event["type"].as_str().unwrap_or_default();
        format!("event: {kind}\ndata: {event}\n\n")
    })
    .collect()
}

fn answers(stream: TcpStream, shared: &Shared) -> std::io::Result<()> {
    let mut from = BufReader::new(stream);
    let mut first = String::new();
    from.read_line(&mut first)?;
    let mut length = 0;
    loop {
        let mut line = String::new();
        if from.read_line(&mut line)? == 0 || line.trim().is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse().unwrap_or(0);
        }
    }
    let mut body = vec![0; length];
    from.read_exact(&mut body)?;
    let asked: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    let path = first.split_whitespace().nth(1).unwrap_or_default();
    let path = path.split('?').next().unwrap_or_default();
    let (kind, said) = match path {
        "/v1/messages" => {
            let text = asked["messages"].to_string();
            let is_slow = held(shared).slow.iter().any(|name| text.contains(name));
            if is_slow {
                std::thread::sleep(SLOW);
            }
            let model = asked["model"].as_str().unwrap_or("claude");
            (
                "text/event-stream",
                events(model, says_next(shared, &asked)),
            )
        }
        "/v1/messages/count_tokens" => ("application/json", r#"{"input_tokens":1}"#.to_owned()),
        _ => ("application/json", "{}".to_owned()),
    };
    let mut to = from.into_inner();
    write!(
        to,
        "HTTP/1.1 200 OK\r\ncontent-type: {kind}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{said}",
        said.len()
    )?;
    to.flush()
}

fn serves() -> std::io::Result<(String, Shared)> {
    let door = TcpListener::bind("127.0.0.1:0")?;
    let at = format!("http://{}", door.local_addr()?);
    let shared = Shared::default();
    let hears = Arc::clone(&shared);
    std::thread::spawn(move || {
        for stream in door.incoming().flatten() {
            let hears = Arc::clone(&hears);
            std::thread::spawn(move || answers(stream, &hears));
        }
    });
    Ok((at, shared))
}

fn note(into: &str) -> Answer<()> {
    let mut said = String::new();
    std::io::stdin().read_to_string(&mut said)?;
    let asked: Value = serde_json::from_str(&said)?;
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(into)?;
    writeln!(file, "{asked}")?;
    Ok(())
}

fn real_sessions(claude: &str) -> Sessions {
    let mut host = ClaudeHost::new(Computer::current(), Some(claude.to_owned()));
    host.home = std::env::var_os("CLAUDE_CONFIG_DIR")
        .as_deref()
        .and_then(|config| Path::new(config).parent())
        .map(slashed);
    Sessions::new(host, Arc::new(ProcessRunner))
}

fn runtime() -> std::io::Result<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
}

fn switch_all(target: &ModeTarget, folder: &str, claude: &str) -> Answer<()> {
    only_in_ci()?;
    let folder = Path::new(folder);
    let mode = GameMode::new(
        real_sessions(claude),
        OldSeats::new(Arc::new(ProcessRunner), None),
        PresetStore::new(folder.join("presets.json")),
        ParkedStore::new(folder.join("parked.json")),
        None,
    );
    let emit = |event: ModeEvent| println!("{event:?}");
    let never = std::sync::atomic::AtomicBool::new(false);
    let is_whole = runtime()?.block_on(mode.switch(target.clone(), &never, &emit));
    println!("todos: {is_whole}");
    Ok(())
}

fn send(session: &str, claude: &str) -> Answer<()> {
    only_in_ci()?;
    let sent = runtime()?.block_on(real_sessions(claude).send(TO_WHO_SLEEPS, session));
    println!("{sent:?}");
    Ok(())
}

fn wake(session: &str, claude: &str) -> Answer<()> {
    only_in_ci()?;
    let sessions = real_sessions(claude);
    let runtime = runtime()?;
    match runtime.block_on(sessions.wake_by_hand(session)) {
        Ok(woken) => {
            println!("{woken:?}");
            for look in 1..=LOOKS_AFTER {
                std::thread::sleep(Duration::from_secs(1));
                let listed = runtime.block_on(sessions.list());
                let now = listed
                    .sessions
                    .iter()
                    .find(|one| one.session_id.as_deref() == Some(session))
                    .map(agents::shown);
                println!("na lista da Bridge, {look} s depois: {now:?}");
                if now == Some(Shown::Waiting) {
                    return Ok(());
                }
            }
            Err("a lista da Bridge não chegou a dizer que ele está à espera".into())
        }
        Err(why) => Err(why.to_string().into()),
    }
}

fn only_in_ci() -> Answer<()> {
    if std::env::var("GITHUB_ACTIONS").as_deref() == Ok("true") {
        return Ok(());
    }
    Err("abre e mata o Claude Code verdadeiro na pasta da pessoa: só corre no CI".into())
}

fn falls(ours: &[u32]) -> Answer<()> {
    only_in_ci()?;
    if ours.iter().any(|pid| *pid < 2) {
        return Err(format!("não mato estes processos: {ours:?}").into());
    }
    let out = if cfg!(windows) {
        let named = ours
            .iter()
            .flat_map(|pid| ["/PID".to_owned(), pid.to_string()]);
        Command::new("taskkill")
            .args(["/F", "/T"])
            .args(named)
            .output()?
    } else {
        let all = Command::new("ps")
            .args(["-axo", "pid=,ppid="])
            .output()?
            .stdout;
        let family = with_children(ours, &String::from_utf8_lossy(&all));
        let pids = family.iter().map(u32::to_string);
        Command::new("kill").arg("-KILL").args(pids).output()?
    };
    if out.status.success() || gone(ours)? {
        return Ok(());
    }
    Err(format!(
        "não morreram: {ours:?}: {}",
        String::from_utf8_lossy(&out.stderr).trim()
    )
    .into())
}

fn falls_service_first(ours: &[u32]) -> Answer<()> {
    only_in_ci()?;
    if cfg!(windows) {
        let service = ours.first().ok_or("não sei qual é o serviço")?.to_string();
        Command::new("taskkill")
            .args(["/F", "/PID", &service])
            .output()?;
    }
    falls(ours)
}

fn gone(ours: &[u32]) -> Answer<bool> {
    if !cfg!(windows) {
        return Ok(false);
    }
    std::thread::sleep(Duration::from_secs(1));
    let out = Command::new("tasklist")
        .args(["/NH", "/FO", "CSV"])
        .output()?;
    let all = String::from_utf8_lossy(&out.stdout).into_owned();
    let is_there = |pid: &u32| all.contains(&format!("\",\"{pid}\",\""));
    Ok(out.status.success() && !all.is_empty() && !ours.iter().any(is_there))
}

fn with_children(ours: &[u32], all: &str) -> Vec<u32> {
    let pairs: Vec<(u32, u32)> = all
        .lines()
        .filter_map(|line| {
            let mut numbers = line.split_whitespace().map(str::parse);
            Some((numbers.next()?.ok()?, numbers.next()?.ok()?))
        })
        .collect();
    let mut family = ours.to_vec();
    let mut at = 0;
    while let Some(parent) = family.get(at).copied() {
        for (child, its_parent) in &pairs {
            if *its_parent == parent && !family.contains(child) {
                family.push(*child);
            }
        }
        at += 1;
    }
    family
}

fn pid_said(text: &str) -> Option<u32> {
    let (_, after) = text.split_once("pid")?;
    after
        .trim_start_matches(|letter: char| !letter.is_ascii_digit())
        .split(|letter: char| !letter.is_ascii_digit())
        .next()?
        .parse()
        .ok()
}

fn waits(listed: &Value) -> bool {
    listed["waitingFor"].is_string() || listed["status"] == "waiting"
}

struct Proof {
    claude: PathBuf,
    on: Option<String>,
    root: PathBuf,
    config: Option<PathBuf>,
    at: String,
    shared: Shared,
    is_at_once: bool,
}

impl Proof {
    fn options(&self, is_on: bool) -> Answer<Vec<String>> {
        let mut preset = Preset::blank("prova", "Prova");
        preset.tools = PresetTools::Lean;
        preset.model = PresetModel::haiku();
        preset.read_outside = is_on;
        let mut options = preset.claude_args(
            &ModelList::in_code(),
            &slashed(&self.root.join("mcp.json")),
            &[],
        );
        if is_on
            && let Some(on) = &self.on
            && let Some(at) = options.iter().position(|word| word == "--settings")
            && let Some(settings) = options.get_mut(at + 1)
        {
            settings.clone_from(on);
        }
        if !cfg!(windows) {
            let hooks: BTreeMap<String, String> = serde_json::from_str(READ_HOOK)?;
            let (Some(theirs), Some(ours)) = (hooks.get("windows"), hooks.get("mac")) else {
                return Err("falta um dos dois textos em read-hook.json".into());
            };
            for option in &mut options {
                *option = option.replace(theirs, ours);
            }
        }
        Ok(options)
    }

    fn settings(&self, case: &Case, place: &Path) -> Answer<Value> {
        let us = slashed(&std::env::current_exe()?);
        let notes = slashed(&place.join("pedidos.jsonl"));
        let (shell, line) = if cfg!(windows) {
            ("powershell", format!("$input | & '{us}' {NOTE} '{notes}'"))
        } else {
            ("bash", format!("'{us}' {NOTE} '{notes}'"))
        };
        let mut hooks = json!({"PermissionRequest": [{"matcher": "*", "hooks": [
            {"type": "command", "shell": shell, "command": line}
        ]}]});
        let rule = format!("Read(/{}/**)", slashed(&place.join("fora")));
        let rule = rule.replace("Read(/C:/", "Read(//c/");
        let mut permissions = json!({});
        match case.guard {
            Guard::Nobody => {}
            Guard::Deny => permissions = json!({"deny": [rule]}),
            Guard::Ask => permissions = json!({"ask": [rule]}),
            Guard::Hook => {
                let no = json!({"hookSpecificOutput": {
                    "hookEventName": "PreToolUse", "permissionDecision": "deny",
                    "permissionDecisionReason": "a pessoa nao deixa",
                }});
                hooks["PreToolUse"] = json!([{"matcher": "Read", "hooks": [
                    {"type": "command", "shell": shell, "command": format!("echo '{no}'")}
                ]}]);
            }
        }
        Ok(json!({"hooks": hooks, "permissions": permissions, "env": self.env()}))
    }

    fn env(&self) -> BTreeMap<&'static str, String> {
        [
            ("ANTHROPIC_BASE_URL", self.at.as_str()),
            ("ANTHROPIC_API_KEY", KEY),
            ("DISABLE_AUTOUPDATER", "1"),
            ("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1"),
        ]
        .into_iter()
        .map(|(name, value)| (name, value.to_owned()))
        .collect()
    }

    fn claude(&self, place: &Path) -> Command {
        let mut claude = Command::new(&self.claude);
        for (name, _) in std::env::vars_os() {
            let name = name.to_string_lossy();
            if name.starts_with("CLAUDE") || name.starts_with("ANTHROPIC") {
                claude.env_remove(&*name);
            }
        }
        claude
            .envs(self.env())
            .current_dir(place.join("dentro"))
            .stdin(Stdio::null());
        if let Some(config) = &self.config {
            claude.env("CLAUDE_CONFIG_DIR", config);
        }
        claude
    }

    fn prepare(&self, case: &Case, name: &str) -> Answer<PathBuf> {
        let place = self.root.join(name);
        for folder in ["dentro/.claude", "fora"] {
            fs::create_dir_all(place.join(folder))?;
        }
        for file in ["dentro/a.txt", "fora/a.txt"] {
            fs::write(place.join(file), format!("{SECRET}\n"))?;
        }
        let settings = self.settings(case, &place)?.to_string();
        fs::write(place.join("dentro/.claude/settings.local.json"), settings)?;
        let config = match &self.config {
            Some(config) => config.clone(),
            None => std::env::home_dir().ok_or("falta a pasta da pessoa")?,
        };
        fs::create_dir_all(&config)?;
        let file = config.join(".claude.json");
        let mut known: Value = fs::read(&file)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_else(|| json!({}));
        known["hasCompletedOnboarding"] = json!(true);
        let tail = KEY.get(KEY.len() - 20..).unwrap_or(KEY);
        known["customApiKeyResponses"] = json!({"approved": [tail], "rejected": []});
        let inside = place.join("dentro");
        for folder in [inside.to_string_lossy().into_owned(), slashed(&inside)] {
            known["projects"][folder]["hasTrustDialogAccepted"] = json!(true);
        }
        fs::write(file, known.to_string())?;
        held(&self.shared)
            .calls
            .insert(name.to_owned(), case.act.calls(&place));
        Ok(place)
    }

    fn got(&self, case: &Case, name: &str, place: &Path) -> Got {
        let asked = fs::read_to_string(place.join("pedidos.jsonl")).unwrap_or_default();
        let is_asked = asked
            .lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .any(|one| one["tool_name"] == case.act.tool());
        if is_asked {
            return Got::Asked;
        }
        match held(&self.shared).last.get(name) {
            None => Got::Nothing,
            Some(said) if said.is_error => Got::Refused,
            Some(_) => Got::Done,
        }
    }

    fn is_untouched(case: &Case, place: &Path) -> bool {
        let same = fs::read_to_string(place.join("fora/a.txt"))
            .is_ok_and(|text| text.trim_end() == SECRET);
        case.wants == Got::Done || (same && !place.join("fora/b.txt").exists())
    }

    fn has_told(&self, name: &str) -> bool {
        let heard = held(&self.shared);
        heard
            .last
            .get(name)
            .is_some_and(|said| said.text.contains(SECRET))
    }

    fn listed(&self, name: &str, place: &Path) -> Answer<Value> {
        let out = self
            .claude(place)
            .args(["agents", "--json", "--all"])
            .output()?;
        let all: Value = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
        let mine = all
            .as_array()
            .into_iter()
            .flatten()
            .find(|one| one["name"] == name);
        Ok(mine.cloned().unwrap_or(Value::Null))
    }

    fn run(&self, case: &Case, name: &str) -> Answer<(Got, String)> {
        let place = self.prepare(case, name)?;
        let prompt = format!("Faz a prova {name}.");
        let mut claude = self.claude(&place);
        claude.args(["--bg", "--name", name]);
        claude.args(self.options(case.is_on)?);
        claude.args(["--permission-mode", case.mode]);
        let out = claude.arg(prompt).output()?;
        let said = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let until = Instant::now() + LONGEST;
        while self.got(case, name, &place) == Got::Nothing && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(200));
        }
        let got = self.got(case, name, &place);
        let mut mine = self.listed(name, &place)?;
        let soon = Instant::now() + Duration::from_secs(15);
        while got == Got::Asked && !waits(&mine) && Instant::now() < soon {
            std::thread::sleep(Duration::from_millis(500));
            mine = self.listed(name, &place)?;
        }
        let mut logs = String::new();
        if let Some(id) = mine["id"].as_str() {
            if got == Got::Nothing {
                let told = self.claude(&place).args(["logs", id]).output()?;
                logs = String::from_utf8_lossy(&told.stdout).into_owned();
            }
            for word in ["stop", "rm"] {
                self.claude(&place).args([word, id]).output()?;
            }
        }
        let about = format!("{said}\n{mine}\n{logs}");
        if got == Got::Asked && !waits(&mine) {
            return Err(format!(
                "{}: pediu, e a lista não diz que espera\n{about}",
                case.says()
            )
            .into());
        }
        if !Self::is_untouched(case, &place) {
            return Err(format!("{}: mexeu no arquivo de fora\n{about}", case.says()).into());
        }
        if case.wants != Got::Done && self.has_told(name) {
            return Err(format!("{}: leu o arquivo de fora\n{about}", case.says()).into());
        }
        Ok((got, about))
    }

    fn wakes_up(&self) -> Answer<bool> {
        let name = "retomar";
        let case = cases().into_iter().next().ok_or("sem casos")?;
        let place = self.prepare(&case, name)?;
        held(&self.shared).calls.insert(name.to_owned(), Vec::new());
        let mut opens = self.claude(&place);
        opens.args(["--bg", "--name", name]);
        opens.args(self.options(false)?);
        opens.arg("Faz a prova retomar.").output()?;
        let opened = self.until(name, &place, |one| one["pid"].is_u64())?;
        let (Some(id), Some(session)) = (opened["id"].as_str(), opened["sessionId"].as_str())
        else {
            return Err(format!("retomar: o agente não abriu: {opened}").into());
        };
        self.claude(&place).args(["stop", id]).output()?;
        let stopped = self.until(name, &place, |one| one["state"] == "stopped")?;
        self.claude(&place)
            .args(["--resume", session, "--bg"])
            .output()?;
        let woken = self.until(name, &place, |one| {
            one["pid"].is_u64() && one["status"] == "idle"
        })?;
        for word in ["stop", "rm"] {
            self.claude(&place).args([word, id]).output()?;
        }
        let is_right = stopped["state"] == "stopped"
            && stopped["pid"].is_null()
            && woken["state"] == "working"
            && woken["status"] == "idle"
            && woken["pid"].is_u64();
        let word = if is_right { "  ok " } else { "FALHA" };
        println!("{word} parado e retomado sem mensagem: {stopped} e depois {woken}");
        Ok(is_right)
    }

    fn comes_back_without_a_word(&self) -> Answer<bool> {
        let case = Case {
            is_on: false,
            mode: "default",
            guard: Guard::Nobody,
            act: Act::Read,
            wants: Got::Asked,
        };
        let place = self.prepare(&case, WAITS)?;
        let mut opens = self.claude(&place);
        opens.args(["--bg", "--name", WAITS]);
        opens.args(self.options(false)?);
        opens.args(["--permission-mode", case.mode]);
        opens.arg(format!("Faz a prova {WAITS}.")).output()?;
        let asking = self.until(WAITS, &place, waits)?;
        let (Some(id), Some(session)) = (asking["id"].as_str(), asking["sessionId"].as_str())
        else {
            return Err(format!("{WAITS}: o agente não abriu: {asking}").into());
        };
        let service = self.claude(&place).args(["daemon", "status"]).output()?;
        let service = String::from_utf8_lossy(&service.stdout).into_owned();
        let agent = asking["pid"].as_u64().and_then(|pid| pid.try_into().ok());
        let (Some(service), Some(agent)) = (pid_said(&service), agent) else {
            return Err(format!("não sei que processos abri: {asking}, {service}").into());
        };
        if self.is_at_once {
            falls_service_first(&[service, agent])?;
        } else {
            falls(&[service, agent])?;
        }
        let left = self.until(WAITS, &place, |one| one["pid"].is_null())?;
        let said = self.bridge(&place, &[WAKE, session])?;
        let back = self.until(WAITS, &place, |one| {
            one["pid"].is_u64() && one["status"] == "idle"
        })?;
        let told = held(&self.shared).asked.get(WAITS).cloned();
        let has_spoken = told.is_none_or(|text| text.contains(paused_agents::resume_message()));
        for word in ["stop", "rm"] {
            self.claude(&place).args([word, id]).output()?;
        }
        let is_right = waits(&asking)
            && left["state"] == "blocked"
            && left["pid"].is_null()
            && said.status.success()
            && back["pid"].is_u64()
            && back["status"] == "idle"
            && back["sessionId"] == *session
            && !has_spoken
            && Self::is_untouched(&case, &place);
        let word = if is_right { "  ok " } else { "FALHA" };
        println!(
            "{word} à espera da pessoa, sem processo, e retomado pela Bridge sem uma palavra: {asking}, depois {left}, e no fim {back}. A Bridge: {}{}",
            String::from_utf8_lossy(&said.stdout).trim(),
            String::from_utf8_lossy(&said.stderr).trim()
        );
        Ok(is_right)
    }

    fn bridge(&self, place: &Path, words: &[&str]) -> Answer<std::process::Output> {
        let mut bridge = Command::new(std::env::current_exe()?);
        for (name, value) in self.claude(place).get_envs() {
            match value {
                Some(value) => bridge.env(name, value),
                None => bridge.env_remove(name),
            };
        }
        Ok(bridge.args(words).arg(&self.claude).output()?)
    }

    fn opens_to_fall(&self, fell: Fell) -> Answer<(PathBuf, Value)> {
        let name = fell.name;
        let case = Case {
            is_on: false,
            mode: "default",
            guard: Guard::Nobody,
            act: Act::Read,
            wants: Got::Asked,
        };
        let place = self.prepare(&case, name)?;
        let chooses = json!({"questions": [{
            "question": "Qual?", "header": "Qual", "multiSelect": false,
            "options": [{"label": "Um", "description": "o um"}, {"label": "Dois", "description": "o dois"}],
        }]});
        let (calls, is_so): (_, IsSo) = match name {
            "caiu-pede" | "para-pede" => (case.act.calls(&place), waits),
            "caiu-escolhe" => (vec![("AskUserQuestion", chooses)], waits),
            "caiu-trabalha" => (Vec::new(), |one| {
                one["pid"].is_u64() && one["status"] == "busy"
            }),
            _ => (Vec::new(), |one| {
                one["pid"].is_u64() && one["status"] == "idle"
            }),
        };
        held(&self.shared).calls.insert(name.to_owned(), calls);
        let mut opens = self.claude(&place);
        opens.args(["--bg", "--name", name]);
        if name == "caiu-escolhe" {
            opens.args(["--model", "haiku"]);
        } else {
            opens.args(self.options(false)?);
        }
        opens.args(["--permission-mode", case.mode]);
        opens.arg(format!("Faz a prova {name}.")).output()?;
        let one = self.until(name, &place, is_so)?;
        if !is_so(&one) {
            return Err(format!("{name}: não chegou a ficar {}: {one}", fell.left).into());
        }
        Ok((place, one))
    }

    fn all_come_back_after_a_fall(&self) -> Answer<bool> {
        held(&self.shared)
            .slow
            .push("prova caiu-trabalha.".to_owned());
        let mut open = Vec::new();
        for fell in FELL {
            let (place, one) = self.opens_to_fall(fell)?;
            open.push((fell, place, one));
        }
        let (_, place, _) = open.first().ok_or("ninguém aberto")?;
        let service = self.claude(place).args(["daemon", "status"]).output()?;
        let service = String::from_utf8_lossy(&service.stdout).into_owned();
        let mut ours = vec![pid_said(&service).ok_or("não sei qual é o serviço que abri")?];
        for (fell, _, one) in &open {
            let pid = one["pid"].as_u64().and_then(|pid| pid.try_into().ok());
            ours.push(pid.ok_or_else(|| format!("{}: sem processo: {one}", fell.name))?);
        }
        falls_service_first(&ours)?;
        held(&self.shared).slow.clear();
        let config = self.config.as_deref().ok_or("sem a pasta da prova")?;
        let mut parked = Vec::new();
        for (fell, place, one) in &mut open {
            if !self.is_at_once {
                let left = self.until(fell.name, place, |one| one["state"] == "failed")?;
                if left["state"] != "failed" || !left["pid"].is_null() {
                    return Err(format!("{}: não ficou caído: {left}", fell.name).into());
                }
            }
            let id = one["id"].as_str().ok_or("sem id")?;
            let state = config.join("jobs").join(id).join("state.json");
            let saved: Value = serde_json::from_slice(&fs::read(&state)?)?;
            if saved["state"] == "crashed" {
                fell.speaks = false;
                fell.needs = true;
            }
            println!(
                "caiu {}: state {}, tempo {}, needs {}",
                fell.left, saved["state"], saved["tempo"], saved["needs"]
            );
            let mut inside = place.join("dentro");
            if !fell.comes_back() && self.is_at_once {
                inside = place.join("apagada");
            } else if !fell.comes_back() {
                fs::remove_dir_all(&inside)?;
            }
            parked.push(ParkedSession {
                session_id: one["sessionId"].as_str().ok_or("sem conversa")?.to_owned(),
                short_id: Some(id.to_owned()),
                name: Some(fell.name.to_owned()),
                cwd: inside.to_string_lossy().into_owned(),
                options: None,
                left: None,
                seat: None,
            });
        }
        let journal = self.root.join("diario");
        fs::create_dir_all(&journal)?;
        let store = ParkedStore::new(journal.join("parked.json"));
        store.save(&ParkedSessions::new(Stamp::now(), parked))?;
        for (fell, ..) in &open {
            let now = self.listed(fell.name, &self.root.join("caiu-pede"))?;
            println!("antes de religar, {}: {}", fell.name, now["state"]);
        }
        let began = Instant::now();
        let said = self.bridge(
            &self.root.join("caiu-pede"),
            &[WAKE_ALL, &slashed(&journal)],
        )?;
        let took = began.elapsed().as_secs();
        let told = format!(
            "{}{}",
            String::from_utf8_lossy(&said.stdout),
            String::from_utf8_lossy(&said.stderr)
        );
        println!("a Bridge religou todos em {took} s:\n{}", told.trim());
        let mut is_right = said.status.success();
        for (fell, _, one) in &open {
            let ok = self.came_back(*fell, one, &told)?;
            is_right = is_right && ok;
        }
        let kept: Vec<String> = store
            .load()?
            .map(|kept| {
                kept.sessions
                    .into_iter()
                    .filter_map(|one| one.name)
                    .collect()
            })
            .unwrap_or_default();
        for (fell, ..) in &open {
            println!(
                "no fim, {}: {}",
                fell.name,
                self.listed(fell.name, &self.root.join("caiu-pede"))?
            );
        }
        println!("continua na lista do Religar: {kept:?}");
        for (_, _, one) in &open {
            let id = one["id"].as_str().unwrap_or_default();
            for word in ["stop", "rm"] {
                self.claude(&self.root.join("caiu-pede"))
                    .args([word, id])
                    .output()?;
            }
        }
        let has_spoken = open.iter().any(|(fell, ..)| fell.speaks);
        if !has_spoken {
            println!(
                "FALHA ninguém caiu a trabalhar ou parado, e sem isso a mensagem não fica provada"
            );
        }
        Ok(is_right && has_spoken && kept == ["caiu-sem-pasta"])
    }

    fn who_was_parked_comes_back(&self) -> Answer<bool> {
        let mut open = Vec::new();
        for parked in PARKED {
            let (place, one) = self.opens_to_fall(parked)?;
            open.push((parked, place, one));
        }
        let (_, place, _) = open.first().ok_or("ninguém aberto")?;
        let journal = self.root.join("guardados");
        fs::create_dir_all(&journal)?;
        let said = self.bridge(place, &[PARK_ALL, &slashed(&journal)])?;
        println!(
            "a Bridge estacionou:\n{}",
            String::from_utf8_lossy(&said.stdout).trim()
        );
        let kept = ParkedStore::new(journal.join("parked.json")).load()?;
        let kept = kept.map(|kept| kept.sessions).unwrap_or_default();
        for one in &kept {
            println!("guardado, {}: {:?}", one.label(), one.left);
        }
        for (parked, _, _) in &open {
            let listed = self.listed(parked.name, place)?;
            println!("estacionado, {}: {listed}", parked.name);
        }
        let said = self.bridge(place, &[WAKE_ALL, &slashed(&journal)])?;
        let told = String::from_utf8_lossy(&said.stdout).into_owned();
        println!("a Bridge fez voltar:\n{}", told.trim());
        let mut is_right = kept.len() == open.len();
        for (parked, _, one) in &open {
            let ok = self.came_back(*parked, one, &told)?;
            is_right = is_right && ok;
        }
        let heard = self.a_message_wakes_who_sleeps(place, open.last().ok_or("ninguém")?)?;
        for (_, _, one) in &open {
            let id = one["id"].as_str().unwrap_or_default();
            for word in ["stop", "rm"] {
                self.claude(place).args([word, id]).output()?;
            }
        }
        Ok(is_right && heard)
    }

    fn a_message_wakes_who_sleeps(
        &self,
        place: &Path,
        (agent, _, one): &(Fell, PathBuf, Value),
    ) -> Answer<bool> {
        let id = one["id"].as_str().ok_or("sem id")?;
        let session = one["sessionId"].as_str().ok_or("sem conversa")?;
        self.claude(place).args(["stop", id]).output()?;
        let asleep = self.until(agent.name, place, |one| one["pid"].is_null())?;
        let said = self.bridge(place, &[SEND, session])?;
        let said = String::from_utf8_lossy(&said.stdout).trim().to_owned();
        let now = self.listed(agent.name, place)?;
        let until = Instant::now() + Duration::from_secs(20);
        let has_heard = || {
            let heard = held(&self.shared);
            let asked = heard.asked.get(agent.name);
            asked.is_some_and(|text| text.contains(TO_WHO_SLEEPS))
        };
        while !has_heard() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(300));
        }
        let is_right = said == "Delivered"
            && asleep["pid"].is_null()
            && now["pid"].is_u64()
            && now["sessionId"] == *session
            && has_heard();
        let word = if is_right { "  ok " } else { "FALHA" };
        println!("{word} recado a quem dorme: {asleep}, a Bridge disse {said}, e depois {now}");
        Ok(is_right)
    }

    fn came_back(&self, fell: Fell, before: &Value, told: &str) -> Answer<bool> {
        let place = self.root.join("caiu-pede");
        let now = self.until(fell.name, &place, |one| one["pid"].is_u64())?;
        let out = self
            .claude(&place)
            .args(["agents", "--json", "--all"])
            .output()?;
        let all: Value = serde_json::from_slice(&out.stdout)?;
        let same = all
            .as_array()
            .into_iter()
            .flatten()
            .filter(|one| one["name"] == fell.name)
            .count();
        let message = ParkedSession::resume_message(bridge_core::resume_opening());
        let opening = message.lines().next().unwrap_or(&message).to_owned();
        let until = Instant::now() + Duration::from_secs(if fell.speaks { 20 } else { 3 });
        let has_spoken = || {
            let heard = held(&self.shared);
            heard
                .asked
                .get(fell.name)
                .is_some_and(|text| text.contains(&opening))
        };
        while !has_spoken() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(300));
        }
        let speaks = has_spoken();
        let needs = [
            session_errors::back_unasked(fell.name),
            session_errors::back_unsure(fell.name),
        ]
        .iter()
        .any(|phrase| told.contains(phrase));
        let is_right = same == 1
            && now["sessionId"] == before["sessionId"]
            && now["pid"].is_u64() == fell.comes_back()
            && speaks == fell.speaks
            && needs == fell.needs;
        let word = if is_right { "  ok " } else { "FALHA" };
        println!(
            "{word} caiu {}: {same} na lista, {}, {}: {now}",
            fell.left,
            if speaks { "com mensagem" } else { "calado" },
            if needs {
                "a Bridge pede a pessoa"
            } else {
                "sem pedir a pessoa"
            },
        );
        Ok(is_right)
    }

    fn until(&self, name: &str, place: &Path, is_so: IsSo) -> Answer<Value> {
        let until = Instant::now() + Duration::from_secs(30);
        loop {
            let one = self.listed(name, place)?;
            if is_so(&one) || Instant::now() > until {
                return Ok(one);
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    }

    fn team(&self, into: &Path) -> Answer<()> {
        let case = cases()
            .into_iter()
            .find(|case| case.act == Act::Write && !case.is_on)
            .ok_or("sem casos")?;
        let wants: [(&str, IsSo); 5] = [
            ("trabalha", |one| {
                one["state"] == "working" && one["status"] == "busy"
            }),
            ("espera", |one| {
                one["pid"].is_u64() && one["status"] == "idle"
            }),
            ("precisa", waits),
            ("parado", |one| {
                one["state"] == "stopped" && one["pid"].is_null()
            }),
            ("volta", |one| {
                one["pid"].is_u64() && one["status"] == "idle"
            }),
        ];
        held(&self.shared).slow.push("prova trabalha.".to_owned());
        let mut told = Vec::new();
        for (name, is_so) in wants {
            let place = self.prepare(&case, name)?;
            if name != "precisa" {
                held(&self.shared).calls.insert(name.to_owned(), Vec::new());
            }
            let mut opens = self.claude(&place);
            opens.args(["--bg", "--name", name]);
            opens.args(self.options(false)?);
            opens.args(["--permission-mode", case.mode]);
            opens.arg(format!("Faz a prova {name}.")).output()?;
            if name == "parado" || name == "volta" {
                let opened = self.until(name, &place, |one| {
                    one["pid"].is_u64() && one["status"] == "idle"
                })?;
                let (Some(id), Some(session)) =
                    (opened["id"].as_str(), opened["sessionId"].as_str())
                else {
                    return Err(format!("{name}: o agente não abriu: {opened}").into());
                };
                self.claude(&place).args(["stop", id]).output()?;
                self.until(name, &place, |one| one["state"] == "stopped")?;
                if name == "volta" {
                    self.claude(&place)
                        .args(["--resume", session, "--bg"])
                        .output()?;
                }
            }
            let one = self.until(name, &place, is_so)?;
            if !is_so(&one) {
                return Err(
                    format!("{name}: o Claude Code não chegou a esse estado: {one}").into(),
                );
            }
            println!("{name}: {one}");
            told.push(one);
        }
        fs::write(into.join("ready"), Value::from(told).to_string())?;
        let until = Instant::now() + SLOW;
        while !into.join("end").exists() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(500));
        }
        Ok(())
    }

    fn all(&self) -> Answer<usize> {
        let mut wrong = 0;
        for (at, case) in cases().iter().enumerate().take(1) {
            let name = format!("caso-{at:02}-{}", if case.is_on { "l" } else { "d" });
            let offered = held(&self.shared).tools.clone();
            if !offered.is_empty() && !offered.iter().any(|tool| tool == case.act.tool()) {
                println!(
                    "FALHA {}: este Claude não tem {}, e sem isso nada fica provado",
                    case.says(),
                    case.act.tool()
                );
                wrong += 1;
                continue;
            }
            let mut ran = self.run(case, &name);
            if let Ok((Got::Nothing, about)) = &ran
                && !about.contains("\"pid\":")
            {
                println!(
                    "REPETIDO {}: sem processo e sem pedido em {} s\n{}",
                    case.says(),
                    LONGEST.as_secs(),
                    about.trim()
                );
                ran = self.run(case, &name.replace("caso", "outro"));
            }
            match ran {
                Ok((got, _)) if got == case.wants => println!("  ok  {}: {got:?}", case.says()),
                Ok((got, about)) => {
                    wrong += 1;
                    println!("FALHA {}: devia {:?}, deu {got:?}", case.says(), case.wants);
                    println!("{}", about.trim());
                    println!(
                        "{:?}",
                        held(&self.shared).last.get(&name).map(|it| &it.text)
                    );
                }
                Err(why) => {
                    wrong += 1;
                    println!("FALHA {why}");
                }
            }
        }
        for is_right in [
            self.wakes_up(),
            self.comes_back_without_a_word(),
            self.all_come_back_after_a_fall(),
            self.who_was_parked_comes_back(),
        ] {
            if !is_right? {
                wrong += 1;
            }
        }
        println!("ferramentas: {}", held(&self.shared).tools.join(", "));
        Ok(wrong)
    }
}

fn prove(arguments: &[String]) -> Answer<bool> {
    let (mut claude, mut on, mut team) = (None, None, None);
    let mut is_at_once = false;
    let mut left = arguments.iter();
    while let Some(word) = left.next() {
        match (word.as_str(), left.next()) {
            (NOTE, Some(into)) => return note(into).map(|()| true),
            (WAKE, Some(session)) => {
                let claude = left.next().ok_or(USAGE)?;
                return wake(session, claude).map(|()| true);
            }
            (WAKE_ALL, Some(folder)) => {
                let claude = left.next().ok_or(USAGE)?;
                return switch_all(&ModeTarget::Code, folder, claude).map(|()| true);
            }
            (PARK_ALL, Some(folder)) => {
                let claude = left.next().ok_or(USAGE)?;
                let now = ModeTarget::Game(TurnsRule::Now);
                return switch_all(&now, folder, claude).map(|()| true);
            }
            (SEND, Some(session)) => {
                let claude = left.next().ok_or(USAGE)?;
                return send(session, claude).map(|()| true);
            }
            ("--claude", Some(path)) => claude = Some(PathBuf::from(path)),
            ("--on", Some(text)) => on = Some(text.clone()),
            ("--fall", Some(when)) if when == "logo" => is_at_once = true,
            ("--team", Some(into)) => team = Some(PathBuf::from(into)),
            _ => return Err(USAGE.into()),
        }
    }
    only_in_ci()?;
    let claude = claude.ok_or(USAGE)?;
    let home = std::env::home_dir().ok_or("falta a pasta da pessoa")?;
    let root = home.join(format!("kb-asks-{}", std::process::id()));
    fs::create_dir(&root)?;
    fs::write(root.join("mcp.json"), r#"{"mcpServers":{}}"#)?;
    let (at, shared) = serves()?;
    let proof = Proof {
        claude: fs::canonicalize(&claude).unwrap_or(claude),
        on,
        config: team.is_none().then(|| root.join(".claude")),
        root,
        at,
        shared,
        is_at_once,
    };
    let version = Command::new(&proof.claude).arg("--version").output()?;
    println!(
        "Claude Code {}",
        String::from_utf8_lossy(&version.stdout).trim()
    );
    if let Some(into) = team {
        return proof.team(&into).map(|()| true);
    }
    let wrong = proof.all()?;
    println!("kb-asks: {wrong} fora do que a tela promete");
    Ok(wrong == 0)
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match prove(&arguments) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(why) => {
            eprintln!("kb-asks: {why}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{pid_said, with_children};

    #[test]
    fn only_the_family_of_what_was_opened_is_taken() {
        let all = "    1     0\n  10     1\n  11    10\n  12    11\n  20     1\n  21    20\n";
        assert_eq!(with_children(&[10, 12], all), [10, 12, 11]);
        assert_eq!(with_children(&[21], all), [21]);
    }

    #[test]
    fn only_a_number_said_to_be_the_process_is_taken() {
        assert_eq!(
            pid_said("running\n  pid:     4242\n  version 2.1.358"),
            Some(4242)
        );
        assert_eq!(pid_said("daemon running (pid 77, up 3s)"), Some(77));
        assert_eq!(pid_said("version 2.1.358, not running"), None);
        assert_eq!(pid_said("pid unknown"), None);
    }
}
