use std::sync::Mutex;

use tokio::time::timeout;

use super::*;
use crate::client::{Server, ServerError};
use crate::joining::tests::server::{Loses, NAME, accounts_with, line_to};
use crate::post::Post;
use crate::roads::Addresses;
use crate::touch::{State, Touch};

const SOON: Duration = Duration::from_secs(40);

type Signs = Box<dyn Fn(&str) -> Vec<u8>>;

fn touch(side: &Side, place: &str, lost: Option<&'static str>) -> Touch<Loses, Signs> {
    let secret = side.endpoint.secret_key().clone();
    let sign: Signs = Box::new(move |text| secret.sign(text.as_bytes()).to_bytes().to_vec());
    let line = line_to(place, lost);
    let server = Server::new(line, NAME.to_owned(), side.keys.identity(), sign);
    Touch {
        host: Arc::clone(&side.host),
        endpoint: side.endpoint.clone(),
        relays: Vec::new(),
        addresses: Addresses::default(),
        bridges: side.bridges.clone(),
        post: Post::new(server).unwrap(),
    }
}

async fn until(is_so: impl Fn() -> bool) {
    while !is_so() {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test]
async fn two_that_joined_find_each_other_with_no_address_given() {
    for lost in [None, Some("/v1/addresses"), Some("/v1/address-put")] {
        let Pair { sides: [a, b], .. } = pair(true).await;
        let ids = [a.keys.identity(), b.keys.identity()];
        let (place, _folder) = accounts_with(ids).await;
        let (of_a, of_b) = (touch(&a, &place, lost), touch(&b, &place, lost));
        let addresses = [of_a.addresses.clone(), of_b.addresses.clone()];
        let reached = Mutex::new(BTreeSet::new());
        let in_reach = |machine| {
            reached.lock().unwrap().insert(machine);
        };
        let both = || {
            let knows = addresses[0].of(ids[1]).is_some() && addresses[1].of(ids[0]).is_some();
            knows && a.has(&b) && b.has(&a) && reached.lock().unwrap().len() == 2
        };
        let met = timeout(SOON, async {
            tokio::select! {
                () = of_a.keep(in_reach, |_| ()) => {}
                () = of_b.keep(in_reach, |_| ()) => {}
                () = until(both) => {}
            }
        });
        assert!(met.await.is_ok(), "{lost:?}");
        assert!(matches!(a.sees(&b).await, Ok(Answer::Seen(_))));
    }
}

#[tokio::test]
async fn with_no_bridge_nothing_is_asked_and_the_address_is_forgotten() {
    let Pair { sides: [a, b], .. } = pair(true).await;
    let nowhere = "http://127.0.0.1:9";
    let of_a = touch(&a, nowhere, None);
    let addresses = of_a.addresses.clone();
    let there = b.keys.identity();
    assert!(addresses.put(there, b.address.clone()));
    assert!(a.host.leave(there, Leaving::TakenOut).await);
    let said = Mutex::new(Vec::new());
    let says = |state: &State| said.lock().unwrap().push(state.clone());
    let kept = of_a.keep(|_| (), says);
    assert!(timeout(Duration::from_secs(2), kept).await.is_err());
    assert_eq!(addresses.of(there), None);
    assert!(said.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_server_that_does_not_answer_is_said_once() {
    let Pair { sides: [a, _b], .. } = pair(true).await;
    let said = Mutex::new(Vec::new());
    let says = |state: &State| said.lock().unwrap().push(state.failed.clone());
    let kept = touch(&a, "http://127.0.0.1:9", None).keep(|_| (), says);
    assert!(timeout(Duration::from_secs(9), kept).await.is_err());
    assert_eq!(*said.lock().unwrap(), [Some(ServerError::NoAnswer)]);
}
