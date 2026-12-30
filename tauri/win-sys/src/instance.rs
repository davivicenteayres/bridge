use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr::null;
use std::thread;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows_sys::Win32::System::Threading::{
    CreateEventW, CreateMutexW, INFINITE, ResetEvent, SetEvent, WaitForSingleObject,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};

pub const BRIDGE_INSTANCE: &str = r"Local\kiwibridge-uma-so";

const TURN_MS: u32 = 50;

pub struct FirstInstance {
    _place: OwnedHandle,
    wake: OwnedHandle,
    closing: OwnedHandle,
}

pub struct SecondInstance(Asking);

struct Asking {
    place: OwnedHandle,
    wake: OwnedHandle,
    closing: OwnedHandle,
}

pub struct ClosingSignal(OwnedHandle);

pub enum Instance {
    First(FirstInstance),
    Second(SecondInstance),
    StillClosing,
}

fn wide(name: &str, part: &str) -> Vec<u16> {
    name.encode_utf16()
        .chain(part.encode_utf16())
        .chain([0])
        .collect()
}

fn owned(raw: HANDLE) -> io::Result<OwnedHandle> {
    if raw.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `raw` is the handle a Create call just returned to this module: valid, and owned by nobody else.
    Ok(unsafe { OwnedHandle::from_raw_handle(raw) })
}

fn named_event(name: &[u16], stays_set: bool) -> io::Result<OwnedHandle> {
    // SAFETY: null attributes ask for the default security, and `name` is a NUL-terminated UTF-16 name that outlives the call.
    owned(unsafe { CreateEventW(null(), i32::from(stays_set), 0, name.as_ptr()) })
}

fn named_mutex(name: &[u16]) -> io::Result<OwnedHandle> {
    // SAFETY: null attributes ask for the default security, and `name` is a NUL-terminated UTF-16 name that outlives the call.
    owned(unsafe { CreateMutexW(null(), 0, name.as_ptr()) })
}

fn wait(handle: &OwnedHandle, wait_ms: u32) -> io::Result<bool> {
    // SAFETY: the handle is alive for the call, which takes no pointers.
    match unsafe { WaitForSingleObject(handle.as_raw_handle(), wait_ms) } {
        WAIT_OBJECT_0 | WAIT_ABANDONED => Ok(true),
        WAIT_TIMEOUT => Ok(false),
        _ => Err(io::Error::last_os_error()),
    }
}

/// The place belongs to the thread that calls this: Windows frees it when that thread ends,
/// however the process died. The closing signal never decides who opens, only whether to wait.
pub fn claim_instance(name: &str, patience: Duration) -> io::Result<Instance> {
    if name.contains('\0') {
        return Err(io::Error::from(io::ErrorKind::InvalidInput));
    }
    Asking {
        place: named_mutex(&wide(name, "-lugar"))?,
        wake: named_event(&wide(name, ""), false)?,
        closing: named_event(&wide(name, "-fechando"), true)?,
    }
    .settle(patience)
}

impl Asking {
    fn settle(self, patience: Duration) -> io::Result<Instance> {
        let asked = Instant::now();
        let mut turn = 0;
        loop {
            if wait(&self.place, turn)? {
                return self.takes_the_place();
            }
            if !wait(&self.closing, 0)? {
                return Ok(Instance::Second(SecondInstance(self)));
            }
            if asked.elapsed() >= patience {
                return Ok(Instance::StillClosing);
            }
            turn = TURN_MS;
        }
    }

    fn takes_the_place(self) -> io::Result<Instance> {
        // SAFETY: the event handle is alive for the call, which takes no pointers.
        if unsafe { ResetEvent(self.closing.as_raw_handle()) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Instance::First(FirstInstance {
            _place: self.place,
            wake: self.wake,
            closing: self.closing,
        }))
    }
}

impl FirstInstance {
    pub fn closing_signal(&self) -> io::Result<ClosingSignal> {
        self.closing.try_clone().map(ClosingSignal)
    }

    pub fn on_second(self, mut opened: impl FnMut() + Send + 'static) -> io::Result<()> {
        thread::Builder::new()
            .name("bridge-uma-so".to_owned())
            .spawn(move || {
                while self.woken() {
                    opened();
                }
            })
            .map(drop)
    }

    fn woken(&self) -> bool {
        wait(&self.wake, INFINITE).unwrap_or(false)
    }
}

impl ClosingSignal {
    pub fn tell(&self) -> io::Result<()> {
        set(&self.0)
    }
}

fn set(event: &OwnedHandle) -> io::Result<()> {
    // SAFETY: the event handle is alive for the call, which takes no pointers.
    if unsafe { SetEvent(event.as_raw_handle()) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

impl SecondInstance {
    pub fn wake_first(&self) -> io::Result<()> {
        // SAFETY: AllowSetForegroundWindow takes no pointers; a refusal only leaves the first window behind the others.
        unsafe { AllowSetForegroundWindow(ASFW_ANY) };
        set(&self.0.wake)
    }

    /// The first may have been asked to quit an instant before this call and not have said so yet:
    /// leaving right after waking it would leave no Bridge at all.
    pub fn stay(self, linger: Duration, patience: Duration) -> io::Result<Instance> {
        let called = Instant::now();
        while called.elapsed() < linger {
            if wait(&self.0.place, TURN_MS)? {
                return self.0.takes_the_place();
            }
            if wait(&self.0.closing, 0)? {
                return self.0.settle(patience);
            }
        }
        Ok(Instance::Second(self))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::mpsc::{self, Sender};
    use std::thread::{self, JoinHandle};
    use std::time::{Duration, Instant};

    use super::{FirstInstance, Instance, SecondInstance, claim_instance};

    const WAIT: Duration = Duration::from_secs(30);
    const QUIET: Duration = Duration::from_millis(300);

    static NEXT: AtomicU32 = AtomicU32::new(0);

    fn name() -> String {
        format!(
            r"Local\kiwibridge-teste-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        )
    }

    struct OtherBridge {
        first: Option<FirstInstance>,
        end: Sender<()>,
        life: JoinHandle<()>,
    }

    impl OtherBridge {
        fn open(name: &str) -> Self {
            let name = name.to_owned();
            let (tell, told) = mpsc::channel();
            let (end, ended) = mpsc::channel::<()>();
            let life = thread::spawn(move || {
                if let Ok(Instance::First(first)) = claim_instance(&name, WAIT) {
                    tell.send(first).ok();
                }
                ended.recv().ok();
            });
            let first = told.recv_timeout(WAIT).unwrap();
            Self {
                first: Some(first),
                end,
                life,
            }
        }

        fn starts_closing(&self) {
            let first = self.first.as_ref().unwrap();
            first.closing_signal().unwrap().tell().unwrap();
        }

        fn dies(self) {
            drop(self.end);
            self.life.join().unwrap();
        }
    }

    fn claim(name: &str) -> Instance {
        claim_instance(name, WAIT).unwrap()
    }

    #[test]
    fn with_a_bridge_open_every_later_one_is_a_second_and_never_waits() {
        let name = name();
        let _open = OtherBridge::open(&name);
        let asked = Instant::now();
        assert!(matches!(claim(&name), Instance::Second(_)));
        assert!(matches!(claim(&name), Instance::Second(_)));
        assert!(asked.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn a_bridge_that_dies_without_a_word_leaves_the_place_free() {
        let name = name();
        OtherBridge::open(&name).dies();
        assert!(matches!(claim(&name), Instance::First(_)));
    }

    #[test]
    fn a_bridge_that_dies_while_closing_leaves_the_place_free_and_no_notice_behind() {
        let name = name();
        let old = OtherBridge::open(&name);
        let other_handles = old.first.as_ref().unwrap().closing_signal().unwrap();
        old.starts_closing();
        old.dies();
        let asked = Instant::now();
        let _new = OtherBridge::open(&name);
        assert!(asked.elapsed() < Duration::from_secs(5));
        assert!(matches!(claim(&name), Instance::Second(_)));
        drop(other_handles);
    }

    #[test]
    fn while_the_old_one_closes_the_new_one_waits_and_then_opens() {
        let name = name();
        let old = OtherBridge::open(&name);
        old.starts_closing();
        let ending = thread::spawn(move || {
            thread::sleep(QUIET);
            old.dies();
        });
        let asked = Instant::now();
        assert!(matches!(claim(&name), Instance::First(_)));
        assert!(asked.elapsed() >= QUIET / 2);
        ending.join().unwrap();
    }

    #[test]
    fn two_openings_waiting_become_one_first_and_one_second() {
        let name = name();
        let old = OtherBridge::open(&name);
        old.starts_closing();
        let (tell, told) = mpsc::channel();
        let (end, ended) = mpsc::channel::<()>();
        let ended = std::sync::Arc::new(std::sync::Mutex::new(ended));
        let waiting: Vec<_> = (0..2)
            .map(|_| {
                let (name, tell, ended) = (name.clone(), tell.clone(), ended.clone());
                thread::spawn(move || {
                    let claimed = claim(&name);
                    let kind = match &claimed {
                        Instance::First(_) => "first",
                        Instance::Second(_) => "second",
                        Instance::StillClosing => "still closing",
                    };
                    tell.send(kind).unwrap();
                    ended.lock().unwrap().recv().ok();
                })
            })
            .collect();
        assert!(told.recv_timeout(QUIET).is_err());
        old.dies();
        let mut kinds = [
            told.recv_timeout(WAIT).unwrap(),
            told.recv_timeout(WAIT).unwrap(),
        ];
        kinds.sort_unstable();
        assert_eq!(kinds, ["first", "second"]);
        drop(end);
        for one in waiting {
            one.join().unwrap();
        }
    }

    #[test]
    fn when_the_old_one_never_ends_the_new_one_says_so_after_the_deadline() {
        let name = name();
        let old = OtherBridge::open(&name);
        old.starts_closing();
        assert!(matches!(
            claim_instance(&name, QUIET).unwrap(),
            Instance::StillClosing
        ));
    }

    fn second(name: &str) -> SecondInstance {
        let Instance::Second(second) = claim(name) else {
            panic!("com o primeiro de pé e sem aviso, o pedido devia ser um segundo");
        };
        second.wake_first().unwrap();
        second
    }

    #[test]
    fn a_second_that_called_a_bridge_about_to_close_takes_its_place() {
        for says_so in [true, false] {
            let name = name();
            let old = OtherBridge::open(&name);
            let late = second(&name);
            let ending = thread::spawn(move || {
                thread::sleep(QUIET);
                if says_so {
                    old.starts_closing();
                    thread::sleep(QUIET);
                }
                old.dies();
            });
            assert!(matches!(late.stay(WAIT, WAIT), Ok(Instance::First(_))));
            ending.join().unwrap();
        }
    }

    #[test]
    fn a_second_that_called_a_bridge_that_stays_leaves_after_the_linger() {
        let name = name();
        let _open = OtherBridge::open(&name);
        let asked = Instant::now();
        assert!(matches!(
            second(&name).stay(QUIET, WAIT),
            Ok(Instance::Second(_))
        ));
        assert!(asked.elapsed() >= QUIET);
    }

    #[test]
    fn a_second_that_called_a_bridge_stuck_in_closing_says_so() {
        let name = name();
        let old = OtherBridge::open(&name);
        let late = second(&name);
        old.starts_closing();
        assert!(matches!(late.stay(WAIT, QUIET), Ok(Instance::StillClosing)));
    }

    #[test]
    fn two_that_called_a_bridge_about_to_close_become_one_first_and_one_second() {
        let name = name();
        let old = OtherBridge::open(&name);
        let (tell, told) = mpsc::channel();
        let (end, ended) = mpsc::channel::<()>();
        let ended = std::sync::Arc::new(std::sync::Mutex::new(ended));
        let (called, both) = mpsc::channel();
        let late: Vec<_> = (0..2)
            .map(|_| {
                let (name, tell, ended) = (name.clone(), tell.clone(), ended.clone());
                let called = called.clone();
                thread::spawn(move || {
                    let late = second(&name);
                    called.send(()).unwrap();
                    let kept = late.stay(QUIET * 10, WAIT).unwrap();
                    tell.send(matches!(kept, Instance::First(_))).unwrap();
                    ended.lock().unwrap().recv().ok();
                })
            })
            .collect();
        for _ in 0..2 {
            both.recv_timeout(WAIT).unwrap();
        }
        old.starts_closing();
        old.dies();
        let firsts = [
            told.recv_timeout(WAIT).unwrap(),
            told.recv_timeout(WAIT).unwrap(),
        ];
        assert_eq!(firsts.iter().filter(|first| **first).count(), 1);
        drop(end);
        for one in late {
            one.join().unwrap();
        }
    }

    #[test]
    fn two_names_do_not_see_each_other() {
        let _open = OtherBridge::open(&name());
        assert!(matches!(claim(&name()), Instance::First(_)));
    }

    #[test]
    fn a_second_wakes_the_first_once_per_opening_and_only_then() {
        let name = name();
        let mut open = OtherBridge::open(&name);
        let (tell, told) = mpsc::channel();
        let first = open.first.take().unwrap();
        first
            .on_second(move || {
                tell.send(()).ok();
            })
            .unwrap();
        assert!(told.recv_timeout(QUIET).is_err());
        for _ in 0..2 {
            let Instance::Second(second) = claim(&name) else {
                panic!("com o primeiro de pé, o pedido devia ser um segundo");
            };
            second.wake_first().unwrap();
            assert!(told.recv_timeout(WAIT).is_ok());
            assert!(told.recv_timeout(QUIET).is_err());
        }
    }

    #[test]
    fn a_wake_sent_before_the_first_listens_is_not_lost() {
        let name = name();
        let mut open = OtherBridge::open(&name);
        let Instance::Second(second) = claim(&name) else {
            panic!("com o primeiro de pé, o pedido devia ser um segundo");
        };
        second.wake_first().unwrap();
        let (tell, told) = mpsc::channel();
        let first = open.first.take().unwrap();
        first
            .on_second(move || {
                tell.send(()).ok();
            })
            .unwrap();
        assert!(told.recv_timeout(WAIT).is_ok());
    }

    #[test]
    fn a_name_with_a_nul_is_refused() {
        assert!(claim_instance("Local\\kiwi\0bridge", WAIT).is_err());
    }
}
