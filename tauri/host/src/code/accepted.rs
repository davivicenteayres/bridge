use std::path::Path;

use serde::{Deserialize, Serialize};

use super::repo::Sha;
use crate::kept;
use crate::order::Base64Bytes;

const FILE: &str = "accepted-orders.json";
const MOST: usize = 200;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Accepted {
    repo: Sha,
    sha256: Base64Bytes<32>,
}

impl Accepted {
    fn of(roots: &[Sha], sha256: Base64Bytes<32>) -> Option<Self> {
        let repo = roots.iter().min()?.clone();
        Some(Self { repo, sha256 })
    }
}

pub fn is_known(folder: &Path, roots: &[Sha], sha256: Base64Bytes<32>) -> bool {
    let all: Vec<Accepted> = kept::read(folder, FILE).unwrap_or_default();
    Accepted::of(roots, sha256).is_some_and(|one| all.contains(&one))
}

pub fn remember(folder: &Path, roots: &[Sha], sha256: Base64Bytes<32>) {
    let Some(one) = Accepted::of(roots, sha256) else {
        return;
    };
    let mut all: Vec<Accepted> = kept::read(folder, FILE).unwrap_or_default();
    all.retain(|it| *it != one);
    all.push(one);
    let from = all.len().saturating_sub(MOST);
    if let Ok(bytes) = serde_json::to_vec(&all[from..])
        && kept::write(folder, FILE, &bytes).is_err()
    {
        eprintln!("bridge-host: não consegui guardar o que foi aceito.");
    }
}

#[cfg(test)]
mod kept_by_earlier {
    use super::*;
    use crate::frozen;

    #[test]
    fn what_was_accepted_with_every_earlier_bridge_still_reads() {
        let now = [Accepted {
            repo: Sha::new(&"ab".repeat(20)).unwrap(),
            sha256: Base64Bytes([3; 32]),
        }];
        frozen::still_reads("accepted-orders", &now.to_vec());
    }
}
