use std::fs::{File, TryLockError};
use std::path::Path;

use bridge_core::sessions::{Session, State};

use crate::lines::Step;
use crate::ours::{Ours, Sent};

pub fn only_one(file: &Path) -> Step<File> {
    let lock = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(file)
        .map_err(|error| format!("não abri a trava {}: {error}", file.display()))?;
    match lock.try_lock() {
        Ok(()) => Ok(lock),
        Err(TryLockError::WouldBlock) => {
            Err("há outra prova a correr neste computador: espere ela acabar".to_owned())
        }
        Err(TryLockError::Error(error)) => Err(format!("não tranquei {}: {error}", file.display())),
    }
}

pub struct Others(Vec<Session>);

fn shown(session: &Session) -> String {
    format!(
        "{}, {}, em {}",
        session.name.as_deref().unwrap_or("sem nome"),
        session
            .short_id
            .as_deref()
            .or(session.session_id.as_deref())
            .unwrap_or("sem id"),
        session.cwd
    )
}

fn plain(folder: &str) -> String {
    let folder = std::fs::canonicalize(folder).map_or_else(
        |_| folder.to_owned(),
        |real| real.to_string_lossy().into_owned(),
    );
    if cfg!(windows) {
        folder
            .trim_start_matches(r"\\?\")
            .replace('\\', "/")
            .to_lowercase()
    } else {
        folder
    }
}

fn same(one: &Session, other: &Session) -> bool {
    (one.session_id.is_some() && one.session_id == other.session_id)
        || (one.short_id.is_some() && one.short_id == other.short_id)
}

pub fn is_of_a_proof(session: &Session, test_folder: &str) -> bool {
    Path::new(&plain(&session.cwd)).starts_with(plain(test_folder))
        || session
            .name
            .as_deref()
            .is_some_and(|name| name.starts_with("kb-prova-"))
}

impl Others {
    pub fn new(there: Vec<Session>, test_folder: &str) -> Step<Self> {
        there
            .iter()
            .find(|session| is_of_a_proof(session, test_folder))
            .map_or(Ok(()), |session| {
                Err(format!(
                    "há um agente que esta prova não abriu na pasta dela, ou de outra prova ({}): espere, ou feche-o",
                    shown(session)
                ))
            })?;
        Ok(Self(there))
    }

    pub const fn count(&self) -> usize {
        self.0.len()
    }

    pub fn compare(&self, after: &[Session], sent: &Sent) -> Step<Vec<String>> {
        let mut alone = Vec::new();
        for session in &self.0 {
            let mut now = after.iter().filter(|now| same(now, session)).peekable();
            let what = if now.peek().is_none() {
                "saiu da lista"
            } else if session.state != Some(State::Stopped)
                && now.all(|now| now.state == Some(State::Stopped))
            {
                "parou"
            } else {
                continue;
            };
            if sent.has(session.short_id.as_deref()) || sent.has(session.session_id.as_deref()) {
                return Err(format!(
                    "a prova mexeu num agente alheio, que {what}: {}",
                    shown(session)
                ));
            }
            alone.push(format!(
                "AVISO  um agente alheio {what} durante a prova, sem ordem dela: {}",
                shown(session)
            ));
        }
        Ok(alone)
    }
}

pub fn nothing_loose(after: &[Session], ours: &Ours, test_folder: &str) -> Step {
    let loose: Vec<String> = after
        .iter()
        .filter(|session| is_of_a_proof(session, test_folder) && !ours.knows(session))
        .map(shown)
        .collect();
    if loose.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "ficou de pé, sem estar anotado, e não lhe toquei: {}",
            loose.join("; ")
        ))
    }
}

#[cfg(test)]
mod tests {
    use bridge_core::sessions::Kind;

    use super::*;

    fn session(id: &str, name: &str, cwd: &str, state: State) -> Session {
        Session {
            short_id: Some(id.to_owned()),
            session_id: Some(format!("{id}-0000")),
            name: Some(name.to_owned()),
            cwd: cwd.to_owned(),
            kind: Kind::Background,
            state: Some(state),
            pid: None,
            status: None,
            waiting_for: None,
            started_at_ms: Some(0.0),
        }
    }

    #[test]
    fn a_stranger_in_the_test_folder_or_from_another_proof_stops_it() {
        for (name, cwd) in [
            ("b1", "/t/prova"),
            ("b1", "/t/prova/Bridge"),
            ("kb-prova-mac", "/x"),
        ] {
            assert!(
                Others::new(vec![session("a", name, cwd, State::Working)], "/t/prova").is_err()
            );
        }
        for cwd in ["/t", "/t/prova-dois"] {
            assert!(Others::new(vec![session("a", "b1", cwd, State::Working)], "/t/prova").is_ok());
        }
    }

    #[test]
    fn a_change_the_proof_ordered_fails_and_one_it_did_not_is_a_warning() {
        let before = session("a", "b1", "/x", State::Working);
        let others = Others::new(vec![before.clone()], "/t").unwrap();
        let sent = Sent::default();
        assert!(others.compare(&[before], &sent).unwrap().is_empty());
        let stopped = [session("a", "b1", "/x", State::Stopped)];
        assert!(others.compare(&stopped, &sent).unwrap()[0].contains("parou"));
        assert!(others.compare(&[], &sent).unwrap()[0].contains("saiu da lista"));
        sent.note("a");
        assert!(others.compare(&stopped, &sent).is_err());
        assert!(others.compare(&[], &sent).is_err());
    }
}
