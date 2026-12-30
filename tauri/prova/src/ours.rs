use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Mutex;

use bridge_core::sessions::{
    MessageOutcome, OpenAsk, OpenOutcome, PersonStep, Session, SessionList, SessionStart, Sessions,
    open,
};
use bridge_core::{ModelList, Preset};
use serde::{Deserialize, Serialize};

pub const NOT_OURS: &str = "esse agente não foi aberto por esta prova, então não lhe toco";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Agent {
    pub short_id: String,
    pub session_id: String,
}

#[derive(Default)]
pub struct Sent(Mutex<HashSet<String>>);

impl Sent {
    pub fn note(&self, id: &str) {
        if let Ok(mut sent) = self.0.lock() {
            sent.insert(id.to_owned());
        }
    }

    pub fn has(&self, id: Option<&str>) -> bool {
        id.is_some_and(|id| self.0.lock().map_or(true, |sent| sent.contains(id)))
    }
}

pub struct Ours {
    sessions: Sessions,
    file: PathBuf,
    agents: Vec<Agent>,
    sent: Sent,
}

pub struct New<'a> {
    pub preset: &'a Preset,
    pub models: &'a ModelList,
    pub folder: &'a str,
    pub name: &'a str,
    pub message: &'a str,
    pub options: Option<Vec<String>>,
}

impl Ours {
    pub fn new(sessions: Sessions, file: PathBuf) -> Result<Self, String> {
        let agents = match std::fs::read(&file) {
            Ok(text) => serde_json::from_slice(&text)
                .map_err(|error| format!("não li a lista dos agentes da prova: {error}"))?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(error) => return Err(format!("não li a lista dos agentes da prova: {error}")),
        };
        Ok(Self {
            sessions,
            file,
            agents,
            sent: Sent::default(),
        })
    }

    pub const fn sent(&self) -> &Sent {
        &self.sent
    }

    pub fn knows(&self, session: &Session) -> bool {
        self.agents.iter().any(|agent| {
            session.short_id.as_ref() == Some(&agent.short_id)
                || session.session_id.as_ref() == Some(&agent.session_id)
        })
    }

    pub fn left(&self) -> usize {
        self.agents.len()
    }

    fn keep(&self) -> Result<(), String> {
        serde_json::to_vec(&self.agents)
            .and_then(|text| std::fs::write(&self.file, text).map_err(serde_json::Error::io))
            .map_err(|error| format!("não gravei a lista dos agentes da prova: {error}"))
    }

    fn mine(&self, id: &str) -> Result<&Agent, String> {
        self.agents
            .iter()
            .find(|agent| agent.short_id == id || agent.session_id == id)
            .ok_or_else(|| NOT_OURS.to_owned())
    }

    pub async fn list(&self) -> Result<Vec<Session>, String> {
        let SessionList {
            sessions, problem, ..
        } = self.sessions.list().await;
        problem.map_or(Ok(sessions), Err)
    }

    pub async fn open(&mut self, new: New<'_>) -> Result<Agent, String> {
        let trusts = HashSet::from([PersonStep::TrustFolder]);
        let before: HashSet<Option<String>> = self
            .list()
            .await?
            .into_iter()
            .map(|session| session.short_id)
            .collect();
        let short_id = match new.options {
            None => {
                let ask = OpenAsk {
                    preset: new.preset,
                    models: new.models,
                    mcp_config: None,
                    folder: new.folder,
                    name: new.name,
                    message: new.message,
                    accepts: trusts,
                };
                match open(&self.sessions, ask).await {
                    OpenOutcome::Started {
                        short_id,
                        note: None,
                        ..
                    } => short_id,
                    OpenOutcome::Started {
                        short_id,
                        note: Some(note),
                        ..
                    } => {
                        self.add(&short_id).await?;
                        return Err(note);
                    }
                    OpenOutcome::NeedsPerson { step, .. } => {
                        return Err(format!("ainda pede a mão de uma pessoa: {step:?}"));
                    }
                    OpenOutcome::Refused { why, .. } => return Err(why),
                }
            }
            Some(options) => {
                let start = SessionStart {
                    name: new.name.to_owned(),
                    folder: new.folder.to_owned(),
                    prompt: (!new.message.is_empty()).then(|| new.message.to_owned()),
                    options,
                };
                self.sessions
                    .accepting(trusts)
                    .start(&start)
                    .await
                    .map_err(|error| error.to_string())?
                    .short_id
            }
        };
        if before.contains(&Some(short_id.clone())) {
            return Err(format!("{short_id} já existia: {NOT_OURS}"));
        }
        self.add(&short_id).await
    }

    async fn add(&mut self, short_id: &str) -> Result<Agent, String> {
        let session_id = self
            .list()
            .await?
            .into_iter()
            .find(|session| session.short_id.as_deref() == Some(short_id))
            .and_then(|session| session.session_id);
        let agent = Agent {
            short_id: short_id.to_owned(),
            session_id: session_id.clone().unwrap_or_default(),
        };
        self.agents.push(agent.clone());
        self.keep()?;
        session_id
            .map(|_| agent)
            .ok_or_else(|| "o agente abriu e não apareceu na lista".to_owned())
    }

    pub async fn look(&self, id: &str) -> Result<Option<Session>, String> {
        let short_id = self.mine(id)?.short_id.clone();
        Ok(self
            .list()
            .await?
            .into_iter()
            .find(|session| session.short_id.as_deref() == Some(short_id.as_str())))
    }

    pub async fn say(&self, id: &str, text: &str) -> Result<MessageOutcome, String> {
        let agent = self.mine(id)?;
        Ok(self.sessions.send(text, &agent.session_id).await)
    }

    pub async fn stop(&self, id: &str) -> Result<(), String> {
        let agent = self.mine(id)?;
        self.sent.note(&agent.short_id);
        self.sessions
            .stop(&agent.short_id)
            .await
            .map_err(|error| error.to_string())
    }

    pub async fn close(&mut self, id: &str) -> Result<(), String> {
        let agent = self.mine(id)?.clone();
        match self.look(id).await? {
            Some(session) if session.is_alive() => {
                self.stop(id).await?;
                self.remove(&agent).await?;
            }
            Some(_) => self.remove(&agent).await?,
            None => {}
        }
        self.agents.retain(|kept| *kept != agent);
        self.keep()
    }

    async fn remove(&self, agent: &Agent) -> Result<(), String> {
        self.sent.note(&agent.short_id);
        self.sessions
            .remove(&agent.short_id)
            .await
            .map_err(|error| error.to_string())
    }

    pub async fn close_all(&mut self) -> Result<(), String> {
        let mut problems = Vec::new();
        for agent in self.agents.clone() {
            if let Err(why) = self.close(&agent.short_id).await {
                problems.push(format!("{}: {why}", agent.short_id));
            }
        }
        if problems.is_empty() {
            Ok(())
        } else {
            Err(problems.join("; "))
        }
    }
}
