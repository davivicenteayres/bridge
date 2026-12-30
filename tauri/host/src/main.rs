use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use bridge_host::confirm::Role;
use bridge_host::desk::Desk;
use bridge_host::hands::CoreHands;
use bridge_host::launch::{
    Mode, Until, Verdict, is_privileged, keep_stdio, mode_of, open_until, peers_for, verdict,
};
use bridge_host::link::{End, Link};
use bridge_host::net::{Host, secured};
use bridge_host::peers::{MachineId, Peers};
use iroh::SecretKey;
use tokio::sync::oneshot;

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let Some(mode) = mode_of(words.iter().map(String::as_str)) else {
        eprintln!("bridge-host: argumento desconhecido.");
        return ExitCode::from(2);
    };
    if keep_stdio().is_err() {
        eprintln!("bridge-host: não consegui guardar a ligação com a Bridge só pra mim.");
        return ExitCode::FAILURE;
    }
    let peers = peers_for(mode, Peers::default);
    let verdict = verdict(mode, &is_privileged(), peers.machines().count());
    match verdict {
        Verdict::Privileged => {
            eprintln!("bridge-host: não abro como administrador nem como root.");
        }
        Verdict::NoBridge => say("sem ponte, nada a abrir."),
        Verdict::Open => return open(mode, peers),
    }
    ExitCode::from(verdict.exit_code())
}

fn open(mode: Mode, peers: Peers) -> ExitCode {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build();
    match runtime {
        Ok(runtime) => runtime.block_on(serve(mode, peers)),
        Err(why) => {
            eprintln!("bridge-host: não começou: {why}");
            ExitCode::FAILURE
        }
    }
}

async fn serve(mode: Mode, peers: Peers) -> ExitCode {
    let relays = match mode {
        Mode::Serve => Vec::new(),
        Mode::Weigh => iroh::defaults::prod::default_relay_map().urls(),
    };
    let Some(data) = data_folder() else {
        eprintln!("bridge-host: não achei a pasta de dados deste usuário.");
        return ExitCode::FAILURE;
    };
    let identity = SecretKey::generate();
    let here = MachineId::new(*identity.public().as_bytes());
    let hands = CoreHands::here(data, mode == Mode::Serve);
    hands.turn_on_what_never_left().await;
    let host = Host::new(
        Desk::new(here, Role::default(), peers),
        Box::new(hands),
        Box::new(say),
    );
    let endpoint = match secured(identity, &relays, host.guests()).bind().await {
        Ok(endpoint) => endpoint,
        Err(_) => {
            eprintln!("bridge-host: não abriu a rede.");
            return ExitCode::FAILURE;
        }
    };
    say("aberto.");
    tokio::select! {
        () = Arc::clone(&host).serve(endpoint.clone()) => {}
        () = told_to_close(open_until(mode, cfg!(target_os = "linux"))) => {}
    }
    endpoint.close().await;
    ExitCode::SUCCESS
}

fn data_folder() -> Option<PathBuf> {
    let set = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty());
    let home = |inside: &str| set("HOME").map(|home| PathBuf::from(home).join(inside));
    if cfg!(windows) {
        set("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        home("Library/Application Support")
    } else {
        set("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|folder| folder.is_absolute())
            .or_else(|| home(".local/share"))
    }
}

fn say(line: &str) {
    drop(writeln!(std::io::stderr(), "bridge-host: {line}"));
}

async fn told_to_close(until: Until) {
    match until {
        Until::Parent => parent_gone().await,
        Until::System => std::future::pending().await,
        Until::Bridge => {
            let (_link, end, _wishes) = Link::over(std::io::stdin(), std::io::stdout());
            if end.await == Ok(End::NotUnderstood) {
                eprintln!("bridge-host: não entendi a Bridge, e fechei.");
            }
        }
    }
}

async fn parent_gone() {
    let (gone, heard) = oneshot::channel::<()>();
    std::thread::spawn(move || {
        let mut byte = [0];
        while matches!(std::io::stdin().read(&mut byte), Ok(1..)) {}
        drop(gone);
    });
    drop(heard.await);
}
