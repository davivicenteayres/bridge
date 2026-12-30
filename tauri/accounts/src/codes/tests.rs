use std::net::{IpAddr, Ipv4Addr};

use super::*;

const LINUX: Identity = [3; 32];
const WAIT: Duration = Duration::from_secs(5);

fn site(last: u8) -> Site {
    Site::of(IpAddr::V4(Ipv4Addr::new(192, 0, 2, last)))
}

fn opened(life: Duration, wait: Duration) -> Opened {
    Opened {
        provider: Provider::GitHub,
        device_code: "a".to_owned(),
        life,
        wait,
    }
}

fn given(codes: &mut Codes, life: Duration, wait: Duration, now: Instant) -> Place {
    let place = codes.open(LINUX, site(1), now).unwrap();
    codes.keep(LINUX, place, opened(life, wait), now).unwrap();
    place
}

#[test]
fn it_asks_the_provider_no_faster_than_it_was_told() {
    let (mut codes, now) = (Codes::default(), Instant::now());
    let place = given(&mut codes, LONGEST_LIFE, WAIT, now);
    assert_eq!(codes.ask(LINUX, now).err(), Some(Refused::TooSoon));
    assert!(codes.ask(LINUX, now + WAIT).is_ok());
    assert_eq!(codes.ask(LINUX, now + WAIT).err(), Some(Refused::TooSoon));
    codes.slow_down(LINUX, place, now + WAIT);
    let soon = codes.ask(LINUX, now + WAIT * 2);
    assert_eq!(soon.err(), Some(Refused::TooSoon));
    assert!(codes.ask(LINUX, now + WAIT * 3).is_ok());
}

#[test]
fn a_code_ends_once_and_only_for_the_one_that_asked() {
    let (mut codes, now) = (Codes::default(), Instant::now());
    let place = given(&mut codes, LONGEST_LIFE, WAIT, now);
    assert_eq!(codes.ask([9; 32], now + WAIT).err(), Some(Refused::Unknown));
    assert_eq!(codes.finish([9; 32], place, now), Err(Refused::Unknown));
    assert_eq!(codes.finish(LINUX, place, now), Ok(()));
    assert_eq!(codes.finish(LINUX, place, now), Err(Refused::Unknown));
}

#[test]
fn an_answer_to_one_given_up_or_replaced_enters_nowhere() {
    let (mut codes, now) = (Codes::default(), Instant::now());
    let first = codes.open(LINUX, site(1), now).unwrap();
    let second = given(&mut codes, LONGEST_LIFE, WAIT, now);
    let late = codes.keep(LINUX, first, opened(LONGEST_LIFE, WAIT), now);
    assert_eq!(late, Err(Refused::Unknown));
    assert_eq!(codes.finish(LINUX, first, now), Err(Refused::Unknown));
    codes.give_up(LINUX);
    assert_eq!(codes.finish(LINUX, second, now), Err(Refused::Unknown));
}

#[test]
fn whatever_the_provider_says_a_code_has_an_end() {
    let (mut codes, now) = (Codes::default(), Instant::now());
    for wait in [Duration::ZERO, Duration::MAX] {
        given(&mut codes, Duration::MAX, wait, now);
        assert_eq!(codes.ask(LINUX, now).err(), Some(Refused::TooSoon));
        let late = codes.ask(LINUX, now + LONGEST_LIFE);
        assert_eq!(late.err(), Some(Refused::Expired));
    }
    let place = given(&mut codes, LONGEST_LIFE, Duration::MAX, now);
    codes.slow_down(LINUX, place, now);
    let late = codes.finish(LINUX, place, now + LONGEST_LIFE);
    assert_eq!(late, Err(Refused::Expired));
}

#[test]
fn a_provider_that_takes_too_long_opened_nothing() {
    let (mut codes, now) = (Codes::default(), Instant::now());
    let place = codes.open(LINUX, site(1), now).unwrap();
    assert_eq!(codes.ask(LINUX, now).err(), Some(Refused::TooSoon));
    let late = now + ANSWER_LIFE;
    let kept = codes.keep(LINUX, place, opened(LONGEST_LIFE, WAIT), late);
    assert_eq!(kept, Err(Refused::Expired));
}

#[test]
fn opening_and_giving_up_counts_the_same() {
    let (mut codes, now) = (Codes::default(), Instant::now());
    for _ in 0..MOST_BY_SITE {
        codes.open(LINUX, site(1), now).unwrap();
        codes.give_up(LINUX);
    }
    assert_eq!(codes.open(LINUX, site(1), now), Err(Refused::Busy));
    assert!(codes.open(LINUX, site(2), now).is_ok());
    assert!(codes.open(LINUX, site(1), now + LONGEST_LIFE).is_ok());
    assert_eq!(format!("{:?}", opened(WAIT, WAIT)), "Opened");
}
