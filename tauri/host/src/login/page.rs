use aws_lc_rs::digest::{SHA256, digest};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use bridge_core::words::login::login_page;

#[derive(Clone, Copy, Debug)]
pub struct Words {
    pub done: [&'static str; 2],
    pub not_done: [&'static str; 2],
    pub unsure: [&'static str; 2],
}

#[must_use]
pub fn after_login() -> Words {
    Words {
        done: [login_page::done(), login_page::may_close()],
        not_done: [login_page::not_done(), login_page::try_again()],
        unsure: [login_page::unsure(), login_page::may_close()],
    }
}

#[must_use]
pub fn after_deleting() -> Words {
    Words {
        done: [login_page::deleted(), login_page::may_close()],
        not_done: [login_page::not_deleted(), login_page::try_again()],
        unsure: [login_page::unsure_deleted(), login_page::may_close()],
    }
}

const PAGE: &str = include_str!("page.html");

pub fn page([title, line]: [&str; 2]) -> String {
    PAGE.replace("{language}", login_page::language())
        .replace("{title}", title)
        .replace("{line}", line)
}

pub fn only_itself() -> String {
    let style = PAGE.split_once("<style>").map_or("", |(_, rest)| rest);
    let style = style.split_once("</style>").map_or("", |(style, _)| style);
    let hash = STANDARD.encode(digest(&SHA256, style.as_bytes()));
    format!("default-src 'none'; style-src 'sha256-{hash}'; img-src data:")
}
