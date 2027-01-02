use bridge_core::mac_view::ago;
use bridge_core::words::uses::{use_holes, use_lines, use_went, use_what};

use super::{Road, Times, Used, Went, What};

const fn what(of: What) -> fn() -> &'static str {
    match of {
        What::Opened => use_what::opened,
        What::Stopped => use_what::stopped,
        What::Wrote => use_what::wrote,
        What::Took => use_what::took,
        What::Brought => use_what::brought,
        What::SawCode => use_what::saw_code,
    }
}

const fn road(of: Road) -> fn() -> &'static str {
    match of {
        Road::Direct => use_lines::direct,
        Road::Internet => use_lines::internet,
    }
}

const fn went(of: Went) -> fn() -> &'static str {
    match of {
        Went::Done => use_went::done,
        Went::NotDone => use_went::not_done,
        Went::Refused => use_went::refused,
        Went::Unknown => use_went::unknown,
    }
}

fn since(at: u64, now: u64) -> String {
    ago(i64::try_from(now.saturating_sub(at)).unwrap_or(i64::MAX))
}

fn line(one: &Times, now: u64) -> String {
    let mut parts = vec![
        since(one.last, now),
        what(one.what)().to_owned(),
        road(one.road)().to_owned(),
        went(one.went)().to_owned(),
    ];
    if one.count > 1 {
        parts.push(use_lines::times(
            usize::try_from(one.count).unwrap_or(usize::MAX),
        ));
    }
    format!("  {}", parts.join(" · "))
}

pub fn lines(all: &[Used], now: u64) -> Vec<String> {
    if all.is_empty() {
        return vec![use_lines::nobody().to_owned()];
    }
    let mut told = Vec::new();
    for used in all {
        let name = used.name.clone().unwrap_or_else(|| {
            let start: String = used.machine.to_string().chars().take(10).collect();
            format!("{} ({start})", use_lines::a_computer())
        });
        told.push(use_lines::did_here(&name));
        told.extend(used.times.iter().map(|it| line(it, now)));
        let missed = |at: u64| since(at, now);
        let holes = [
            used.cut.map(|_| use_holes::cut().to_owned()),
            used.lost.map(|at| use_holes::lost(&missed(at))),
            used.unread.map(|at| use_holes::unread(&missed(at))),
        ];
        told.extend(holes.into_iter().flatten().map(|it| format!("  {it}")));
    }
    told.push(use_lines::stays_here().to_owned());
    told
}
