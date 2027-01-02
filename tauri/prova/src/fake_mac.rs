mod talks;

use std::error::Error;
use std::fs;
use std::io::{BufRead as _, BufReader, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

const CLAUDE_HOME: &str = "KB_FAKE_CLAUDE_HOME";
const PIPE: &str = r"\\.\pipe\kiwibridge-elo";
const TRIES_EVERY: Duration = Duration::from_millis(500);
const ACTIONS: [&str; 16] = [
    "mac.status",
    "mac.sessions",
    "mac.presets",
    "mac.settings",
    "mac.stuck",
    "elo.challenge",
    "elo.ping",
    "elo.computer",
    "session.start",
    "session.stop",
    "session.message",
    "mac.park",
    "mac.resume",
    "crossing.toWindows",
    "crossing.toMac",
    "crossing.toWindowsBatch",
];
const USAGE: &str = "fake-mac --data PASTA --claude CAMINHO --folder PASTA

  --data PASTA      onde ficam os agentes do Mac imitado e o que lhe pediram
  --claude CAMINHO  o claude imitado do Windows, para trazer e levar
  --folder PASTA    a pasta do Windows onde abre um agente que vem do Mac";

type Answer<T> = Result<T, Box<dyn Error>>;

struct Mac {
    data: PathBuf,
    claude: PathBuf,
    folder: PathBuf,
    asked: Option<(String, Value)>,
    asks: u32,
}

fn agent(at: u32, name: &str) -> Value {
    json!({
        "session": format!("{at:08x}-0000-4000-8000-00000000c0de"), "shortID": format!("{at:08x}"),
        "name": name, "folder": "/Users/dev/code/side-project", "kind": "background",
        "state": "waiting", "startedAt": "2027-01-02T00:00:00Z",
    })
}

fn sessions_in(args: &Value) -> Vec<String> {
    let one = args["session"].as_str().into_iter();
    let many = args["sessions"].as_array().into_iter().flatten();
    one.chain(many.filter_map(Value::as_str))
        .map(str::to_owned)
        .collect()
}

fn is_signed(action: &str, args: &Value, nonce: &str, signature: &str) -> bool {
    let Ok(mut text) = STANDARD.decode(signature) else {
        return false;
    };
    text.reverse();
    let Ok(text) = String::from_utf8(text) else {
        return false;
    };
    let lines: Vec<&str> = text.lines().collect();
    let sessions = sessions_in(args).join(",");
    lines.first() == Some(&"kiwibridge-elo-action-v1")
        && lines.get(1) == Some(&format!("action:{action}").as_str())
        && lines.last() == Some(&format!("nonce:{nonce}").as_str())
        && (sessions.is_empty()
            || lines
                .iter()
                .filter_map(|line| line.split_once(':'))
                .any(|(name, said)| name.starts_with("session") && said == sessions))
}

impl Mac {
    fn read(&self, name: &str) -> Vec<Value> {
        fs::read(self.data.join(name))
            .ok()
            .and_then(|text| serde_json::from_slice(&text).ok())
            .unwrap_or_default()
    }

    fn keep(&self, name: &str, agents: &[Value]) -> Answer<()> {
        let half = self.data.join("metade.json");
        fs::write(&half, serde_json::to_vec(agents)?)?;
        Ok(fs::rename(half, self.data.join(name))?)
    }

    fn note(&self, what: &str, action: &str, args: &Value) -> Answer<()> {
        let mut file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.data.join("pedidos.jsonl"))?;
        let line = json!({"what": what, "action": action, "args": args});
        Ok(file.write_all(format!("{line}\n").as_bytes())?)
    }

    fn hello() -> Value {
        json!({"elo": 1, "type": "hello", "side": "mac", "bridge": bridge_core::VERSION, "actions": ACTIONS})
    }

    fn hears(&mut self, line: &str) -> Answer<Vec<Value>> {
        let line: Value = serde_json::from_str(line)?;
        if line["type"] != "request" {
            return Ok(Vec::new());
        }
        let id = line["id"].as_str().ok_or("um pedido sem número")?;
        let action = line["action"].as_str().ok_or("um pedido sem ação")?;
        let args = &line["args"];
        let mut said = Vec::new();
        let answer = match self.looks(action, args)? {
            Some(seen) => Ok(seen),
            None => self.acts(action, args, &line["approval"], |step, done| {
                said.push(json!({"elo": 1, "type": "event", "id": id, "event": {"step": step, "done": done, "of": 2}}));
            })?,
        };
        said.push(match answer {
            Ok(result) => {
                json!({"elo": 1, "type": "response", "id": id, "ok": true, "result": result})
            }
            Err((code, why)) => {
                json!({"elo": 1, "type": "response", "id": id, "ok": false, "error": {"code": code, "message": why}})
            }
        });
        Ok(said)
    }

    fn looks(&mut self, action: &str, args: &Value) -> Answer<Option<Value>> {
        Ok(Some(match action {
            "elo.ping" => json!({}),
            "elo.computer" => json!({"computer": null}),
            "mac.status" => json!({
                "bridge": bridge_core::VERSION, "onPower": true, "lidOpen": true, "externalDisplay": false,
                "memoryUsedBytes": 8_000_000_000_u64, "memoryTotalBytes": 16_000_000_000_u64,
                "availableBytes": 100_000_000_000_u64, "parkWaitSeconds": 60,
            }),
            "mac.sessions" => json!({"sessions": self.read("agentes.json"), "problem": null}),
            "mac.presets" => json!({"presets": [{
                "id": "builder", "name": "Builder", "shortcut": "b", "model": "opus", "effort": "high",
                "skipPermissions": false, "role": "builder", "openFromOutside": true,
            }]}),
            "mac.settings" => json!({
                "liveCrossing": false, "stayHere": [], "defaultFolder": "/Users/dev/Bridge",
                "projectFolders": [{"project": "side-project", "folder": "/Users/dev/code/side-project"}],
                "windowsHello": {"registered": false},
            }),
            "mac.stuck" => json!({"crossings": []}),
            "elo.challenge" => {
                let action = args["action"]
                    .as_str()
                    .ok_or("uma pergunta sem ação")?
                    .to_owned();
                self.note("perguntou", &action, &args["args"])?;
                self.asks += 1;
                let nonce = format!("{:A>43}", self.asks);
                let mut challenge = json!({"nonce": nonce, "summary": [format!("O Mac imitado recebeu {action}.")], "signed": []});
                if let Some(message) = args["args"].get("message") {
                    challenge["message"] = message.clone();
                }
                self.asked = Some((nonce, args.clone()));
                challenge
            }
            _ => return Ok(None),
        }))
    }

    fn acts(
        &mut self,
        action: &str,
        args: &Value,
        approval: &Value,
        mut step: impl FnMut(&str, u32),
    ) -> Answer<Result<Value, (&'static str, String)>> {
        let asked = self.asked.take();
        let same = asked.as_ref().is_some_and(|(nonce, before)| {
            approval["nonce"] == *nonce
                && before["action"] == action
                && before["args"] == *args
                && is_signed(
                    action,
                    args,
                    nonce,
                    approval["signature"].as_str().unwrap_or_default(),
                )
        });
        if !same {
            self.note("recusou", action, args)?;
            return Ok(Err((
                "not_allowed",
                "O Mac imitado não recebeu a aprovação deste pedido.".to_owned(),
            )));
        }
        let mut agents = self.read("agentes.json");
        let sessions = sessions_in(args);
        let gone: Vec<Value> = agents
            .iter()
            .filter(|agent| sessions.iter().any(|one| agent["session"] == *one))
            .cloned()
            .collect();
        if gone.len() != sessions.len() && action != "crossing.toMac" {
            self.note("não achou", action, args)?;
            return Ok(Err((
                "not_found",
                "O Mac imitado não tem esse agente.".to_owned(),
            )));
        }
        let result = match action {
            "session.start" => {
                let name = args["name"].as_str().unwrap_or("b-mac").to_owned();
                let new = agent(0x0e0e_0000 + self.asks, &name);
                let done = json!({"shortID": new["shortID"], "name": name});
                agents.push(new);
                self.keep("agentes.json", &agents)?;
                done
            }
            "session.message" => json!({"delivery": "delivered"}),
            "session.stop" => {
                agents.retain(|agent| !gone.contains(agent));
                self.keep("agentes.json", &agents)?;
                json!({})
            }
            "mac.park" => {
                self.keep("parados.json", &agents)?;
                self.keep("agentes.json", &[])?;
                json!({"done": [], "problems": []})
            }
            "mac.resume" => {
                agents.extend(self.read("parados.json"));
                self.keep("agentes.json", &agents)?;
                self.keep("parados.json", &[])?;
                json!({"done": [], "problems": []})
            }
            "crossing.toWindows" | "crossing.toWindowsBatch" => {
                for one in &gone {
                    step("parar no Mac imitado", 1);
                    self.opens_on_windows(one)?;
                    step("abrir no Windows", 2);
                }
                agents.retain(|agent| !gone.contains(agent));
                self.keep("agentes.json", &agents)?;
                let crossed: Vec<Value> = sessions
                    .iter()
                    .map(|one| json!({"session": one, "outcome": "crossed"}))
                    .collect();
                if action == "crossing.toWindows" {
                    json!({"done": [], "problems": []})
                } else {
                    json!({"agents": crossed})
                }
            }
            "crossing.toMac" => {
                step("parar no Windows", 1);
                agents.push(self.takes_from_windows(&sessions)?);
                self.keep("agentes.json", &agents)?;
                step("abrir no Mac imitado", 2);
                json!({"done": [], "problems": []})
            }
            other => return Err(format!("o Mac imitado não conhece {other}").into()),
        };
        self.note("fez", action, args)?;
        Ok(Ok(result))
    }

    fn claude(&self, arguments: &[&str]) -> Answer<String> {
        let out = Command::new(&self.claude)
            .args(arguments)
            .current_dir(&self.folder)
            .output()?;
        if out.status.success() {
            return Ok(String::from_utf8(out.stdout)?);
        }
        Err(format!(
            "o claude imitado recusou {arguments:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        )
        .into())
    }

    fn opens_on_windows(&self, agent: &Value) -> Answer<()> {
        let (Some(session), Some(name)) = (agent["session"].as_str(), agent["name"].as_str())
        else {
            return Err(format!("um agente sem conversa ou sem nome: {agent}").into());
        };
        let home = std::env::var_os(CLAUDE_HOME).ok_or("falta a pasta do claude imitado")?;
        let talks = Path::new(&home)
            .join(".claude")
            .join("projects")
            .join(talks::conversation_folder(&self.folder.to_string_lossy()));
        fs::create_dir_all(&talks)?;
        let first =
            json!({"type": "user", "message": {"role": "user", "content": "começou no Mac"}});
        fs::write(talks.join(format!("{session}.jsonl")), format!("{first}\n"))?;
        self.claude(&["--resume", session, "--bg", "--name", name])
            .map(drop)
    }

    fn takes_from_windows(&self, sessions: &[String]) -> Answer<Value> {
        let listed: Vec<Value> = serde_json::from_str(&self.claude(&["agents", "--json"])?)?;
        let one = listed
            .iter()
            .find(|agent| {
                sessions
                    .iter()
                    .any(|session| agent["sessionId"] == *session)
            })
            .ok_or("o Windows não tem o agente que lhe pediram para levar")?;
        let id = one["id"].as_str().ok_or("um agente sem número")?;
        self.claude(&["stop", id])?;
        self.claude(&["rm", id])?;
        let mut taken = agent(0, one["name"].as_str().unwrap_or_default());
        taken["session"] = one["sessionId"].clone();
        taken["shortID"] = one["id"].clone();
        Ok(taken)
    }

    fn talks(&mut self) -> Answer<()> {
        let pipe = fs::OpenOptions::new().read(true).write(true).open(PIPE)?;
        let mut writer = pipe.try_clone()?;
        writer.write_all(format!("{}\n", Self::hello()).as_bytes())?;
        for line in BufReader::new(pipe).lines() {
            for said in self.hears(&line?)? {
                writer.write_all(format!("{said}\n").as_bytes())?;
            }
        }
        Ok(())
    }
}

fn start() -> Answer<Mac> {
    if std::env::var("GITHUB_ACTIONS").as_deref() != Ok("true") {
        return Err("faz de Mac para a Bridge deste computador: só corre no CI".into());
    }
    let (mut data, mut claude, mut folder) = (None, None, None);
    let mut left = std::env::args().skip(1);
    while let Some(word) = left.next() {
        let value = left.next().map(PathBuf::from);
        match word.as_str() {
            "--data" => data = value,
            "--claude" => claude = value,
            "--folder" => folder = value,
            _ => return Err(USAGE.into()),
        }
    }
    let (Some(data), Some(claude), Some(folder)) = (data, claude, folder) else {
        return Err(USAGE.into());
    };
    let mac = Mac {
        data,
        claude,
        folder,
        asked: None,
        asks: 0,
    };
    fs::create_dir_all(&mac.data)?;
    mac.keep(
        "agentes.json",
        &[
            agent(0x0a0a_0001, "b-vem"),
            agent(0x0a0a_0002, "b-ouve"),
            agent(0x0a0a_0003, "b-para"),
        ],
    )?;
    Ok(mac)
}

fn main() -> ExitCode {
    let mut mac = match start() {
        Ok(mac) => mac,
        Err(why) => {
            eprintln!("fake-mac: {why}");
            return ExitCode::from(64);
        }
    };
    let mut before = String::new();
    loop {
        let said = match mac.talks() {
            Ok(()) => "a Bridge fechou a ligação".to_owned(),
            Err(why) => why.to_string(),
        };
        if said != before {
            eprintln!("fake-mac: {said}");
            before = said;
        }
        std::thread::sleep(TRIES_EVERY);
    }
}

#[cfg(test)]
mod tests {
    use bridge_core::elo::{
        Challenge, Command as Order, MacMove, Message, Said, Start, text_to_sign,
    };

    use super::*;

    fn mac(name: &str) -> Mac {
        let data = std::env::temp_dir().join(format!("kb-mac-{name}-{}", std::process::id()));
        fs::remove_dir_all(&data).ok();
        fs::create_dir_all(&data).unwrap();
        let mac = Mac {
            claude: data.join("claude"),
            folder: data.clone(),
            data,
            asked: None,
            asks: 0,
        };
        mac.keep("agentes.json", &[agent(1, "b1"), agent(2, "b2")])
            .unwrap();
        mac
    }

    fn says(mac: &mut Mac, order: &Value) -> Value {
        let mut line = order.clone();
        line["type"] = json!("request");
        line["id"] = json!("w-1");
        mac.hears(&line.to_string()).unwrap().pop().unwrap()
    }

    fn orders(mac: &mut Mac, order: &Order, sign: impl Fn(&str) -> String) -> Value {
        let asked = serde_json::to_value(order).unwrap();
        let answer = says(mac, &json!({"action": "elo.challenge", "args": asked}));
        let challenge: Challenge = serde_json::from_value(answer["result"].clone()).unwrap();
        let text = text_to_sign(order, &challenge).unwrap();
        let signature = STANDARD.encode(sign(&text).bytes().rev().collect::<Vec<u8>>());
        let mut line = asked;
        line["approval"] =
            json!({"key": "windows", "nonce": challenge.nonce, "signature": signature});
        says(mac, &line)
    }

    fn names(mac: &Mac) -> Vec<String> {
        mac.read("agentes.json")
            .iter()
            .map(|agent| agent["name"].as_str().unwrap().to_owned())
            .collect()
    }

    #[test]
    fn what_the_bridge_signs_is_done() {
        let mut mac = mac("faz");
        let b1 = || "00000001-0000-4000-8000-00000000c0de".to_owned();
        let same = str::to_owned;
        let said = MacMove::Message(Said {
            session: b1(),
            message: Message::new("olá"),
        });
        let answer = orders(&mut mac, &said.command(), same);
        assert_eq!(answer["result"]["delivery"], "delivered");
        let opens = MacMove::Start(Start {
            preset: "builder".to_owned(),
            project: None,
            name: Some("b3".to_owned()),
            message: None,
        });
        assert_eq!(orders(&mut mac, &opens.command(), same)["ok"], true);
        assert_eq!(names(&mac), ["b1", "b2", "b3"]);
        let stops = MacMove::Stop { session: b1() };
        assert_eq!(orders(&mut mac, &stops.command(), same)["ok"], true);
        assert_eq!(names(&mac), ["b2", "b3"]);
        assert_eq!(orders(&mut mac, &MacMove::Park.command(), same)["ok"], true);
        assert!(names(&mac).is_empty());
        assert_eq!(
            orders(&mut mac, &MacMove::Resume.command(), same)["ok"],
            true
        );
        assert_eq!(names(&mac), ["b2", "b3"]);
        fs::remove_dir_all(&mac.data).unwrap();
    }

    #[test]
    fn without_the_signature_of_that_very_order_nothing_changes() {
        let mut mac = mac("recusa");
        let stops = MacMove::Stop {
            session: "00000001-0000-4000-8000-00000000c0de".to_owned(),
        }
        .command();
        let refused = |answer: &Value| answer["error"]["code"] == "not_allowed";
        let alone = serde_json::to_value(&stops).unwrap();
        assert!(refused(&says(&mut mac, &alone)));
        assert!(refused(&orders(&mut mac, &stops, |_| "nada".to_owned())));
        assert!(refused(&orders(&mut mac, &stops, |text| {
            text.replace("00000001", "00000002")
        })));
        assert_eq!(names(&mac), ["b1", "b2"]);
        fs::remove_dir_all(&mac.data).unwrap();
    }
}
