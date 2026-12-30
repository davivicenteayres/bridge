const TICKET: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Accounts(String);

impl Accounts {
    pub fn new(address: &str) -> Option<Self> {
        let place = address.strip_prefix("https://")?;
        let is_place = !place.is_empty()
            && place
                .bytes()
                .all(|it| it.is_ascii_alphanumeric() || matches!(it, b'.' | b'-' | b':'));
        is_place.then(|| Self(address.to_owned()))
    }

    pub fn is_ours(&self, page: &str) -> bool {
        page.strip_prefix(&self.0)
            .and_then(|rest| rest.strip_prefix("/go/"))
            .is_some_and(|ticket| {
                ticket.len() == TICKET
                    && ticket
                        .bytes()
                        .all(|it| matches!(it, b'0'..=b'9' | b'a'..=b'f'))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::Accounts;

    #[test]
    fn the_two_bridges_open_the_same_pages() {
        let pages: serde_json::Value =
            serde_json::from_str(include_str!("../../../Tests/shared/host-pages.json")).unwrap();
        let every = |list: &serde_json::Value| -> Vec<String> {
            let words: Vec<String> = serde_json::from_value(list.clone()).unwrap();
            assert!(!words.is_empty());
            words
        };
        let ours = Accounts::new(pages["address"].as_str().unwrap()).unwrap();
        for page in every(&pages["opens"]) {
            assert!(ours.is_ours(&page), "{page}");
        }
        for page in every(&pages["refused"]) {
            assert!(!ours.is_ours(&page), "{page}");
        }
        for address in every(&pages["addresses"]["good"]) {
            assert!(Accounts::new(&address).is_some(), "{address}");
        }
        for address in every(&pages["addresses"]["bad"]) {
            assert!(Accounts::new(&address).is_none(), "{address}");
        }
    }
}
