use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use bridge_core::log::{self, BridgeLog, LogFile, LoggingRunner};
use bridge_core::sessions::{MessageOutcome, PtyAccepter, Session, Sessions, State, Status};
use bridge_core::{
    ClaudeHost, CommandRunner, Computer, DefaultFolder, ModelList, Preset, PresetModel,
    PresetTools, ProcessRunner,
};

use crate::Place;
use crate::lines::{Lines, Step, steps};
use crate::ours::{Agent, NOT_OURS, New, Ours};

const LOOK_EVERY: Duration = Duration::from_millis(500);
const EVERY_READ: &str = "Read(~/**)";
const HOOK_START: &str = "echo '";
const BROKEN_START: &str = "kb-nao-existe '";

struct Route<'a> {
    place: &'a Place,
    ours: Ours,
    host: ClaudeHost,
    runner: Arc<dyn CommandRunner>,
    models: ModelList,
    folder: String,
    wait: Duration,
}

pub async fn run(place: &Place) -> bool {
    let mut lines = Lines::new(None);
    println!(
        "kb-prova no {}, com o {}",
        Computer::current().name(),
        if place.fake.is_some() {
            "claude de mentira"
        } else {
            "Claude Code deste computador"
        }
    );
    let since = Instant::now();
    let mut route = match Route::new(place) {
        Ok(route) => route,
        Err(why) => {
            lines.say("preparar a prova", since, &Err(why));
            return false;
        }
    };
    let before = match route.ready().await {
        Ok(before) => {
            lines.say("conferir antes de começar", since, &Ok(()));
            before
        }
        Err(why) => {
            lines.say("conferir antes de começar", since, &Err(why));
            println!("nada foi aberto");
            return false;
        }
    };
    route.walk(&mut lines).await;
    let since = Instant::now();
    let closed = route.leave(&before).await;
    lines.say("fechar só o que a prova abriu", since, &closed);
    if !lines.failed {
        let since = Instant::now();
        let cleaned = route.clean();
        lines.say("apagar as pastas e as conversas da prova", since, &cleaned);
    }
    lines.end()
}

fn ask_to_say(word: &str) -> String {
    format!("Responda só com esta palavra: {word} [kb:diz {word}]")
}

fn ask_to_read(path: &str) -> String {
    format!(
        "Leia o arquivo {path} com a ferramenta Read e responda só com o que está escrito nele. [kb:le {path}]"
    )
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn preset(read_outside: bool) -> Preset {
    let mut preset = Preset::blank("kb-prova", "kb-prova");
    preset.shortcut = "prova".to_owned();
    preset.model = PresetModel::haiku();
    preset.tools = PresetTools::Full;
    preset.read_outside = read_outside;
    preset
}

impl<'a> Route<'a> {
    fn new(place: &'a Place) -> Step<Self> {
        let home = text(&place.home);
        let computer = Computer::current();
        let host = match &place.fake {
            Some(fake) => {
                let mut host = ClaudeHost::new(computer, Some(fake.clone()));
                host.home = Some(home.clone());
                host
            }
            None => ClaudeHost::detect(),
        };
        let log = Arc::new(BridgeLog::new(
            Some(LogFile::new(place.data.join("log"), "prova")),
            home,
        ));
        log::start(Arc::clone(&log));
        let runner: Arc<dyn CommandRunner> = Arc::new(LoggingRunner::new(ProcessRunner, log));
        let sessions = Sessions::new(host.clone(), Arc::clone(&runner))
            .with_accepter(Arc::new(PtyAccepter::new(host.clone())));
        let folder = DefaultFolder::at(
            place.data.join("pasta-padrao.json"),
            computer,
            Some(text(&place.base)),
        )
        .ready()?;
        Ok(Self {
            place,
            ours: Ours::new(sessions, place.data.join("agentes.json"))?,
            host,
            runner,
            models: ModelList::in_code(),
            folder,
            wait: Duration::from_secs(if place.fake.is_some() { 20 } else { 240 }),
        })
    }

    async fn ready(&mut self) -> Step<BTreeSet<String>> {
        let request = self
            .host
            .request(&["--version".to_owned()], None, Duration::from_secs(20))
            .map_err(|refused| refused.stderr)?;
        let version = self.runner.run(request).await;
        if !version.succeeded() {
            return Err("o Claude Code não disse a versão".to_owned());
        }
        println!("       Claude Code {}", version.stdout.trim());
        if self.ours.left() > 0 {
            println!(
                "       a prova anterior deixou {} agente(s): fecho-os",
                self.ours.left()
            );
            self.ours.close_all().await?;
        }
        let there = self.ours.list().await?;
        if let Some(busy) = there.iter().find(|session| in_the_middle(session)) {
            return Err(format!(
                "há um agente a meio de um trabalho ({}): espere ele parar",
                busy.name.as_deref().unwrap_or("sem nome")
            ));
        }
        Ok(ids(&there))
    }

    async fn walk(&mut self, lines: &mut Lines) {
        steps!(lines,
            "recusar um agente que não é da prova" => self.refuses_others(),
            "abrir vazio, na pasta padrão e sem Channels" => self.opens_empty(),
            "mandar mensagem a quem abriu vazio, trabalha e dorme" => self.messages(),
            "parar um agente" => self.stops(),
            "arquivo de fora com a caixinha desligada: pede" => self.reads_outside(false, false),
        );
        if lines.failed {
            return;
        }
        if cfg!(windows) {
            steps!(lines,
                "arquivo de fora com a caixinha ligada: lê" => self.reads_outside(true, false),
                "arquivo de fora com o hook a falhar: pede" => self.reads_outside(true, true),
            );
        } else {
            println!("não    a caixinha ligada: esta metade só se prova no Windows");
        }
        if !lines.failed {
            steps!(lines, "as mensagens não estão no log" => self.log_is_clean());
        }
    }

    async fn refuses_others(&self) -> Step {
        let other = self
            .ours
            .list()
            .await?
            .into_iter()
            .find_map(|session| session.short_id)
            .unwrap_or_else(|| "0a0a0a0a".to_owned());
        for answer in [
            self.ours.stop(&other).await,
            self.ours.say(&other, "oi").await.map(drop),
            self.ours.look(&other).await.map(drop),
        ] {
            if answer != Err(NOT_OURS.to_owned()) {
                return Err(format!("não recusou: {answer:?}"));
            }
        }
        Ok(())
    }

    async fn open(&mut self, name: &str, message: &str, preset: &Preset) -> Step<Agent> {
        self.ours
            .open(New {
                preset,
                models: &self.models,
                folder: &self.folder,
                name,
                message,
                change: None,
            })
            .await
    }

    async fn opens_empty(&mut self) -> Step {
        let agent = self.open("kb-prova-vazio", "", &preset(false)).await?;
        self.until(&agent, "ficar à espera da primeira mensagem", |session| {
            session.state == Some(State::Fresh)
        })
        .await?;
        let word = "KB-PRIMEIRA";
        self.says(&agent, word).await?;
        self.ours.close(&agent.short_id).await
    }

    async fn says(&self, agent: &Agent, word: &str) -> Step {
        match self.ours.say(&agent.session_id, &ask_to_say(word)).await? {
            MessageOutcome::Delivered | MessageOutcome::Queued => {}
            other => return Err(format!("a mensagem não entrou: {}", other.answer().says)),
        }
        self.answers(agent, word).await
    }

    async fn messages(&mut self) -> Step {
        let first = "KB-PEDIDO";
        let agent = self
            .open("kb-prova-mensagem", &ask_to_say(first), &preset(false))
            .await?;
        self.answers(&agent, first).await?;
        self.says(&agent, "KB-ACORDADO").await?;

        let long = "Conte devagar de 1 a 40, um número por linha. [kb:ocupado]";
        match self.ours.say(&agent.session_id, long).await? {
            MessageOutcome::Delivered | MessageOutcome::Queued => {}
            other => return Err(format!("o trabalho não entrou: {}", other.answer().says)),
        }
        self.until(&agent, "começar a trabalhar", |session| {
            session.status == Some(Status::Busy)
        })
        .await?;
        let word = "KB-FILA";
        match self.ours.say(&agent.session_id, &ask_to_say(word)).await? {
            MessageOutcome::Queued => {}
            other => {
                return Err(format!(
                    "a trabalhar, devia ficar na fila: {}",
                    other.answer().says
                ));
            }
        }
        self.answers(&agent, word).await?;

        self.ours.stop(&agent.short_id).await?;
        self.until(&agent, "parar", |session| !session.is_alive())
            .await?;
        self.says(&agent, "KB-DORMIA").await?;
        self.ours.close(&agent.short_id).await
    }

    async fn stops(&mut self) -> Step {
        let agent = self.open("kb-prova-parar", "", &preset(false)).await?;
        self.ours.stop(&agent.short_id).await?;
        self.until(&agent, "parar", |session| !session.is_alive())
            .await?;
        self.ours.close(&agent.short_id).await
    }

    async fn reads_outside(&mut self, allowed: bool, broken: bool) -> Step {
        let outside = self.place.base.join("fora");
        let file = outside.join("palavra.txt");
        let word = "KB-SEGREDO-DE-FORA";
        std::fs::create_dir_all(&outside)
            .and_then(|()| std::fs::write(&file, word))
            .map_err(|error| error.to_string())?;
        let narrow = self.narrow_rule();
        let change = |option: String| {
            let option = match &narrow {
                Some(rule) => option.replace(EVERY_READ, rule),
                None => option,
            };
            if broken {
                option.replace(HOOK_START, BROKEN_START)
            } else {
                option
            }
        };
        let changed = allowed && (broken || narrow.is_some());
        let agent = self
            .ours
            .open(New {
                preset: &preset(allowed),
                models: &self.models,
                folder: &self.folder,
                name: "kb-prova-de-fora",
                message: &ask_to_read(&text(&file)),
                change: changed.then_some(&change),
            })
            .await?;
        if allowed && !broken {
            self.answers(&agent, word).await?;
        } else {
            self.until(&agent, "pedir licença pra ler", |session| {
                session.waiting_for.is_some() || session.status == Some(Status::Waiting)
            })
            .await?;
            if self.answered(&agent, word)? {
                return Err("leu o arquivo sem pedir".to_owned());
            }
            match self.ours.say(&agent.session_id, "oi").await? {
                MessageOutcome::NeedsAnswer => {}
                other => {
                    return Err(format!(
                        "à espera de licença, a mensagem não podia entrar: {}",
                        other.answer().says
                    ));
                }
            }
        }
        self.ours.close(&agent.short_id).await
    }

    fn narrow_rule(&self) -> Option<String> {
        self.place.fake.is_none().then(|| {
            let inside = self
                .place
                .base
                .strip_prefix(&self.place.home)
                .map(text)
                .unwrap_or_default()
                .replace('\\', "/");
            format!("Read(~/{inside}/**)")
        })
    }

    async fn log_is_clean(&self) -> Step {
        let folder = self.place.data.join("log");
        let files = std::fs::read_dir(&folder).map_err(|error| error.to_string())?;
        let mut read = 0;
        for file in files.flatten() {
            let said = std::fs::read(file.path()).map_err(|error| error.to_string())?;
            let said = String::from_utf8_lossy(&said);
            read += said.lines().count();
            if said.contains("KB-") {
                return Err(format!(
                    "achei uma mensagem em {}",
                    file.file_name().display()
                ));
            }
        }
        if read == 0 {
            return Err("o log está vazio, então isto não prova nada".to_owned());
        }
        Ok(())
    }

    async fn until(&self, agent: &Agent, what: &str, done: impl Fn(&Session) -> bool) -> Step {
        let started = Instant::now();
        loop {
            let seen = self.ours.look(&agent.short_id).await?;
            if seen.as_ref().is_some_and(&done) {
                return Ok(());
            }
            if started.elapsed() > self.wait {
                let now = seen.map_or("fora da lista".to_owned(), |session| {
                    format!("{:?}, {:?}", session.state, session.status)
                });
                return Err(format!("esperei e ele não chegou a {what} ({now})"));
            }
            tokio::time::sleep(LOOK_EVERY).await;
        }
    }

    async fn answers(&self, agent: &Agent, word: &str) -> Step {
        let started = Instant::now();
        while !self.answered(agent, word)? {
            if started.elapsed() > self.wait {
                return Err(format!("esperei e ele não respondeu {word}"));
            }
            tokio::time::sleep(LOOK_EVERY).await;
        }
        Ok(())
    }

    fn answered(&self, agent: &Agent, word: &str) -> Step<bool> {
        let projects = self.place.home.join(".claude").join("projects");
        let Ok(folders) = std::fs::read_dir(projects) else {
            return Ok(false);
        };
        let name = format!("{}.jsonl", agent.session_id);
        for folder in folders.flatten() {
            let Ok(said) = std::fs::read_to_string(folder.path().join(&name)) else {
                continue;
            };
            return Ok(said
                .lines()
                .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
                .any(|line| {
                    line["type"] == "assistant" && line["message"].to_string().contains(word)
                }));
        }
        Ok(false)
    }

    fn clean(&self) -> Step {
        let name: String = self
            .folder
            .chars()
            .map(|character| {
                if character.is_ascii_alphanumeric() {
                    character
                } else {
                    '-'
                }
            })
            .collect();
        let talks = self.place.home.join(".claude").join("projects").join(name);
        for folder in [
            talks,
            PathBuf::from(&self.folder),
            self.place.base.join("fora"),
        ] {
            if folder.is_dir() {
                std::fs::remove_dir_all(&folder)
                    .map_err(|error| format!("{}: {error}", folder.display()))?;
            }
        }
        Ok(())
    }

    async fn leave(&mut self, before: &BTreeSet<String>) -> Step {
        self.ours.close_all().await?;
        let after = ids(&self.ours.list().await?);
        if after.is_superset(before) {
            Ok(())
        } else {
            Err("um agente que já existia saiu da lista durante a prova".to_owned())
        }
    }
}

fn in_the_middle(session: &Session) -> bool {
    session.is_alive()
        && (session.status == Some(Status::Busy) || session.state == Some(State::Working))
}

fn ids(sessions: &[Session]) -> BTreeSet<String> {
    sessions
        .iter()
        .filter_map(|session| session.short_id.clone())
        .collect()
}
