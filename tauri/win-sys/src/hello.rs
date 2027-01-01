use std::fmt;

use windows::Security::Credentials::{
    KeyCredential, KeyCredentialCreationOption, KeyCredentialManager, KeyCredentialStatus,
};
use windows::Security::Cryptography::Core::CryptographicPublicKeyBlobType;
use windows::Security::Cryptography::CryptographicBuffer;
use windows::Storage::Streams::IBuffer;
use windows::core::{Array, HSTRING};

pub const HELLO_KEY: &str = "kiwibridge-elo";
const CONFIRM_KEY: &str = "kiwibridge-confirmacao-";
const CONFIRM_HEADERS: [&str; 4] = [
    "kiwibridge-host-confirm-v1\n",
    "kiwibridge-host-pass-v1\n",
    "kiwibridge-host-join-v1\n",
    "kiwibridge-host-stand-v1\n",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HelloError {
    Unsupported,
    Exists,
    NoKey,
    Canceled,
    Locked,
    Failed(String),
}

impl fmt::Display for HelloError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported => write!(f, "o Windows Hello não está configurado neste Windows"),
            Self::Exists => write!(f, "a chave da Bridge já existe no Windows Hello"),
            Self::NoKey => write!(f, "a chave da Bridge não existe no Windows Hello"),
            Self::Canceled => write!(f, "o pedido foi cancelado"),
            Self::Locked => write!(f, "o Windows Hello está bloqueado por tentativas erradas"),
            Self::Failed(why) => write!(f, "o Windows Hello falhou: {why}"),
        }
    }
}

impl HelloError {
    #[must_use]
    pub fn what_happened(&self) -> String {
        match self {
            Self::Unsupported => "não está configurado neste Windows".to_owned(),
            Self::Exists => "já tem a chave da Bridge".to_owned(),
            Self::NoKey => "não tem a chave da Bridge".to_owned(),
            Self::Canceled => "foi cancelado".to_owned(),
            Self::Locked => "está bloqueado por tentativas erradas".to_owned(),
            Self::Failed(why) => format!("falhou ({why})"),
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
        KeyCredentialStatus::CredentialAlreadyExists => HelloError::Exists,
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

pub fn create_key() -> Result<Vec<u8>, HelloError> {
    create_named(HELLO_KEY)
}

pub fn public_key() -> Result<Option<Vec<u8>>, HelloError> {
    public_key_named(HELLO_KEY)
}

pub fn sign(text: &[u8]) -> Result<Vec<u8>, HelloError> {
    sign_named(HELLO_KEY, text)
}

pub fn delete_key() -> Result<(), HelloError> {
    delete_named(HELLO_KEY)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BridgeName(String);

impl BridgeName {
    pub fn new(text: &str) -> Option<Self> {
        let is_one = text.len() == 32
            && text
                .bytes()
                .all(|digit| matches!(digit, b'0'..=b'9' | b'a'..=b'f'));
        is_one.then(|| Self(format!("{CONFIRM_KEY}{text}")))
    }
}

pub fn create_confirm_key(bridge: &BridgeName) -> Result<Vec<u8>, HelloError> {
    create_named(&bridge.0)
}

pub fn confirm_public_key(bridge: &BridgeName) -> Result<Option<Vec<u8>>, HelloError> {
    public_key_named(&bridge.0)
}

pub fn confirm(bridge: &BridgeName, text: &str) -> Result<Vec<u8>, HelloError> {
    if !is_confirmation(text) {
        return Err(HelloError::Failed(
            "o texto não é uma confirmação".to_owned(),
        ));
    }
    sign_named(&bridge.0, text.as_bytes())
}

pub fn delete_confirm_key(bridge: &BridgeName) -> Result<(), HelloError> {
    delete_named(&bridge.0)
}

fn is_confirmation(text: &str) -> bool {
    CONFIRM_HEADERS
        .iter()
        .any(|header| text.starts_with(header))
}

fn create_named(name: &str) -> Result<Vec<u8>, HelloError> {
    if !hello_supported()? {
        return Err(HelloError::Unsupported);
    }
    let created = KeyCredentialManager::RequestCreateAsync(
        &HSTRING::from(name),
        KeyCredentialCreationOption::FailIfExists,
    )?
    .join()?;
    match created.Status()? {
        KeyCredentialStatus::Success => spki(&created.Credential()?),
        status => Err(refusal(status)),
    }
}

fn public_key_named(name: &str) -> Result<Option<Vec<u8>>, HelloError> {
    match open(name) {
        Ok(key) => spki(&key).map(Some),
        Err(HelloError::NoKey) => Ok(None),
        Err(error) => Err(error),
    }
}

fn sign_named(name: &str, text: &[u8]) -> Result<Vec<u8>, HelloError> {
    let key = open(name)?;
    let signed = key
        .RequestSignAsync(&CryptographicBuffer::CreateFromByteArray(text)?)?
        .join()?;
    match signed.Status()? {
        KeyCredentialStatus::Success => bytes(&signed.Result()?),
        status => Err(refusal(status)),
    }
}

fn delete_named(name: &str) -> Result<(), HelloError> {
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
    fn what_happened_follows_the_windows_hello_without_naming_it_again() {
        for error in [
            HelloError::Unsupported,
            HelloError::Exists,
            HelloError::NoKey,
            HelloError::Canceled,
            HelloError::Locked,
            HelloError::Failed("o dispositivo não respondeu".to_owned()),
        ] {
            let words = error.what_happened();
            assert!(!words.contains("Windows Hello"), "{words}");
            assert!(!words.starts_with("o "), "{words}");
        }
        assert_eq!(
            HelloError::Locked.what_happened(),
            "está bloqueado por tentativas erradas"
        );
    }

    #[test]
    fn each_refusal_says_what_the_person_can_do() {
        assert_eq!(refusal(KeyCredentialStatus::NotFound), HelloError::NoKey);
        assert_eq!(
            refusal(KeyCredentialStatus::CredentialAlreadyExists),
            HelloError::Exists
        );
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
    fn the_key_of_confirmation_is_another_and_signs_nothing_else() {
        let bridge = BridgeName::new(&"a1".repeat(16)).unwrap();
        let other = BridgeName::new(&"b2".repeat(16)).unwrap();
        assert_ne!(bridge, other);
        assert!(!bridge.0.starts_with(HELLO_KEY));
        assert_eq!(confirm_public_key(&bridge), Ok(None));
        for text in ["", "../x", &"A1".repeat(16), &"a".repeat(33)] {
            assert_eq!(BridgeName::new(text), None);
        }
        for header in CONFIRM_HEADERS {
            assert!(is_confirmation(&format!("{header}from:a\n")));
        }
        for text in [
            "",
            "kiwibridge-elo-action-v1\n",
            "kiwibridge-host-order-v1\nfrom:a\n",
            "kiwibridge-host-list-v1\nfrom:a\n",
        ] {
            assert!(
                matches!(confirm(&bridge, text), Err(HelloError::Failed(_))),
                "{text}"
            );
        }
    }

    #[test]
    fn asking_if_hello_is_there_never_opens_a_dialog() {
        assert!(hello_supported().is_ok());
    }

    #[test]
    fn a_key_that_does_not_exist_has_no_public_key_and_deleting_it_is_fine() {
        let name = format!("kiwibridge-test-{}", std::process::id());
        assert_eq!(public_key_named(&name), Ok(None));
        assert_eq!(delete_named(&name), Ok(()));
    }

    #[test]
    fn bytes_go_through_a_windows_buffer_unchanged() {
        let text = "kiwibridge-elo-action-v1\naction:mac.park\nnonce:ç\n".as_bytes();
        let buffer = CryptographicBuffer::CreateFromByteArray(text).unwrap();
        assert_eq!(bytes(&buffer).unwrap(), text);
    }
}
