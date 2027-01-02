use std::sync::{Arc, Condvar, Mutex, PoisonError, Weak};
use std::time::Duration;

use crate::host_keeper::{Closing, Told};
use crate::words::agents::stays_awake;

const LOOKS_AT_THE_PLUG: Duration = Duration::from_secs(20);

pub trait Power: Send + 'static {
    fn is_plugged_in(&self) -> bool;
    fn hold(&mut self, reason: &str) -> bool;
    fn release(&mut self);
}

#[derive(Default)]
struct Shared {
    guests: Mutex<usize>,
    changed: Condvar,
}

pub struct Awake(Arc<Shared>);

struct Holder<P> {
    power: P,
    is_holding: bool,
}

impl<P: Power> Holder<P> {
    fn settle(&mut self, guests: usize) {
        let wants = guests > 0 && self.power.is_plugged_in();
        if wants && !self.is_holding {
            self.is_holding = self.power.hold(&stays_awake::reason(guests));
        } else if !wants && self.is_holding {
            self.power.release();
            self.is_holding = false;
        }
    }
}

fn keep<P: Power>(shared: &Weak<Shared>, power: P) {
    let mut holder = Holder {
        power,
        is_holding: false,
    };
    let mut settled = None;
    while let Some(shared) = shared.upgrade() {
        let now = shared.guests.lock().unwrap_or_else(PoisonError::into_inner);
        let (now, _) = shared
            .changed
            .wait_timeout_while(now, LOOKS_AT_THE_PLUG, |now| settled == Some(*now))
            .unwrap_or_else(PoisonError::into_inner);
        let guests = *now;
        drop(now);
        holder.settle(guests);
        settled = Some(guests);
    }
    holder.settle(0);
}

impl Awake {
    pub fn new(power: impl Power) -> Self {
        let shared = Arc::<Shared>::default();
        let seen = Arc::downgrade(&shared);
        std::thread::spawn(move || keep(&seen, power));
        Self(shared)
    }

    pub fn hear(&self, told: &Told) {
        match told {
            Told::Guests(count) => self.guests(*count),
            Told::Closed { how, .. } if *how != Closing::HostGone => self.guests(0),
            _ => {}
        }
    }

    fn guests(&self, count: usize) {
        *self.0.guests.lock().unwrap_or_else(PoisonError::into_inner) = count;
        self.0.changed.notify_all();
    }
}

impl Drop for Awake {
    fn drop(&mut self) {
        self.guests(0);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::{Receiver, Sender, channel};

    use super::*;

    struct Fake {
        plug: Arc<AtomicBool>,
        said: Sender<&'static str>,
    }

    impl Power for Fake {
        fn is_plugged_in(&self) -> bool {
            self.plug.load(Ordering::SeqCst)
        }
        fn hold(&mut self, _: &str) -> bool {
            self.said.send("hold").unwrap();
            true
        }
        fn release(&mut self) {
            self.said.send("release").unwrap();
        }
    }

    fn fake(is_plugged_in: bool) -> (Fake, Arc<AtomicBool>, Receiver<&'static str>) {
        let plug = Arc::new(AtomicBool::new(is_plugged_in));
        let (said, heard) = channel();
        let fake = Fake {
            plug: Arc::clone(&plug),
            said,
        };
        (fake, plug, heard)
    }

    #[test]
    fn on_battery_it_lets_go_and_holds_again_on_the_plug() {
        let (power, plug, heard) = fake(false);
        let mut holder = Holder {
            power,
            is_holding: false,
        };
        holder.settle(1);
        assert!(heard.try_recv().is_err());
        plug.store(true, Ordering::SeqCst);
        holder.settle(1);
        holder.settle(3);
        plug.store(false, Ordering::SeqCst);
        holder.settle(3);
        plug.store(true, Ordering::SeqCst);
        holder.settle(3);
        holder.settle(0);
        holder.settle(0);
        let all: Vec<_> = heard.try_iter().collect();
        assert_eq!(all, ["hold", "release", "hold", "release"]);
    }

    #[test]
    fn it_follows_what_the_host_says_and_lets_go_when_bridge_closes() {
        let (power, _plug, heard) = fake(true);
        let awake = Awake::new(power);
        let soon = Duration::from_secs(5);
        awake.hear(&Told::Guests(2));
        assert_eq!(heard.recv_timeout(soon), Ok("hold"));
        let closed = |how| Told::Closed {
            how,
            left: BTreeSet::new(),
        };
        awake.hear(&closed(Closing::HostGone));
        assert!(heard.recv_timeout(Duration::from_millis(200)).is_err());
        awake.hear(&closed(Closing::NothingToDo));
        assert_eq!(heard.recv_timeout(soon), Ok("release"));
        awake.hear(&Told::Guests(1));
        assert_eq!(heard.recv_timeout(soon), Ok("hold"));
        drop(awake);
        assert_eq!(heard.recv_timeout(soon), Ok("release"));
    }
}
