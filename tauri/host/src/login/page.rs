use aws_lc_rs::digest::{SHA256, digest};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;

#[derive(Clone, Copy, Debug)]
pub struct Words {
    pub done: [&'static str; 2],
    pub not_done: [&'static str; 2],
    pub unsure: [&'static str; 2],
}

pub const LOGIN: Words = Words {
    done: ["Pronto, você entrou.", "Já pode fechar esta página."],
    not_done: ["O login não terminou.", "Volte à Bridge e tente de novo."],
    unsure: [
        "Volte à Bridge para ver se o login terminou.",
        "Já pode fechar esta página.",
    ],
};

pub const DELETE: Words = Words {
    done: [
        "Pronto, a conta foi apagada.",
        "Já pode fechar esta página.",
    ],
    not_done: [
        "A conta não foi apagada.",
        "Volte à Bridge e tente de novo.",
    ],
    unsure: [
        "Volte à Bridge para ver se a conta foi apagada.",
        "Já pode fechar esta página.",
    ],
};

const PAGE: &str = include_str!("page.html");

pub fn page([title, line]: [&str; 2]) -> String {
    PAGE.replace("{title}", title).replace("{line}", line)
}

pub fn only_itself() -> String {
    let style = PAGE.split_once("<style>").map_or("", |(_, rest)| rest);
    let style = style.split_once("</style>").map_or("", |(style, _)| style);
    let hash = STANDARD.encode(digest(&SHA256, style.as_bytes()));
    format!("default-src 'none'; style-src 'sha256-{hash}'; img-src data:")
}
