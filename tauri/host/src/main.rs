use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use bridge_host::account::{Desk as People, Here, Signs};
use bridge_host::client::{Server, ServerError, Web};
use bridge_host::computers::keep_telling;
use bridge_host::desk::Desk;
use bridge_host::errands;
use bridge_host::hands::CoreHands;
use bridge_host::joins::Joins;
use bridge_host::keyring::{Keyring, list_at, list_or_new, role_here};
use bridge_host::launch::{
    Mode, Until, Verdict, exit_after, is_privileged, keep_stdio, mode_of, open_until, peers_for,
    verdict,
};
use bridge_host::link::{End, Link, ToBridge, Wish};
use bridge_host::members::Book;
use bridge_host::net::{Host, secured, with_relays_later};
use bridge_host::peers::{MachineId, Peers};
use bridge_host::post::Post;
use bridge_host::roads::{Addresses, Settler, Ways};
use bridge_host::roster::{Roster, has_a_list};
use bridge_host::touch::{State, Touch};
use bridge_host::visits::Visits;
use iroh::{RelayUrl, SecretKey};
use tokio::sync::{Notify, mpsc, oneshot, watch};

const ACCOUNTS: Option<&str> = option_env!("KIWIBRIDGE_ACCOUNTS");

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
    let is_privileged = is_privileged();
    let may_read = mode != Mode::Weigh && matches!(is_privileged, Ok(false));
    let until = open_until(mode, cfg!(target_os = "linux"));
    let read = may_read.then(|| read_list(mode, until)).transpose();
    let (list, heard) = match read.map(Option::unwrap_or_default) {
        Ok(read) => read,
        Err(why) => {
            eprintln!("bridge-host: {why}.");
            return ExitCode::FAILURE;
        }
    };
    let peers = peers_for(mode, || {
        list.as_ref().map_or_else(Peers::default, Roster::peers)
    });
    let waiting = list.as_ref().map_or(0, |list| list.waiting(now()).count());
    let bridges = peers.machines().count() + waiting;
    let verdict = verdict(mode, &is_privileged, bridges);
    match verdict {
        Verdict::Privileged => {
            eprintln!("bridge-host: não abro como administrador nem como root.");
        }
        Verdict::NoBridge => say("sem ponte, nada a abrir."),
        Verdict::Open => {
            let (talk, end) = heard.unzip();
            return open(mode, peers, list, talk, told_to_close(until, end));
        }
    }
    ExitCode::from(verdict.exit_code())
}

fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| since.as_secs())
}

struct Talk {
    link: Arc<Link>,
    wishes: mpsc::Receiver<Wish>,
}

type Ending = oneshot::Receiver<End>;
type Heard = (Talk, Ending);
type ListRead = (Option<Roster<Keyring>>, Option<Heard>);

fn read_list(mode: Mode, until: Until) -> Result<ListRead, String> {
    let data = data_folder().ok_or("não achei a pasta de dados deste usuário")?;
    let folder = data.join("KiwiBridge").join("computers");
    let talks = until == Until::Bridge && (mode == Mode::Join || has_a_list(&folder));
    let link = talks.then(|| Link::over(std::io::stdin(), std::io::stdout()));
    let heard = link.map(|(link, end, wishes)| (Talk { link, wishes }, end));
    let link = heard.as_ref().map(|(talk, _)| Arc::clone(&talk.link));
    let list = match mode {
        Mode::Join => list_or_new(&folder, link, now()).map(Some),
        Mode::Serve | Mode::Weigh => list_at(&folder, link, now()),
    };
    let list = list.map_err(|why| why.to_string())?;
    Ok((list, heard))
}

fn open(
    mode: Mode,
    peers: Peers,
    list: Option<Roster<Keyring>>,
    talk: Option<Talk>,
    closed: impl Future<Output = ExitCode>,
) -> ExitCode {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build();
    match runtime {
        Ok(runtime) => {
            let code = runtime.block_on(serve(mode, peers, list, talk, closed));
            runtime.shutdown_background();
            code
        }
        Err(why) => {
            eprintln!("bridge-host: não começou: {why}");
            ExitCode::FAILURE
        }
    }
}

async fn serve(
    mode: Mode,
    peers: Peers,
    list: Option<Roster<Keyring>>,
    talk: Option<Talk>,
    closed: impl Future<Output = ExitCode>,
) -> ExitCode {
    let relays: Vec<RelayUrl> = match mode {
        Mode::Serve | Mode::Join => ACCOUNTS
            .and_then(|place| place.parse().ok())
            .into_iter()
            .collect(),
        Mode::Weigh => iroh::defaults::prod::default_relay_map().urls(),
    };
    let Some(data) = data_folder() else {
        eprintln!("bridge-host: não achei a pasta de dados deste usuário.");
        return ExitCode::FAILURE;
    };
    let identity = list
        .as_ref()
        .map_or_else(SecretKey::generate, |list| list.keys().secret().clone());
    let role = list.as_ref().map_or_else(role_here, Roster::role);
    let here = MachineId::new(*identity.public().as_bytes());
    let hands = CoreHands::here(data, mode != Mode::Weigh);
    let list = list.map(|list| Arc::new(Mutex::new(list)));
    let book = list.clone().map(|list| {
        let hands = hands.clone();
        let tell = Box::new(move |controllers| hands.these_control(controllers));
        Book::new(list, tell)
    });
    let bridges = book.as_ref().map(Book::bridges);
    hands.turn_on_what_never_left().await;
    let host = Host::new(
        Desk::new(here, role, peers),
        Box::new(hands.clone()),
        Box::new(say),
    );
    if let Some(book) = book {
        host.keep_members(Box::new(book));
    }
    let signs = identity.clone();
    let mut builder = secured(identity, &relays, host.guests());
    if mode != Mode::Weigh && !relays.is_empty() {
        builder = with_relays_later(builder);
    }
    let endpoint = match builder.bind().await {
        Ok(endpoint) => endpoint,
        Err(_) => {
            eprintln!("bridge-host: não abriu a rede.");
            return ExitCode::FAILURE;
        }
    };
    let addresses = Addresses::default();
    let to_server = || {
        let place = ACCOUNTS?;
        let secret = signs.clone();
        let sign: Signs = Box::new(move |text| secret.sign(text.as_bytes()).to_bytes().to_vec());
        Some(Server::new(Web::new(place)?, place.to_owned(), here, sign))
    };
    let mut settles = None;
    let entered = Arc::new(Notify::new());
    let (mut watched, mut reaches) = (watch::Sender::default().subscribe(), None);
    if let (Some(Talk { link, wishes }), Some(bridges)) = (talk, bridges.clone()) {
        let ways = Arc::new(Ways {
            endpoint: endpoint.clone(),
            relays: relays.clone(),
            link: Arc::clone(&link),
            addresses: addresses.clone(),
            bridges: bridges.clone(),
            host: Arc::clone(&host),
        });
        let telling = Arc::clone(&link);
        let visits = Visits {
            host: Arc::clone(&host),
            endpoint: endpoint.clone(),
            relays: relays.clone(),
            addresses: addresses.clone(),
            bridges: bridges.clone(),
            watched: link.watched(),
            person_asks: link.far_errands(),
        };
        let tells = Arc::clone(&link);
        tokio::spawn(visits.keep(move |what| tells.unasked(&what)));
        watched = link.watched();
        reaches = Some(Arc::clone(&link));
        let tells = move |what| telling.unasked(&what);
        tokio::spawn(keep_telling(Arc::clone(&host), bridges.seen(), tells));
        let (expecting, moving) = (Arc::clone(&host), hands.clone());
        let people = to_server().zip(to_server()).zip(list);
        let people = people.map(|((ours, joining), list)| Here {
            entered: Arc::clone(&entered),
            account: People::new(ours),
            joins: Joins {
                server: joining,
                list,
                expects: Box::new(move |machine| expecting.joined(machine)),
                is_moving: Box::new(move |machine| moving.is_open_with(machine)),
                now,
                one: tokio::sync::Mutex::new(()),
            },
        });
        settles = Some(Settler {
            hands: hands.clone(),
            ways: Arc::clone(&ways),
        });
        tokio::spawn(errands::serve(
            link,
            hands,
            ways,
            people.map(Arc::new),
            wishes,
        ));
    }
    let touch = bridges.and_then(|bridges| {
        Some(Touch {
            host: Arc::clone(&host),
            endpoint: endpoint.clone(),
            relays,
            addresses,
            bridges,
            post: Post::new(to_server()?).ok()?,
            settles,
            entered,
            watched,
            is_relayed: false,
        })
    });
    let says = |state: &State| {
        say_state(state);
        if let Some(link) = &reaches {
            link.unasked(&ToBridge::Reach(state.reach()));
        }
    };
    let keeps_in_touch = async {
        match touch {
            Some(touch) => touch.keep(says).await,
            None => std::future::pending().await,
        }
    };
    say("aberto.");
    let code = tokio::select! {
        () = Arc::clone(&host).serve(endpoint.clone()) => ExitCode::FAILURE,
        () = keeps_in_touch => ExitCode::FAILURE,
        code = closed => code,
    };
    endpoint.close().await;
    code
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

fn say_state(state: &State) {
    match state.failed {
        Some(ServerError::NoAnswer) => say("o servidor não respondeu."),
        Some(_) => say("o servidor não aceitou o pedido."),
        None => say("o servidor respondeu."),
    }
    if !state.wrong_clocks.is_empty() {
        say("o relógio de um dos computadores está errado.");
    }
}

fn say(line: &str) {
    drop(writeln!(std::io::stderr(), "bridge-host: {line}"));
}

async fn told_to_close(until: Until, end: Option<Ending>) -> ExitCode {
    match until {
        Until::Parent => parent_gone().await,
        Until::System => std::future::pending().await,
        Until::Bridge => {
            let Some(end) = end else {
                return ExitCode::FAILURE;
            };
            let end = end.await.ok();
            match end {
                Some(End::NotUnderstood) => {
                    eprintln!("bridge-host: não entendi a Bridge, e fechei.");
                }
                Some(End::StartsAgain) => say("começo do zero ao abrir de novo."),
                Some(End::BridgeGone) | None => {}
            }
            return ExitCode::from(exit_after(end));
        }
    }
    ExitCode::SUCCESS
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
