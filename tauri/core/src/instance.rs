use std::time::Duration;

use crate::autostart::starts_in_the_tray;
use crate::computer::Computer;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecondOpening {
    ShowsTheFirst,
    LeavesQuietly,
}

pub fn on_second_opening<A: AsRef<str>>(arguments: impl IntoIterator<Item = A>) -> SecondOpening {
    if starts_in_the_tray(arguments) {
        SecondOpening::LeavesQuietly
    } else {
        SecondOpening::ShowsTheFirst
    }
}

pub const fn one_at_a_time(computer: Computer, demo: bool) -> bool {
    matches!(computer, Computer::Windows) && !demo
}

pub struct Alone {
    #[cfg(windows)]
    first: Option<bridge_win_sys::FirstInstance>,
    trouble: Option<String>,
}

pub enum Opening {
    First(Alone),
    Second(Option<String>),
    Refused(&'static str),
}

pub const CLOSING_PATIENCE: Duration = Duration::from_secs(15);

#[cfg(windows)]
const LINGER: Duration = Duration::from_millis(500);

pub const NO_ANSWER: &str = "A Bridge que já está aberta não respondeu, por isso esta não abriu. Espere um pouco e abra de novo. Se continuar assim, reinicie o Windows.";

pub const STILL_CLOSING: &str = "A Bridge que você fechou ainda não terminou de sair, por isso esta não abriu. Espere um pouco e abra de novo. Se continuar assim, reinicie o Windows.";

/// Tells the next openings that this one is on its way out, so they wait for the place instead of
/// calling a window that is already gone.
#[derive(Default)]
pub struct ClosingNotice {
    #[cfg(windows)]
    signal: Option<bridge_win_sys::ClosingSignal>,
}

#[cfg(windows)]
pub use bridge_win_sys::Answer;

#[cfg(not(windows))]
#[derive(Clone)]
pub struct Answer;

#[cfg(not(windows))]
impl Answer {
    pub const fn tell(&self) -> std::io::Result<()> {
        Ok(())
    }
}

impl ClosingNotice {
    pub fn tell(&self) -> Option<String> {
        #[cfg(windows)]
        if let Some(signal) = &self.signal {
            return signal.tell().err().map(|why| {
                format!("Não deu pra avisar que a Bridge está fechando: {why}. Aberta de novo agora, ela pode não aparecer.")
            });
        }
        None
    }
}

impl Alone {
    const fn unclaimed(trouble: Option<String>) -> Self {
        Self {
            #[cfg(windows)]
            first: None,
            trouble,
        }
    }

    pub fn closing_notice(&self) -> ClosingNotice {
        ClosingNotice {
            #[cfg(windows)]
            signal: self
                .first
                .as_ref()
                .and_then(|first| first.closing_signal().ok()),
        }
    }

    pub fn on_second(self, opened: impl FnMut(Answer) + Send + 'static) -> Option<String> {
        #[cfg(windows)]
        if let Some(first) = self.first {
            return first.on_second(opened).err().map(|why| {
                format!(
                    "Não deu pra ficar de olho numa segunda abertura da Bridge: {why}. Abrir de novo não traz esta janela de volta."
                )
            });
        }
        drop(opened);
        self.trouble
    }
}

pub fn open<A: AsRef<str>>(demo: bool, arguments: impl IntoIterator<Item = A>) -> Opening {
    if one_at_a_time(Computer::current(), demo) {
        claim(arguments)
    } else {
        Opening::First(Alone::unclaimed(None))
    }
}

#[cfg(windows)]
fn claim<A: AsRef<str>>(arguments: impl IntoIterator<Item = A>) -> Opening {
    use bridge_win_sys::{BRIDGE_INSTANCE, Instance, claim_instance};

    match claim_instance(BRIDGE_INSTANCE, CLOSING_PATIENCE) {
        Ok(Instance::StillClosing) => Opening::Refused(STILL_CLOSING),
        Ok(Instance::First(first)) => Opening::First(Alone {
            first: Some(first),
            trouble: None,
        }),
        Ok(Instance::Second(second)) => match on_second_opening(arguments) {
            SecondOpening::ShowsTheFirst => call(second),
            SecondOpening::LeavesQuietly => Opening::Second(None),
        },
        Err(why) => Opening::First(Alone::unclaimed(Some(format!(
            "Não deu pra conferir se já há uma Bridge aberta: {why}. Esta abriu mesmo assim."
        )))),
    }
}

#[cfg(windows)]
fn call(second: bridge_win_sys::SecondInstance) -> Opening {
    use bridge_win_sys::Called;

    match second.call(LINGER, CLOSING_PATIENCE) {
        Ok(Called::First(first)) => Opening::First(Alone {
            first: Some(first),
            trouble: None,
        }),
        Ok(Called::Answered) => Opening::Second(None),
        Ok(Called::StillClosing) => Opening::Refused(STILL_CLOSING),
        Ok(Called::NoAnswer) => Opening::Refused(NO_ANSWER),
        Err(why) => Opening::Second(Some(format!(
            "Já há uma Bridge aberta, e não deu pra chamar a janela dela: {why}."
        ))),
    }
}

#[cfg(not(windows))]
fn claim<A: AsRef<str>>(_arguments: impl IntoIterator<Item = A>) -> Opening {
    Opening::First(Alone::unclaimed(None))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::*;

    #[test]
    fn only_the_real_bridge_on_windows_is_one_at_a_time() {
        assert!(one_at_a_time(Computer::Windows, false));
        assert!(!one_at_a_time(Computer::Windows, true));
        assert!(!one_at_a_time(Computer::Mac, false));
        assert!(!one_at_a_time(Computer::Mac, true));
    }

    #[test]
    fn a_second_opening_shows_the_first_unless_windows_started_it() {
        assert_eq!(
            on_second_opening([r"C:\Bridge\bridge.exe"]),
            SecondOpening::ShowsTheFirst
        );
        assert_eq!(
            on_second_opening([r"C:\Bridge\bridge.exe", "--na-bandeja"]),
            SecondOpening::LeavesQuietly
        );
    }

    #[test]
    fn a_demonstration_always_opens_and_never_listens_for_a_second_one() {
        let Opening::First(alone) = open(true, ["bridge", "--demo"]) else {
            panic!("a demonstração devia abrir");
        };
        let called = Arc::new(AtomicBool::new(false));
        let mark = Arc::clone(&called);
        assert_eq!(
            alone.on_second(move |_| mark.store(true, Ordering::SeqCst)),
            None
        );
        assert!(matches!(
            open(true, ["bridge", "--demo"]),
            Opening::First(_)
        ));
        assert!(!called.load(Ordering::SeqCst));
    }

    #[test]
    fn a_demonstration_has_nobody_to_tell_that_it_is_closing() {
        let Opening::First(alone) = open(true, ["bridge", "--demo"]) else {
            panic!("a demonstração devia abrir");
        };
        assert_eq!(alone.closing_notice().tell(), None);
    }
}
