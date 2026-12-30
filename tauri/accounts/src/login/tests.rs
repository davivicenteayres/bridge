use std::net::{IpAddr, Ipv4Addr};

use super::*;
use crate::providers::tests::bare;

const BRIDGE: Identity = [1; 32];
const THIEF: Identity = [9; 32];
const SECRET: Secret = [5; 32];

fn wish(from: Identity) -> Wish {
    Wish {
        from,
        provider: Provider::GitHub,
        secret_hash: hash(&SECRET),
        port: 50_000,
        site: site(1),
    }
}

fn site(last: u8) -> Site {
    Site::of(IpAddr::V4(Ipv4Addr::new(192, 0, 2, last)))
}

fn home(logins: &mut Logins, from: Identity, now: Instant) -> Home {
    let ticket = logins.ask(wish(from), now).unwrap();
    let leaving = logins.leave(&ticket, now).unwrap();
    let returned = logins.come_back(&leaving.state, Some(&leaving.cookie), now);
    let returned = returned.unwrap();
    assert_eq!(returned.verifier, leaving.verifier);
    logins
        .send_home(&returned, bare(Provider::GitHub, "123"), now)
        .unwrap()
}

#[test]
fn the_one_that_asked_enters_once() {
    let (mut logins, now) = (Logins::default(), Instant::now());
    let Home { port, pass } = home(&mut logins, BRIDGE, now);
    assert_eq!(port, 50_000);
    let account = logins.finish(BRIDGE, &pass, &SECRET, now).unwrap();
    assert_eq!(
        (account.provider, account.number.as_str()),
        (Provider::GitHub, "123")
    );
    let again = logins.finish(BRIDGE, &pass, &SECRET, now);
    assert_eq!(again, Err(Refused::Unknown));
}

#[test]
fn a_pass_alone_or_with_another_identity_enters_nowhere_and_is_burnt() {
    for (from, secret) in [(THIEF, SECRET), (BRIDGE, [6; 32])] {
        let (mut logins, now) = (Logins::default(), Instant::now());
        let pass = home(&mut logins, BRIDGE, now).pass;
        let stolen = logins.finish(from, &pass, &secret, now);
        assert_eq!(stolen, Err(Refused::NotTheOneThatAsked));
        let late = logins.finish(BRIDGE, &pass, &SECRET, now);
        assert_eq!(late, Err(Refused::Unknown));
    }
}

#[test]
fn a_return_in_another_browser_is_refused_and_ends_it() {
    for cookie in [None, Some([7; 32])] {
        let (mut logins, now) = (Logins::default(), Instant::now());
        let ticket = logins.ask(wish(BRIDGE), now).unwrap();
        let leaving = logins.leave(&ticket, now).unwrap();
        let other = logins.come_back(&leaving.state, cookie.as_ref(), now);
        assert_eq!(other.err(), Some(Refused::AnotherBrowser));
        let own = logins.come_back(&leaving.state, Some(&leaving.cookie), now);
        assert_eq!(own.err(), Some(Refused::Unknown));
    }
}

#[test]
fn an_address_opens_once_and_everything_has_a_deadline() {
    let (mut logins, now) = (Logins::default(), Instant::now());
    let ticket = logins.ask(wish(BRIDGE), now).unwrap();
    assert!(logins.leave(&ticket, now).is_ok());
    assert_eq!(logins.leave(&ticket, now).err(), Some(Refused::Unknown));

    let ticket = logins.ask(wish(BRIDGE), now).unwrap();
    let late = logins.leave(&ticket, now + LOGIN_LIFE);
    assert_eq!(late.err(), Some(Refused::Expired));

    let pass = home(&mut logins, BRIDGE, now).pass;
    let late = logins.finish(BRIDGE, &pass, &SECRET, now + PASS_LIFE);
    assert_eq!(late, Err(Refused::Expired));
}

#[test]
fn asking_again_or_giving_up_ends_the_one_before() {
    let (mut logins, now) = (Logins::default(), Instant::now());
    let first = logins.ask(wish(BRIDGE), now).unwrap();
    let second = logins.ask(wish(BRIDGE), now).unwrap();
    assert_eq!(logins.leave(&first, now).err(), Some(Refused::Unknown));
    logins.give_up(BRIDGE);
    assert_eq!(logins.leave(&second, now).err(), Some(Refused::Unknown));
    let pass = home(&mut logins, BRIDGE, now).pass;
    logins.give_up(THIEF);
    assert!(logins.finish(BRIDGE, &pass, &SECRET, now).is_ok());
}

#[test]
fn a_port_of_the_system_is_refused() {
    let mut logins = Logins::default();
    let asked = Wish {
        port: 80,
        ..wish(BRIDGE)
    };
    assert_eq!(logins.ask(asked, Instant::now()), Err(Refused::BadPort));
}

#[test]
fn one_place_cannot_take_every_open_login() {
    let (mut logins, now) = (Logins::default(), Instant::now());
    for byte in 0..MOST_BY_SITE {
        let from = [u8::try_from(byte).unwrap(); 32];
        assert!(logins.ask(wish(from), now).is_ok());
    }
    let one_more = wish([200; 32]);
    assert_eq!(logins.ask(one_more, now), Err(Refused::Busy));
    let elsewhere = Wish {
        site: site(2),
        ..one_more
    };
    assert!(logins.ask(elsewhere, now).is_ok());
    assert!(logins.ask(one_more, now + LOGIN_LIFE).is_ok());
}

#[test]
fn nothing_secret_is_ever_printed() {
    let (mut logins, now) = (Logins::default(), Instant::now());
    let ticket = logins.ask(wish(BRIDGE), now).unwrap();
    let leaving = logins.leave(&ticket, now).unwrap();
    assert_eq!(format!("{leaving:?}"), "Leaving");
    let returned = logins.come_back(&leaving.state, Some(&leaving.cookie), now);
    let returned = returned.unwrap();
    assert_eq!(format!("{returned:?}"), "Returned");
    let home = logins
        .send_home(&returned, bare(Provider::GitHub, "123"), now)
        .unwrap();
    assert_eq!(format!("{home:?}"), "Home");
    let account = logins.finish(BRIDGE, &home.pass, &SECRET, now).unwrap();
    assert_eq!(format!("{account:?}"), "Account");
}
