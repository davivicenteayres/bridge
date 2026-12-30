use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

use data_encoding::HEXLOWER;
use iroh_base::EndpointId;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::{Instant, sleep, sleep_until, timeout};

pub const LINE: &str = "kb-line";
const LONGEST_HEAD: usize = 16 * 1024;
const HEAD_PATIENCE: Duration = Duration::from_secs(10);
const PIECE: usize = 16 * 1024;
const SLOW_PIECE: usize = 4 * 1024;
const AHEAD: Duration = Duration::from_millis(100);
const AFTER_AN_ERROR: Duration = Duration::from_millis(100);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Speeds {
    pub total: u64,
    pub slow: u64,
}

struct Pace {
    free_at: Instant,
}

#[derive(Default)]
struct Passer {
    turn: tokio::sync::Mutex<Option<Pace>>,
    is_slow: AtomicBool,
    passed: AtomicU64,
}

#[derive(Default)]
struct Kept {
    lines: BTreeMap<String, Arc<OnceLock<Arc<Passer>>>>,
    passers: BTreeMap<EndpointId, Arc<Passer>>,
    slow: BTreeSet<EndpointId>,
}

pub struct Gate {
    speeds: Speeds,
    everyone: tokio::sync::Mutex<Option<Pace>>,
    kept: Mutex<Kept>,
}

struct Open<'a> {
    gate: &'a Gate,
    name: String,
}

impl Drop for Open<'_> {
    fn drop(&mut self) {
        self.gate.kept().lines.remove(&self.name);
    }
}

impl Pace {
    async fn passes(pace: &mut Option<Self>, bytes: u64, speed: u64) {
        let now = Instant::now();
        let earliest = now.checked_sub(AHEAD).unwrap_or(now);
        let free_at = pace.as_ref().map_or(earliest, |it| it.free_at);
        let nanos = bytes.saturating_mul(1_000_000_000) / speed.max(1);
        let free_at = free_at.max(earliest) + Duration::from_nanos(nanos);
        *pace = Some(Self { free_at });
        if free_at > now {
            sleep_until(free_at).await;
        }
    }
}

impl Gate {
    pub fn new(speeds: Speeds) -> Arc<Self> {
        Arc::new(Self {
            speeds,
            everyone: tokio::sync::Mutex::default(),
            kept: Mutex::default(),
        })
    }

    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn knows(&self, name: &str, machine: EndpointId) -> bool {
        let mut kept = self.kept();
        let line = kept.lines.get(name).filter(|it| it.get().is_none());
        let Some(line) = line.cloned() else {
            return false;
        };
        let is_slow = kept.slow.contains(&machine);
        let passer = Arc::clone(kept.passers.entry(machine).or_default());
        passer.is_slow.store(is_slow, Ordering::Relaxed);
        line.set(passer).is_ok()
    }

    pub fn passed(&self) -> BTreeMap<EndpointId, u64> {
        let mut passed = BTreeMap::new();
        self.kept().passers.retain(|machine, passer| {
            passed.insert(*machine, passer.passed.swap(0, Ordering::Relaxed));
            Arc::strong_count(passer) > 1
        });
        passed
    }

    pub fn slows(&self, asked: &BTreeSet<EndpointId>, slow: &BTreeSet<EndpointId>) {
        let mut kept = self.kept();
        kept.slow.retain(|it| !asked.contains(it));
        kept.slow.extend(slow.intersection(asked));
        for (machine, passer) in &kept.passers {
            let is_slow = kept.slow.contains(machine);
            passer.is_slow.store(is_slow, Ordering::Relaxed);
        }
    }

    pub fn slow(&self) -> BTreeSet<EndpointId> {
        self.kept().slow.clone()
    }

    pub async fn keep(self: Arc<Self>, door: TcpListener, relay: SocketAddr) {
        loop {
            let Ok((outside, _)) = door.accept().await else {
                sleep(AFTER_AN_ERROR).await;
                continue;
            };
            let gate = Arc::clone(&self);
            tokio::spawn(async move { gate.joins(outside, relay).await });
        }
    }

    async fn joins(&self, mut outside: TcpStream, relay: SocketAddr) -> io::Result<()> {
        let mut name = [0; 16];
        aws_lc_rs::rand::fill(&mut name).map_err(io::Error::other)?;
        let open = Open {
            gate: self,
            name: HEXLOWER.encode(&name),
        };
        let line = Arc::<OnceLock<_>>::default();
        self.kept()
            .lines
            .insert(open.name.clone(), Arc::clone(&line));
        outside.set_nodelay(true)?;
        let head = timeout(HEAD_PATIENCE, head_of(&mut outside, &open.name)).await??;
        let mut inside = TcpStream::connect(relay).await?;
        inside.set_nodelay(true)?;
        inside.write_all(&head).await?;
        let (mut from_outside, mut to_outside) = outside.split();
        let (mut from_inside, mut to_inside) = inside.split();
        let comes = async {
            self.passes(&line, &mut from_outside, &mut to_inside)
                .await?;
            to_inside.shutdown().await?;
            std::future::pending::<io::Result<()>>().await
        };
        tokio::select! {
            ended = comes => ended,
            ended = tokio::io::copy(&mut from_inside, &mut to_outside) => ended.map(drop),
        }
    }

    async fn passes(
        &self,
        line: &OnceLock<Arc<Passer>>,
        from: &mut (impl AsyncRead + Unpin),
        to: &mut (impl AsyncWrite + Unpin),
    ) -> io::Result<()> {
        let mut piece = vec![0; PIECE];
        loop {
            let is_slow = |it: &Arc<Passer>| it.is_slow.load(Ordering::Relaxed);
            let most = if line.get().is_some_and(is_slow) {
                SLOW_PIECE
            } else {
                PIECE
            };
            let read = from.read(&mut piece[..most]).await?;
            if read == 0 {
                return Ok(());
            }
            let bytes = read as u64;
            if let Some(passer) = line.get() {
                let mut turn = passer.turn.lock().await;
                if is_slow(passer) {
                    Pace::passes(&mut turn, bytes, self.speeds.slow).await;
                }
                self.waits_for_all(bytes).await;
                passer.passed.fetch_add(bytes, Ordering::Relaxed);
            } else {
                self.waits_for_all(bytes).await;
            }
            to.write_all(&piece[..read]).await?;
        }
    }

    async fn waits_for_all(&self, bytes: u64) {
        let mut everyone = self.everyone.lock().await;
        Pace::passes(&mut everyone, bytes, self.speeds.total).await;
    }
}

async fn head_of(from: &mut (impl AsyncRead + Unpin), name: &str) -> io::Result<Vec<u8>> {
    let mut read = Vec::new();
    let end = loop {
        if let Some(at) = read.windows(4).position(|it| it == b"\r\n\r\n") {
            break at + 4;
        }
        if read.len() > LONGEST_HEAD || from.read_buf(&mut read).await? == 0 {
            return Err(io::ErrorKind::InvalidData.into());
        }
    };
    let rest = read.split_off(end);
    let is_named = |line: &[u8], name: &str| {
        let named = line.get(..name.len());
        named.is_some_and(|it| it.eq_ignore_ascii_case(name.as_bytes()))
    };
    let mut lines = read.split(|byte| *byte == b'\n');
    let stays_open = lines.any(|line| is_named(line, "upgrade:"));
    let is_ours =
        |line: &[u8]| is_named(line, LINE) || (!stays_open && is_named(line, "connection:"));
    let mut head = Vec::with_capacity(read.len() + rest.len() + 64);
    for (at, line) in read.split_inclusive(|byte| *byte == b'\n').enumerate() {
        if at == 1 {
            head.extend_from_slice(format!("{LINE}: {name}\r\n").as_bytes());
            if !stays_open {
                head.extend_from_slice(b"connection: close\r\n");
            }
        }
        if at == 0 || !is_ours(line) {
            head.extend_from_slice(line);
        }
    }
    head.extend_from_slice(&rest);
    Ok(head)
}

#[cfg(test)]
mod tests;
