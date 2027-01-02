use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use super::kept::{LastMoment, Left};
use super::{Kind, Session, State};

#[derive(Clone, Default)]
pub(super) struct Falls {
    seen: Arc<Mutex<HashMap<String, Option<LastMoment>>>>,
    gone: Arc<Mutex<HashMap<String, Instant>>>,
}

fn may_be_falling(session: &Session) -> bool {
    session.kind == Kind::Background
        && !session.is_alive()
        && matches!(session.state, Some(State::Blocked | State::Working))
}

impl Falls {
    pub(super) fn remember(&self, home: Option<&Path>, sessions: &[Session]) {
        let Some(home) = home else { return };
        let mut seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        for session in sessions {
            let Some(id) = session.short_id.as_deref() else {
                continue;
            };
            let has_fallen = session.state == Some(State::Failed) && !session.is_alive();
            if !has_fallen && !may_be_falling(session) {
                seen.remove(id);
            } else if crate::agents::is_attach_id(id) && !seen.contains_key(id) {
                seen.insert(id.to_owned(), LastMoment::read(home, id));
            }
        }
    }

    pub(super) fn watch(&self, sessions: &[Session]) {
        let now = Instant::now();
        let mut gone = self.gone.lock().unwrap_or_else(PoisonError::into_inner);
        for session in sessions {
            let Some(id) = session.session_id.as_deref() else {
                continue;
            };
            if may_be_falling(session) {
                gone.entry(id.to_owned()).or_insert(now);
            } else {
                gone.remove(id);
            }
        }
    }

    pub(super) fn is_settling(&self, session: &Session, within: Duration) -> bool {
        let gone = self.gone.lock().unwrap_or_else(PoisonError::into_inner);
        let since = session.session_id.as_deref().and_then(|id| gone.get(id));
        since.is_some_and(|since| since.elapsed() < within)
    }

    pub(super) fn left(&self, home: &Path, id: &str) -> Left {
        let Some(now) = LastMoment::read(home, id) else {
            return Left::Unsure;
        };
        let seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        match seen.get(id).and_then(Option::as_ref) {
            Some(before) if now.was_marked_after(before) => before.left(),
            _ => now.left(),
        }
    }
}
