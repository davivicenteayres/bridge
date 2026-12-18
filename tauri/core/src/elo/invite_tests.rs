use super::invite::{InviteProblem, join_from_pasted};

const PASTED: &str = r#"sh -c 'k=$(command -v kiwi || echo "$HOME/.kiwi/bin/kiwi"); [ -x "$k" ] || curl -fsSL "https://example.com/install" | sh; exec "$k" "$@"' kiwi join kc-abc-def --nick b1 --invite eyJyb29tIjoieCJ9"#;

#[test]
fn the_whole_pasted_invite_gives_the_join() {
    let join = join_from_pasted(PASTED, None).expect("the invite reads");
    assert_eq!(join.code, "kc-abc-def");
    assert_eq!(join.nick, "b1");
    assert_eq!(join.invite, "eyJyb29tIjoieCJ9");
}

#[test]
fn a_short_invite_with_equals_and_quotes_reads_the_same() {
    let join = join_from_pasted(
        "~/.kiwi/bin/kiwi join 'kc-abc-def' --invite=\"eyJyb29tIjoieCJ9\" --nick=b1",
        None,
    )
    .expect("the invite reads");
    assert_eq!(
        (join.code.as_str(), join.nick.as_str(), join.invite.as_str()),
        ("kc-abc-def", "b1", "eyJyb29tIjoieCJ9")
    );
}

#[test]
fn a_typed_nick_wins_over_the_pasted_one_and_fills_a_missing_one() {
    let typed = join_from_pasted(PASTED, Some(" b2 ")).expect("the invite reads");
    assert_eq!(typed.nick, "b2");
    let missing = join_from_pasted("kiwi join kc-abc-def --invite eyJ", Some("exp"))
        .expect("the invite reads");
    assert_eq!(missing.nick, "exp");
    assert_eq!(
        join_from_pasted("kiwi join kc-abc-def --invite eyJ", Some("  ")).err(),
        Some(InviteProblem::NoNick)
    );
}

#[test]
fn each_wrong_part_says_what_is_wrong() {
    let cases = [
        ("kc-abc-def --nick b1 --invite eyJ", InviteProblem::NoJoin),
        ("kiwi join", InviteProblem::BadCode),
        (
            "kiwi join -rf --nick b1 --invite eyJ",
            InviteProblem::BadCode,
        ),
        (
            "kiwi join kc;rm --nick b1 --invite eyJ",
            InviteProblem::BadCode,
        ),
        ("kiwi join kc-abc-def --invite eyJ", InviteProblem::NoNick),
        (
            "kiwi join kc-abc-def --nick B1 --invite eyJ",
            InviteProblem::BadNick,
        ),
        (
            "kiwi join kc-abc-def --nick b1;x --invite eyJ",
            InviteProblem::BadNick,
        ),
        ("kiwi join kc-abc-def --nick b1", InviteProblem::NoInvite),
        (
            "kiwi join kc-abc-def --nick b1 --invite e$(x)",
            InviteProblem::BadInvite,
        ),
        (
            "kiwi join kc-abc-def --nick b1 --invite",
            InviteProblem::NoInvite,
        ),
    ];
    for (pasted, problem) in cases {
        assert_eq!(
            join_from_pasted(pasted, None).err(),
            Some(problem),
            "{pasted}"
        );
    }
    let long = format!("kiwi join kc --nick b1 --invite {}", "a".repeat(4097));
    assert_eq!(
        join_from_pasted(&long, None).err(),
        Some(InviteProblem::BadInvite)
    );
    let nick = format!("kiwi join kc --nick {} --invite eyJ", "a".repeat(33));
    assert_eq!(
        join_from_pasted(&nick, None).err(),
        Some(InviteProblem::BadNick)
    );
}

#[test]
fn no_problem_says_the_invite_itself() {
    for problem in [
        InviteProblem::NoJoin,
        InviteProblem::BadCode,
        InviteProblem::NoNick,
        InviteProblem::BadNick,
        InviteProblem::NoInvite,
        InviteProblem::BadInvite,
    ] {
        assert!(!problem.words().contains("eyJ"));
        assert!(!problem.words().is_empty());
    }
}
