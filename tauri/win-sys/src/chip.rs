use std::fmt;
use std::ptr::null;

use windows_sys::Win32::Foundation::{
    NTE_BAD_KEYSET, NTE_DEVICE_NOT_FOUND, NTE_DEVICE_NOT_READY, NTE_EXISTS, NTE_NOT_FOUND,
};
use windows_sys::Win32::Security::Cryptography::{
    BCRYPT_ECCPUBLIC_BLOB, BCRYPT_ECDSA_PUBLIC_P256_MAGIC, MS_PLATFORM_CRYPTO_PROVIDER,
    NCRYPT_ECDSA_P256_ALGORITHM, NCRYPT_SILENT_FLAG, NCryptCreatePersistedKey, NCryptDeleteKey,
    NCryptExportKey, NCryptFinalizeKey, NCryptFreeObject, NCryptOpenKey, NCryptOpenStorageProvider,
    NCryptSignHash,
};
use windows_sys::core::{HRESULT, PCWSTR};

pub const ORDER_KEYS: &str = "kiwibridge-orders-";
const HALF: usize = 32;
const BLOB: usize = 8 + 2 * HALF;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChipError {
    NoChip,
    NoKey,
    Exists,
    Failed(HRESULT),
}

impl fmt::Display for ChipError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoChip => write!(f, "este Windows não tem um chip de segurança pronto (TPM)"),
            Self::NoKey => write!(f, "a chave de ordens da Bridge não existe no chip"),
            Self::Exists => write!(f, "a chave de ordens da Bridge já existe no chip"),
            Self::Failed(code) => write!(f, "o chip de segurança falhou: {code:#010x}"),
        }
    }
}

impl std::error::Error for ChipError {}

const fn check(result: HRESULT) -> Result<(), ChipError> {
    match result {
        0 => Ok(()),
        NTE_DEVICE_NOT_READY | NTE_DEVICE_NOT_FOUND => Err(ChipError::NoChip),
        NTE_BAD_KEYSET | NTE_NOT_FOUND => Err(ChipError::NoKey),
        NTE_EXISTS => Err(ChipError::Exists),
        other => Err(ChipError::Failed(other)),
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

struct Handle(usize);

impl Handle {
    fn provider(name: PCWSTR) -> Result<Self, ChipError> {
        let mut handle = 0;
        // SAFETY: `name` is a constant that ends with a zero, and `handle` is a local the call writes.
        check(unsafe { NCryptOpenStorageProvider(&raw mut handle, name, 0) })?;
        Ok(Self(handle))
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: the handle came from NCrypt, belongs to this value alone and is freed once.
        unsafe { NCryptFreeObject(self.0) };
    }
}

pub struct ChipKey(Handle);

impl ChipKey {
    pub fn create(name: &str) -> Result<Self, ChipError> {
        Self::create_in(MS_PLATFORM_CRYPTO_PROVIDER, name)
    }

    pub fn open(name: &str) -> Result<Self, ChipError> {
        Self::open_in(MS_PLATFORM_CRYPTO_PROVIDER, name)
    }

    fn create_in(provider: PCWSTR, name: &str) -> Result<Self, ChipError> {
        let provider = Handle::provider(provider)?;
        let name = wide(name);
        let mut handle = 0;
        // SAFETY: the provider is open, both texts end with a zero, and `handle` is a local the call writes.
        check(unsafe {
            NCryptCreatePersistedKey(
                provider.0,
                &raw mut handle,
                NCRYPT_ECDSA_P256_ALGORITHM,
                name.as_ptr(),
                0,
                0,
            )
        })?;
        let key = Self(Handle(handle));
        // SAFETY: the key was just created, is owned here and was not finalized yet.
        check(unsafe { NCryptFinalizeKey(key.0.0, NCRYPT_SILENT_FLAG) })?;
        Ok(key)
    }

    fn open_in(provider: PCWSTR, name: &str) -> Result<Self, ChipError> {
        let provider = Handle::provider(provider)?;
        let name = wide(name);
        let mut handle = 0;
        // SAFETY: the provider is open, `name` ends with a zero, and `handle` is a local the call writes.
        check(unsafe {
            NCryptOpenKey(
                provider.0,
                &raw mut handle,
                name.as_ptr(),
                0,
                NCRYPT_SILENT_FLAG,
            )
        })?;
        Ok(Self(Handle(handle)))
    }

    pub fn public_point(&self) -> Result<[u8; 1 + 2 * HALF], ChipError> {
        let mut blob = [0; BLOB];
        let mut written = 0;
        // SAFETY: the key is open, `blob` has the length given, and `written` is a local the call writes.
        check(unsafe {
            NCryptExportKey(
                self.0.0,
                0,
                BCRYPT_ECCPUBLIC_BLOB,
                null(),
                blob.as_mut_ptr(),
                BLOB as u32,
                &raw mut written,
                NCRYPT_SILENT_FLAG,
            )
        })?;
        let is_p256 = blob.starts_with(&BCRYPT_ECDSA_PUBLIC_P256_MAGIC.to_le_bytes())
            && written as usize == BLOB;
        if !is_p256 {
            return Err(ChipError::NoKey);
        }
        let mut point = [4; 1 + 2 * HALF];
        point[1..].copy_from_slice(&blob[8..]);
        Ok(point)
    }

    pub fn sign_hash(&self, hash: &[u8; 32]) -> Result<[u8; 2 * HALF], ChipError> {
        let mut signature = [0; 2 * HALF];
        let mut written = 0;
        // SAFETY: the key is open, `hash` and `signature` have the lengths given, and `written` is a local the call writes.
        check(unsafe {
            NCryptSignHash(
                self.0.0,
                null(),
                hash.as_ptr(),
                hash.len() as u32,
                signature.as_mut_ptr(),
                signature.len() as u32,
                &raw mut written,
                NCRYPT_SILENT_FLAG,
            )
        })?;
        if written as usize == signature.len() {
            Ok(signature)
        } else {
            Err(ChipError::Failed(0))
        }
    }

    pub fn delete(self) -> Result<(), ChipError> {
        // SAFETY: the key is open and owned here.
        check(unsafe { NCryptDeleteKey(self.0.0, NCRYPT_SILENT_FLAG) })?;
        std::mem::forget(self);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use aws_lc_rs::digest::{SHA256, digest};
    use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED, UnparsedPublicKey};
    use windows_sys::Win32::Security::Cryptography::MS_KEY_STORAGE_PROVIDER;

    use super::*;

    fn name(of: &str) -> String {
        format!("kiwibridge-test-{of}-{}", std::process::id())
    }

    fn signs_what_others_verify(key: &ChipKey) {
        let hash: [u8; 32] = digest(&SHA256, b"see").as_ref().try_into().unwrap();
        let signature = key.sign_hash(&hash).unwrap();
        let point = key.public_point().unwrap();
        let public = UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, point);
        assert!(public.verify(b"see", &signature).is_ok());
        assert!(public.verify(b"stop", &signature).is_err());
    }

    #[test]
    fn a_key_is_made_once_comes_back_the_same_and_goes_away() {
        let (store, name) = (MS_KEY_STORAGE_PROVIDER, name("software"));
        assert_eq!(ChipKey::open_in(store, &name).err(), Some(ChipError::NoKey));
        let made = ChipKey::create_in(store, &name).unwrap();
        signs_what_others_verify(&made);
        assert_eq!(
            ChipKey::create_in(store, &name).err(),
            Some(ChipError::Exists)
        );
        let again = ChipKey::open_in(store, &name).unwrap();
        assert_eq!(again.public_point(), made.public_point());
        drop(made);
        again.delete().unwrap();
        assert_eq!(ChipKey::open_in(store, &name).err(), Some(ChipError::NoKey));
    }

    #[test]
    fn the_chip_signs_or_says_there_is_none_and_never_falls_to_software() {
        match ChipKey::create(&name("chip")) {
            Ok(key) => {
                signs_what_others_verify(&key);
                println!("this computer has a chip, and it signed");
                key.delete().unwrap();
            }
            Err(why) => {
                println!("this computer has no chip: {why}");
                assert_eq!(why, ChipError::NoChip);
            }
        }
    }
}
