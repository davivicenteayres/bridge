use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use super::kept::{LastMoment, Left};
use super::{Session, State};

#[derive(Clone, Default)]
pub(super) struct Falls(Arc<Mutex<HashMap<String, Option<LastMoment>>>>);

impl Falls {
    pub(super) fn remember(&self, home: Option<&Path>, sessions: &[Session]) {
        let Some(home) = home else { return };
        let mut seen = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        for session in sessions {
            let Some(id) = session.short_id.as_deref() else {
                continue;
            };
            if session.state != Some(State::Failed) || session.is_alive() {
                seen.remove(id);
            } else if crate::agents::is_attach_id(id) && !seen.contains_key(id) {
                seen.insert(id.to_owned(), LastMoment::read(home, id));
            }
        }
    }

    pub(super) fn left(&self, home: &Path, id: &str) -> Left {
        let Some(now) = LastMoment::read(home, id) else {
            return Left::Unsure;
        };
        let seen = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        match seen.get(id).and_then(Option::as_ref) {
            Some(before) if now.was_marked_after(before) => before.left(),
            _ => now.left(),
        }
    }
}
