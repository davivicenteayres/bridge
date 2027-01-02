use std::path::Path;

use serde_json::json;

use super::two_computers::{Place, Typed, join, step};
use super::two_houses::{a_linux_that_controls, the_linux, the_windows};

const ABOUT_THE_PERSON: &str = "data/KiwiBridge/computers/you.json";

fn knows(root: &Path) -> String {
    std::fs::read_to_string(root.join(ABOUT_THE_PERSON)).unwrap_or_default()
}

struct Terminal {
    place: Option<Place>,
    open: Option<Typed>,
}

impl Terminal {
    fn does(&mut self, wish: &str) -> String {
        let (what, rest) = wish.split_once(' ').unwrap_or((wish, ""));
        match what {
            "joins" => {
                self.is_cut();
                let place = self.place.take().unwrap();
                self.open = Some(Typed::at(place, &["join"]));
            }
            "types" => self.open.as_mut().unwrap().types(rest),
            "said" => return self.open.as_ref().unwrap().has_said(),
            "knows" => return knows(self.open.as_ref().unwrap().root()),
            other => panic!("the terminal does not know {other}"),
        }
        String::new()
    }

    fn is_cut(&mut self) {
        if let Some(open) = self.open.take() {
            self.place = Some(open.is_cut());
        }
    }
}

fn answers(window: &Path, does: impl FnOnce(&str) -> String) {
    let wish = window.join("wish");
    let Ok(wanted) = std::fs::read_to_string(&wish) else {
        return;
    };
    std::fs::remove_file(&wish).unwrap();
    let part = window.join("granted.part");
    std::fs::write(&part, does(wanted.trim())).unwrap();
    std::fs::rename(part, window.join("granted")).unwrap();
}

#[test]
#[ignore = "opens the real window of a Windows and a real Linux terminal: only the CI runs it"]
fn a_person_joins_a_windows_and_a_linux_by_the_buttons() {
    step("os dois entram na mesma conta");
    let mut home = the_windows("by-hand", "by-hand").opens();
    home.enters();
    let home = home.closes();
    let mut enters = Typed::at(the_linux("by-hand-linux"), &["login"]);
    enters.shows("Entrar com: 1 GitHub, 2 Google.");
    enters.types("1");
    enters.shows("Este computador entrou na conta");
    let mut terminal = Terminal {
        place: Some(enters.ends()),
        open: None,
    };

    step("a pessoa junta-os pelos botões da janela e pelo terminal");
    home.at_the_window("join-windows.ps1", &[], |window| {
        answers(window, |wish| match wish {
            "hello says no" => {
                home.declines(true);
                String::new()
            }
            "hello says yes" => {
                home.declines(false);
                String::new()
            }
            other => terminal.does(other),
        });
    });
    terminal.is_cut();
}

#[test]
#[ignore = "opens the real window of a Windows and a real Linux program: only the CI runs it"]
fn a_nickname_changed_in_the_window_reaches_another_computer_that_controls() {
    step("um Windows e outro computador que manda entram na mesma conta, e juntam-se");
    let mut home = the_windows("nickname", "nickname").opens();
    let mut other = a_linux_that_controls("nickname-there").opens();
    home.enters();
    other.enters();
    let here = home.wants(&json!("join"));
    for ended in join(&mut home, here, &mut other, true) {
        assert!(ended["joined"]["machine"].is_string(), "{ended}");
    }
    let home = home.closes();

    step("a pessoa muda o apelido na janela, e o outro computador fica a saber");
    let words = ["-OnlyNickname", "-LoadSeconds", "240"];
    home.at_the_window("join-windows.ps1", &words, |window| {
        answers(window, |wish| {
            assert_eq!(wish, "knows");
            knows(&other.place.root)
        });
    });
    other.closes();
}
