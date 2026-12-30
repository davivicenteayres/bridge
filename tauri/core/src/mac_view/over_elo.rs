use std::sync::{Arc, Mutex, PoisonError};

use crate::demo::DemoMac;
use crate::elo::{EloClient, EloLink};
use crate::log::{self, Area, Level, Note};

use super::read_trail::{NO_ELO, ReadTrail, level_of, why_missed};
use super::{MacAsk, MacFuture, MacProblem, MacSource, problem_of, read_traced};

pub trait CurrentMac: Send + Sync {
    type Mac: MacAsk + Send + Sync;

    fn current(&self) -> Option<Self::Mac>;
    fn ours(&self) -> Option<Option<String>>;
}

impl CurrentMac for EloLink {
    type Mac = EloClient;

    fn current(&self) -> Option<EloClient> {
        self.client()
    }

    fn ours(&self) -> Option<Option<String>> {
        EloLink::ours(self)
    }
}

pub struct OverElo<C> {
    link: Arc<C>,
    trail: Mutex<ReadTrail>,
    note: Note,
}

impl<C> OverElo<C> {
    pub fn new(link: Arc<C>) -> Self {
        Self::noting(
            link,
            Arc::new(|level, text| log::write(level, Area::Elo, text)),
        )
    }

    pub fn noting(link: Arc<C>, note: Note) -> Self {
        Self {
            link,
            trail: Mutex::new(ReadTrail::default()),
            note,
        }
    }

    fn trace<T>(&self, read: &Result<T, String>) {
        let line = {
            let mut trail = self.trail.lock().unwrap_or_else(PoisonError::into_inner);
            match read {
                Ok(_) => trail.worked().map(|line| (Level::Info, line)),
                Err(why) => trail.failed(why.clone()).map(|line| (level_of(why), line)),
            }
        };
        if let Some((level, line)) = line {
            (self.note)(level, &line);
        }
    }
}

impl<C: CurrentMac> MacSource for OverElo<C> {
    fn read(&self) -> MacFuture<'_> {
        let mac = self.link.current();
        let ours = self.link.ours();
        Box::pin(async move {
            let read = match mac {
                Some(mac) => read_traced(&mac, ours)
                    .await
                    .map_err(|missed| (why_missed(&missed), problem_of(missed.error))),
                None => Err((NO_ELO.to_owned(), MacProblem::NotLinked)),
            };
            self.trace(&read.as_ref().map_err(|(why, _)| why.clone()));
            read.map_err(|(_, problem)| problem)
        })
    }
}

pub fn mac_source<C: CurrentMac + 'static>(
    demo: Option<DemoMac>,
    link: Arc<C>,
) -> Arc<dyn MacSource> {
    match demo {
        Some(mac) => Arc::new(mac),
        None => Arc::new(OverElo::new(link)),
    }
}

#[cfg(test)]
mod tests {
    use std::future::Future;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use serde::Deserialize;
    use serde::de::DeserializeOwned;

    use super::super::read_trail::READ_BACK;
    use super::*;
    use crate::elo::{Command, EloError, Failure};

    #[derive(Deserialize)]
    struct Answer<T> {
        result: T,
    }

    struct FixtureMac {
        announced: Vec<String>,
        fails: Option<(&'static str, EloError)>,
    }

    impl MacAsk for FixtureMac {
        fn announced(&self) -> &[String] {
            &self.announced
        }

        fn ask<T: DeserializeOwned + Send>(
            &self,
            command: &Command,
        ) -> impl Future<Output = Result<T, EloError>> + Send {
            if let Some((action, error)) = &self.fails
                && *action == command.action()
            {
                return std::future::ready(Err(error.clone()));
            }
            let lines: Vec<&str> = include_str!("swift-reads.jsonl").lines().collect();
            let line = match command.action() {
                "mac.status" => Some(lines[0]),
                "mac.sessions" => Some(lines[1]),
                "mac.seats" => Some(lines[2]),
                _ => None,
            };
            let answer = line
                .and_then(|line| serde_json::from_str::<Answer<T>>(line).ok())
                .map(|answer| answer.result)
                .ok_or(EloError::BadResult);
            std::future::ready(answer)
        }
    }

    #[derive(Default)]
    struct Link {
        linked: Mutex<bool>,
        fails: Mutex<Option<(&'static str, EloError)>>,
        asked: AtomicUsize,
    }

    impl Link {
        fn linked(&self, now: bool) {
            *self.linked.lock().expect("the switch is kept") = now;
        }

        fn fails(&self, action: &'static str, error: EloError) {
            *self.fails.lock().expect("the failure is kept") = Some((action, error));
        }

        fn answers(&self) {
            *self.fails.lock().expect("the failure is kept") = None;
        }
    }

    impl CurrentMac for Link {
        type Mac = FixtureMac;

        fn ours(&self) -> Option<Option<String>> {
            None
        }

        fn current(&self) -> Option<FixtureMac> {
            self.asked.fetch_add(1, Ordering::SeqCst);
            self.linked
                .lock()
                .expect("the switch is kept")
                .then(|| FixtureMac {
                    fails: self.fails.lock().expect("the failure is kept").clone(),
                    announced: ["mac.status", "mac.sessions", "mac.seats"]
                        .map(str::to_owned)
                        .to_vec(),
                })
        }
    }

    #[tokio::test]
    async fn outside_the_demo_the_mac_is_read_over_the_elo() {
        let link = Arc::new(Link::default());
        link.linked(true);
        let source = mac_source(None, Arc::clone(&link));
        let read = source.read().await.expect("the linked Mac answers");
        assert_eq!(read.status.bridge, "0.1.0");
        assert!(!read.sessions.sessions.is_empty());
        assert_eq!(link.asked.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn without_the_elo_the_card_says_not_linked() {
        let link = Arc::new(Link::default());
        let source = mac_source(None, Arc::clone(&link));
        assert_eq!(source.read().await, Err(MacProblem::NotLinked));
        assert_eq!(link.asked.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn the_elo_is_looked_up_again_on_every_read() {
        let link = Arc::new(Link::default());
        let source = mac_source(None, Arc::clone(&link));
        assert_eq!(source.read().await, Err(MacProblem::NotLinked));
        link.linked(true);
        assert!(source.read().await.is_ok());
        link.linked(false);
        assert_eq!(source.read().await, Err(MacProblem::NotLinked));
        assert_eq!(link.asked.load(Ordering::SeqCst), 3);
    }

    #[tokio::test]
    async fn the_demo_reads_its_own_mac_and_never_the_elo() {
        let link = Arc::new(Link::default());
        link.linked(true);
        let source = mac_source(Some(DemoMac::default()), Arc::clone(&link));
        assert_eq!(source.read().await, Ok(DemoMac::default().reading()));
        assert_eq!(link.asked.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn the_demo_without_channels_has_no_seat_and_no_build() {
        let alone = DemoMac {
            no_channels: true,
            ..DemoMac::default()
        }
        .reading();
        assert!(!alone.seats.channels);
        assert!(alone.seats.seats.is_empty());
        assert_eq!(alone.builds, None);
        assert_eq!(alone.sessions, DemoMac::default().reading().sessions);
    }

    #[tokio::test]
    async fn the_demo_stuck_crossing_reaches_the_reading_through_the_source() {
        let link = Arc::new(Link::default());
        let stuck = mac_source(
            Some(DemoMac {
                stuck: true,
                ..DemoMac::default()
            }),
            Arc::clone(&link),
        );
        let read = stuck.read().await.map(|reading| reading.stuck);
        assert_eq!(read, Ok(Some(vec![DemoMac::stuck_crossing()])));
        let calm = mac_source(Some(DemoMac::default()), Arc::clone(&link));
        assert_eq!(
            calm.read().await.map(|reading| reading.stuck),
            Ok(Some(Vec::new()))
        );
    }

    #[tokio::test]
    async fn a_real_elo_link_that_never_connected_is_not_linked() {
        let source = mac_source(None, Arc::new(EloLink::default()));
        assert_eq!(source.read().await, Err(MacProblem::NotLinked));
    }

    type Notes = Arc<Mutex<Vec<(Level, String)>>>;

    fn noted(link: &Arc<Link>) -> (OverElo<Link>, Notes) {
        let notes: Notes = Arc::default();
        let kept = Arc::clone(&notes);
        let source = OverElo::noting(
            Arc::clone(link),
            Arc::new(move |level, text: &str| {
                kept.lock()
                    .expect("the notes are kept")
                    .push((level, text.to_owned()));
            }),
        );
        (source, notes)
    }

    fn taken(notes: &Notes) -> Vec<(Level, String)> {
        std::mem::take(&mut *notes.lock().expect("the notes are kept"))
    }

    #[tokio::test]
    async fn a_failing_read_is_logged_once_per_change_and_once_when_it_comes_back() {
        let link = Arc::new(Link::default());
        link.linked(true);
        let (source, notes) = noted(&link);

        assert!(source.read().await.is_ok());
        assert_eq!(taken(&notes), []);

        link.fails("mac.sessions", EloError::TimedOut);
        assert_eq!(source.read().await, Err(MacProblem::NoAnswer));
        assert_eq!(
            taken(&notes),
            [(
                Level::Error,
                "a leitura do Mac falhou: mac.sessions: o Mac não respondeu a tempo (TimedOut)"
                    .to_owned()
            )]
        );
        assert!(source.read().await.is_err());
        assert!(source.read().await.is_err());
        assert_eq!(taken(&notes), []);

        link.fails("mac.status", EloError::Closed);
        assert!(source.read().await.is_err());
        assert_eq!(
            taken(&notes),
            [(
                Level::Error,
                "a leitura do Mac falhou: mac.status: a conexão fechou (Closed)".to_owned()
            )]
        );

        link.answers();
        assert!(source.read().await.is_ok());
        assert!(source.read().await.is_ok());
        assert_eq!(taken(&notes), [(Level::Info, READ_BACK.to_owned())]);
    }

    #[tokio::test]
    async fn the_log_line_names_the_cause_and_nothing_the_mac_said() {
        let link = Arc::new(Link::default());
        link.linked(true);
        let (source, notes) = noted(&link);

        link.fails(
            "mac.seats",
            EloError::Refused(Failure {
                code: "unknown_action".to_owned(),
                message: "nada em /Users/dev/side-project".to_owned(),
            }),
        );
        assert!(source.read().await.is_err());
        link.fails(
            "mac.seats",
            EloError::Refused(Failure {
                code: "/Users/dev/work/web-server".to_owned(),
                message: "b1".to_owned(),
            }),
        );
        assert!(source.read().await.is_err());
        link.fails("mac.status", EloError::Bye("Mac de dev saiu".to_owned()));
        assert!(source.read().await.is_err());

        let lines: Vec<String> = taken(&notes).into_iter().map(|(_, line)| line).collect();
        assert_eq!(
            lines,
            [
                "a leitura do Mac falhou: mac.seats: o Mac recusou, código unknown_action (Refused)",
                "a leitura do Mac falhou: mac.seats: o Mac recusou (Refused)",
                "a leitura do Mac falhou: mac.status: o Mac encerrou o elo (Bye)",
            ]
        );
    }

    #[tokio::test]
    async fn without_the_elo_the_log_says_so_once_as_info() {
        let link = Arc::new(Link::default());
        let (source, notes) = noted(&link);

        assert_eq!(source.read().await, Err(MacProblem::NotLinked));
        assert_eq!(source.read().await, Err(MacProblem::NotLinked));
        assert_eq!(
            taken(&notes),
            [(Level::Info, format!("a leitura do Mac falhou: {NO_ELO}"))]
        );

        link.linked(true);
        assert!(source.read().await.is_ok());
        assert_eq!(taken(&notes), [(Level::Info, READ_BACK.to_owned())]);
    }
}
