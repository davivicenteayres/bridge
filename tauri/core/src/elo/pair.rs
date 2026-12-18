use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use sha2::{Digest, Sha256};

pub fn key_digest(spki: &[u8]) -> String {
    Sha256::digest(spki)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub fn pair_code(spki: &[u8], pair_nonce: &str) -> Option<String> {
    let nonce = URL_SAFE_NO_PAD.decode(pair_nonce).ok()?;
    if nonce.len() != 32 {
        return None;
    }
    let mut hash = Sha256::new();
    hash.update(spki);
    hash.update(&nonce);
    let hash = hash.finalize();
    let number = hash
        .iter()
        .take(4)
        .fold(0u32, |n, byte| (n << 8) | u32::from(*byte));
    Some(format!("{:06}", number % 1_000_000))
}

#[cfg(test)]
mod tests {
    use base64::engine::general_purpose::STANDARD;

    use super::*;

    const SPKI: &str = "MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEAtQJf7nh6P+MgrzGzRvbxbd+wIsSB2rl215/WrFtV3xeAjezG5dYrksR7M3kwQTYwLssCH6abfqKMmY+MV5erz4NGaABQ0u61ys+HMcqQbzDU6rqrc6ApluZabUrMTWoKRd5mLYcd4BsvZvErGhjmOCGhn/6ZjTL55b8vRj5By2Ci/9ZQ5KbFk2yS9DnQ4IJfhaX3rP7Yup9czQcAYsYujLHjS+yZqRXwJirwvvvZzI4lMJryeHBvZT/K7A6aXuIShFX0s5bLyN4pBa6yIsEw6QQgZPoPFeMlXJol/5DZkrg8qpu875rzsOxhCOwl+GFqBp76QIEPlg6yZEpNkR0G2wIDAQAB";

    fn spki() -> Vec<u8> {
        STANDARD.decode(SPKI).unwrap()
    }

    #[test]
    fn the_code_is_the_same_the_mac_shows() {
        let nonce = URL_SAFE_NO_PAD.encode((0u8..32).collect::<Vec<u8>>());
        assert_eq!(pair_code(&spki(), &nonce).as_deref(), Some("289956"));
    }

    #[test]
    fn the_code_keeps_its_leading_zeros() {
        let nonce = URL_SAFE_NO_PAD.encode([3u8; 32]);
        assert_eq!(pair_code(&spki(), &nonce).as_deref(), Some("023652"));
    }

    #[test]
    fn a_pair_nonce_that_is_not_32_bytes_in_base64url_gives_no_code() {
        assert_eq!(pair_code(&spki(), &URL_SAFE_NO_PAD.encode([1u8; 31])), None);
        assert_eq!(pair_code(&spki(), "not+base64url/"), None);
        assert_eq!(
            pair_code(&spki(), &format!("{}=", URL_SAFE_NO_PAD.encode([1u8; 32]))),
            None
        );
    }
}
