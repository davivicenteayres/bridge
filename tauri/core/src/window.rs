use std::time::Duration;

pub const WEBVIEW_BUSY: &str = "A pasta do WebView2 ainda está em uso por uma Bridge que fechou; abra de novo em alguns segundos.";
pub const OPEN_TRIES: u32 = 10;
pub const OPEN_WAIT: Duration = Duration::from_millis(500);

#[derive(Debug, PartialEq, Eq)]
pub struct Opened<T> {
    pub window: T,
    pub tries: u32,
}

pub fn is_busy(why: &str) -> bool {
    why.to_ascii_uppercase().contains("0X800700AA")
}

pub fn open_window<T>(
    mut create: impl FnMut() -> Result<T, String>,
    mut wait: impl FnMut(Duration),
) -> Result<Opened<T>, String> {
    for tries in 1..=OPEN_TRIES {
        match create() {
            Ok(window) => return Ok(Opened { window, tries }),
            Err(why) if is_busy(&why) => {
                if tries < OPEN_TRIES {
                    wait(OPEN_WAIT);
                }
            }
            Err(why) => return Err(format!("A janela da Bridge não abriu: {why}")),
        }
    }
    Err(WEBVIEW_BUSY.to_owned())
}

pub fn opened_line(took: Duration, glass: Option<crate::glass::Glass>) -> String {
    let glass = glass.map_or("sem vidro", crate::glass::Glass::label);
    format!(
        "A janela foi criada {} ms depois do começo do .setup ({glass}).",
        took.as_millis()
    )
}

pub fn retried_line(tries: u32) -> String {
    format!(
        "A pasta do WebView2 estava em uso por uma Bridge que fechou; a janela abriu na tentativa {tries}."
    )
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    const BUSY: &str = "runtime error: failed to create webview: WebView2 error: WindowsError(Error { code: HRESULT(0x800700AA), message: \"The requested resource is in use.\" })";

    #[test]
    fn the_opened_line_says_how_long_the_setup_took_and_the_glass() {
        assert_eq!(
            opened_line(Duration::from_millis(1234), None),
            "A janela foi criada 1234 ms depois do começo do .setup (sem vidro)."
        );
        assert_eq!(
            opened_line(Duration::from_millis(80), Some(crate::glass::Glass::Mica)),
            "A janela foi criada 80 ms depois do começo do .setup (Mica)."
        );
    }

    #[test]
    fn only_the_resource_in_use_error_is_busy() {
        assert!(is_busy(BUSY));
        assert!(is_busy("hresult(0x800700aa)"));
        assert!(!is_busy("WebView2 error: HRESULT(0x80070005)"));
        assert!(!is_busy(""));
    }

    #[test]
    fn a_window_that_opens_first_time_never_waits() {
        let waits = RefCell::new(0);
        let opened = open_window(|| Ok::<_, String>("main"), |_| *waits.borrow_mut() += 1);
        assert_eq!(
            opened,
            Ok(Opened {
                window: "main",
                tries: 1
            })
        );
        assert_eq!(*waits.borrow(), 0);
    }

    #[test]
    fn a_busy_folder_is_tried_again_until_it_frees() {
        let calls = RefCell::new(0);
        let waits = RefCell::new(Vec::new());
        let opened = open_window(
            || {
                *calls.borrow_mut() += 1;
                if *calls.borrow() < 3 {
                    Err(BUSY.to_owned())
                } else {
                    Ok("main")
                }
            },
            |wait| waits.borrow_mut().push(wait),
        );
        assert_eq!(
            opened,
            Ok(Opened {
                window: "main",
                tries: 3
            })
        );
        assert_eq!(*waits.borrow(), vec![OPEN_WAIT, OPEN_WAIT]);
        assert!(retried_line(3).contains("tentativa 3"));
    }

    #[test]
    fn a_folder_still_busy_after_about_five_seconds_gives_the_clear_sentence() {
        let calls = RefCell::new(0);
        let waits = RefCell::new(Duration::ZERO);
        let opened = open_window(
            || {
                *calls.borrow_mut() += 1;
                Err::<&str, _>(BUSY.to_owned())
            },
            |wait| *waits.borrow_mut() += wait,
        );
        assert_eq!(opened, Err(WEBVIEW_BUSY.to_owned()));
        assert_eq!(*calls.borrow(), OPEN_TRIES);
        assert_eq!(*waits.borrow(), Duration::from_millis(4500));
    }

    #[test]
    fn any_other_error_is_not_tried_again() {
        let calls = RefCell::new(0);
        let opened = open_window(
            || {
                *calls.borrow_mut() += 1;
                Err::<&str, _>("WebView2 error: HRESULT(0x80070005)".to_owned())
            },
            |_| {},
        );
        assert_eq!(
            opened,
            Err("A janela da Bridge não abriu: WebView2 error: HRESULT(0x80070005)".to_owned())
        );
        assert_eq!(*calls.borrow(), 1);
    }
}
