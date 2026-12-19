use std::sync::{Mutex, PoisonError};

use super::MacBuild;
use crate::stamp::Stamp;

pub const ALERT_TITLE: &str = "Um pedido de build espera você";
pub const ALERT_BODY_UNNAMED: &str =
    "Um agente pede um build no Mac. Abra a Bridge pra aprovar ou negar.";
const PROJECT_MAX: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildAlert {
    pub id: i32,
    pub request: String,
    pub body: String,
}

pub fn alert_project(repo: &str) -> Option<&str> {
    let fits = !repo.is_empty()
        && repo.chars().count() <= PROJECT_MAX
        && repo
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '_'));
    fits.then_some(repo)
}

pub fn alert_body(repo: &str) -> String {
    alert_project(repo).map_or_else(
        || ALERT_BODY_UNNAMED.to_owned(),
        |project| format!("{project}: abra a Bridge pra aprovar ou negar."),
    )
}

#[derive(Debug, Clone)]
struct Shown {
    id: i32,
    request: String,
    until: Stamp,
    seen: bool,
}

#[derive(Default)]
struct Alerted {
    shown: Vec<Shown>,
    last_id: i32,
}

#[derive(Default)]
pub struct BuildAlerts {
    alerted: Mutex<Alerted>,
}

impl BuildAlerts {
    pub fn fresh(&self, builds: &[MacBuild], now: Stamp) -> Vec<BuildAlert> {
        let mut alerted = self.alerted.lock().unwrap_or_else(PoisonError::into_inner);
        alerted.shown.retain(|shown| {
            shown.until.unix() > now.unix()
                || builds.iter().any(|build| build.request == shown.request)
        });
        let mut fresh = Vec::new();
        for build in builds {
            let waiting = build.until.unix() > now.unix();
            let known = alerted
                .shown
                .iter()
                .any(|shown| shown.request == build.request);
            if !waiting || known {
                continue;
            }
            alerted.last_id = alerted.last_id.checked_add(1).unwrap_or(1);
            let id = alerted.last_id;
            alerted.shown.push(Shown {
                id,
                request: build.request.clone(),
                until: build.until,
                seen: false,
            });
            fresh.push(BuildAlert {
                id,
                request: build.request.clone(),
                body: alert_body(&build.repo),
            });
        }
        fresh
    }

    pub fn clicked(&self, id: i32) -> Option<String> {
        let mut alerted = self.alerted.lock().unwrap_or_else(PoisonError::into_inner);
        let shown = alerted.shown.iter_mut().find(|shown| shown.id == id)?;
        shown.seen = true;
        Some(shown.request.clone())
    }

    pub fn unseen(&self, builds: &[MacBuild], now: Stamp) -> Option<String> {
        let mut alerted = self.alerted.lock().unwrap_or_else(PoisonError::into_inner);
        let shown = alerted.shown.iter_mut().rev().find(|shown| {
            !shown.seen
                && shown.until.unix() > now.unix()
                && builds.iter().any(|build| build.request == shown.request)
        })?;
        shown.seen = true;
        Some(shown.request.clone())
    }

    pub fn all_seen(&self) {
        let mut alerted = self.alerted.lock().unwrap_or_else(PoisonError::into_inner);
        for shown in &mut alerted.shown {
            shown.seen = true;
        }
    }

    pub fn kept(&self) -> usize {
        self.alerted
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .shown
            .len()
    }
}

#[cfg(test)]
mod tests {
    use super::{ALERT_BODY_UNNAMED, BuildAlerts, alert_body, alert_project};
    use crate::mac_view::MacBuild;
    use crate::stamp::Stamp;

    const NOW: i64 = 1_797_000_000;

    fn build(request: &str, repo: &str, left: i64) -> MacBuild {
        MacBuild {
            request: request.to_owned(),
            repo: repo.to_owned(),
            commit: "3f2a9c1e0b7d4e5f6a7b8c9d0e1f2a3b4c5d6e7f".to_owned(),
            command: "test".to_owned(),
            from: "b1".to_owned(),
            channel: "web-server".to_owned(),
            task: None,
            until: Stamp::from_unix(NOW + left),
            run: None,
            branch: None,
            subject: None,
            asked: None,
        }
    }

    fn at(seconds: i64) -> Stamp {
        Stamp::from_unix(NOW + seconds)
    }

    #[test]
    fn each_request_is_alerted_once_however_many_reads_bring_it() {
        let alerts = BuildAlerts::default();
        let one = [build("req-1", "web-server", 120)];
        let first = alerts.fresh(&one, at(0));
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].request, "req-1");
        assert_eq!(
            first[0].body,
            "web-server: abra a Bridge pra aprovar ou negar."
        );
        for read in 1..10 {
            assert!(alerts.fresh(&one, at(read * 5)).is_empty());
        }
        let two = [
            build("req-1", "web-server", 120),
            build("req-2", "side-project", 120),
        ];
        let second = alerts.fresh(&two, at(60));
        assert_eq!(second.len(), 1);
        assert_eq!(second[0].request, "req-2");
        assert_ne!(second[0].id, first[0].id);
    }

    #[test]
    fn a_request_already_past_its_time_is_not_alerted() {
        let alerts = BuildAlerts::default();
        assert!(
            alerts
                .fresh(&[build("req-1", "web-server", 0)], at(0))
                .is_empty()
        );
        assert!(
            alerts
                .fresh(&[build("req-1", "web-server", -5)], at(0))
                .is_empty()
        );
    }

    #[test]
    fn the_kept_ids_do_not_grow_forever() {
        let alerts = BuildAlerts::default();
        for n in 0..50 {
            let request = format!("req-{n}");
            let alerted = alerts.fresh(&[build(&request, "web-server", n * 60 + 30)], at(n * 60));
            assert_eq!(alerted.len(), 1);
        }
        assert_eq!(alerts.kept(), 1);
    }

    #[test]
    fn a_request_that_leaves_the_list_before_its_time_is_still_not_alerted_again() {
        let alerts = BuildAlerts::default();
        let one = [build("req-1", "web-server", 120)];
        assert_eq!(alerts.fresh(&one, at(0)).len(), 1);
        assert!(alerts.fresh(&[], at(5)).is_empty());
        assert!(alerts.fresh(&one, at(10)).is_empty());
        assert!(alerts.fresh(&[], at(121)).is_empty());
        assert_eq!(alerts.kept(), 0);
    }

    #[test]
    fn the_body_names_only_a_checked_project() {
        assert_eq!(alert_project("web-server"), Some("web-server"));
        assert_eq!(alert_project("side_project.v2"), Some("side_project.v2"));
        assert_eq!(alert_project(""), None);
        assert_eq!(alert_project("/Users/dev/code/web-server"), None);
        assert_eq!(alert_project(r"C:\code\web-server"), None);
        assert_eq!(alert_project("web server; rm -rf"), None);
        assert_eq!(alert_project(&"a".repeat(65)), None);
        assert_eq!(alert_project(&"a".repeat(64)).map(str::len), Some(64));
        assert_eq!(alert_body("work/web-server"), ALERT_BODY_UNNAMED);
    }

    #[test]
    fn a_click_finds_its_request_once_and_an_unknown_id_finds_nothing() {
        let alerts = BuildAlerts::default();
        let shown = alerts.fresh(&[build("req-1", "web-server", 120)], at(0));
        assert_eq!(alerts.clicked(shown[0].id), Some("req-1".to_owned()));
        assert_eq!(alerts.clicked(shown[0].id + 100), None);
    }

    #[test]
    fn opening_again_goes_to_the_newest_unseen_request_still_waiting_and_only_once() {
        let alerts = BuildAlerts::default();
        let both = [
            build("req-1", "web-server", 120),
            build("req-2", "web-server", 120),
        ];
        alerts.fresh(&both, at(0));
        assert_eq!(alerts.unseen(&both, at(5)), Some("req-2".to_owned()));
        assert_eq!(alerts.unseen(&both, at(5)), Some("req-1".to_owned()));
        assert_eq!(alerts.unseen(&both, at(5)), None);
    }

    #[test]
    fn opening_again_skips_what_was_clicked_answered_or_looked_at() {
        let alerts = BuildAlerts::default();
        let both = [
            build("req-1", "web-server", 120),
            build("req-2", "web-server", 120),
        ];
        let shown = alerts.fresh(&both, at(0));
        alerts.clicked(shown[1].id);
        let left = [build("req-2", "web-server", 120)];
        assert_eq!(alerts.unseen(&left, at(5)), None);
        assert_eq!(alerts.unseen(&both, at(200)), None);
        let fresh = alerts.fresh(&[build("req-3", "web-server", 120)], at(10));
        assert_eq!(fresh.len(), 1);
        alerts.all_seen();
        assert_eq!(
            alerts.unseen(&[build("req-3", "web-server", 120)], at(15)),
            None
        );
    }
}
