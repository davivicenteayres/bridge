use std::time::Duration;

use super::PersonStep;

pub const NO_TEXT: &str = "No, exit";
pub const DOWN: &[u8] = b"\x1b[B";
pub const ENTER: &[u8] = b"\r";

impl PersonStep {
    pub const fn yes_text(self) -> &'static str {
        match self {
            Self::TrustFolder => "Yes, I trust",
            Self::AcceptBypass => "Yes, I accept",
        }
    }

    pub const fn claude_arguments(self) -> &'static [&'static str] {
        match self {
            Self::TrustFolder => &[],
            Self::AcceptBypass => &["--dangerously-skip-permissions"],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Accepted,
    NotAccepted,
    NoPrompt,
    Closed,
    Invalid,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Marked {
    Yes,
    No,
    Unsure,
    NoPrompt,
}

pub fn look(screen: &str, yes: &str) -> Marked {
    let Some(yes_prefix) = prefix_before(screen, yes) else {
        return Marked::NoPrompt;
    };
    let no_prefix = prefix_before(screen, NO_TEXT).unwrap_or_default();
    match yes_prefix.cmp(&no_prefix) {
        std::cmp::Ordering::Greater => Marked::Yes,
        std::cmp::Ordering::Less => Marked::No,
        std::cmp::Ordering::Equal => Marked::Unsure,
    }
}

fn prefix_before(screen: &str, text: &str) -> Option<usize> {
    screen.lines().find_map(|line| {
        line.find(text).map(|at| {
            line.get(..at)
                .unwrap_or_default()
                .chars()
                .filter(|character| !character.is_whitespace())
                .count()
        })
    })
}

pub trait PromptTerminal: Send {
    fn screen(&mut self) -> Option<String>;
    fn send(&mut self, keys: &[u8]);
}

#[derive(Debug, Clone, Copy)]
pub struct Timing {
    pub poll: Duration,
    pub settle: Duration,
    pub after_move: Duration,
    pub move_tries: u32,
    pub prompt_tries: u32,
    pub rounds: u32,
    pub moves: u32,
    pub close_tries: u32,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            poll: Duration::from_millis(500),
            settle: Duration::from_millis(1500),
            after_move: Duration::from_millis(300),
            move_tries: 20,
            prompt_tries: 50,
            rounds: 12,
            moves: 3,
            close_tries: 10,
        }
    }
}

pub async fn answer_prompt(
    terminal: &mut dyn PromptTerminal,
    yes: &str,
    timing: Timing,
) -> Outcome {
    let mut tries = 0;
    loop {
        match terminal.screen().map(|screen| look(&screen, yes)) {
            None => return Outcome::Closed,
            Some(Marked::Yes | Marked::No) => break,
            Some(Marked::Unsure | Marked::NoPrompt) => {}
        }
        tries += 1;
        if tries > timing.prompt_tries {
            return Outcome::NoPrompt;
        }
        tokio::time::sleep(timing.poll).await;
    }
    let mut moves = 0;
    let mut rounds = 0;
    loop {
        rounds += 1;
        if rounds > timing.rounds {
            return Outcome::NotAccepted;
        }
        let before = terminal.screen().map(|screen| look(&screen, yes));
        tokio::time::sleep(timing.settle).await;
        let Some(screen) = terminal.screen() else {
            return Outcome::Closed;
        };
        let now = look(&screen, yes);
        if matches!(now, Marked::NoPrompt | Marked::Unsure) {
            return Outcome::NotAccepted;
        }
        if before != Some(now) {
            continue;
        }
        if now == Marked::Yes {
            break;
        }
        moves += 1;
        if moves > timing.moves {
            return Outcome::NotAccepted;
        }
        terminal.send(DOWN);
        for _ in 0..timing.move_tries.max(1) {
            tokio::time::sleep(timing.after_move).await;
            let moved = terminal.screen().map(|screen| look(&screen, yes));
            if moved != Some(Marked::No) {
                break;
            }
        }
    }
    terminal.send(ENTER);
    let mut waited = 0;
    loop {
        tokio::time::sleep(timing.poll).await;
        match terminal.screen().map(|screen| look(&screen, yes)) {
            None => return Outcome::Closed,
            Some(Marked::NoPrompt) => return Outcome::Accepted,
            Some(_) => {}
        }
        waited += 1;
        if waited > timing.close_tries {
            return Outcome::NotAccepted;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{DOWN, ENTER, Marked, Outcome, PromptTerminal, Timing, answer_prompt, look};
    use crate::sessions::PersonStep;

    const TRUST: &str = "Yes, I trust";
    const SLOW_LOOKS: u32 = 6;

    fn dialog(marked_yes: bool, yes: &str, numbered: bool) -> String {
        let row = |marked: bool, number: u8, text: &str| {
            let mark = if marked { "❯ " } else { "  " };
            let number = if numbered {
                format!("{number}. ")
            } else {
                String::new()
            };
            format!(" {mark}{number}{text}\n")
        };
        format!(
            "Do you trust the files in this folder?\n\n{}{}",
            row(!marked_yes, 1, "No, exit"),
            row(marked_yes, 2, yes)
        )
    }

    #[test]
    fn the_marked_option_is_the_one_with_the_longer_prefix() {
        let yes = "Yes, I trust this folder";
        assert_eq!(look(&dialog(false, yes, false), TRUST), Marked::No);
        assert_eq!(look(&dialog(true, yes, false), TRUST), Marked::Yes);
        assert_eq!(look(&dialog(false, yes, true), TRUST), Marked::No);
        assert_eq!(look(&dialog(true, yes, true), TRUST), Marked::Yes);
        assert_eq!(
            look("   No, exit\n   Yes, I trust this folder\n", TRUST),
            Marked::Unsure
        );
        assert_eq!(look("❯ Try \"refactor\"\n", TRUST), Marked::NoPrompt);
        assert_eq!(look("", TRUST), Marked::NoPrompt);
        assert_eq!(look(" ❯ Yes, I trust this folder\n", TRUST), Marked::Yes);
        assert_eq!(
            look(&dialog(true, "Yes, I accept", false), TRUST),
            Marked::NoPrompt
        );
    }

    #[test]
    fn each_step_has_its_yes_and_its_claude_options() {
        assert_eq!(PersonStep::TrustFolder.yes_text(), "Yes, I trust");
        assert_eq!(PersonStep::AcceptBypass.yes_text(), "Yes, I accept");
        assert_eq!(PersonStep::TrustFolder.claude_arguments(), [] as [&str; 0]);
        assert_eq!(
            PersonStep::AcceptBypass.claude_arguments(),
            ["--dangerously-skip-permissions"]
        );
    }

    #[derive(Clone, Copy, PartialEq)]
    enum Mode {
        Plain,
        Once,
        Stuck,
        Numbered,
        Chain,
        Closes,
        NeverOpens,
        Slow,
    }

    struct FakePrompt {
        mode: Mode,
        yes: &'static str,
        marked_yes: bool,
        answered: bool,
        looks_since_move: u32,
        bounced: bool,
        gone: bool,
        pending: Vec<u32>,
        sent: Vec<Vec<u8>>,
    }

    impl FakePrompt {
        fn new(mode: Mode, yes: &'static str) -> Self {
            Self {
                mode,
                yes,
                marked_yes: false,
                answered: false,
                looks_since_move: 0,
                bounced: false,
                gone: false,
                pending: Vec::new(),
                sent: Vec::new(),
            }
        }
    }

    impl PromptTerminal for FakePrompt {
        fn screen(&mut self) -> Option<String> {
            if self.gone {
                return None;
            }
            if self.mode == Mode::NeverOpens {
                return Some("carregando…\n".to_owned());
            }
            if self.answered {
                return Some(if self.mode == Mode::Chain {
                    " ❯ No, exit\n   Yes, I trust this folder\n".to_owned()
                } else {
                    "❯ Try \"refactor\"\n".to_owned()
                });
            }
            for looks_left in &mut self.pending {
                *looks_left = looks_left.saturating_sub(1);
            }
            let landed = self
                .pending
                .iter()
                .filter(|looks_left| **looks_left == 0)
                .count();
            self.pending.retain(|looks_left| *looks_left > 0);
            if landed % 2 == 1 {
                self.marked_yes = !self.marked_yes;
            }
            self.looks_since_move += 1;
            if self.mode == Mode::Once
                && self.marked_yes
                && !self.bounced
                && self.looks_since_move > 1
            {
                self.bounced = true;
                self.marked_yes = false;
            }
            Some(dialog(
                self.marked_yes,
                self.yes,
                self.mode == Mode::Numbered,
            ))
        }

        fn send(&mut self, keys: &[u8]) {
            self.sent.push(keys.to_vec());
            if keys == DOWN && self.mode == Mode::Slow {
                self.pending.push(SLOW_LOOKS);
                return;
            }
            if keys == DOWN && self.mode != Mode::Stuck {
                self.marked_yes = !self.marked_yes;
                self.looks_since_move = 0;
            }
            if keys == ENTER {
                if self.mode == Mode::Closes || !self.marked_yes {
                    self.gone = true;
                } else {
                    self.answered = true;
                }
            }
        }
    }

    fn instant() -> Timing {
        Timing {
            poll: Duration::ZERO,
            settle: Duration::ZERO,
            after_move: Duration::ZERO,
            ..Timing::default()
        }
    }

    async fn run(mode: Mode, yes: &'static str, saying: &str) -> (Outcome, FakePrompt) {
        let mut prompt = FakePrompt::new(mode, yes);
        let outcome = answer_prompt(&mut prompt, saying, instant()).await;
        (outcome, prompt)
    }

    #[tokio::test]
    async fn yes_is_confirmed_after_one_move_down() {
        let (outcome, prompt) = run(Mode::Plain, "Yes, I trust this folder", TRUST).await;
        assert_eq!(outcome, Outcome::Accepted);
        assert_eq!(prompt.sent, [DOWN.to_vec(), ENTER.to_vec()]);
    }

    #[tokio::test]
    async fn yes_is_confirmed_only_after_it_stays_marked_even_when_the_prompt_jumps_back_once() {
        let (outcome, prompt) = run(Mode::Once, "Yes, I trust this folder", TRUST).await;
        assert_eq!(outcome, Outcome::Accepted);
        assert!(prompt.answered);
        assert_eq!(prompt.sent, [DOWN.to_vec(), DOWN.to_vec(), ENTER.to_vec()]);
    }

    #[tokio::test]
    async fn a_slow_prompt_gets_one_arrow_and_no_second_one_while_the_first_is_on_its_way() {
        let (outcome, prompt) = run(Mode::Slow, "Yes, I trust this folder", TRUST).await;
        assert_eq!(outcome, Outcome::Accepted);
        assert!(prompt.answered);
        assert_eq!(prompt.sent, [DOWN.to_vec(), ENTER.to_vec()]);
    }

    #[tokio::test]
    async fn a_prompt_where_the_mark_never_moves_is_given_up_without_confirming_anything() {
        let (outcome, prompt) = run(Mode::Stuck, "Yes, I trust this folder", TRUST).await;
        assert_eq!(outcome, Outcome::NotAccepted);
        assert!(!prompt.answered);
        assert_eq!(prompt.sent, [DOWN.to_vec(), DOWN.to_vec(), DOWN.to_vec()]);
    }

    #[tokio::test]
    async fn numbered_options_do_not_fool_it_about_which_one_is_marked() {
        let (outcome, prompt) = run(Mode::Numbered, "Yes, I trust this folder", TRUST).await;
        assert_eq!(outcome, Outcome::Accepted);
        assert!(prompt.answered);
    }

    #[tokio::test]
    async fn the_skip_permissions_warning_is_accepted_even_when_the_folder_question_comes_right_after()
     {
        let accept = PersonStep::AcceptBypass.yes_text();
        let (outcome, prompt) = run(Mode::Chain, "Yes, I accept", accept).await;
        assert_eq!(outcome, Outcome::Accepted);
        assert_eq!(prompt.sent, [DOWN.to_vec(), ENTER.to_vec()]);
    }

    #[tokio::test]
    async fn a_terminal_that_closes_or_never_shows_the_prompt_is_told_apart() {
        let (outcome, _) = run(Mode::Closes, "Yes, I trust this folder", TRUST).await;
        assert_eq!(outcome, Outcome::Closed);
        let (outcome, prompt) = run(Mode::NeverOpens, "Yes, I trust this folder", TRUST).await;
        assert_eq!(outcome, Outcome::NoPrompt);
        assert_eq!(prompt.sent, Vec::<Vec<u8>>::new());
        let mut gone = FakePrompt::new(Mode::Plain, "Yes, I trust this folder");
        gone.gone = true;
        assert_eq!(
            answer_prompt(&mut gone, TRUST, instant()).await,
            Outcome::Closed
        );
    }
}
