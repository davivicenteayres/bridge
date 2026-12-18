use std::fmt;
use std::sync::Arc;

use serde::Serialize;

use super::client::{EloClient, EloError};
use super::pair::key_digest;

pub const MAC_KEY_NAME: &str = "windows-hello";
pub const DEMO_CODE: &str = "116619";

pub trait HelloKeys: Send + Sync + 'static {
    type Error: fmt::Display + Send + 'static;

    fn supported(&self) -> bool;
    fn public_key(&self) -> Result<Option<Vec<u8>>, Self::Error>;
    fn create_key(&self) -> Result<Vec<u8>, Self::Error>;
    fn delete_key(&self) -> Result<(), Self::Error>;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyState {
    pub supported: bool,
    pub has_key: bool,
    pub sha256: Option<String>,
    pub problem: Option<String>,
}

impl KeyState {
    #[must_use]
    pub const fn without_key(supported: bool) -> Self {
        Self {
            supported,
            has_key: false,
            sha256: None,
            problem: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PairProblem {
    NoLink,
    MacTooOld,
    NoHello,
    Hello(String),
    Refused(String),
    TimedOut,
    Link,
}

impl fmt::Display for PairProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoLink => write!(
                f,
                "O elo com o Mac não está ligado. Ligue nos Ajustes da Bridge do Mac e tente de novo."
            ),
            Self::MacTooOld => write!(
                f,
                "A Bridge do Mac ainda não aceita registro. Atualize a Bridge do Mac."
            ),
            Self::NoHello => write!(
                f,
                "Este Windows não tem o Windows Hello configurado. Configure um PIN ou a biometria nos Ajustes do Windows."
            ),
            Self::Hello(why) => write!(f, "Não deu pra usar o Windows Hello: {why}."),
            Self::Refused(why) => write!(f, "{why}"),
            Self::TimedOut => write!(f, "O Mac não respondeu ao registro. Tente de novo."),
            Self::Link => write!(f, "O elo caiu no meio do registro. Tente de novo."),
        }
    }
}

impl From<EloError> for PairProblem {
    fn from(error: EloError) -> Self {
        match error {
            EloError::Refused(failure) => Self::Refused(failure.message),
            EloError::TimedOut | EloError::Silent => Self::TimedOut,
            _ => Self::Link,
        }
    }
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, PairProblem> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| PairProblem::Hello("a chamada parou no meio".to_owned()))
}

pub async fn key_state<K: HelloKeys>(keys: &Arc<K>) -> KeyState {
    let keys = Arc::clone(keys);
    blocking(move || {
        if !keys.supported() {
            return KeyState::without_key(false);
        }
        match keys.public_key() {
            Ok(found) => KeyState {
                supported: true,
                has_key: found.is_some(),
                sha256: found.as_deref().map(key_digest),
                problem: None,
            },
            Err(why) => KeyState {
                supported: true,
                has_key: false,
                sha256: None,
                problem: Some(why.to_string()),
            },
        }
    })
    .await
    .unwrap_or(KeyState::without_key(false))
}

pub async fn remove_key<K: HelloKeys>(keys: &Arc<K>) -> Result<KeyState, PairProblem> {
    let removing = Arc::clone(keys);
    blocking(move || {
        removing
            .delete_key()
            .map_err(|why| PairProblem::Hello(why.to_string()))
    })
    .await??;
    Ok(key_state(keys).await)
}

pub async fn register<K: HelloKeys>(
    client: Option<EloClient>,
    keys: &Arc<K>,
    again: bool,
) -> Result<String, PairProblem> {
    let client = client.ok_or(PairProblem::NoLink)?;
    if !client
        .mac()
        .actions
        .iter()
        .any(|action| action == "elo.pair")
    {
        return Err(PairProblem::MacTooOld);
    }
    let keys = Arc::clone(keys);
    let spki = blocking(move || {
        if !keys.supported() {
            return Err(PairProblem::NoHello);
        }
        if again {
            keys.delete_key()
                .map_err(|why| PairProblem::Hello(why.to_string()))?;
        } else if let Some(spki) = keys
            .public_key()
            .map_err(|why| PairProblem::Hello(why.to_string()))?
        {
            return Ok(spki);
        }
        keys.create_key()
            .map_err(|why| PairProblem::Hello(why.to_string()))
    })
    .await??;
    Ok(client.pair(MAC_KEY_NAME, &spki).await?)
}
