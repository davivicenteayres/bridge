use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr::null;
use std::thread;

use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, SetLastError, WAIT_OBJECT_0};
use windows_sys::Win32::System::Threading::{
    CreateEventW, INFINITE, SetEvent, WaitForSingleObject,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};

pub const BRIDGE_INSTANCE: &str = r"Local\kiwibridge-uma-so";

pub struct FirstInstance(OwnedHandle);

pub struct SecondInstance(OwnedHandle);

pub enum Instance {
    First(FirstInstance),
    Second(SecondInstance),
}

pub fn claim_instance(name: &str) -> io::Result<Instance> {
    if name.contains('\0') {
        return Err(io::Error::from(io::ErrorKind::InvalidInput));
    }
    let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
    // SAFETY: SetLastError takes no pointers; it only clears this thread's last error, so what is read below is what CreateEventW said.
    unsafe { SetLastError(0) };
    // SAFETY: null attributes ask for the default security, and `wide` is a NUL-terminated UTF-16 name that outlives the call.
    let raw = unsafe { CreateEventW(null(), 0, 0, wide.as_ptr()) };
    let said = io::Error::last_os_error();
    if raw.is_null() {
        return Err(said);
    }
    // SAFETY: `raw` is the event handle CreateEventW just returned: valid, and owned by nobody else.
    let event = unsafe { OwnedHandle::from_raw_handle(raw) };
    if said.raw_os_error() == i32::try_from(ERROR_ALREADY_EXISTS).ok() {
        Ok(Instance::Second(SecondInstance(event)))
    } else {
        Ok(Instance::First(FirstInstance(event)))
    }
}

impl FirstInstance {
    pub fn on_second(self, mut opened: impl FnMut() + Send + 'static) -> io::Result<()> {
        thread::Builder::new()
            .name("bridge-uma-so".to_owned())
            .spawn(move || {
                while self.wait() {
                    opened();
                }
            })
            .map(drop)
    }

    fn wait(&self) -> bool {
        // SAFETY: the event handle is alive for as long as `self`, and the call takes no pointers.
        let woke = unsafe { WaitForSingleObject(self.0.as_raw_handle(), INFINITE) };
        woke == WAIT_OBJECT_0
    }
}

impl SecondInstance {
    pub fn wake_first(&self) -> io::Result<()> {
        // SAFETY: AllowSetForegroundWindow takes no pointers; a refusal only leaves the first window behind the others.
        unsafe { AllowSetForegroundWindow(ASFW_ANY) };
        // SAFETY: the event handle is alive for as long as `self`, and the call takes no pointers.
        let set = unsafe { SetEvent(self.0.as_raw_handle()) };
        if set == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::mpsc;
    use std::time::Duration;

    use super::{Instance, claim_instance};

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

    #[test]
    fn the_first_claim_is_the_first_and_every_later_one_is_a_second() {
        let name = name();
        let first = claim_instance(&name).unwrap();
        assert!(matches!(first, Instance::First(_)));
        assert!(matches!(
            claim_instance(&name).unwrap(),
            Instance::Second(_)
        ));
        assert!(matches!(
            claim_instance(&name).unwrap(),
            Instance::Second(_)
        ));
    }

    #[test]
    fn once_the_first_is_gone_the_name_is_free_again() {
        let name = name();
        drop(claim_instance(&name).unwrap());
        assert!(matches!(claim_instance(&name).unwrap(), Instance::First(_)));
    }

    #[test]
    fn two_names_do_not_see_each_other() {
        let first = claim_instance(&name()).unwrap();
        assert!(matches!(first, Instance::First(_)));
        assert!(matches!(
            claim_instance(&name()).unwrap(),
            Instance::First(_)
        ));
    }

    #[test]
    fn a_second_wakes_the_first_once_per_opening_and_only_then() {
        let name = name();
        let Instance::First(first) = claim_instance(&name).unwrap() else {
            panic!("o primeiro pedido devia ser o primeiro");
        };
        let (tell, told) = mpsc::channel();
        first
            .on_second(move || {
                tell.send(()).ok();
            })
            .unwrap();
        assert!(told.recv_timeout(QUIET).is_err());
        for _ in 0..2 {
            let Instance::Second(second) = claim_instance(&name).unwrap() else {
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
        let Instance::First(first) = claim_instance(&name).unwrap() else {
            panic!("o primeiro pedido devia ser o primeiro");
        };
        let Instance::Second(second) = claim_instance(&name).unwrap() else {
            panic!("com o primeiro de pé, o pedido devia ser um segundo");
        };
        second.wake_first().unwrap();
        let (tell, told) = mpsc::channel();
        first
            .on_second(move || {
                tell.send(()).ok();
            })
            .unwrap();
        assert!(told.recv_timeout(WAIT).is_ok());
    }

    #[test]
    fn a_name_with_a_nul_is_refused() {
        assert!(claim_instance("Local\\kiwi\0bridge").is_err());
    }
}
