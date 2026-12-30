use std::net::{IpAddr, Ipv4Addr};

use super::*;

const LINUX: Identity = [3; 32];
const WAIT: Duration = Duration::from_secs(5);

fn site(last: u8) -> Site {
    Site::of(IpAddr::V4(Ipv4Addr::new(192, 0, 2, last)))
}

fn opened(code: &str) -> Opened {
    Opened {
        provider: Provider::GitHub,
        device_code: code.to_owned(),
        life: Duration::from_mins(15),
        wait: WAIT,
    }
}

#[test]
fn it_asks_the_provider_no_faster_than_it_was_told() {
    let (mut codes, now) = (Codes::default(), Instant::now());
    codes.keep(LINUX, site(1), opened("a"), now).unwrap();
    assert_eq!(codes.ask(LINUX, now).err(), Some(Refused::TooSoon));
    assert!(codes.ask(LINUX, now + WAIT).is_ok());
    assert_eq!(codes.ask(LINUX, now + WAIT).err(), Some(Refused::TooSoon));
    codes.slow_down(LINUX, now + WAIT);
    let soon = codes.ask(LINUX, now + WAIT * 2);
    assert_eq!(soon.err(), Some(Refused::TooSoon));
    assert!(codes.ask(LINUX, now + WAIT * 3).is_ok());
}

#[test]
fn a_code_ends_once_and_only_for_the_one_that_asked() {
    let (mut codes, now) = (Codes::default(), Instant::now());
    codes.keep(LINUX, site(1), opened("a"), now).unwrap();
    let asked = codes.ask(LINUX, now + WAIT).unwrap();
    assert_eq!(codes.ask([9; 32], now + WAIT).err(), Some(Refused::Unknown));
    assert_eq!(codes.finish([9; 32], &asked), Err(Refused::Unknown));
    assert_eq!(codes.finish(LINUX, &asked), Ok(()));
    assert_eq!(codes.finish(LINUX, &asked), Err(Refused::Unknown));
}

#[test]
fn an_answer_to_one_given_up_or_replaced_enters_nowhere() {
    let (mut codes, now) = (Codes::default(), Instant::now());
    codes.keep(LINUX, site(1), opened("a"), now).unwrap();
    let first = codes.ask(LINUX, now + WAIT).unwrap();
    codes.keep(LINUX, site(1), opened("b"), now).unwrap();
    assert_eq!(codes.finish(LINUX, &first), Err(Refused::Unknown));
    let second = codes.ask(LINUX, now + WAIT).unwrap();
    codes.give_up(LINUX);
    assert_eq!(codes.finish(LINUX, &second), Err(Refused::Unknown));
}

#[test]
fn whatever_the_provider_says_a_code_has_an_end() {
    let (mut codes, now) = (Codes::default(), Instant::now());
    let forever = Opened {
        life: Duration::from_hours(24),
        wait: Duration::ZERO,
        ..opened("a")
    };
    codes.keep(LINUX, site(1), forever, now).unwrap();
    assert_eq!(codes.ask(LINUX, now).err(), Some(Refused::TooSoon));
    let late = codes.ask(LINUX, now + LONGEST_LIFE);
    assert_eq!(late.err(), Some(Refused::Expired));
}

#[test]
fn one_place_cannot_take_every_code() {
    let (mut codes, now) = (Codes::default(), Instant::now());
    for byte in 0..MOST_BY_SITE {
        let from = [u8::try_from(byte).unwrap(); 32];
        codes.keep(from, site(1), opened("a"), now).unwrap();
    }
    assert_eq!(codes.has_room(site(1), now), Err(Refused::Busy));
    assert_eq!(codes.has_room(site(2), now), Ok(()));
    assert_eq!(codes.has_room(site(1), now + LONGEST_LIFE), Ok(()));
    assert_eq!(format!("{:?}", opened("a")), "Opened");
}
