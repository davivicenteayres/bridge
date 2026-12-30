use std::io;
use std::net::Ipv4Addr;
use std::time::Duration;

use aws_lc_rs::digest::{SHA256, digest};
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinSet;
use tokio::time::error::Elapsed;
use tokio::time::{Instant, timeout, timeout_at};

use crate::client::{Line, Server, ServerError, hex};

#[cfg(test)]
mod tests;

const LASTS: Duration = Duration::from_secs(5 * 60);
const ENDS_FOR: Duration = Duration::from_secs(30);
const READS_FOR: Duration = Duration::from_secs(5);
const LONGEST_REQUEST: usize = 16 * 1024;
const MOST_LINES: usize = 32;
const CAME_BACK: &str = "Pode fechar esta página e voltar à Bridge.\n";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    GitHub,
    Google,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoginError {
    NoPort,
    StrangePage,
    Expired,
    Failed(String),
    Server(ServerError),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Code {
    pub code: String,
    pub page: String,
    pub life: u64,
    pub wait: u64,
}

impl Code {
    pub fn is_of(&self, provider: Provider) -> bool {
        let page = match provider {
            Provider::GitHub => "https://github.com/login/device",
            Provider::Google => "https://www.google.com/device",
        };
        let is_plain = |it: u8| it.is_ascii_alphanumeric() || it == b'-';
        self.page == page && (4..=32).contains(&self.code.len()) && self.code.bytes().all(is_plain)
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Ask {
    provider: Provider,
    secret_hash: String,
    port: u16,
}

#[derive(Deserialize)]
struct Page {
    page: String,
}

#[derive(Clone, Serialize)]
pub struct Proof {
    pub pass: String,
    pub secret: String,
}

enum Came {
    Pass(String),
    Failed(String),
}

pub async fn through_the_browser<L: Line, S: Fn(&str) -> Vec<u8>, T, E>(
    server: &Server<L, S>,
    provider: Provider,
    opens: impl Fn(String),
    ends: impl Fn(Proof) -> E,
) -> Result<T, LoginError>
where
    E: Future<Output = Result<T, ServerError>>,
{
    within(LASTS, server, provider, opens, ends).await
}

async fn within<L: Line, S: Fn(&str) -> Vec<u8>, T, E>(
    lasts: Duration,
    server: &Server<L, S>,
    provider: Provider,
    opens: impl Fn(String),
    ends: impl Fn(Proof) -> E,
) -> Result<T, LoginError>
where
    E: Future<Output = Result<T, ServerError>>,
{
    let door = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await;
    let door = door.map_err(|_| LoginError::NoPort)?;
    let port = door.local_addr().map_err(|_| LoginError::NoPort)?.port();
    let mut secret = [0; 32];
    aws_lc_rs::rand::fill(&mut secret).map_err(|_| LoginError::NoPort)?;
    let ask = Ask {
        provider,
        secret_hash: hex(digest(&SHA256, &secret).as_ref()),
        port,
    };
    let Page { page } = server
        .ask("login", &ask)
        .await
        .map_err(LoginError::Server)?;
    if !is_ours(&page, server.name()) {
        return Err(LoginError::StrangePage);
    }
    opens(page);
    let secret = hex(&secret);
    let until = Instant::now() + lasts;
    let mut lines = JoinSet::new();
    loop {
        let came = timeout_at(until, wait(&door, port, &mut lines)).await;
        let pass = match came.map_err(|_| LoginError::Expired)? {
            Came::Failed(why) => return Err(LoginError::Failed(why)),
            Came::Pass(pass) => pass,
        };
        let secret = secret.clone();
        let ended = timeout(ENDS_FOR, ends(Proof { pass, secret })).await;
        match ended.unwrap_or(Err(ServerError::NoAnswer)) {
            Err(ServerError::Refused(why)) if why == "unknownLogin" => {}
            ended => return ended.map_err(LoginError::Server),
        }
    }
}

type Heard = Result<io::Result<Option<Came>>, Elapsed>;

async fn wait(door: &TcpListener, port: u16, lines: &mut JoinSet<Heard>) -> Came {
    loop {
        tokio::select! {
            line = door.accept(), if lines.len() < MOST_LINES => {
                if let Ok((line, _)) = line {
                    lines.spawn(timeout(READS_FOR, hear(line, port)));
                }
            }
            Some(heard) = lines.join_next() => {
                if let Ok(Ok(Ok(Some(came)))) = heard {
                    return came;
                }
            }
        }
    }
}

async fn hear(mut line: TcpStream, port: u16) -> io::Result<Option<Came>> {
    let mut read = Vec::new();
    while !read.ends_with(b"\r\n\r\n") {
        let left = LONGEST_REQUEST.saturating_sub(read.len());
        let mut piece = [0; 1024];
        let most = left.min(piece.len());
        let count = line.read(piece.get_mut(..most).unwrap_or_default()).await?;
        if count == 0 {
            return Ok(None);
        }
        read.extend(piece.iter().take(count));
    }
    let came = came_with(&String::from_utf8_lossy(&read), port);
    let (status, said) = match came {
        Some(_) => ("200 OK", CAME_BACK),
        None => ("404 Not Found", ""),
    };
    let answer = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n{said}",
        said.len()
    );
    let _ = line.write_all(answer.as_bytes()).await;
    let _ = line.shutdown().await;
    Ok(came)
}

fn came_with(request: &str, port: u16) -> Option<Came> {
    let mut lines = request.split("\r\n");
    let place = lines.next()?.strip_prefix("GET /entered?")?;
    let place = place.strip_suffix(" HTTP/1.1")?;
    let hosts: Vec<&str> = lines
        .filter_map(|line| line.split_once(':'))
        .filter(|(name, _)| name.eq_ignore_ascii_case("host"))
        .map(|(_, value)| value.trim())
        .collect();
    if hosts != [format!("127.0.0.1:{port}").as_str()] {
        return None;
    }
    if let Some(pass) = place.strip_prefix("pass=") {
        return is_secret(pass).then(|| Came::Pass(pass.to_owned()));
    }
    let why = place.strip_prefix("failed=")?;
    let is_word =
        !why.is_empty() && why.len() <= 32 && why.bytes().all(|it| it.is_ascii_alphabetic());
    is_word.then(|| Came::Failed(why.to_owned()))
}

fn is_ours(page: &str, name: &str) -> bool {
    let ticket = page
        .strip_prefix(name)
        .and_then(|it| it.strip_prefix("/go/"));
    ticket.is_some_and(is_secret)
}

fn is_secret(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|it| matches!(it, b'0'..=b'9' | b'a'..=b'f'))
}
