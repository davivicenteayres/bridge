use std::path::PathBuf;
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use bridge_core::host_keeper::{Closing, HostKeeper, Pace, Told, Unasked, beside};
use serde_json::json;

#[test]
#[ignore = "opens the real program on the network: only the CI runs it, as a person who is no administrator"]
fn the_keeper_opens_the_real_program_only_when_asked_and_closes_it() {
    let program = PathBuf::from(std::env::var_os("KB_REAL_HOST").unwrap());
    let data = PathBuf::from(std::env::var_os("KB_REAL_DATA").unwrap());
    let said = Arc::new(Mutex::new(Vec::<String>::new()));
    let hears = Arc::clone(&said);
    let open = beside(
        program,
        Arc::new(move |line: &str| hears.lock().unwrap().push(line.to_owned())),
    );
    let (tells, told) = mpsc::channel();
    let folder = data.join("KiwiBridge").join("computers");
    let list = folder.join("computers.json");
    let keeper = HostKeeper::new(folder, Pace::default(), open, None, move |what| {
        drop(tells.send(what));
    });

    keeper.wake();
    let look = keeper.ask(keeper.number(), &json!("account"));
    assert_eq!(look, Err(Unasked::NothingKept));
    assert!(told.recv_timeout(Duration::from_secs(4)).is_err());
    assert!(!list.exists());
    assert!(said.lock().unwrap().is_empty());

    let errand = keeper.number();
    let asked = keeper.ask(errand, &json!({"login": {"with": "github"}}));
    assert_eq!(asked, Ok(()), "{:?}", said.lock().unwrap());
    let next = || {
        let what = told.recv_timeout(Duration::from_secs(20));
        what.unwrap_or_else(|why| panic!("{why}; it said {:?}", said.lock().unwrap()))
    };
    assert_eq!(next(), Told::Ready);
    let ends = |errand: u64| loop {
        match next() {
            Told::News { errand: of, what } => {
                assert_eq!(of, errand);
                break what;
            }
            Told::Closed { how, .. } => panic!("{how:?}; it said {:?}", said.lock().unwrap()),
            _ => {}
        }
    };
    let no_server = json!({"ended": {"notDone": "noServer"}});
    assert_eq!(ends(errand), no_server);
    let errand = keeper.number();
    assert_eq!(keeper.ask(errand, &json!("account")), Ok(()));
    assert_eq!(ends(errand), no_server);
    assert!(!list.exists());

    let started = Instant::now();
    keeper.stop();
    let took = started.elapsed();
    let closed = loop {
        if let Told::Closed { how, .. } = next() {
            break how;
        }
    };
    assert_eq!(
        closed,
        Closing::NothingToDo,
        "it left by itself, in {took:?}"
    );
    let said = said.lock().unwrap();
    assert!(said.iter().any(|line| line.contains("aberto.")), "{said:?}");
}
