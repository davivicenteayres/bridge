use std::path::Path;

use serde::Deserialize;

use super::{Kind, Session, State, Status};
use crate::agents::is_attach_id;

const FIRST_NEED: &str = "send a prompt to start";

#[derive(Deserialize)]
struct Job {
    #[serde(default)]
    needs: Option<String>,
}

fn awaits_first_message(home: &Path, short_id: &str) -> bool {
    let file = home
        .join(".claude")
        .join("jobs")
        .join(short_id)
        .join("state.json");
    std::fs::read(file)
        .ok()
        .and_then(|text| serde_json::from_slice::<Job>(&text).ok())
        .is_some_and(|job| job.needs.as_deref() == Some(FIRST_NEED))
}

fn may_be_fresh(session: &Session) -> bool {
    session.kind == Kind::Background
        && session.is_alive()
        && session.state == Some(State::Blocked)
        && session.status == Some(Status::Idle)
        && session.waiting_for.is_none()
}

pub(super) fn marked(mut sessions: Vec<Session>, home: Option<&str>) -> Vec<Session> {
    let Some(home) = home.map(Path::new) else {
        return sessions;
    };
    for session in sessions.iter_mut().filter(|session| may_be_fresh(session)) {
        let fresh = session
            .short_id
            .as_deref()
            .is_some_and(|id| is_attach_id(id) && awaits_first_message(home, id));
        if fresh {
            session.state = Some(State::Fresh);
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
            started_at_ms: 1.0,
        }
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
                format!(r#"{{"detail":"x","needs":"{needs}"}}"#),
            )
            .unwrap();
            assert_eq!(state(idle()), Some(expected));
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
}
