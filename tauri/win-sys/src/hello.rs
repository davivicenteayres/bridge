use std::fmt;

use windows::Security::Credentials::{
    KeyCredential, KeyCredentialCreationOption, KeyCredentialManager, KeyCredentialStatus,
};
use windows::Security::Cryptography::Core::CryptographicPublicKeyBlobType;
use windows::Security::Cryptography::CryptographicBuffer;
use windows::Storage::Streams::IBuffer;
use windows::core::{Array, HSTRING};

pub const HELLO_KEY: &str = "kiwibridge-elo";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HelloError {
    Unsupported,
    NoKey,
    Canceled,
    Locked,
    Failed(String),
}

impl fmt::Display for HelloError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported => write!(f, "o Windows Hello não está configurado neste Windows"),
            Self::NoKey => write!(f, "a chave da Bridge não existe no Windows Hello"),
            Self::Canceled => write!(f, "o pedido do Windows Hello foi cancelado"),
            Self::Locked => write!(f, "o Windows Hello está bloqueado por tentativas erradas"),
            Self::Failed(why) => write!(f, "o Windows Hello falhou: {why}"),
        }
    }
}

impl std::error::Error for HelloError {}

impl From<windows::core::Error> for HelloError {
    fn from(error: windows::core::Error) -> Self {
        Self::Failed(error.message())
    }
}

fn refusal(status: KeyCredentialStatus) -> HelloError {
    match status {
        KeyCredentialStatus::NotFound => HelloError::NoKey,
        KeyCredentialStatus::UserCanceled | KeyCredentialStatus::UserPrefersPassword => {
            HelloError::Canceled
        }
        KeyCredentialStatus::SecurityDeviceLocked => HelloError::Locked,
        other => HelloError::Failed(format!("status {}", other.0)),
    }
}

fn bytes(buffer: &IBuffer) -> Result<Vec<u8>, HelloError> {
    let mut out = Array::<u8>::new();
    CryptographicBuffer::CopyToByteArray(buffer, &mut out)?;
    Ok(out.to_vec())
}

fn spki(key: &KeyCredential) -> Result<Vec<u8>, HelloError> {
    bytes(
        &key.RetrievePublicKeyWithBlobType(
            CryptographicPublicKeyBlobType::X509SubjectPublicKeyInfo,
        )?,
    )
}

fn open(name: &str) -> Result<KeyCredential, HelloError> {
    let found = KeyCredentialManager::OpenAsync(&HSTRING::from(name))?.join()?;
    match found.Status()? {
        KeyCredentialStatus::Success => Ok(found.Credential()?),
        status => Err(refusal(status)),
    }
}

pub fn hello_supported() -> Result<bool, HelloError> {
    Ok(KeyCredentialManager::IsSupportedAsync()?.join()?)
}

pub fn create_key(name: &str) -> Result<Vec<u8>, HelloError> {
    if !hello_supported()? {
        return Err(HelloError::Unsupported);
    }
    let created = KeyCredentialManager::RequestCreateAsync(
        &HSTRING::from(name),
        KeyCredentialCreationOption::ReplaceExisting,
    )?
    .join()?;
    match created.Status()? {
        KeyCredentialStatus::Success => spki(&created.Credential()?),
        status => Err(refusal(status)),
    }
}

pub fn public_key(name: &str) -> Result<Option<Vec<u8>>, HelloError> {
    match open(name) {
        Ok(key) => spki(&key).map(Some),
        Err(HelloError::NoKey) => Ok(None),
        Err(error) => Err(error),
    }
}

pub fn sign(name: &str, text: &[u8]) -> Result<Vec<u8>, HelloError> {
    let key = open(name)?;
    let signed = key
        .RequestSignAsync(&CryptographicBuffer::CreateFromByteArray(text)?)?
        .join()?;
    match signed.Status()? {
        KeyCredentialStatus::Success => bytes(&signed.Result()?),
        status => Err(refusal(status)),
    }
}

pub fn delete_key(name: &str) -> Result<(), HelloError> {
    match KeyCredentialManager::DeleteAsync(&HSTRING::from(name))?.join() {
        Ok(()) => Ok(()),
        Err(_) if matches!(open(name), Err(HelloError::NoKey)) => Ok(()),
        Err(error) => Err(error.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_refusal_says_what_the_person_can_do() {
        assert_eq!(refusal(KeyCredentialStatus::NotFound), HelloError::NoKey);
        assert_eq!(
            refusal(KeyCredentialStatus::UserCanceled),
            HelloError::Canceled
        );
        assert_eq!(
            refusal(KeyCredentialStatus::UserPrefersPassword),
            HelloError::Canceled
        );
        assert_eq!(
            refusal(KeyCredentialStatus::SecurityDeviceLocked),
            HelloError::Locked
        );
        assert_eq!(
            refusal(KeyCredentialStatus::UnknownError),
            HelloError::Failed("status 1".into())
        );
    }

    #[test]
    fn asking_if_hello_is_there_never_opens_a_dialog() {
        assert!(hello_supported().is_ok());
    }

    #[test]
    fn a_key_that_does_not_exist_has_no_public_key_and_deleting_it_is_fine() {
        let name = format!("kiwibridge-test-{}", std::process::id());
        assert_eq!(public_key(&name), Ok(None));
        assert_eq!(delete_key(&name), Ok(()));
    }

    #[test]
    fn bytes_go_through_a_windows_buffer_unchanged() {
        let text = "kiwibridge-elo-action-v1\naction:mac.park\nnonce:ç\n".as_bytes();
        let buffer = CryptographicBuffer::CreateFromByteArray(text).unwrap();
        assert_eq!(bytes(&buffer).unwrap(), text);
    }
}
