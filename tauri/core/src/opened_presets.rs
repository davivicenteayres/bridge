use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::agents::is_attach_id;

const KEPT: usize = 500;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Entry {
    preset: String,
    #[serde(rename = "openedAt")]
    opened_at: f64,
}

pub struct OpenedPresets {
    path: PathBuf,
}

impl OpenedPresets {
    pub const fn at(path: PathBuf) -> Self {
        Self { path }
    }

    fn entries(&self) -> BTreeMap<String, Entry> {
        std::fs::read(&self.path)
            .ok()
            .and_then(|text| serde_json::from_slice(&text).ok())
            .unwrap_or_default()
    }

    pub fn presets(&self) -> impl Fn(&str) -> Option<String> + use<> {
        let entries = self.entries();
        move |session_id| {
            let entry = entries.get(session_id.get(..8)?)?;
            Some(entry.preset.clone())
        }
    }

    pub fn preset_of(&self, session_id: &str) -> Option<String> {
        self.presets()(session_id)
    }

    pub fn remember(&self, short_id: &str, preset: &str, now_seconds: f64) -> bool {
        if !is_attach_id(short_id) {
            return false;
        }
        let mut entries = self.entries();
        entries.insert(
            short_id.to_owned(),
            Entry {
                preset: preset.to_owned(),
                opened_at: now_seconds,
            },
        );
        while entries.len() > KEPT {
            let Some(oldest) = entries
                .iter()
                .min_by(|a, b| a.1.opened_at.total_cmp(&b.1.opened_at))
                .map(|(id, _)| id.clone())
            else {
                break;
            };
            entries.remove(&oldest);
        }
        self.write(&entries).is_ok()
    }

    fn write(&self, entries: &BTreeMap<String, Entry>) -> std::io::Result<()> {
        let text = serde_json::to_string_pretty(entries)?;
        if let Some(folder) = self.path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let temporary = self
            .path
            .with_extension(format!("json.{}.tmp", std::process::id()));
        std::fs::write(&temporary, text)?;
        std::fs::rename(&temporary, &self.path).inspect_err(|_| {
            drop(std::fs::remove_file(&temporary));
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{KEPT, OpenedPresets};

    #[test]
    fn the_preset_of_each_opened_agent_is_kept_and_the_oldest_leave_first() {
        let folder = std::env::temp_dir().join(format!("kb-opened-{}", std::process::id()));
        let store = OpenedPresets::at(folder.join("inner").join("opened-presets.json"));
        let session = "5af853de-38d0-483b-94c0-0f58eb87dc79";
        assert_eq!(store.preset_of(session), None);
        assert!(!store.remember("../x", "builder", 1.0));
        assert!(store.remember("5af853de", "builder", 1.0));
        assert_eq!(store.preset_of(session).as_deref(), Some("builder"));
        assert_eq!(store.preset_of("é"), None);
        for n in 0..KEPT {
            assert!(store.remember(
                &format!("{n:08x}"),
                "lead",
                2.0 + f64::from(u32::try_from(n).unwrap())
            ));
        }
        assert_eq!(store.preset_of(session), None);
        assert_eq!(store.entries().len(), KEPT);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}

#[cfg(test)]
mod kept_by_earlier {
    use super::*;
    use crate::frozen;

    #[test]
    fn who_opened_with_what_kept_by_every_earlier_bridge_still_reads() {
        let entry = Entry {
            preset: "docs".to_owned(),
            opened_at: 1_000_000.5,
        };
        let now = BTreeMap::from([("4c86d518".to_owned(), entry)]);
        frozen::still_reads("opened-presets", &now);
    }
}
