use std::time::Duration;

use crate::autostart::{PageReport, PageWaiter};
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
pub const PAGE_START_ASKS: u32 = 3;
pub const KICKED_LINE: &str =
    "A página não começou a carregar em 10 s; a janela pediu o endereço do app de novo.";
pub const NOT_OPENED_TEXT: &str = "A Bridge não conseguiu abrir a tela. Use o Sair do ícone da Bridge na bandeja e abra a Bridge de novo.";

pub const fn app_url(computer: Computer, https: bool) -> &'static str {
    match (computer, https) {
        (Computer::Windows, false) => "http://tauri.localhost/",
        (Computer::Windows, true) => "https://tauri.localhost/",
        (Computer::Mac, _) => "tauri://localhost/",
    }
}

pub fn starts_the_app(loading: &str, app: &str) -> bool {
    !app.is_empty() && loading.starts_with(app)
}

pub fn hear_load(report: &PageReport, loading: &str, app: &str) {
    if starts_the_app(loading, app) {
        report.heard();
    }
}

pub fn kicked_line(ask: u32) -> String {
    if ask <= 1 {
        KICKED_LINE.to_owned()
    } else {
        format!(
            "A página do app ainda não começou a carregar; a janela pediu o endereço do app de novo ({ask}º pedido de {PAGE_START_ASKS})."
        )
    }
}

pub fn not_opened_script() -> String {
    format!(
        "document.documentElement.innerHTML = '<body></body>'; document.body.style.font = '16px system-ui, sans-serif'; document.body.style.margin = '32px'; document.body.textContent = '{NOT_OPENED_TEXT}';"
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageStart {
    Started,
    Kicked(u32),
    GaveUp(u32),
    KickFailed(String),
}

impl PageStart {
    pub fn line(&self) -> Option<String> {
        match self {
            Self::Started => None,
            Self::Kicked(asks) => Some(format!(
                "A página do app começou a carregar depois de {asks} pedido(s) do endereço."
            )),
            Self::GaveUp(asks) => Some(format!(
                "A página do app não começou a carregar nem depois de {asks} pedidos do endereço; a janela diz que a Bridge não abriu a tela."
            )),
            Self::KickFailed(why) => Some(format!(
                "A página não começou a carregar em 10 s, e a janela não conseguiu pedir o endereço do app de novo: {why}"
            )),
        }
    }
}

pub async fn start_or_kick(
    mut started: PageWaiter,
    limit: Duration,
    asks: u32,
    mut kick: impl FnMut(u32) -> Result<(), String>,
) -> PageStart {
    let mut asked = 0;
    loop {
        if started.heard_by(limit).await {
            return if asked == 0 {
                PageStart::Started
            } else {
                PageStart::Kicked(asked)
            };
        }
        if asked == asks {
            return PageStart::GaveUp(asked);
        }
        asked += 1;
        if let Err(why) = kick(asked) {
            return PageStart::KickFailed(why);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;
    use crate::autostart::PageReport;

    const APP: &str = "http://tauri.localhost/";

    #[tokio::test(start_paused = true)]
    async fn a_page_that_stays_silent_is_asked_again_up_to_the_limit_and_then_given_up() {
        let report = PageReport::default();
        let kicks = RefCell::new(Vec::new());
        let started = tokio::time::Instant::now();
        let outcome = start_or_kick(report.waiter(), PAGE_START_LIMIT, PAGE_START_ASKS, |ask| {
            kicks.borrow_mut().push(ask);
            Ok(())
        })
        .await;
        assert_eq!(outcome, PageStart::GaveUp(PAGE_START_ASKS));
        assert_eq!(*kicks.borrow(), vec![1, 2, 3]);
        assert_eq!(started.elapsed(), PAGE_START_LIMIT * (PAGE_START_ASKS + 1));
        assert!(
            outcome
                .line()
                .is_some_and(|line| line.contains("carregar nem depois de 3 pedidos"))
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_page_that_starts_in_time_is_left_alone() {
        let report = std::sync::Arc::new(PageReport::default());
        let waiting = tokio::spawn(start_or_kick(
            report.waiter(),
            PAGE_START_LIMIT,
            PAGE_START_ASKS,
            |_| Err("não devia pedir de novo".to_owned()),
        ));
        tokio::time::sleep(Duration::from_secs(6)).await;
        hear_load(&report, APP, APP);
        assert_eq!(waiting.await.ok(), Some(PageStart::Started));
        assert_eq!(PageStart::Started.line(), None);
    }

    #[tokio::test(start_paused = true)]
    async fn about_blank_before_and_after_the_ask_is_not_the_app_starting() {
        let report = std::sync::Arc::new(PageReport::default());
        let kicks = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let asked = std::sync::Arc::clone(&kicks);
        let waiting = tokio::spawn(start_or_kick(
            report.waiter(),
            PAGE_START_LIMIT,
            PAGE_START_ASKS,
            move |ask| {
                if let Ok(mut kicks) = asked.lock() {
                    kicks.push(ask);
                }
                Ok(())
            },
        ));
        tokio::time::sleep(Duration::from_secs(6)).await;
        hear_load(&report, "about:blank", APP);
        tokio::time::sleep(Duration::from_millis(4001)).await;
        hear_load(&report, "about:blank", APP);
        tokio::time::sleep(PAGE_START_LIMIT).await;
        assert!(!waiting.is_finished());
        assert_eq!(
            kicks.lock().map(|kicks| kicks.clone()).ok(),
            Some(vec![1, 2])
        );
        hear_load(&report, "http://tauri.localhost/index.html", APP);
        assert_eq!(waiting.await.ok(), Some(PageStart::Kicked(2)));
    }

    #[tokio::test(start_paused = true)]
    async fn a_page_that_started_loading_is_never_cut_however_slow_it_is() {
        let report = PageReport::default();
        hear_load(&report, APP, APP);
        let kicks = std::cell::Cell::new(0);
        let watching = start_or_kick(report.waiter(), PAGE_START_LIMIT, PAGE_START_ASKS, |_| {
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
        let outcome = start_or_kick(report.waiter(), PAGE_START_LIMIT, PAGE_START_ASKS, |_| {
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
    fn only_a_load_of_the_app_address_counts_as_the_app_starting() {
        assert!(starts_the_app("http://tauri.localhost/", APP));
        assert!(starts_the_app("http://tauri.localhost/index.html", APP));
        assert!(starts_the_app(
            "http://localhost:5173/",
            "http://localhost:5173/"
        ));
        assert!(!starts_the_app("about:blank", APP));
        assert!(!starts_the_app("http://tauri.localhost.example/", APP));
        assert!(!starts_the_app("https://tauri.localhost/", APP));
        assert!(!starts_the_app("about:blank", ""));
    }

    #[test]
    fn every_ask_line_says_the_window_asked_again_for_the_page_wait_in_the_smoke() {
        assert_eq!(kicked_line(1), KICKED_LINE);
        for ask in 1..=PAGE_START_ASKS {
            assert!(kicked_line(ask).contains("a janela pediu o endereço do app de novo"));
        }
        assert!(kicked_line(2).contains("2º pedido de 3"));
        assert!(
            PageStart::GaveUp(PAGE_START_ASKS)
                .line()
                .is_some_and(|line| line.contains("carregar nem depois de"))
        );
        assert_eq!(
            PageStart::Kicked(1).line().as_deref(),
            Some("A página do app começou a carregar depois de 1 pedido(s) do endereço.")
        );
    }

    #[test]
    fn the_blank_window_script_writes_the_text_without_html() {
        let script = not_opened_script();
        assert!(script.contains(&format!("textContent = '{NOT_OPENED_TEXT}'")));
        assert!(!NOT_OPENED_TEXT.contains('\''));
        assert!(!NOT_OPENED_TEXT.contains('\\'));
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
