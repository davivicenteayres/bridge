pub const TITLE: &str = "Um computador espera a sua autorização";
pub const BODY: &str = "Abra a Bridge para responder. O pedido acaba em poucos minutos.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Waits {
    pub request: u64,
    pub seconds_left: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeStep {
    Nothing,
    Tells(Waits),
    TakesBack,
}

#[derive(Debug, Default)]
pub struct WaitingNotice {
    told: Option<u64>,
    is_up: bool,
}

impl WaitingNotice {
    pub fn follows(&mut self, waits: Option<Waits>, is_in_front: bool) -> NoticeStep {
        let request = waits.map(|waits| waits.request);
        if request == self.told {
            return NoticeStep::Nothing;
        }
        self.told = request;
        let was_up = self.is_up;
        let tells = waits.filter(|_| !is_in_front);
        self.is_up = tells.is_some();
        match tells {
            Some(waits) => NoticeStep::Tells(waits),
            None if was_up => NoticeStep::TakesBack,
            None => NoticeStep::Nothing,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use serde_json::json;

    use super::{NoticeStep, WaitingNotice, Waits};
    use crate::host_keeper::{Closing, Told};
    use crate::tray_menu::Answering;

    fn asked(all: &[(u64, bool)]) -> Told {
        let all = all
            .iter()
            .map(|(request, answered)| {
                json!({"request": request, "secondsLeft": 290, "answered": answered})
            })
            .collect::<Vec<_>>();
        Told::VouchAsked(json!(all))
    }

    fn tells(request: u64) -> NoticeStep {
        NoticeStep::Tells(Waits {
            request,
            seconds_left: 290,
        })
    }

    #[test]
    fn a_request_is_told_once_and_goes_when_it_ends() {
        let answering = Answering::default();
        let mut notice = WaitingNotice::default();
        let mut hears = |told: &Told, is_in_front| {
            answering.hear(told);
            notice.follows(answering.waits(), is_in_front)
        };
        assert_eq!(hears(&asked(&[]), false), NoticeStep::Nothing);
        assert_eq!(hears(&asked(&[(4, false)]), false), tells(4));
        assert_eq!(hears(&asked(&[(4, false)]), false), NoticeStep::Nothing);
        assert_eq!(hears(&asked(&[(4, true)]), false), NoticeStep::TakesBack);
        assert_eq!(hears(&asked(&[(4, true), (5, false)]), false), tells(5));
        assert_eq!(hears(&asked(&[(6, false)]), false), tells(6));
        assert_eq!(hears(&asked(&[]), false), NoticeStep::TakesBack);
        assert_eq!(hears(&asked(&[(7, false)]), false), tells(7));
        let closed = Told::Closed {
            how: Closing::NothingToDo,
            left: BTreeSet::new(),
        };
        assert_eq!(hears(&closed, false), NoticeStep::TakesBack);
    }

    #[test]
    fn with_the_bridge_in_front_the_window_already_says_it() {
        let mut notice = WaitingNotice::default();
        let waits = |request| {
            Some(Waits {
                request,
                seconds_left: 290,
            })
        };
        assert_eq!(notice.follows(waits(4), true), NoticeStep::Nothing);
        assert_eq!(notice.follows(waits(4), false), NoticeStep::Nothing);
        assert_eq!(notice.follows(waits(5), false), tells(5));
        assert_eq!(notice.follows(waits(6), true), NoticeStep::TakesBack);
        assert_eq!(notice.follows(None, false), NoticeStep::Nothing);
    }
}
