use std::cell::RefCell;
use std::fs;

use super::*;
use fake_accounts::Fake;

use crate::client::Web;
use crate::client::tests::contract;
use crate::roster::tests::Folder;

const BOTH: [Provider; 2] = [Provider::GitHub, Provider::Google];

#[test]
fn what_the_server_says_is_read_as_the_contract_means() {
    let contract = contract();
    let logins = contract["logins"].as_array().unwrap();
    assert_eq!(logins.len(), 7);
    for one in logins {
        let means: Option<Vec<Provider>> = serde_json::from_value(one["means"].clone()).unwrap();
        let body = one["body"].as_str().unwrap();
        assert_eq!(read(body.as_bytes()), means, "{body}");
    }
    let long = format!("{}{}", r#"{"logins":["github"]}"#, " ".repeat(LONGEST));
    assert_eq!(read(long.as_bytes()), None);
}

#[test]
fn what_is_kept_is_only_of_the_server_that_said_it() {
    let folder = Folder::new();
    fs::create_dir_all(&folder.0).unwrap();
    assert_eq!(kept(&folder.0, "https://ours.example"), None);
    keep(&folder.0, "https://ours.example", &BOTH);
    assert_eq!(kept(&folder.0, "https://ours.example"), Some(BOTH.to_vec()));
    assert_eq!(kept(&folder.0, "https://other.example"), None);
    keep(&folder.0, "https://ours.example", &BOTH[..1]);
    assert_eq!(
        kept(&folder.0, "https://ours.example"),
        Some(BOTH[..1].to_vec())
    );
    fs::write(folder.0.join(FILE), "{}").unwrap();
    assert_eq!(kept(&folder.0, "https://ours.example"), None);
}

async fn hears(place: &str, server: &str, folder: Option<&Path>) -> Vec<Vec<Provider>> {
    let heard = RefCell::new(Vec::new());
    let says = |it: &[Provider]| heard.borrow_mut().push(it.to_vec());
    ask(&Web::plain(place), server, folder, says).await;
    heard.into_inner()
}

#[tokio::test]
async fn it_says_what_it_knew_and_then_only_what_changed() {
    const OURS: &str = "https://ours.example";
    let folder = Folder::new();
    fs::create_dir_all(&folder.0).unwrap();
    let fake = Fake::new(OURS).unwrap();
    let (place, serving) = fake.serve(0).await.unwrap();
    let place = format!("http://{place}");
    let (both, one) = (BOTH.to_vec(), BOTH[..1].to_vec());
    let here = Some(folder.0.as_path());
    assert_eq!(hears(&place, OURS, here).await, std::slice::from_ref(&both));
    assert_eq!(hears(&place, OURS, here).await, std::slice::from_ref(&both));
    fake.has_no_google();
    assert_eq!(hears(&place, OURS, here).await, [both, one.clone()]);
    assert_eq!(hears(&place, OURS, None).await, std::slice::from_ref(&one));
    serving.abort();
    assert!(serving.await.unwrap_err().is_cancelled());
    assert_eq!(hears(&place, OURS, here).await, [one]);
    let other = hears(&place, "https://other.example", here).await;
    assert!(other.is_empty());
    assert!(hears(&place, OURS, None).await.is_empty());
    assert_eq!(line(&BOTH), r#"{"logins":["github","google"]}"#);
}

#[test]
fn the_logins_kept_by_every_earlier_bridge_still_read() {
    let now = Kept {
        server: "https://contas.example".to_owned(),
        logins: vec![Provider::GitHub, Provider::Google],
    };
    crate::frozen::still_reads("logins", &now);
}
