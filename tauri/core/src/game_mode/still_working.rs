use crate::words::pausing::still_working as still;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde::Serialize;

use super::{ModeTiming, is_open, name_of};
use crate::Computer;
use crate::sessions::{Session, Sessions, Status};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Why {
    Slow,
    Unread,
    Changed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StillWorking {
    pub why: Why,
    pub names: Vec<String>,
    pub session_ids: Vec<String>,
    pub waited: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TurnsRule {
    Wait,
    Now,
    StopAnyway { knowing: Vec<String> },
}

pub(super) enum Turns {
    Over(Vec<Session>),
    Still(StillWorking),
    Cancelled,
}

fn wait_words(waited: Duration) -> String {
    let seconds = waited.as_secs();
    match (seconds / 60, seconds % 60) {
        (0, seconds) => format!("{seconds} s"),
        (minutes, 0) => format!("{minutes} min"),
        (minutes, seconds) => still::and_seconds(&minutes.to_string(), &seconds.to_string()),
    }
}

fn list(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [others @ .., last] => still::and(&others.join(", "), last),
    }
}

impl StillWorking {
    fn new(why: Why, naming: &[&Session], busy: &[&Session], waited: Duration) -> Self {
        Self {
            why,
            names: naming.iter().map(|one| name_of(one)).collect(),
            session_ids: busy
                .iter()
                .filter_map(|one| one.session_id.clone())
                .collect(),
            waited: wait_words(waited),
        }
    }

    pub fn words(&self, on: Computer) -> String {
        let (names, waited) = (list(&self.names), &self.waited);
        let reason = match (self.why, self.names.len()) {
            (Why::Slow, 1) => still::slow_one(&names, waited),
            (Why::Slow, _) => still::slow_many(&names, waited),
            (Why::Unread, _) => still::unread(waited),
            (Why::Changed, 1) => still::changed_one(&names),
            (Why::Changed, _) => still::changed_many(&names),
        };
        match on {
            Computer::Mac => still::mac_not(&reason),
            Computer::Windows => still::windows_not(&reason),
        }
    }
}

fn busy(open: &[Session]) -> Vec<&Session> {
    open.iter()
        .filter(|session| session.status == Some(Status::Busy))
        .collect()
}

pub(super) async fn follow(
    sessions: &Sessions,
    timing: ModeTiming,
    first: Vec<Session>,
    rule: &TurnsRule,
    cancel: &AtomicBool,
    on_busy: impl Fn(&[&Session], Duration) + Send + Sync,
) -> Turns {
    let limit = timing.turn_wait;
    let mut open = first;
    if cancel.load(Ordering::SeqCst) {
        return Turns::Cancelled;
    }
    match rule {
        TurnsRule::Now => return Turns::Over(open),
        TurnsRule::StopAnyway { knowing } => {
            let busy = busy(&open);
            let is_known = |one: &&Session| {
                let id = one.session_id.as_ref();
                id.is_some_and(|id| knowing.contains(id))
            };
            let new: Vec<&Session> = busy.iter().copied().filter(|one| !is_known(one)).collect();
            if new.is_empty() {
                return Turns::Over(open);
            }
            return Turns::Still(StillWorking::new(Why::Changed, &new, &busy, limit));
        }
        TurnsRule::Wait => {}
    }
    let began = Instant::now();
    let mut is_read = true;
    loop {
        {
            let busy = busy(&open);
            if is_read && busy.is_empty() {
                break;
            }
            if began.elapsed() >= limit {
                let why = if is_read { Why::Slow } else { Why::Unread };
                return Turns::Still(StillWorking::new(why, &busy, &busy, limit));
            }
            if is_read {
                on_busy(&busy, began.elapsed());
            }
        }
        tokio::time::sleep(timing.poll_every).await;
        if cancel.load(Ordering::SeqCst) {
            return Turns::Cancelled;
        }
        let fresh = sessions.list().await;
        is_read = fresh.problem.is_none();
        if is_read {
            open = fresh.sessions.into_iter().filter(is_open).collect();
        }
    }
    Turns::Over(open)
}
