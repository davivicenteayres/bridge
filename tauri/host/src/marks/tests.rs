use super::*;
use crate::frozen;

#[test]
fn what_is_kept_still_reads() {
    let mark = Mark {
        number: 7,
        secret: Base64Bytes([7; 32]),
    };
    let given = Given {
        exchange: Base64Bytes([1; 32]),
        now: Some(mark),
        next: Some(mark),
        stopped: Some(Stopped::TwoOfIt),
    };
    let mine = Mine {
        exchange: Base64Bytes([1; 32]),
        mark,
    };
    frozen::still_reads("mark-given", &given);
    frozen::still_reads("mark-mine", &mine);
    frozen::still_says("mark-words", &[("stopped", frozen::words::<Stopped>())]);
}
