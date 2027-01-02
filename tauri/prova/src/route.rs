use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use bridge_core::log::{self, BridgeLog, LogFile, LoggingRunner};
use bridge_core::sessions::{
    MessageOutcome, PtyAccepter, Session, Sessions, State, Status, options,
};
use bridge_core::{
    ClaudeHost, CommandRunner, Computer, DefaultFolder, ModelList, Preset, PresetModel,
    PresetTools, ProcessRunner,
};

use crate::Place;
use crate::lines::{Lines, Step};
use crate::others::{Others, nothing_loose, only_one};
use crate::ours::{Agent, NOT_OURS, New, Ours};

const LOOK_EVERY: Duration = Duration::from_millis(500);
const EVERY_READ: &str = "Read(~/**)";
const ASKS: [&str; 2] = ["--permission-mode", "manual"];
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
    let lock = match only_one(&place.lock()) {
        Ok(lock) => lock,
        Err(why) => {
            lines.say("conferir antes de começar", since, &Err(why));
            println!("nada foi aberto");
            return false;
        }
    };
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
    let closed = route.ours.close_all().await;
    lines.say("fechar só o que a prova abriu", since, &closed);
    let since = Instant::now();
    let kept = match route.ours.list().await {
        Ok(after) => {
            let loose = nothing_loose(&after, &route.ours, &text(&place.base));
            lines.say("nenhum agente da prova ficou por fechar", since, &loose);
            before.compare(&after, route.ours.sent())
        }
        Err(why) => Err(why),
    };
    for warning in kept.iter().flatten() {
        println!("{warning}");
    }
    lines.say(
        "a prova não mexeu em nenhum agente alheio",
        since,
        &kept.map(drop),
    );
    if !lines.failed {
        let since = Instant::now();
        let cleaned = route.clean();
        lines.say("apagar as pastas e as conversas da prova", since, &cleaned);
    }
    drop(lock);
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

fn standard(place: &Place, computer: Computer) -> DefaultFolder {
    DefaultFolder::at(
        place.data.join("pasta-padrao.json"),
        computer,
        Some(text(&place.base)),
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
        let folder = standard(place, computer).ready()?;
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

    async fn ready(&mut self) -> Step<Others> {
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
        let others = Others::new(self.ours.list().await?, &text(&self.place.base))?;
        println!(
            "       agentes alheios, que ficam como estão: {}",
            others.count()
        );
        Ok(others)
    }

    async fn walk(&mut self, lines: &mut Lines) {
        let since = Instant::now();
        let refused = self.refuses_others().await;
        if !lines.say("recusar um agente que não é da prova", since, &refused) {
            return;
        }
        let since = Instant::now();
        let opened = self.opens_empty().await;
        if !lines.say(
            "abrir vazio, na pasta padrão e sem Channels",
            since,
            &opened,
        ) {
            return;
        }
        let since = Instant::now();
        let changed = self.changes_default_folder().await;
        lines.say(
            "trocar a pasta padrão em Ajustes: o agente seguinte abre na nova; se ela sumir, a Bridge diz; repor volta à de fábrica",
            since,
            &changed,
        );
        if !self.goes_on(lines, &changed).await {
            return;
        }
        let since = Instant::now();
        let said = self.messages().await;
        lines.say(
            "mandar mensagem a quem abriu vazio, trabalha e dorme",
            since,
            &said,
        );
        if !self.goes_on(lines, &said).await {
            return;
        }
        let since = Instant::now();
        let stopped = self.stops().await;
        lines.say("parar um agente", since, &stopped);
        if !self.goes_on(lines, &stopped).await {
            return;
        }
        for (what, allowed, broken) in [
            (
                "arquivo de fora com a caixinha desligada: pede",
                false,
                false,
            ),
            ("arquivo de fora com a caixinha ligada: lê", true, false),
            ("arquivo de fora com o hook a falhar: pede", true, true),
        ] {
            if allowed && !cfg!(windows) {
                println!("não    {what} (só se prova no Windows)");
                continue;
            }
            let since = Instant::now();
            let read = self.reads_outside(allowed, broken).await;
            lines.say(what, since, &read);
            if !self.goes_on(lines, &read).await {
                return;
            }
        }
        let since = Instant::now();
        let clean = self.log_is_clean().await;
        lines.say("as mensagens não estão no log", since, &clean);
    }

    async fn goes_on(&mut self, lines: &mut Lines, result: &Step) -> bool {
        if result.is_ok() {
            return true;
        }
        let since = Instant::now();
        let closed = self.ours.close_all().await;
        closed.is_ok() || lines.say("fechar o agente do passo que falhou", since, &closed)
    }

    async fn refuses_others(&self) -> Step {
        let alive = if self.place.fake.is_some() {
            self.ours.list().await?
        } else {
            Vec::new()
        };
        let other = alive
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
        only_reads(
            options(preset, None, &self.models),
            self.narrow_rule()?.as_deref(),
            false,
            false,
        )?;
        self.ours
            .open(New {
                preset,
                models: &self.models,
                folder: &self.folder,
                name,
                message,
                options: None,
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

    async fn changes_default_folder(&mut self) -> Step {
        let standard = standard(self.place, Computer::current());
        let factory = standard.ready()?;
        let chosen = self.place.base.join("outra-pasta");
        std::fs::create_dir_all(&chosen).map_err(|error| error.to_string())?;
        let chosen = text(&chosen);
        if standard.choose(Some(&text(&self.place.base))).is_ok() {
            return Err("aceitou a pasta pessoal inteira".to_owned());
        }
        standard.choose(Some(&chosen))?;
        self.opens_in(standard.ready()?, &chosen).await?;
        std::fs::remove_dir_all(&chosen).map_err(|error| error.to_string())?;
        if let Ok(folder) = standard.ready() {
            return Err(format!(
                "a pasta escolhida sumiu, e a Bridge ia abrir em {folder}"
            ));
        }
        standard.choose(None)?;
        self.opens_in(standard.ready()?, &factory).await
    }

    async fn opens_in(&mut self, ready: String, wanted: &str) -> Step {
        self.folder = ready;
        let agent = self.open("kb-prova-pasta", "", &preset(false)).await?;
        let listed = self.ours.look(&agent.session_id).await?;
        let cwd = listed.map(|session| session.cwd).unwrap_or_default();
        let real = |folder: &str| std::fs::canonicalize(folder).map_err(|error| error.to_string());
        if real(&cwd)? != real(wanted)? {
            return Err(format!("abriu em {cwd}, e a pasta padrão é {wanted}"));
        }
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

        let long = "Conte de 1 a 1000, um número por linha. [kb:ocupado]";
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
        let narrow = self.narrow_rule()?;
        let preset = preset(allowed);
        let checked = only_reads(
            options(&preset, None, &self.models),
            narrow.as_deref(),
            allowed,
            broken,
        )?;
        let agent = self
            .ours
            .open(New {
                preset: &preset,
                models: &self.models,
                folder: &self.folder,
                name: "kb-prova-de-fora",
                message: &ask_to_read(&text(&file)),
                options: Some(checked.into_iter().chain(ASKS.map(str::to_owned)).collect()),
            })
            .await?;
        if allowed && !broken {
            self.reads(&agent, word).await?;
        } else {
            self.asks(&agent, word).await?;
            match self.ours.say(&agent.session_id, "oi").await? {
                MessageOutcome::QueuedBehindPermission => {}
                other => {
                    return Err(format!(
                        "à espera de permissão, a mensagem devia ficar na fila: {}",
                        other.answer().says
                    ));
                }
            }
            let seen = self.ours.look(&agent.short_id).await?;
            if self.answered(&agent, word)? || !seen.as_ref().is_some_and(wants_leave) {
                return Err("a mensagem respondeu ao pedido de permissão".to_owned());
            }
        }
        self.ours.close(&agent.short_id).await
    }

    async fn reads(&self, agent: &Agent, word: &str) -> Step {
        let started = Instant::now();
        while !self.answered(agent, word)? {
            let seen = self.ours.look(&agent.short_id).await?;
            if seen.as_ref().is_some_and(wants_leave) {
                return Err("pediu permissão, com a caixinha ligada".to_owned());
            }
            self.still_time(started, "responder com o que leu", seen)?;
            tokio::time::sleep(LOOK_EVERY).await;
        }
        Ok(())
    }

    async fn asks(&self, agent: &Agent, word: &str) -> Step {
        let started = Instant::now();
        loop {
            let seen = self.ours.look(&agent.short_id).await?;
            if self.answered(agent, word)? {
                return Err("leu sem pedir".to_owned());
            }
            if seen.as_ref().is_some_and(wants_leave) {
                return Ok(());
            }
            if seen
                .as_ref()
                .is_some_and(|session| session.state == Some(State::Done))
            {
                return Err("acabou sem ler e sem pedir permissão".to_owned());
            }
            self.still_time(started, "pedir permissão pra ler", seen)?;
            tokio::time::sleep(LOOK_EVERY).await;
        }
    }

    fn still_time(&self, started: Instant, what: &str, seen: Option<Session>) -> Step {
        if started.elapsed() <= self.wait {
            return Ok(());
        }
        let now = seen.map_or("fora da lista".to_owned(), |session| {
            format!("{:?}, {:?}", session.state, session.status)
        });
        Err(format!("esperei e ele não chegou a {what} ({now})"))
    }

    fn narrow_rule(&self) -> Step<Option<String>> {
        if self.place.fake.is_some() {
            return Ok(None);
        }
        let inside = self
            .place
            .base
            .strip_prefix(&self.place.home)
            .map(|inside| text(inside).replace('\\', "/"))
            .ok()
            .filter(|inside| !inside.is_empty())
            .ok_or("a pasta da prova não está dentro da pessoal")?;
        Ok(Some(format!("Read(~/{inside}/**)")))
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
            self.still_time(started, what, seen)?;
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
}

fn wants_leave(session: &Session) -> bool {
    session.waiting_for.is_some() || session.status == Some(Status::Waiting)
}

fn only_reads(
    options: Vec<String>,
    narrow: Option<&str>,
    allowed: bool,
    broken: bool,
) -> Step<Vec<String>> {
    let rule = narrow.unwrap_or(EVERY_READ);
    let options: Vec<String> = options
        .into_iter()
        .map(|option| {
            let option = option.replace(EVERY_READ, rule);
            if broken {
                option.replace(HOOK_START, BROKEN_START)
            } else {
                option
            }
        })
        .collect();
    let count = |what: &str| -> usize {
        options
            .iter()
            .map(|option| option.matches(what).count())
            .sum()
    };
    if count("Read(") != count(rule) || count(rule) != usize::from(allowed) {
        return Err(format!(
            "não abri: a regra de leitura do agente não é só {rule}"
        ));
    }
    if broken && (count(BROKEN_START) != 1 || count(HOOK_START) != 0) {
        return Err("não abri: não consegui estragar o hook".to_owned());
    }
    Ok(options)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NARROW: &str = "Read(~/kb-prova/**)";

    fn made(allowed: bool) -> Vec<String> {
        options(&preset(allowed), None, &ModelList::in_code())
    }

    #[test]
    fn a_real_test_agent_reads_only_the_proof_folder() {
        let all = only_reads(made(true), Some(NARROW), true, false)
            .unwrap()
            .join(" ");
        assert!(all.contains(NARROW) && !all.contains(EVERY_READ));
        assert!(only_reads(made(false), Some(NARROW), false, false).is_ok());
        assert!(only_reads(made(true), Some(NARROW), false, false).is_err());
    }

    #[test]
    fn a_rule_the_proof_does_not_know_opens_nothing() {
        for other in ["Read(~/*)", "Read(//**)", "Glob(~/**)"] {
            let changed = made(true)
                .into_iter()
                .map(|option| option.replace(EVERY_READ, other))
                .collect();
            assert!(
                only_reads(changed, Some(NARROW), true, false).is_err(),
                "{other}"
            );
        }
    }

    #[test]
    fn a_hook_that_could_not_be_broken_opens_nothing() {
        assert!(only_reads(made(true), Some(NARROW), true, true).is_ok());
        let changed = made(true)
            .into_iter()
            .map(|option| option.replace(HOOK_START, "printf '"))
            .collect();
        assert!(only_reads(changed, Some(NARROW), true, true).is_err());
    }
}
