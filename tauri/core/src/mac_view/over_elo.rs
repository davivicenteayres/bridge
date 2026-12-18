use std::sync::Arc;

use crate::demo::DemoMac;
use crate::elo::{EloClient, EloLink};

use super::{MacAsk, MacFuture, MacProblem, MacSource, read_over_elo};

pub trait CurrentMac: Send + Sync {
    type Mac: MacAsk + Send + Sync;

    fn current(&self) -> Option<Self::Mac>;
}

impl CurrentMac for EloLink {
    type Mac = EloClient;

    fn current(&self) -> Option<EloClient> {
        self.client()
    }
}

pub struct OverElo<C> {
    link: Arc<C>,
}

impl<C> OverElo<C> {
    pub fn new(link: Arc<C>) -> Self {
        Self { link }
    }
}

impl<C: CurrentMac> MacSource for OverElo<C> {
    fn read(&self) -> MacFuture<'_> {
        let mac = self.link.current();
        Box::pin(async move {
            match mac {
                Some(mac) => read_over_elo(&mac).await,
                None => Err(MacProblem::NotLinked),
            }
        })
    }
}

pub fn mac_source<C: CurrentMac + 'static>(demo: bool, link: Arc<C>) -> Arc<dyn MacSource> {
    if demo {
        Arc::new(DemoMac)
    } else {
        Arc::new(OverElo::new(link))
    }
}

#[cfg(test)]
mod tests {
    use std::future::Future;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use serde::Deserialize;
    use serde::de::DeserializeOwned;

    use super::*;
    use crate::elo::{Command, EloError};

    #[derive(Deserialize)]
    struct Answer<T> {
        result: T,
    }

    struct FixtureMac {
        announced: Vec<String>,
    }

    impl MacAsk for FixtureMac {
        fn announced(&self) -> &[String] {
            &self.announced
        }

        fn ask<T: DeserializeOwned + Send>(
            &self,
            command: &Command,
        ) -> impl Future<Output = Result<T, EloError>> + Send {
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
        asked: AtomicUsize,
    }

    impl Link {
        fn linked(&self, now: bool) {
            *self.linked.lock().expect("the switch is kept") = now;
        }
    }

    impl CurrentMac for Link {
        type Mac = FixtureMac;

        fn current(&self) -> Option<FixtureMac> {
            self.asked.fetch_add(1, Ordering::SeqCst);
            self.linked
                .lock()
                .expect("the switch is kept")
                .then(|| FixtureMac {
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
        let source = mac_source(false, Arc::clone(&link));
        let read = source.read().await.expect("the linked Mac answers");
        assert_eq!(read.status.bridge, "0.1.0");
        assert!(!read.sessions.sessions.is_empty());
        assert_eq!(link.asked.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn without_the_elo_the_card_says_not_linked() {
        let link = Arc::new(Link::default());
        let source = mac_source(false, Arc::clone(&link));
        assert_eq!(source.read().await, Err(MacProblem::NotLinked));
        assert_eq!(link.asked.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn the_elo_is_looked_up_again_on_every_read() {
        let link = Arc::new(Link::default());
        let source = mac_source(false, Arc::clone(&link));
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
        let source = mac_source(true, Arc::clone(&link));
        assert_eq!(source.read().await, Ok(DemoMac::reading()));
        assert_eq!(link.asked.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn a_real_elo_link_that_never_connected_is_not_linked() {
        let source = mac_source(false, Arc::new(EloLink::default()));
        assert_eq!(source.read().await, Err(MacProblem::NotLinked));
    }
}
