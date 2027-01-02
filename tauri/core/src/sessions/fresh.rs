use std::path::Path;

use serde::Deserialize;
use serde::de::DeserializeOwned;

use super::{Kind, Session, State, Status};
use crate::agents::is_attach_id;

pub(super) const FIRST_NEED: &str = "send a prompt to start";

pub(super) fn without_the_need(said: &str) -> &str {
    said.strip_suffix(')')
        .and_then(|text| text.strip_suffix(FIRST_NEED))
        .and_then(|text| text.rfind('('))
        .map_or(said, |at| said[..at].trim_end())
}

#[derive(Deserialize)]
struct Asking {
    needs: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Job {
    tempo: Option<String>,
    in_flight: Option<InFlight>,
    children: Option<serde_json::Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct InFlight {
    tasks: Option<u64>,
    queued: Option<u64>,
    drainable_monitors: Option<u64>,
}

impl Job {
    fn is_over(&self) -> bool {
        let nothing_left = self.in_flight.as_ref().is_some_and(|left| {
            [left.tasks, left.queued, left.drainable_monitors]
                .iter()
                .all(|count| count.unwrap_or(0) == 0)
        });
        let no_children = self
            .children
            .as_ref()
            .is_none_or(|children| children.as_array().is_some_and(Vec::is_empty));
        self.tempo.as_deref() == Some("idle") && nothing_left && no_children
    }
}

fn read<T: DeserializeOwned>(home: &Path, short_id: &str) -> Option<T> {
    let file = home
        .join(".claude")
        .join("jobs")
        .join(short_id)
        .join("state.json");
    std::fs::read(file)
        .ok()
        .and_then(|text| serde_json::from_slice(&text).ok())
}

fn may_differ(session: &Session) -> bool {
    if session.kind == Kind::Background && !session.is_alive() {
        return session.state == Some(State::Blocked);
    }
    session.kind == Kind::Background
        && session.is_alive()
        && matches!(session.state, Some(State::Blocked | State::Working))
        && session.status == Some(Status::Idle)
        && session.waiting_for.is_none()
}

fn lives_though_marked(session: &Session) -> bool {
    session.kind == Kind::Background && session.is_alive() && session.state == Some(State::Failed)
}

pub(super) fn marked(mut sessions: Vec<Session>, home: Option<&str>) -> Vec<Session> {
    for session in sessions.iter_mut().filter(|one| lives_though_marked(one)) {
        let is_idle = session.status == Some(Status::Idle);
        session.state = Some(if is_idle { State::Done } else { State::Working });
    }
    let Some(home) = home.map(Path::new) else {
        return sessions;
    };
    for session in sessions.iter_mut().filter(|session| may_differ(session)) {
        let Some(id) = session.short_id.as_deref().filter(|id| is_attach_id(id)) else {
            continue;
        };
        if session.state == Some(State::Blocked) {
            if read::<Asking>(home, id).is_some_and(|job| job.needs.as_deref() == Some(FIRST_NEED))
            {
                session.state = Some(State::Fresh);
            }
        } else if read::<Job>(home, id).is_some_and(|job| job.is_over()) {
            session.state = Some(State::Done);
        }
    }
    sessions
}

#[cfg(test)]
mod tests {
    use super::super::{Kind, Session, State, Status};
    use super::marked;

    fn idle() -> Session {
        Session {
            short_id: Some("4c86d518".to_owned()),
            session_id: None,
            name: None,
            cwd: "/x".to_owned(),
            kind: Kind::Background,
            state: Some(State::Blocked),
            pid: Some(10),
            status: Some(Status::Idle),
            waiting_for: None,
            started_at_ms: Some(1.0),
        }
    }

    #[test]
    fn whoever_has_a_process_did_not_fall_even_if_the_service_marked_it() {
        let state = |pid: Option<i64>, status: Status| {
            let marked_by_the_service = Session {
                state: Some(State::Failed),
                pid,
                status: Some(status),
                ..idle()
            };
            marked(vec![marked_by_the_service], None)[0].state.clone()
        };
        assert_eq!(state(Some(10), Status::Idle), Some(State::Done));
        assert_eq!(state(Some(10), Status::Busy), Some(State::Working));
        assert_eq!(state(None, Status::Idle), Some(State::Failed));
    }

    #[test]
    fn only_the_claude_own_words_make_an_agent_fresh() {
        let home = std::env::temp_dir().join(format!("kb-fresh-{}", std::process::id()));
        let job = home.join(".claude").join("jobs").join("4c86d518");
        std::fs::create_dir_all(&job).unwrap();
        let state = |session: Session| marked(vec![session], home.to_str())[0].state.clone();
        assert_eq!(state(idle()), Some(State::Blocked));
        for (needs, expected) in [
            ("Qual pasta?", State::Blocked),
            ("send a prompt to start", State::Fresh),
        ] {
            std::fs::write(
                job.join("state.json"),
                format!(r#"{{"detail":"x","needs":"{needs}","inFlight":"another shape"}}"#),
            )
            .unwrap();
            assert_eq!(state(idle()), Some(expected.clone()));
            let gone = Session {
                pid: None,
                status: None,
                ..idle()
            };
            assert_eq!(state(gone), Some(expected));
        }
        let asking = Session {
            status: Some(Status::Waiting),
            waiting_for: Some("input needed".to_owned()),
            ..idle()
        };
        assert_eq!(state(asking), Some(State::Blocked));
        assert_eq!(marked(vec![idle()], None)[0].state, Some(State::Blocked));
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn an_agent_with_nothing_left_to_do_is_not_working() {
        let home = std::env::temp_dir().join(format!("kb-over-{}", std::process::id()));
        let job = home.join(".claude").join("jobs").join("4c86d518");
        std::fs::create_dir_all(&job).unwrap();
        let working = || Session {
            state: Some(State::Working),
            ..idle()
        };
        let state = |session: Session| marked(vec![session], home.to_str())[0].state.clone();
        assert_eq!(state(working()), Some(State::Working));
        let cases: Vec<Case> = serde_json::from_str(include_str!(
            "../../../../Tests/shared/finished-agents.json"
        ))
        .unwrap();
        for case in &cases {
            std::fs::write(job.join("state.json"), case.job.to_string()).unwrap();
            let expected = if case.over {
                State::Done
            } else {
                State::Working
            };
            assert_eq!(state(working()), Some(expected), "{}", case.name);
        }
        let over = cases.iter().find(|case| case.over).unwrap();
        std::fs::write(job.join("state.json"), over.job.to_string()).unwrap();
        for status in [Status::Busy, Status::Waiting] {
            let active = Session {
                status: Some(status),
                ..working()
            };
            assert_eq!(state(active), Some(State::Working));
        }
        assert_eq!(state(idle()), Some(State::Blocked));
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[derive(serde::Deserialize)]
    struct Case {
        name: String,
        over: bool,
        job: serde_json::Value,
    }
}
