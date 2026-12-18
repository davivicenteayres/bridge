use std::time::Duration;

use crate::autostart::PageWaiter;
use crate::computer::Computer;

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

pub const PAGE_START_LIMIT: Duration = Duration::from_secs(10);
pub const KICKED_LINE: &str =
    "A página não começou a carregar em 10 s; a janela pediu o endereço do app de novo.";

pub const fn app_url(computer: Computer, https: bool) -> &'static str {
    match (computer, https) {
        (Computer::Windows, false) => "http://tauri.localhost/",
        (Computer::Windows, true) => "https://tauri.localhost/",
        (Computer::Mac, _) => "tauri://localhost/",
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageStart {
    Started,
    Kicked,
    KickFailed(String),
}

impl PageStart {
    pub fn line(&self) -> Option<String> {
        match self {
            Self::Started => None,
            Self::Kicked => Some(KICKED_LINE.to_owned()),
            Self::KickFailed(why) => Some(format!(
                "A página não começou a carregar em 10 s, e a janela não conseguiu pedir o endereço do app de novo: {why}"
            )),
        }
    }
}

pub async fn start_or_kick(
    started: PageWaiter,
    limit: Duration,
    kick: impl FnOnce() -> Result<(), String>,
) -> PageStart {
    if started.heard_within(limit).await {
        return PageStart::Started;
    }
    match kick() {
        Ok(()) => PageStart::Kicked,
        Err(why) => PageStart::KickFailed(why),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;
    use crate::autostart::PageReport;

    #[tokio::test(start_paused = true)]
    async fn a_page_that_stays_silent_until_the_limit_gets_one_new_navigation() {
        let report = PageReport::default();
        let kicks = std::cell::Cell::new(0);
        let started = tokio::time::Instant::now();
        let outcome = start_or_kick(report.waiter(), PAGE_START_LIMIT, || {
            kicks.set(kicks.get() + 1);
            Ok(())
        })
        .await;
        assert_eq!(outcome, PageStart::Kicked);
        assert_eq!(kicks.get(), 1);
        assert_eq!(started.elapsed(), PAGE_START_LIMIT);
        assert_eq!(outcome.line().as_deref(), Some(KICKED_LINE));
    }

    #[tokio::test(start_paused = true)]
    async fn a_page_that_starts_in_time_is_left_alone() {
        let report = std::sync::Arc::new(PageReport::default());
        let waiting = tokio::spawn(start_or_kick(report.waiter(), PAGE_START_LIMIT, || {
            Err("não devia pedir de novo".to_owned())
        }));
        tokio::time::sleep(Duration::from_secs(6)).await;
        report.heard();
        assert_eq!(waiting.await.ok(), Some(PageStart::Started));
        assert_eq!(PageStart::Started.line(), None);
    }

    #[tokio::test(start_paused = true)]
    async fn a_page_that_started_loading_is_never_cut_however_slow_it_is() {
        let report = PageReport::default();
        report.heard();
        let kicks = std::cell::Cell::new(0);
        let watching = start_or_kick(report.waiter(), PAGE_START_LIMIT, || {
            kicks.set(kicks.get() + 1);
            Ok(())
        });
        tokio::time::sleep(PAGE_START_LIMIT * 3).await;
        assert_eq!(watching.await, PageStart::Started);
        assert_eq!(kicks.get(), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn a_new_navigation_that_fails_says_why_in_the_log() {
        let report = PageReport::default();
        let outcome = start_or_kick(report.waiter(), PAGE_START_LIMIT, || {
            Err("a janela já fechou".to_owned())
        })
        .await;
        assert_eq!(
            outcome,
            PageStart::KickFailed("a janela já fechou".to_owned())
        );
        assert!(
            outcome
                .line()
                .is_some_and(|line| line.ends_with("a janela já fechou"))
        );
    }

    #[test]
    fn the_app_address_follows_the_computer_and_the_scheme() {
        assert_eq!(app_url(Computer::Windows, false), "http://tauri.localhost/");
        assert_eq!(app_url(Computer::Windows, true), "https://tauri.localhost/");
        assert_eq!(app_url(Computer::Mac, false), "tauri://localhost/");
    }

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
