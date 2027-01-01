use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::Serialize;

use crate::host_keeper::Told;

use crate::WindowsMode;
use crate::waiting_notice::Waits;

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

pub const fn open_text(someone_waits: bool) -> &'static str {
    if someone_waits {
        "Abrir a Bridge (um computador espera a sua autorização)"
    } else {
        "Abrir a Bridge"
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Leaving {
    AtOnce,
    AsksAboutTheMove,
    TellsTheOthers,
}

impl Leaving {
    pub const fn asks(self) -> Option<&'static str> {
        match self {
            Self::AtOnce => None,
            Self::AsksAboutTheMove => Some(
                "Um agente está mudando de computador. Se você sair agora, a mudança para no meio, e a Bridge só a resolve quando abrir de novo.\n\nSair mesmo assim?",
            ),
            Self::TellsTheOthers => Some(
                "Os seus outros computadores deixam de ver este até a Bridge abrir de novo. Para continuar à vista, feche só a janela: a Bridge fica na bandeja.\n\nSair da Bridge?",
            ),
        }
    }
}

#[derive(Debug, Default)]
struct Seen {
    moving: BTreeSet<u64>,
    joined: Vec<String>,
    answering: BTreeMap<String, bool>,
    is_cut: bool,
    waits: Option<Waits>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Others {
    pub answers: bool,
    pub waits: Option<Waits>,
    pub line: String,
}

#[derive(Debug, Default)]
pub struct Answering(Mutex<Seen>);

impl Answering {
    fn seen(&self) -> MutexGuard<'_, Seen> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn says(&self) -> Others {
        Others {
            answers: self.others(),
            waits: self.waits(),
            line: self.line(),
        }
    }

    pub fn hear(&self, told: &Told) -> bool {
        let before = self.says();
        self.learn(told);
        before != self.says()
    }

    fn learn(&self, told: &Told) {
        let mut seen = self.seen();
        match told {
            Told::Computers(all) => {
                let joined = all.iter().filter(|one| one["waiting"] != true);
                seen.joined = joined
                    .filter_map(|one| one["machine"].as_str().map(str::to_owned))
                    .collect();
            }
            Told::Standing(standing) => {
                seen.is_cut = standing == "cut" || standing == "anotherAccount";
            }
            Told::Path(path) => {
                if let Some(machine) = path["machine"].as_str() {
                    let answers = matches!(path["how"].as_str(), Some("direct" | "internet"));
                    seen.answering.insert(machine.to_owned(), answers);
                }
            }
            Told::VouchAsked(asked) => {
                let mut all = asked.as_array().into_iter().flatten();
                seen.waits = all.find(|one| one["answered"] != true).and_then(|one| {
                    Some(Waits {
                        request: one["request"].as_u64()?,
                        seconds_left: one["secondsLeft"].as_u64()?,
                    })
                });
            }
            Told::Crosses { errand, .. } => {
                seen.moving.insert(*errand);
            }
            Told::News { errand, what } if what.get("ended").is_some() => {
                seen.moving.remove(errand);
            }
            Told::Closed { .. } => {
                seen.moving.clear();
                seen.answering.clear();
                seen.waits = None;
            }
            _ => {}
        }
    }

    pub fn others(&self) -> bool {
        let seen = self.seen();
        !seen.joined.is_empty() && !seen.is_cut
    }

    pub fn leaving(&self, was_told: bool) -> Leaving {
        if !self.seen().moving.is_empty() {
            return Leaving::AsksAboutTheMove;
        }
        if self.others() && !was_told {
            return Leaving::TellsTheOthers;
        }
        Leaving::AtOnce
    }

    pub fn waits(&self) -> Option<Waits> {
        self.seen().waits
    }

    pub fn line(&self) -> String {
        let seen = self.seen();
        if seen.waits.is_some() {
            return "Bridge: um computador espera a sua autorização".to_owned();
        }
        if seen.joined.is_empty() {
            return "Bridge".to_owned();
        }
        let seeing = seen
            .joined
            .iter()
            .filter(|machine| !seen.is_cut && seen.answering.get(*machine) == Some(&true))
            .count();
        match seeing {
            0 => "Bridge: nenhum dos seus outros computadores está vendo este".to_owned(),
            1 => "Bridge: à vista de 1 computador".to_owned(),
            many => format!("Bridge: à vista de {many} computadores"),
        }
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
    fn the_tray_only_says_it_is_seen_by_who_really_answers() {
        let one = serde_json::json!({"machine": "1", "waiting": false});
        let two = serde_json::json!({"machine": "2", "waiting": false});
        let path = |machine: &str, how: &str| {
            Told::Path(serde_json::json!({"machine": machine, "how": how, "lastSeen": null}))
        };
        let answering = Answering::default();
        assert_eq!(answering.line(), "Bridge");
        answering.hear(&Told::Computers(vec![one, two]));
        assert!(answering.line().contains("nenhum"));
        answering.hear(&path("1", "direct"));
        assert_eq!(answering.line(), "Bridge: à vista de 1 computador");
        answering.hear(&path("2", "internet"));
        assert_eq!(answering.line(), "Bridge: à vista de 2 computadores");
        answering.hear(&path("1", "none"));
        assert_eq!(answering.line(), "Bridge: à vista de 1 computador");
        answering.hear(&Told::Standing("cut".into()));
        assert!(answering.line().contains("nenhum"));
        assert!(answering.waits().is_none());
        let asked = Told::VouchAsked(
            serde_json::json!([{"request": 4, "secondsLeft": 290, "answered": false}]),
        );
        assert!(answering.hear(&asked), "the tray is told to change");
        assert!(!answering.hear(&asked), "and only when something changed");
        assert!(answering.waits().is_some());
        assert!(answering.line().contains("espera a sua autorização"));
        answering.hear(&Told::VouchAsked(serde_json::json!([])));
        assert!(answering.waits().is_none());
        assert_ne!(open_text(true), open_text(false));
    }

    #[test]
    fn leaving_asks_about_a_move_every_time_and_about_the_others_once() {
        let answering = Answering::default();
        assert_eq!(answering.leaving(false), Leaving::AtOnce);
        let joined = serde_json::json!({"machine": "2", "waiting": false});
        answering.hear(&Told::Computers(vec![joined]));
        assert_eq!(answering.leaving(false), Leaving::TellsTheOthers);
        assert_eq!(answering.leaving(true), Leaving::AtOnce);
        let news = |what| Told::News { errand: 7, what };
        answering.hear(&Told::Crosses {
            errand: 7,
            crossing: "a1".to_owned(),
        });
        answering.hear(&news(serde_json::json!({"goes": "stopping"})));
        assert_eq!(answering.leaving(true), Leaving::AsksAboutTheMove);
        answering.hear(&news(serde_json::json!({"ended": "noRoad"})));
        assert_eq!(answering.leaving(true), Leaving::AtOnce);
        assert!(Leaving::AtOnce.asks().is_none());
        assert!(Leaving::AsksAboutTheMove.asks().is_some());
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
