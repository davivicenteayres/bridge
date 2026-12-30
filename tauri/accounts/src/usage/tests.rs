use super::*;

const ONE: AccountId = [1; 32];
const TWO: AccountId = [2; 32];
const CAPS: Caps = Caps {
    account: 100,
    month: 1000,
};
const LAST_OF_DECEMBER: u64 = 1_798_761_599;

#[test]
fn a_month_begins_on_its_first_day_in_utc() {
    for (now, ends) in [
        (0, 2_678_400),
        (LAST_OF_DECEMBER, LAST_OF_DECEMBER + 1),
        (LAST_OF_DECEMBER + 1, 1_801_440_000),
        (1_709_164_800, 1_709_251_200),
        (1_709_251_199, 1_709_251_200),
        (1_709_251_200, 1_711_929_600),
    ] {
        assert_eq!(ends_at(now), ends, "{now}");
    }
    let mut last = 0;
    for day in 0..80_000 {
        let month = month_of(day * DAY);
        assert!(month == last || month == last + 1, "{day}");
        last = month;
    }
    assert_eq!(last, 219 * 12);
}

#[test]
fn an_account_over_its_month_is_slow_until_the_next_one() {
    let now = LAST_OF_DECEMBER;
    let usage = Usage::default().with("a", &BTreeMap::from([(ONE, 99), (TWO, 5)]), now);
    assert!(usage.slow(CAPS, now).is_empty());
    let usage = usage.with("b", &BTreeMap::from([(ONE, 1)]), now);
    assert_eq!(usage.slow(CAPS, now), BTreeSet::from([ONE]));
    assert_eq!(
        usage.month(CAPS, now),
        Month {
            percent: 10,
            slow: 1
        }
    );
    assert!(usage.slow(CAPS, now + 1).is_empty());
    assert_eq!(
        usage.month(CAPS, now + 1),
        Month {
            percent: 0,
            slow: 0
        }
    );
    let next = usage.with("c", &BTreeMap::from([(ONE, 1)]), now + 1);
    assert_eq!(next.accounts, BTreeMap::from([(ONE, 1)]));
}

#[test]
fn what_was_said_twice_counts_once_even_over_the_end_of_the_month() {
    let passed = BTreeMap::from([(ONE, 60)]);
    let usage = Usage::default().with("a", &passed, LAST_OF_DECEMBER);
    assert!(usage.with("a", &passed, LAST_OF_DECEMBER) == usage);
    let next = usage.with("a", &passed, LAST_OF_DECEMBER + 1);
    assert_eq!((next.total, next.accounts.len()), (0, 0));
}

#[test]
fn a_clock_that_goes_back_clears_nobody_and_a_deleted_account_leaves_no_sum() {
    let passed = BTreeMap::from([(ONE, 100)]);
    let usage = Usage::default().with("a", &passed, LAST_OF_DECEMBER + 1);
    let back = usage.with("b", &BTreeMap::new(), LAST_OF_DECEMBER);
    assert_eq!(back.slow(CAPS, LAST_OF_DECEMBER), BTreeSet::from([ONE]));
    let without = usage.without(ONE);
    assert_eq!((without.accounts.len(), without.total), (0, 100));
}

#[test]
fn the_warning_comes_once_a_month() {
    let now = LAST_OF_DECEMBER;
    let mut usage = Usage::default().with("a", &BTreeMap::from([(ONE, 799)]), now);
    assert_eq!(usage.warns(CAPS, now), None);
    usage = usage.with("b", &BTreeMap::from([(TWO, 1)]), now);
    assert_eq!(usage.warns(CAPS, now), Some(80));
    assert_eq!(usage.warns(CAPS, now), None);
    usage = usage.with("c", &BTreeMap::from([(TWO, 900)]), now + 1);
    assert_eq!(usage.warns(CAPS, now + 1), Some(90));
}

#[test]
fn a_clock_that_jumped_ahead_once_leaves_nobody_slow_when_it_is_right_again() {
    let far = LAST_OF_DECEMBER + 4 * 365 * DAY;
    let jumped = Usage::default().with("a", &BTreeMap::from([(ONE, 100)]), far);
    assert_eq!(jumped.slow(CAPS, far), BTreeSet::from([ONE]));
    assert!(jumped.slow(CAPS, LAST_OF_DECEMBER).is_empty());
    let mut usage = jumped;
    let mut now = LAST_OF_DECEMBER;
    for batch in ["b", "c", "d", "e", "f"] {
        usage = usage.with(batch, &BTreeMap::from([(ONE, 30)]), now);
        assert_eq!(usage.accounts, BTreeMap::from([(ONE, 30)]), "{batch}");
        assert!(usage.slow(CAPS, now).is_empty(), "{batch}");
        now = ends_at(now);
    }
}
