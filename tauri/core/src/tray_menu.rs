use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;

use crate::host_keeper::Told;

use crate::WindowsMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TrayAsk {
    Free,
    Wake,
}

impl TrayAsk {
    pub const fn for_mode(mode: &WindowsMode) -> Self {
        if mode.free { Self::Wake } else { Self::Free }
    }

    pub const fn item_text(self) -> &'static str {
        match self {
            Self::Free => "Liberar o Windows",
            Self::Wake => "Religar o Windows",
        }
    }
}

pub const fn quit_text(answers_others: bool) -> &'static str {
    if answers_others {
        "Sair (este computador deixa de responder aos outros)"
    } else {
        "Sair"
    }
}

#[derive(Debug, Default)]
pub struct Answering {
    has_others: AtomicBool,
    is_cut: AtomicBool,
}

impl Answering {
    pub fn hear(&self, told: &Told) {
        match told {
            Told::Computers(all) => {
                let has_others = all.iter().any(|one| one["waiting"] != true);
                self.has_others.store(has_others, Ordering::Relaxed);
            }
            Told::Standing(standing) => {
                let is_cut = standing == "cut" || standing == "anotherAccount";
                self.is_cut.store(is_cut, Ordering::Relaxed);
            }
            _ => {}
        }
    }

    pub fn others(&self) -> bool {
        self.has_others.load(Ordering::Relaxed) && !self.is_cut.load(Ordering::Relaxed)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrayAskMessage {
    pub id: u64,
    pub ask: TrayAsk,
}

#[derive(Debug)]
pub struct TrayAsks<S> {
    screen: Option<S>,
    pending: Option<TrayAskMessage>,
    sent: u64,
}

impl<S> Default for TrayAsks<S> {
    fn default() -> Self {
        Self {
            screen: None,
            pending: None,
            sent: 0,
        }
    }
}

impl<S> TrayAsks<S> {
    pub fn ask(&mut self, ask: TrayAsk, send: impl Fn(&S, TrayAskMessage) -> bool) {
        self.sent += 1;
        let message = TrayAskMessage { id: self.sent, ask };
        let delivered = self
            .screen
            .as_ref()
            .is_some_and(|screen| send(screen, message));
        self.pending = (!delivered).then_some(message);
    }

    pub fn listen(&mut self, screen: S, send: impl Fn(&S, TrayAskMessage) -> bool) {
        if let Some(message) = self.pending
            && send(&screen, message)
        {
            self.pending = None;
        }
        self.screen = Some(screen);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    fn mode(free: bool) -> WindowsMode {
        WindowsMode {
            free,
            parked: 0,
            problem: None,
            turn_wait_minutes: 3,
        }
    }

    #[test]
    fn the_tray_offers_only_what_the_ponte_would_offer_now() {
        assert_eq!(TrayAsk::for_mode(&mode(false)), TrayAsk::Free);
        assert_eq!(TrayAsk::for_mode(&mode(true)), TrayAsk::Wake);
        assert_eq!(TrayAsk::Free.item_text(), "Liberar o Windows");
        assert_eq!(TrayAsk::Wake.item_text(), "Religar o Windows");
    }

    #[test]
    fn leaving_says_who_loses_this_computer_only_when_someone_does() {
        let waiting = serde_json::json!({"machine": "1", "waiting": true});
        let joined = serde_json::json!({"machine": "2", "waiting": false});
        let answering = Answering::default();
        assert!(!answering.others());
        answering.hear(&Told::Computers(vec![waiting.clone()]));
        assert!(!answering.others());
        answering.hear(&Told::Computers(vec![waiting, joined]));
        assert!(answering.others());
        for (standing, answers) in [
            (serde_json::json!("cut"), false),
            (serde_json::json!("fine"), true),
            (serde_json::json!("anotherAccount"), false),
            (serde_json::json!({"loosensAt": 9}), true),
        ] {
            answering.hear(&Told::Standing(standing));
            assert_eq!(answering.others(), answers);
        }
        assert_eq!(quit_text(false), "Sair");
        assert!(quit_text(true).contains("deixa de responder aos outros"));
    }

    #[test]
    fn a_journal_that_cannot_be_read_still_offers_to_free_like_the_ponte() {
        let unreadable = WindowsMode {
            problem: Some("Não consegui ler o diário de quem está estacionado.".to_owned()),
            ..mode(false)
        };
        assert_eq!(TrayAsk::for_mode(&unreadable), TrayAsk::Free);
    }

    #[test]
    fn the_message_goes_to_the_screen_as_the_page_reads_it() {
        let message = TrayAskMessage {
            id: 2,
            ask: TrayAsk::Wake,
        };
        assert_eq!(
            serde_json::to_string(&message).ok().as_deref(),
            Some(r#"{"id":2,"ask":"wake"}"#)
        );
    }

    #[test]
    fn an_ask_before_the_page_listens_waits_and_arrives_when_it_does() {
        let got = RefCell::new(Vec::new());
        let send = |_: &(), message: TrayAskMessage| {
            got.borrow_mut().push(message);
            true
        };
        let mut asks = TrayAsks::default();
        asks.ask(TrayAsk::Free, send);
        assert!(got.borrow().is_empty());
        asks.listen((), send);
        assert_eq!(
            *got.borrow(),
            vec![TrayAskMessage {
                id: 1,
                ask: TrayAsk::Free
            }]
        );
        asks.ask(TrayAsk::Wake, send);
        assert_eq!(got.borrow().len(), 2);
        asks.listen((), send);
        assert_eq!(got.borrow().len(), 2);
    }

    #[test]
    fn only_the_last_ask_waits_and_every_ask_gets_a_new_id() {
        let got = RefCell::new(Vec::new());
        let send = |_: &(), message: TrayAskMessage| {
            got.borrow_mut().push(message);
            true
        };
        let mut asks = TrayAsks::default();
        asks.ask(TrayAsk::Free, send);
        asks.ask(TrayAsk::Wake, send);
        asks.listen((), send);
        assert_eq!(
            *got.borrow(),
            vec![TrayAskMessage {
                id: 2,
                ask: TrayAsk::Wake
            }]
        );
    }

    #[test]
    fn a_page_that_went_away_keeps_the_ask_for_the_next_one() {
        let refused = |_: &(), _: TrayAskMessage| false;
        let mut asks = TrayAsks::default();
        asks.listen((), refused);
        asks.ask(TrayAsk::Free, refused);
        let got = RefCell::new(Vec::new());
        asks.listen((), |_: &(), message: TrayAskMessage| {
            got.borrow_mut().push(message);
            true
        });
        assert_eq!(
            *got.borrow(),
            vec![TrayAskMessage {
                id: 1,
                ask: TrayAsk::Free
            }]
        );
    }
}
