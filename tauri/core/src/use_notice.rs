use serde::Deserialize;
use serde_json::Value;

use crate::words::uses::used_notice;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Used {
    machine: String,
    name: Option<String>,
    times: Vec<Times>,
    owes_notice: bool,
}

#[derive(Deserialize)]
struct Times {
    what: String,
    went: String,
    last: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tells {
    pub machine: String,
    pub title: String,
}

pub fn tells(used: &Value, is_in_front: bool, opened_at: u64) -> Option<Tells> {
    let used = Used::deserialize(used).ok()?;
    let counts = |one: &&Times| one.went == "done" && one.what != "sawCode";
    let came_before = || {
        let last = used.times.iter().find(counts);
        last.is_some_and(|one| one.last < opened_at)
    };
    if !used.owes_notice || (is_in_front && !came_before()) {
        return None;
    }
    let title = used.name.map_or_else(
        || used_notice::someone().to_owned(),
        |name| used_notice::title(&name),
    );
    Some(Tells {
        machine: used.machine,
        title,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::tells;

    const OPENED: u64 = 1_798_000_000;

    fn used(times: &[(&str, &str, u64)], name: Option<&str>, owes: bool) -> Value {
        let times: Vec<Value> = times
            .iter()
            .map(|(what, went, last)| {
                json!({
                    "what": what, "went": went, "last": last,
                    "road": "direct", "first": last, "count": 1
                })
            })
            .collect();
        json!({
            "machine": "02", "name": name, "times": times,
            "cut": null, "lost": null, "unread": null, "owesNotice": owes
        })
    }

    #[test]
    fn in_front_it_only_tells_what_came_before_it_opened() {
        let before = used(&[("wrote", "done", OPENED - 9)], Some("Sala"), true);
        let now = used(
            &[
                ("sawCode", "done", OPENED + 20),
                ("wrote", "done", OPENED + 10),
                ("opened", "done", OPENED - 9),
            ],
            None,
            true,
        );
        let told = tells(&before, true, OPENED).unwrap();
        assert_eq!(
            (told.machine.as_str(), told.title.as_str()),
            ("02", "Sala usou este computador")
        );
        assert!(tells(&before, false, OPENED).is_some());
        assert_eq!(tells(&now, true, OPENED), None);
        let told = tells(&now, false, OPENED).unwrap();
        assert_eq!(told.title, "Outro computador usou este");
    }

    #[test]
    fn what_was_already_told_or_is_not_understood_is_not_told() {
        let told = used(&[("wrote", "done", 1)], None, false);
        assert_eq!(tells(&told, false, OPENED), None);
        assert_eq!(tells(&json!({"machine": 2}), false, OPENED), None);
    }
}
