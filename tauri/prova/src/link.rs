use std::path::Path;
use std::time::{Duration, Instant};

use aws_lc_rs::encoding::AsDer as _;
use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::rsa::KeySize;
use aws_lc_rs::signature::{KeyPair as _, RSA_PKCS1_SHA256, RsaKeyPair};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use bridge_core::elo::{
    Command, EloClient, EloError, Message, NoArgs, Said, Session, Start, connect_within,
    text_to_sign,
};
use serde_json::Value;
use tokio::io::BufReader;

use crate::lines::{Lines, Step, steps};

pub const KEY_NAME: &str = "kb-prova";
const PRESET: &str = "kb-prova";
const KEY_FILE: &str = "chave-de-teste.der";
const RESULT: &str = "elo.txt";
const LOOK_EVERY: Duration = Duration::from_millis(500);
const WAIT: Duration = Duration::from_secs(240);
const HELLO: Duration = Duration::from_secs(60);

fn fresh_key() -> Step<RsaKeyPair> {
    RsaKeyPair::generate(KeySize::Rsa2048).map_err(|_| "não criei a chave de teste".to_owned())
}

fn key(data: &Path) -> Step<RsaKeyPair> {
    let file = data.join(KEY_FILE);
    if let Ok(der) = std::fs::read(&file) {
        return RsaKeyPair::from_pkcs8(&der).map_err(|_| "não li a chave de teste".to_owned());
    }
    let key = fresh_key()?;
    let der = key
        .as_der()
        .map_err(|_| "não guardei a chave de teste".to_owned())?;
    std::fs::write(file, der.as_ref()).map_err(|error| error.to_string())?;
    Ok(key)
}

pub fn public_key(data: &Path) -> Step<String> {
    let spki = key(data)?
        .public_key()
        .as_der()
        .map_err(|_| "não li a chave pública de teste".to_owned())?;
    Ok(STANDARD.encode(spki.as_ref()))
}

fn sign(key: &RsaKeyPair, text: &str) -> Step<Vec<u8>> {
    let mut signature = vec![0; key.public_modulus_len()];
    key.sign(
        &RSA_PKCS1_SHA256,
        &SystemRandom::new(),
        text.as_bytes(),
        &mut signature,
    )
    .map_err(|_| "não assinei".to_owned())?;
    Ok(signature)
}

pub async fn run(data: &Path) -> bool {
    let result = data.join(RESULT);
    std::fs::remove_file(&result).ok();
    let mut lines = Lines::new(Some(result));
    let since = Instant::now();
    let key = match key(data) {
        Ok(key) => key,
        Err(why) => return lines.say("preparar a chave de teste", since, &Err(why)),
    };
    let reader = BufReader::new(tokio::io::stdin());
    let connected = connect_within(reader, tokio::io::stdout(), "kb-prova", Some(HELLO)).await;
    let (client, connection) = match connected {
        Ok(both) => both,
        Err((error, ..)) => {
            return lines.say("falar com o Mac", since, &Err(format!("{error:?}")));
        }
    };
    let mut windows = Windows {
        client,
        key,
        agent: None,
    };
    tokio::select! {
        (error, ..) = connection.serve() => {
            lines.say("manter a ligação com o Mac", since, &Err(format!("{error:?}")));
        }
        () = windows.walk(&mut lines) => {}
    }
    lines.end()
}

struct Windows {
    client: EloClient,
    key: RsaKeyPair,
    agent: Option<String>,
}

fn said(error: &EloError) -> String {
    match error {
        EloError::Refused(failure) => failure.message.clone(),
        other => format!("{other:?}"),
    }
}

fn must_refuse<T>(what: &str, answer: Result<T, EloError>) -> Step {
    match answer {
        Err(EloError::Refused(failure)) if failure.code == "not_allowed" => Ok(()),
        Err(other) => Err(format!(
            "{what}: recusou por outro motivo: {}",
            said(&other)
        )),
        Ok(_) => Err(format!("{what}: o Mac aceitou")),
    }
}

impl Windows {
    async fn walk(&mut self, lines: &mut Lines) {
        steps!(lines,
            "o Mac recusa o que não está assinado, ou está mal assinado" => self.refusals(),
            "o Windows abre no Mac, na pasta padrão e sem Channels" => self.opens(),
            "o Windows manda mensagem a um agente do Mac" => self.sends(),
            "o Windows para um agente do Mac" => self.stops(),
        );
    }

    fn start(name: &str) -> Command {
        Command::SessionStart(Start {
            preset: PRESET.to_owned(),
            project: None,
            name: Some(name.to_owned()),
            message: None,
        })
    }

    async fn signed(&self, command: &Command) -> Step<(String, Vec<u8>)> {
        let challenge = self
            .client
            .challenge(command)
            .await
            .map_err(|error| said(&error))?;
        let text = text_to_sign(command, &challenge).map_err(|error| said(&error))?;
        let signature = sign(&self.key, &text)?;
        Ok((challenge.nonce, signature))
    }

    async fn approve(
        &self,
        command: &Command,
        nonce: &str,
        signature: &[u8],
    ) -> Result<Value, EloError> {
        let raw = self
            .client
            .approved(command, KEY_NAME, nonce, signature, |_| {})
            .await?;
        serde_json::from_str(raw.get()).map_err(|_| EloError::BadResult)
    }

    async fn act(&self, command: &Command) -> Step<Value> {
        let (nonce, signature) = self.signed(command).await?;
        self.approve(command, &nonce, &signature)
            .await
            .map_err(|error| said(&error))
    }

    async fn sessions(&self) -> Step<Vec<Value>> {
        let listed: Value = self
            .client
            .ask(&Command::MacSessions(NoArgs {}))
            .await
            .map_err(|error| said(&error))?;
        Ok(listed["sessions"].as_array().cloned().unwrap_or_default())
    }

    async fn refusals(&self) -> Step {
        let command = Self::start("kb-prova-recusado");
        let before = self.sessions().await?.len();
        must_refuse(
            "sem assinatura",
            self.client.ask_raw(&command, None, |_| {}).await,
        )?;

        let (nonce, _) = self.signed(&command).await?;
        must_refuse(
            "assinatura vazia de sentido",
            self.approve(&command, &nonce, b"nada").await,
        )?;

        let challenge = self
            .client
            .challenge(&command)
            .await
            .map_err(|error| said(&error))?;
        let text = text_to_sign(&command, &challenge).map_err(|error| said(&error))?;
        let other = sign(&fresh_key()?, &text)?;
        must_refuse(
            "assinado por outra chave",
            self.approve(&command, &challenge.nonce, &other).await,
        )?;

        let (nonce, signature) = self.signed(&command).await?;
        let swapped = Self::start("kb-prova-trocado");
        must_refuse(
            "trocado depois de assinado",
            self.approve(&swapped, &nonce, &signature).await,
        )?;
        must_refuse(
            "a mesma aprovação outra vez",
            self.approve(&command, &nonce, &signature).await,
        )?;
        if self.sessions().await?.len() == before {
            Ok(())
        } else {
            Err("um pedido recusado abriu um agente".to_owned())
        }
    }

    async fn opens(&mut self) -> Step {
        let done = self.act(&Self::start("kb-prova-do-windows")).await?;
        let short_id = done["shortID"]
            .as_str()
            .ok_or("o Mac não disse que agente abriu")?
            .to_owned();
        let session = self
            .until("ficar pronto", |session| {
                session["shortID"] == short_id.as_str() && session["state"] == "ready"
            })
            .await?;
        self.agent = session["session"].as_str().map(str::to_owned);
        Ok(())
    }

    fn agent(&self) -> Step<String> {
        self.agent
            .clone()
            .ok_or_else(|| "o Mac não disse qual é a conversa do agente".to_owned())
    }

    async fn sends(&self) -> Step {
        let done = self
            .act(&Command::SessionMessage(Said {
                session: self.agent()?,
                message: Message::new(
                    "Responda só com esta palavra: KB-DO-WINDOWS [kb:diz KB-DO-WINDOWS]",
                ),
            }))
            .await?;
        if ["delivered", "queued"]
            .iter()
            .any(|kind| done["delivery"] == *kind)
        {
            Ok(())
        } else {
            Err(format!("não entrou: {done}"))
        }
    }

    async fn stops(&self) -> Step {
        let session = self.agent()?;
        self.act(&Command::SessionStop(Session {
            session: session.clone(),
        }))
        .await?;
        let started = Instant::now();
        while self
            .sessions()
            .await?
            .iter()
            .any(|seen| seen["session"] == session.as_str() && seen["state"] != "stopped")
        {
            if started.elapsed() > WAIT {
                return Err("esperei e ele não parou".to_owned());
            }
            tokio::time::sleep(LOOK_EVERY).await;
        }
        Ok(())
    }

    async fn until(&self, what: &str, done: impl Fn(&Value) -> bool) -> Step<Value> {
        let started = Instant::now();
        loop {
            if let Some(session) = self.sessions().await?.into_iter().find(&done) {
                return Ok(session);
            }
            if started.elapsed() > WAIT {
                return Err(format!("esperei e ele não chegou a {what}"));
            }
            tokio::time::sleep(LOOK_EVERY).await;
        }
    }
}
