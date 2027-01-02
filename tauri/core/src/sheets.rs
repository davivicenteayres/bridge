use serde::Deserialize;

use crate::demo::wants_demo;

pub const DEMO_SPRING_FLAG: &str = "--demo-spring";
const MAX_FRAMES: u32 = 10_000;

pub fn wants_demo_spring<S: AsRef<str>>(arguments: impl IntoIterator<Item = S>) -> bool {
    let words: Vec<S> = arguments.into_iter().collect();
    wants_demo(words.iter().map(AsRef::as_ref))
        && words
            .iter()
            .any(|argument| argument.as_ref() == DEMO_SPRING_FLAG)
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "how", rename_all = "camelCase", deny_unknown_fields)]
pub enum SheetWord {
    NoCard,
    First { late: u32, frames: u32 },
    Off { late: [u32; 2], most: u32 },
}

pub fn sheet_line(word: &SheetWord) -> Option<String> {
    match word {
        SheetWord::NoCard => {
            Some("As folhas abrem logo: o navegador não mostrou uma placa gráfica.".to_owned())
        }
        SheetWord::First { late, frames } if late <= frames && *frames <= MAX_FRAMES => Some(
            format!("A primeira folha com mola: {late} quadros tarde em {frames}."),
        ),
        SheetWord::Off {
            late: [first, second],
            most,
        } if [first, second, most].iter().all(|n| **n <= MAX_FRAMES) => Some(format!(
            "As folhas passam a abrir logo até a Bridge fechar: {first} e {second} quadros tarde em duas seguidas, e o máximo é {most}."
        )),
        SheetWord::First { .. } | SheetWord::Off { .. } => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(word: &str) -> Option<String> {
        sheet_line(&serde_json::from_str(word).ok()?)
    }

    #[test]
    fn the_page_says_only_numbers_and_the_log_gets_a_sentence() {
        assert_eq!(
            said(r#"{"how":"noCard"}"#).as_deref(),
            Some("As folhas abrem logo: o navegador não mostrou uma placa gráfica.")
        );
        assert_eq!(
            said(r#"{"how":"first","late":1,"frames":18}"#).as_deref(),
            Some("A primeira folha com mola: 1 quadros tarde em 18.")
        );
        assert_eq!(
            said(r#"{"how":"off","late":[7,5],"most":4}"#).as_deref(),
            Some(
                "As folhas passam a abrir logo até a Bridge fechar: 7 e 5 quadros tarde em duas seguidas, e o máximo é 4."
            )
        );
        for refused in [
            r#"{"how":"first","late":19,"frames":18}"#,
            r#"{"how":"first","late":1,"frames":10001}"#,
            r#"{"how":"off","late":[7,10001],"most":4}"#,
            r#"{"how":"off","late":[7],"most":4}"#,
            r#"{"how":"first","late":1,"frames":18,"name":"texto"}"#,
            r#"{"how":"texto"}"#,
        ] {
            assert_eq!(said(refused), None, "{refused}");
        }
    }

    #[test]
    fn only_the_demo_can_force_the_spring() {
        assert!(wants_demo_spring(["bridge", "--demo", "--demo-spring"]));
        assert!(!wants_demo_spring(["bridge", "--demo-spring"]));
        assert!(!wants_demo_spring(["bridge", "--demo"]));
    }
}
