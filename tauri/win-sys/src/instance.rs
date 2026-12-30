use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr::null;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows_sys::Win32::System::Threading::{
    CreateEventW, CreateMutexW, INFINITE, ResetEvent, SetEvent, WaitForSingleObject,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};

pub const BRIDGE_INSTANCE: &str = r"Local\kiwibridge-uma-so";

const TURN_MS: u32 = 50;
const CALL_AGAIN: Duration = Duration::from_secs(3);

pub struct FirstInstance {
    _place: OwnedHandle,
    wake: OwnedHandle,
    closing: OwnedHandle,
    answered: OwnedHandle,
}

pub struct SecondInstance(Asking);

struct Asking {
    place: OwnedHandle,
    wake: OwnedHandle,
    closing: OwnedHandle,
    answered: OwnedHandle,
}

pub struct ClosingSignal(OwnedHandle);

/// Tells whoever called that this Bridge is here to stay.
#[derive(Clone)]
pub struct Answer(Arc<OwnedHandle>);

pub enum Called {
    First(FirstInstance),
    Answered,
    StillClosing,
    NoAnswer,
}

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
    let asking = Asking {
        place: named_mutex(&wide(name, "-lugar"))?,
        wake: named_event(&wide(name, ""), false)?,
        closing: named_event(&wide(name, "-fechando"), true)?,
        answered: named_event(&wide(name, "-respondeu"), true)?,
    };
    let asked = Instant::now();
    let mut turn = 0;
    loop {
        if wait(&asking.place, turn)? {
            return asking.takes_the_place().map(Instance::First);
        }
        if !wait(&asking.closing, 0)? {
            return Ok(Instance::Second(SecondInstance(asking)));
        }
        if asked.elapsed() >= patience {
            return Ok(Instance::StillClosing);
        }
        turn = TURN_MS;
    }
}

impl Asking {
    fn takes_the_place(self) -> io::Result<FirstInstance> {
        reset(&self.closing)?;
        Ok(FirstInstance {
            _place: self.place,
            wake: self.wake,
            closing: self.closing,
            answered: self.answered,
        })
    }
}

impl FirstInstance {
    pub fn closing_signal(&self) -> io::Result<ClosingSignal> {
        self.closing.try_clone().map(ClosingSignal)
    }

    pub fn on_second(self, mut opened: impl FnMut(Answer) + Send + 'static) -> io::Result<()> {
        let answer = Answer(Arc::new(self.answered.try_clone()?));
        thread::Builder::new()
            .name("bridge-uma-so".to_owned())
            .spawn(move || {
                while self.woken() {
                    opened(answer.clone());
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

impl Answer {
    pub fn tell(&self) -> io::Result<()> {
        set(&self.0)
    }
}

fn reset(event: &OwnedHandle) -> io::Result<()> {
    // SAFETY: the event handle is alive for the call, which takes no pointers.
    if unsafe { ResetEvent(event.as_raw_handle()) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn set(event: &OwnedHandle) -> io::Result<()> {
    // SAFETY: the event handle is alive for the call, which takes no pointers.
    if unsafe { SetEvent(event.as_raw_handle()) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

impl SecondInstance {
    /// Calls the first and stays until it answers, so that one on its way out never leaves nobody:
    /// when it closes instead of answering, this one takes the place. After the answer it still
    /// looks for `linger`: a click on Quit may have been waiting behind the call. The first may
    /// also change hands in between, and lose the call with it, so the call is repeated.
    pub fn call(self, linger: Duration, patience: Duration) -> io::Result<Called> {
        // SAFETY: AllowSetForegroundWindow takes no pointers; a refusal only leaves the first window behind the others.
        unsafe { AllowSetForegroundWindow(ASFW_ANY) };
        let asking = self.0;
        let mut since = Instant::now();
        let mut was_closing = false;
        let mut called: Option<Instant> = None;
        let mut answered: Option<Instant> = None;
        let mut turn = 0;
        loop {
            if wait(&asking.place, turn)? {
                return asking.takes_the_place().map(Called::First);
            }
            turn = TURN_MS;
            let closing = wait(&asking.closing, 0)?;
            if closing != was_closing {
                was_closing = closing;
                since = Instant::now();
                called = None;
                answered = None;
            }
            let late = since.elapsed() >= patience;
            if closing {
                if late {
                    return Ok(Called::StillClosing);
                }
                continue;
            }
            if let Some(at) = answered {
                if at.elapsed() >= linger {
                    return Ok(Called::Answered);
                }
                continue;
            }
            if called.is_none_or(|at| at.elapsed() >= CALL_AGAIN) {
                if called.is_none() {
                    reset(&asking.answered)?;
                }
                set(&asking.wake)?;
                called = Some(Instant::now());
            }
            if wait(&asking.answered, 0)? {
                answered = Some(Instant::now());
            } else if late {
                return Ok(Called::NoAnswer);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::mpsc::{self, Sender};
    use std::thread::{self, JoinHandle};
    use std::time::{Duration, Instant};

    use super::{Called, FirstInstance, Instance, SecondInstance, claim_instance};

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

    #[test]
    fn two_names_do_not_see_each_other() {
        let _open = OtherBridge::open(&name());
        assert!(matches!(claim(&name()), Instance::First(_)));
    }

    fn second(name: &str) -> SecondInstance {
        let Instance::Second(second) = claim(name) else {
            panic!("com o primeiro de pé, o pedido devia ser um segundo");
        };
        second
    }

    fn kind(called: &Called) -> &'static str {
        match called {
            Called::First(_) => "first",
            Called::Answered => "answered",
            Called::StillClosing => "still closing",
            Called::NoAnswer => "no answer",
        }
    }

    #[test]
    fn a_second_wakes_the_first_once_per_opening_and_leaves_with_the_answer() {
        let name = name();
        let mut open = OtherBridge::open(&name);
        let (tell, told) = mpsc::channel();
        let first = open.first.take().unwrap();
        first
            .on_second(move |answer| {
                answer.tell().unwrap();
                tell.send(()).ok();
            })
            .unwrap();
        assert!(told.recv_timeout(QUIET).is_err());
        for _ in 0..2 {
            let asked = Instant::now();
            let called = second(&name).call(QUIET, WAIT).unwrap();
            assert_eq!(kind(&called), "answered");
            assert!(asked.elapsed() >= QUIET && asked.elapsed() < Duration::from_secs(5));
            assert!(told.recv_timeout(WAIT).is_ok());
            assert!(told.recv_timeout(QUIET).is_err());
        }
    }

    #[test]
    fn a_call_made_before_the_first_listens_is_not_lost() {
        let name = name();
        let mut open = OtherBridge::open(&name);
        let late = second(&name);
        let calling = thread::spawn(move || kind(&late.call(QUIET, WAIT).unwrap()));
        thread::sleep(QUIET);
        let first = open.first.take().unwrap();
        first.on_second(|answer| answer.tell().unwrap()).unwrap();
        assert_eq!(calling.join().unwrap(), "answered");
    }

    /// Calls `openings` times with the old one already asked to quit: it hears the calls, never
    /// answers, and only says that it is closing (or just dies) well after.
    fn called_at_quit(openings: usize, says_so: bool, answers: bool) -> Vec<&'static str> {
        let name = name();
        let mut old = OtherBridge::open(&name);
        let first = old.first.take().unwrap();
        let closing = first.closing_signal().unwrap();
        let (heard, hears) = mpsc::channel();
        first
            .on_second(move |answer| {
                if answers {
                    answer.tell().unwrap();
                }
                heard.send(()).ok();
            })
            .unwrap();
        let (tell, told) = mpsc::channel();
        let (end, ended) = mpsc::channel::<()>();
        let ended = std::sync::Arc::new(std::sync::Mutex::new(ended));
        let late: Vec<_> = (0..openings)
            .map(|_| {
                let (name, tell, ended) = (name.clone(), tell.clone(), ended.clone());
                thread::spawn(move || {
                    let called = second(&name).call(QUIET * 10, WAIT).unwrap();
                    let first = matches!(called, Called::First(_));
                    tell.send(kind(&called)).unwrap();
                    if let Called::First(first) = called {
                        first.on_second(|answer| answer.tell().unwrap()).unwrap();
                    }
                    if first {
                        ended.lock().unwrap().recv().ok();
                    }
                })
            })
            .collect();
        hears.recv_timeout(WAIT).unwrap();
        thread::sleep(QUIET);
        assert!(told.try_recv().is_err());
        if says_so {
            closing.tell().unwrap();
            thread::sleep(QUIET);
        }
        old.dies();
        let mut kinds: Vec<_> = (0..openings)
            .map(|_| told.recv_timeout(WAIT * 2).unwrap())
            .collect();
        kinds.sort_unstable();
        drop(end);
        for one in late {
            one.join().unwrap();
        }
        kinds
    }

    #[test]
    fn opened_between_quit_and_its_notice_the_new_one_takes_the_place() {
        assert_eq!(called_at_quit(1, true, false), ["first"]);
        assert_eq!(called_at_quit(1, false, false), ["first"]);
    }

    #[test]
    fn a_quit_that_was_waiting_behind_the_answer_still_leaves_one() {
        assert_eq!(called_at_quit(1, true, true), ["first"]);
    }

    #[test]
    fn opened_twice_between_quit_and_its_notice_only_one_stays() {
        assert_eq!(called_at_quit(2, true, false), ["answered", "first"]);
        assert_eq!(called_at_quit(2, false, false), ["answered", "first"]);
    }

    #[test]
    fn a_first_that_neither_answers_nor_closes_is_told_apart_after_the_deadline() {
        let name = name();
        let old = OtherBridge::open(&name);
        let asked = Instant::now();
        let called = second(&name).call(QUIET, QUIET).unwrap();
        assert_eq!(kind(&called), "no answer");
        assert!(asked.elapsed() < Duration::from_secs(5));
        let late = second(&name);
        old.starts_closing();
        assert_eq!(kind(&late.call(QUIET, QUIET).unwrap()), "still closing");
    }

    #[test]
    fn a_name_with_a_nul_is_refused() {
        assert!(claim_instance("Local\\kiwi\0bridge", WAIT).is_err());
    }
}
