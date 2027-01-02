use std::future::Future;
use std::process::exit;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use tokio::runtime::Builder;
use tokio::signal::unix::{Signal, SignalKind, signal};
use tokio::sync::Notify;

const KINDS: [SignalKind; 3] = [
    SignalKind::interrupt(),
    SignalKind::terminate(),
    SignalKind::hangup(),
];
const BY_A_SIGNAL: i32 = 128;

#[derive(Default)]
pub struct Leaving {
    is_heard: AtomicBool,
    told: Notify,
}

struct Hearing<'a>(&'a AtomicBool);

impl Drop for Hearing<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

impl Leaving {
    pub fn watches() -> Arc<Self> {
        let leaving = Arc::new(Self::default());
        let watched = Arc::clone(&leaving);
        std::thread::spawn(move || {
            if let Ok(runtime) = Builder::new_current_thread().enable_io().build() {
                runtime.block_on(watched.passes_on());
            }
        });
        leaving
    }

    pub async fn asked(&self) {
        self.is_heard.store(true, Ordering::SeqCst);
        let _hearing = Hearing(&self.is_heard);
        self.told.notified().await;
    }

    fn tells(&self) -> bool {
        let is_heard = self.is_heard.swap(false, Ordering::SeqCst);
        if is_heard {
            self.told.notify_one();
        }
        is_heard
    }

    async fn passes_on(&self) {
        let [Ok(mut stops), Ok(mut ends), Ok(mut hangs_up)] = KINDS.map(signal) else {
            return;
        };
        loop {
            let kind = tokio::select! {
                kind = came(&mut stops, KINDS[0]) => kind,
                kind = came(&mut ends, KINDS[1]) => kind,
                kind = came(&mut hangs_up, KINDS[2]) => kind,
            };
            if !self.tells() {
                exit(BY_A_SIGNAL + kind.as_raw_value());
            }
        }
    }
}

fn came(signal: &mut Signal, kind: SignalKind) -> impl Future<Output = SignalKind> {
    async move {
        signal.recv().await;
        kind
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn only_the_first_one_is_told_and_only_while_someone_hears() {
        let leaving = Leaving::default();
        assert!(!leaving.tells());
        let tells = async {
            tokio::task::yield_now().await;
            [leaving.tells(), leaving.tells()]
        };
        let ((), told) = tokio::join!(leaving.asked(), tells);
        assert_eq!(told, [true, false]);
        assert!(!leaving.tells());
    }

    #[tokio::test]
    async fn whoever_stops_hearing_is_told_nothing() {
        let leaving = Leaving::default();
        tokio::select! {
            biased;
            () = leaving.asked() => unreachable!(),
            () = tokio::task::yield_now() => {}
        }
        assert!(!leaving.tells());
    }
}
