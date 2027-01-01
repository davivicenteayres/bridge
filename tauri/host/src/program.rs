use std::io::{Read, Write};
use std::path::PathBuf;
use std::pin::Pin;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::about_you::{AboutYou, is_in_an_account};
use crate::account::{Desk as People, Here, Signs};
use crate::client::{Call, Line, Server, ServerError, Web};
use crate::computers::keep_telling;
use crate::confirm::Role;
use crate::desk::Desk;
#[cfg(windows)]
use crate::erasing::Ground;
use crate::erasing::here::{self, Real};
use crate::errands;
use crate::hands::CoreHands;
use crate::inside::Inside;
use crate::joins::Joins;
use crate::keyring::{Keyring, is_told_to_control, list_at, list_or_new, role_here, tidied};
use crate::last_seen_at::{EVERYWHERE, LastSeenAt, bind};
use crate::launch::{
    Command, Erase, Mode, Until, Verdict, command_of, exit_after, is_privileged, keep_stdio,
    mode_of, open_until, peers_for, verdict,
};
use crate::link::{End, Link, ToBridge, Wish};
use crate::login::Provider;
use crate::logins;
use crate::members::Book;
use crate::names::Names;
use crate::net::{Host, secured, with_relays_later};
use crate::peers::{MachineId, Peers};
use crate::photo::Unopened;
use crate::post::Post;
use crate::roads::{Addresses, Settler, Ways};
use crate::roster::{Roster, has_a_list};
use crate::starting_again::Again;
use crate::touch::{AT_REST, State, Touch};
use crate::visits::Visits;
use crate::vouching::giving::{self, Vouches};
use crate::vouching::going::GoesWith;
#[cfg(unix)]
use crate::{
    checking::{self, NotYet},
    door, readiness, service,
    updating::{self, Places},
};
use iroh::{RelayUrl, SecretKey};
#[cfg(unix)]
use std::time::Duration;
use tokio::sync::{Notify, mpsc, oneshot, watch};

#[cfg(unix)]
const CLOSED_TO_UPDATE: Duration = Duration::from_secs(60);
const ACCOUNTS: Option<&str> = option_env!("KIWIBRIDGE_ACCOUNTS");

pub fn run() -> ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let said: Vec<&str> = words.iter().map(String::as_str).collect();
    if let Some(command) = command_of(&said) {
        if let Command::Erase(how) = command {
            return erases(how);
        }
        return commanded(command);
    }
    let Some(mode) = mode_of(words.iter().map(String::as_str)) else {
        eprintln!("bridge-host: argumento desconhecido.");
        return ExitCode::from(2);
    };
    if keep_stdio().is_err() {
        eprintln!("bridge-host: não consegui guardar a ligação com a Bridge só pra mim.");
        return ExitCode::FAILURE;
    }
    if mode == Mode::Logins {
        return tells_the_logins();
    }
    if is_told_to_control() {
        say("versão de testes: este Linux controla os outros.");
    }
    #[cfg(feature = "keys-from-the-bridge")]
    {
        if !data_folder().is_some_and(|data| crate::proof_folder::is_one(&data)) {
            eprintln!("bridge-host: versão de testes: só abro numa pasta feita para a prova.");
            return ExitCode::FAILURE;
        }
        say("versão de testes: as chaves vêm da Bridge, e não do chip nem do Windows Hello.");
    }
    let is_privileged = is_privileged();
    let may_read = !mode.weighs() && matches!(is_privileged, Ok(false));
    if may_read && let Some(ground) = data_folder().map(here::ground) {
        let _ = here::ends_the_rest(&ground, &Real { accounts: ACCOUNTS });
    }
    let until = open_until(mode, cfg!(target_os = "linux"));
    #[cfg(unix)]
    let checked = match checked_after_an_update(mode, may_read) {
        Ok(checked) => checked,
        Err(code) => return code,
    };
    #[cfg(windows)]
    let checked = None;
    let read = may_read
        .then(|| read_list(mode, until, checked))
        .transpose();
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
    let is_in = list
        .as_ref()
        .is_some_and(|it| is_in_an_account(it.folder()));
    let has_a_reason = is_in || waiting > 0 || peers.machines().next().is_some();
    let verdict = verdict(mode, &is_privileged, has_a_reason);
    match verdict {
        Verdict::Privileged => {
            eprintln!("bridge-host: não abro como administrador nem como root.");
        }
        Verdict::NoBridge => say("sem ponte, nada a abrir."),
        Verdict::DoesNotRead => {}
        Verdict::Open => {
            let (talk, end) = heard.unzip();
            return open(mode, peers, list, talk, told_to_close(until, end));
        }
    }
    ExitCode::from(verdict.exit_code())
}

fn erases(how: Erase) -> ExitCode {
    if !matches!(is_privileged(), Ok(false)) {
        here::refuses_an_administrator(how == Erase::Now { in_a_box: true });
        return ExitCode::from(Verdict::Privileged.exit_code());
    }
    let Some(ground) = data_folder().map(here::ground) else {
        eprintln!("bridge-host: não achei a pasta de dados deste usuário.");
        return ExitCode::FAILURE;
    };
    let outside = Real { accounts: ACCOUNTS };
    match how {
        Erase::OnlyTheRest => here::ends_the_rest(&ground, &outside),
        Erase::Asks => asks_and_erases(&ground, &outside),
        Erase::Now { in_a_box } => {
            let told = with_the_service_stopped(|| here::erases(&ground, &outside, now()));
            here::says(&told, &ground, in_a_box)
        }
    }
}

#[cfg(windows)]
fn asks_and_erases(_: &Ground, _: &Real) -> ExitCode {
    by_the_bridge()
}

#[cfg(windows)]
fn with_the_service_stopped<T>(erases: impl FnOnce() -> T) -> T {
    erases()
}

fn tells_the_logins() -> ExitCode {
    let verdict = verdict(Mode::Logins, &is_privileged(), false);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build();
    if verdict == Verdict::Open
        && let Ok(runtime) = runtime
    {
        runtime.block_on(ask_the_logins(|it| {
            drop(writeln!(std::io::stdout(), "{}", logins::line(it)));
        }));
    }
    ExitCode::from(verdict.exit_code())
}

async fn ask_the_logins(says: impl Fn(&[Provider])) {
    if let Some(place) = ACCOUNTS
        && let Some(web) = Web::new(place)
    {
        let folder = list_folder().filter(|it| it.is_dir());
        logins::ask(&web, place, folder.as_deref(), says).await;
    }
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

#[cfg(unix)]
fn checked_after_an_update(
    mode: Mode,
    may_read: bool,
) -> Result<Option<Roster<Keyring>>, ExitCode> {
    let places = (cfg!(target_os = "linux") && mode == Mode::Serve && may_read)
        .then(places)
        .flatten();
    let Some(places) = places else {
        return Ok(None);
    };
    let is_halfway = std::env::current_exe().is_ok_and(|it| updating::is_halfway(&places, &it));
    if !is_halfway {
        return Ok(None);
    }
    let stays = |why: &str, verdict: ExitCode| {
        say(&format!("a atualização ainda não está feita: {why}."));
        verdict
    };
    let list = checking::reads_all(
        &places.ours.join("computers"),
        &places.ours.join("crossings"),
    );
    let list = list.map_err(|why| match why {
        NotYet::DoesNotRead(why) => {
            let code = ExitCode::from(Verdict::DoesNotRead.exit_code());
            stays(&format!("{why}. Rode bridge-host install outra vez"), code)
        }
        NotYet::JournalTorn => stays(
            "o registro de uma mudança está estragado",
            Verdict::DoesNotRead.exit_code().into(),
        ),
        NotYet::NotNow(why) => stays(why, ExitCode::FAILURE),
    })?;
    if door::place().is_ok_and(|it| checking::has_someone_at(&it)) {
        return Err(stays("já há um bridge-host aberto", ExitCode::FAILURE));
    }
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build();
    if !runtime.is_ok_and(|it| it.block_on(checking::opens_the_network())) {
        return Err(stays("a rede não abriu", ExitCode::FAILURE));
    }
    if updating::it_opened(&places).is_err() {
        return Err(stays("o disco não deixou gravar", ExitCode::FAILURE));
    }
    Ok(Some(list))
}

#[cfg(unix)]
fn places() -> Option<Places> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let home = home.filter(|it| it.is_absolute())?;
    let ours = data_folder()?.join("KiwiBridge");
    Some(Places::of(&home, &service::folder()?, &ours))
}

fn read_list(
    mode: Mode,
    until: Until,
    checked: Option<Roster<Keyring>>,
) -> Result<ListRead, String> {
    let folder = list_folder().ok_or("não achei a pasta de dados deste usuário")?;
    let talks = until == Until::Bridge
        && (mode == Mode::Join || has_a_list(&folder) || is_in_an_account(&folder));
    let link = talks.then(|| Link::over(std::io::stdin(), std::io::stdout()));
    let heard = link.map(|(link, end, wishes)| (Talk { link, wishes }, end));
    let link = heard.as_ref().map(|(talk, _)| Arc::clone(&talk.link));
    let link = link.filter(|_| role_here() == Role::Controls);
    let list = match mode {
        Mode::Join => list_or_new(&folder, link, now()).map(Some),
        Mode::Serve | Mode::Weigh | Mode::WeighAlone | Mode::Logins => match checked {
            Some(list) => tidied(list, now()).map(Some),
            None => list_at(&folder, link, now()),
        },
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
    let relays = relays_for(mode, ACCOUNTS);
    let Some(data) = data_folder() else {
        eprintln!("bridge-host: não achei a pasta de dados deste usuário.");
        return ExitCode::FAILURE;
    };
    let identity = list
        .as_ref()
        .map_or_else(SecretKey::generate, |list| list.keys().secret().clone());
    let about = list
        .as_ref()
        .filter(|list| list.role() == Role::Controls)
        .map(|list| {
            let fetches = |place: String| -> Pin<Box<dyn Future<Output = _> + Send>> {
                Box::pin(async move { Unopened::fetch(&place).await })
            };
            let here = MachineId::new(*identity.public().as_bytes());
            AboutYou::at(list.folder(), here, Box::new(now), Box::new(fetches))
        });
    let folder = list.as_ref().map(|list| list.folder().to_owned());
    let folder_of_list = folder.clone();
    let role = list.as_ref().map_or_else(role_here, Roster::role);
    let here = MachineId::new(*identity.public().as_bytes());
    #[cfg(unix)]
    let kept_in = data.clone();
    let hands = CoreHands::here(data, !mode.weighs());
    hands.is_here(here);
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
    if let Some(about) = &about {
        host.keep_about_you(Arc::clone(about));
    }
    if let Some(folder) = &folder {
        host.keep_names(Names::at(folder)).await;
    }
    let inside = folder.as_deref().zip(bridges.clone());
    let inside = inside.map(|(folder, bridges)| {
        Inside::at(folder, here, Box::new(now), Arc::clone(&host), bridges)
    });
    let signs = identity.clone();
    let last_seen = folder.map(|folder| LastSeenAt::read(&folder, here));
    let build = || {
        let builder = secured(identity.clone(), &relays, host.guests());
        if mode.weighs() || relays.is_empty() {
            builder
        } else {
            with_relays_later(builder)
        }
    };
    let ports = last_seen.as_ref().map(LastSeenAt::ports);
    let Some(endpoint) = bind(build, EVERYWHERE, ports.unwrap_or_default()).await else {
        eprintln!("bridge-host: não abriu a rede.");
        return ExitCode::FAILURE;
    };
    let addresses = Addresses::default();
    if let Some(mut last_seen) = last_seen {
        last_seen.tell(&addresses, &relays, now());
        let sightings = host.sightings();
        tokio::spawn(last_seen.keep(addresses.clone(), endpoint.clone(), sightings, now));
    }
    let to_server = || {
        let place = ACCOUNTS?;
        let secret = signs.clone();
        let sign: Signs = Box::new(move |text| secret.sign(text.as_bytes()).to_bytes().to_vec());
        Some(Server::new(Web::new(place)?, place.to_owned(), here, sign))
    };
    let goes_with = folder_of_list.as_deref().map(GoesWith::at);
    if let Some(goes_with) = &goes_with {
        host.keep_who_goes_with(Arc::clone(goes_with)).await;
    }
    let vouches = list.clone().zip(goes_with).zip(bridges.clone());
    let vouches = vouches.filter(|_| role == Role::Controls);
    let vouches = vouches.zip(folder_of_list.as_deref());
    let vouches = vouches.map(|(((list, goes_with), bridges), folder)| {
        let ways = giving::Ways {
            endpoint: endpoint.clone(),
            relays: relays.clone(),
            addresses: addresses.clone(),
            bridges,
        };
        Vouches::new(ways, list, goes_with, folder, Box::new(now))
    });
    let mut settles = None;
    let entered = Arc::new(Notify::new());
    let (mut watched, mut reaches) = (watch::Sender::default().subscribe(), None);
    let (expecting, moving) = (Arc::clone(&host), hands.clone());
    #[cfg(unix)]
    let (updated, in_the_way) = (hands.clone(), hands.clone());
    let (starting, crossing) = (Arc::clone(&host), hands.clone());
    let people = to_server().zip(to_server()).zip(list);
    let people = people.map(|((ours, joining), list)| {
        #[cfg(unix)]
        let named = Arc::clone(&list);
        Arc::new(Here {
            entered: Arc::clone(&entered),
            #[cfg(unix)]
            asks_first: Box::new(move || {
                let list = named
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let (listed, all) = (list.listed(now()).collect::<Vec<_>>(), list.machines());
                drop(list);
                let names = listed
                    .into_iter()
                    .filter_map(|it| Some((it.machine, it.name?)));
                crate::in_the_way::asks(&in_the_way.in_the_way(&all), &names.collect())
            }),
            starts_over: Box::new(move |seen| {
                let (host, hands) = (Arc::clone(&starting), crossing.clone());
                Box::pin(async move {
                    let is_free =
                        Box::new(move |listed: &_| hands.may_start_over(seen.as_deref(), listed));
                    host.start_again(Again::SwitchesAccount, is_free).await
                })
            }),
            account: People::new(ours, about.clone(), inside.clone()),
            about: about.clone(),
            inside: inside.clone(),
            #[cfg(unix)]
            looks: Box::new(move || {
                let data = kept_in.clone();
                Box::pin(async move {
                    let claude = crate::hands::claude_here(&data);
                    let ours = data.join("KiwiBridge");
                    readiness::look(&claude, &bridge_core::ProcessRunner, &ours).await
                })
            }),
            #[cfg(unix)]
            closes: Box::new(move || updated.closes_to_moves(CLOSED_TO_UPDATE)),
            vouches: vouches.clone(),
            joins: Joins {
                server: joining,
                list,
                expects: Box::new(move |machine| expecting.joined(machine)),
                inside: inside.clone(),
                is_moving: Box::new(move |machine| moving.is_open_with(machine)),
                now,
                one: tokio::sync::Mutex::new(()),
                bell: host.bell(),
            },
        })
    });
    let is_alone = talk.is_none() && !mode.weighs();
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
        if let Some(inside) = inside.clone() {
            let tells = Arc::clone(&link);
            tokio::spawn(inside.keep_telling(move |what| tells.unasked(&what)));
        }
        if let Some(about) = about.clone() {
            let tells = Arc::clone(&link);
            tokio::spawn(Arc::clone(&about).keep_telling(move |what| tells.unasked(&what)));
            let (tells, opened) = (Arc::clone(&link), link.opened());
            tokio::spawn(about.keep_opening(move |what| tells.unasked(&what), opened));
        }
        if let Some(vouches) = vouches {
            let (tells, in_front) = (Arc::clone(&link), link.watched());
            let tells = move |what| tells.unasked(&what);
            tokio::spawn(vouches.keep(in_front, link.in_sight(), tells));
        }
        settles = Some(Settler {
            hands: hands.clone(),
            ways: Arc::clone(&ways),
        });
        tokio::spawn(errands::serve(link, hands, ways, people.clone(), wishes));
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
            about: about.clone(),
            inside: inside.clone(),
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
    let hears_the_terminal = hears_the_terminal(people.filter(|_| is_alone), mode);
    if mode == Mode::Weigh
        && let Some(place) = first_public_relay()
    {
        tokio::spawn(asks_as_the_accounts_do(place.to_string()));
    }
    say("aberto.");
    let code = tokio::select! {
        () = Arc::clone(&host).serve(endpoint.clone()) => ExitCode::FAILURE,
        () = keeps_in_touch => ExitCode::FAILURE,
        () = hears_the_terminal => ExitCode::SUCCESS,
        code = closed => code,
    };
    endpoint.close().await;
    code
}

fn relays_for(mode: Mode, accounts: Option<&str>) -> Vec<RelayUrl> {
    let one = match mode {
        Mode::Serve | Mode::Join => accounts.and_then(|place| place.parse().ok()),
        Mode::Weigh => first_public_relay(),
        Mode::WeighAlone | Mode::Logins => None,
    };
    one.into_iter().collect()
}

fn first_public_relay() -> Option<RelayUrl> {
    let all: Vec<RelayUrl> = iroh::defaults::prod::default_relay_map().urls();
    all.into_iter().min()
}

async fn asks_as_the_accounts_do(place: String) {
    let Some(web) = Web::new(place.trim_end_matches('/')) else {
        return;
    };
    loop {
        let call = Call {
            path: "/ping".to_owned(),
            signed: None,
        };
        say(match web.call(call).await {
            Some(_) => "o servidor da pesagem respondeu.",
            None => "o servidor da pesagem não respondeu.",
        });
        tokio::time::sleep(AT_REST).await;
    }
}

fn list_folder() -> Option<PathBuf> {
    data_folder().map(|data| data.join("KiwiBridge").join("computers"))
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

#[cfg(windows)]
fn hears_the_terminal(_: Option<Arc<Here>>, _: Mode) -> impl Future<Output = ()> {
    std::future::pending()
}

#[cfg(windows)]
fn commanded(_: Command<'_>) -> ExitCode {
    by_the_bridge()
}

fn by_the_bridge() -> ExitCode {
    eprintln!("bridge-host: neste computador, isso faz-se na Bridge.");
    ExitCode::from(2)
}

#[cfg(unix)]
use terminal::{asks_and_erases, commanded, hears_the_terminal, with_the_service_stopped};

#[cfg(unix)]
mod terminal {
    use std::cell::{Cell, RefCell};
    use std::path::{Path, PathBuf};
    use std::process::ExitCode;
    use std::sync::Arc;
    use std::time::Duration;

    use crate::account::Here;
    use crate::allowing::{allow, allow_none, folders};
    use crate::claude_path::{Search, find_and_keep};
    use crate::door::{Door, NoAnswer, NoPlace, place};
    use crate::erasing::here::{self, Real};
    use crate::erasing::{Erased, Ground, Stays};
    use crate::installing::{Installer, forgets_the_copy, may_leave, may_set_aside};
    use crate::keyring::{list_or_new, why_it_never_opens};
    use crate::launch::{Command, Mode, Verdict, is_privileged};
    use crate::login::Provider;
    use crate::readiness::{Around, NOT_JOINED, status};
    use crate::roster::has_a_list;
    use crate::service::{self, Failed};
    use crate::terminal::{
        Ended, Screen, Terminal, agrees_to_erase, agrees_to_start_over, join, knock, login,
        say_search, start_over, why_not, yes,
    };
    use crate::updating::{self, Done, Refused};

    use super::{ACCOUNTS, ask_the_logins, by_the_bridge, list_folder, now, open, say};

    const CLOSES_IN: usize = 100;
    const LOOKS_EVERY: Duration = Duration::from_millis(200);
    const ASKS: &str = "Deixar a Bridge sempre aberta neste computador, como serviço do seu \
                        usuário? Sem isso, este computador só responde com este terminal aberto.";
    const MAY_NEED_SUDO: &str = "Para continuar depois de sair do SSH, este sistema pode pedir \
                                 administrador. Se pedir, digo o comando.";
    const OPENS_IN: Duration = Duration::from_secs(45);
    const HAS_NO_SERVER: &str = "Esta versão foi feita sem o endereço do servidor da Bridge, e por \
                                 isso não se instala. Nada mudou.";
    const NEEDS_SUDO: &str = "Falta uma coisa: quando você sair, o sistema fecha a Bridge. Para \
                              ela continuar: sudo loginctl enable-linger \"$USER\"";

    pub fn hears_the_terminal(people: Option<Arc<Here>>, mode: Mode) -> impl Future<Output = ()> {
        let door = people
            .filter(|_| cfg!(target_os = "linux"))
            .and_then(|people| {
                let door = place().ok().and_then(|place| Door::open(&place).ok());
                if door.is_none() {
                    say("sem porta para o terminal: login e join não chegam aqui.");
                }
                Some((door?, people))
            });
        async move {
            if let Some((door, people)) = door {
                door.keep(&*people).await;
                if mode == Mode::Serve {
                    return;
                }
            }
            std::future::pending().await
        }
    }

    pub fn commanded(command: Command<'_>) -> ExitCode {
        if !cfg!(target_os = "linux") {
            return by_the_bridge();
        }
        if !matches!(is_privileged(), Ok(false)) {
            eprintln!("bridge-host: não abro como administrador nem como root. Tente sem sudo.");
            return ExitCode::from(Verdict::Privileged.exit_code());
        }
        if command == Command::Version {
            println!("{}", bridge_core::VERSION);
            return ExitCode::SUCCESS;
        }
        if let Command::Uninstall { anyway } = command {
            return uninstall(anyway);
        }
        if command == Command::FindClaude {
            return find_claude(false);
        }
        if let Command::Allow { .. } | Command::Folder(_) = command {
            return chosen_here(command);
        }
        let is_joined = list_folder().is_some_and(|folder| has_a_list(&folder));
        if let Command::Install { sets_aside } = command {
            if ACCOUNTS.is_none() {
                Out.say(HAS_NO_SERVER);
                return ExitCode::FAILURE;
            }
            if !is_joined {
                Out.say(NOT_JOINED);
                return ExitCode::FAILURE;
            }
            if let Some(why) = never_opens() {
                Out.say(&why);
                return ExitCode::FAILURE;
            }
            let code = install(&Out, sets_aside);
            tells_what_is_left(&Out);
            return code;
        }
        if command == Command::Status {
            return if tells_what_is_left(&Out) {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            };
        }
        if ACCOUNTS.is_none() {
            eprintln!("bridge-host: esta versão ainda não tem login.");
            return ExitCode::FAILURE;
        }
        let place = match place() {
            Ok(place) => place,
            Err(why) => {
                eprintln!("bridge-host: {}", no_place(why));
                return ExitCode::FAILURE;
            }
        };
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build();
        let Ok(runtime) = runtime else {
            eprintln!("bridge-host: não começou.");
            return ExitCode::FAILURE;
        };
        if command == Command::Join {
            let _ = find_claude(true);
        }
        let screen = Terminal::open();
        let is_over = matches!(command, Command::StartOver { .. });
        let asks_first = command == (Command::StartOver { anyway: false });
        if asks_first && !runtime.block_on(agrees_to_start_over(&screen)) {
            return ExitCode::FAILURE;
        }
        let code = match runtime.block_on(knock(&place)) {
            Ok(knock) => {
                drop(knock);
                let ended = runtime.block_on(run(command, &place, &screen));
                if ended == Ended::Joined {
                    let _ = runtime.block_on(what_is_left(&screen));
                }
                code_of(ended)
            }
            Err(NoAnswer::NobodyThere) => {
                drop(runtime);
                alone(command, &place, &screen)
            }
            Err(why) => {
                screen.say(why_not(why));
                ExitCode::FAILURE
            }
        };
        if is_over && code == ExitCode::SUCCESS && !has_closed() {
            screen.say("O programa antigo ainda não fechou. Espere um minuto antes de juntar.");
            return ExitCode::FAILURE;
        }
        code
    }

    fn tells_what_is_left(screen: &impl Screen) -> bool {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build();
        runtime.is_ok_and(|runtime| runtime.block_on(what_is_left(screen)))
    }

    async fn what_is_left(screen: &impl Screen) -> bool {
        let services = service::folder();
        let around = Around {
            system: &service::Here,
            services: services.as_deref(),
            user: rustix::process::geteuid().as_raw(),
            is_joined: list_folder().is_some_and(|folder| has_a_list(&folder)),
            is_halfway: super::places().is_some_and(|it| updating::is_noted(&it)),
            never_opens: &never_opens,
        };
        match place() {
            Ok(place) => status(&place, around, screen).await,
            Err(why) => {
                screen.say(no_place(why));
                false
            }
        }
    }

    fn chosen_here(command: Command<'_>) -> ExitCode {
        let Some(ours) = ours() else {
            eprintln!("bridge-host: não achei a pasta de dados deste usuário.");
            return ExitCode::FAILURE;
        };
        let home = std::env::var("HOME").ok().filter(|it| !it.is_empty());
        let is_done = match command {
            Command::Folder(wish) => folders(wish, &ours, home, &Out),
            Command::Allow { off: true } => allow_none(&ours, &Out),
            _ => {
                let runtime = tokio::runtime::Builder::new_current_thread().build();
                let screen = Terminal::open();
                runtime.is_ok_and(|runtime| runtime.block_on(allow(&ours, &screen)))
            }
        };
        if is_done {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        }
    }

    fn ours() -> Option<PathBuf> {
        list_folder()?.parent().map(Path::to_owned)
    }

    struct Out;

    impl Screen for Out {
        fn say(&self, line: &str) {
            println!("{line}");
        }

        async fn ask(&self, _: &str) -> Option<String> {
            None
        }
    }

    fn find_claude(joins: bool) -> ExitCode {
        let home = std::env::var("HOME").ok().filter(|it| !it.is_empty());
        let paths = std::env::var_os("PATH");
        let Some(folder) = list_folder() else {
            eprintln!("bridge-host: não achei a pasta de dados deste usuário.");
            return ExitCode::FAILURE;
        };
        match find_and_keep(home.as_deref(), paths.as_deref(), &folder) {
            Ok(search) => {
                say_search(&search, joins, &Out);
                if matches!(search, Search::Found(_)) {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::FAILURE
                }
            }
            Err(_) => {
                eprintln!("bridge-host: achei o Claude, mas não consegui guardar o caminho dele.");
                ExitCode::FAILURE
            }
        }
    }

    fn never_opens() -> Option<String> {
        why_it_never_opens(&list_folder()?, now())
    }

    fn has_closed() -> bool {
        (0..CLOSES_IN).any(|_| {
            let is_free = list_folder().is_some_and(|it| list_or_new(&it, None, now()).is_ok());
            if !is_free {
                std::thread::sleep(LOOKS_EVERY);
            }
            is_free
        })
    }

    async fn known() -> Vec<Provider> {
        let known = RefCell::new(Vec::new());
        ask_the_logins(|it| *known.borrow_mut() = it.to_vec()).await;
        known.into_inner()
    }

    async fn run(command: Command<'_>, place: &Path, screen: &Terminal) -> Ended {
        match command {
            Command::Login(with) => login(place, with, known, screen).await,
            Command::StartOver { anyway } => start_over(place, anyway, screen).await,
            _ => {
                let ended = join(place, known, screen).await;
                if let (Ended::Joined, Some(ours)) = (ended, ours()) {
                    let _ = allow(&ours, screen).await;
                }
                ended
            }
        }
    }

    const fn code_of(ended: Ended) -> ExitCode {
        match ended {
            Ended::Entered | Ended::Joined | Ended::StartedOver => ExitCode::SUCCESS,
            Ended::Not => ExitCode::FAILURE,
        }
    }

    fn alone(command: Command<'_>, place: &Path, screen: &Terminal) -> ExitCode {
        let Some(folder) = list_folder() else {
            eprintln!("bridge-host: não achei a pasta de dados deste usuário.");
            return ExitCode::FAILURE;
        };
        let list = match list_or_new(&folder, None, now()) {
            Ok(list) => list,
            Err(why) => {
                eprintln!("bridge-host: {why}.");
                return ExitCode::FAILURE;
            }
        };
        let installs = Cell::new(false);
        let person = async {
            let ended = run(command, place, screen).await;
            if ended != Ended::Joined {
                return code_of(ended);
            }
            if service::folder().is_some_and(|it| service::is_installed(&it)) {
                installs.set(true);
                return ExitCode::SUCCESS;
            }
            let user = rustix::process::geteuid().as_raw();
            if !service::stays_after_leaving(&service::Here, user) {
                screen.say(MAY_NEED_SUDO);
            }
            if !yes(ASKS, screen).await {
                screen.say("Este computador responde enquanto este terminal estiver aberto.");
                let _ = what_is_left(screen).await;
                return std::future::pending().await;
            }
            installs.set(true);
            ExitCode::SUCCESS
        };
        let code = open(Mode::Join, list.peers(), Some(list), None, person);
        if installs.get() {
            let code = install(screen, false);
            tells_what_is_left(screen);
            return code;
        }
        code
    }

    fn with_installer<T>(
        sets_aside: bool,
        acts: impl FnOnce(&Installer<'_, service::Here>) -> T,
    ) -> Option<T> {
        let places = super::places()?;
        Some(acts(&Installer {
            system: &service::Here,
            places: &places,
            door: place().ok(),
            version: bridge_core::VERSION,
            patience: OPENS_IN,
            sets_aside,
        }))
    }

    fn installs(sets_aside: bool) -> Result<(Done, PathBuf), Result<Refused, Failed>> {
        let installed = with_installer(sets_aside, |installer| {
            let program = installer.places.program();
            let text = service::text(&program).ok_or(Err(Failed::OddPath))?;
            if service::is_of_another(&installer.places.unit) {
                return Err(Err(Failed::NotOurs));
            }
            let from = std::env::current_exe().map_err(|_| Ok(Refused::Unknown))?;
            let done = updating::install(installer, installer.places, &from, &text);
            done.map(|done| (done, program)).map_err(Ok)
        });
        installed.unwrap_or(Err(Err(Failed::NoFolder)))
    }

    fn install(screen: &impl Screen, sets_aside: bool) -> ExitCode {
        let mut installed = installs(false);
        if matches!(installed, Err(Ok(Refused::JournalTorn))) {
            if !asks(may_set_aside(sets_aside, &Terminal::open())) {
                return ExitCode::FAILURE;
            }
            installed = installs(true);
        }
        let (done, program) = match installed {
            Ok(done) => done,
            Err(why) => {
                screen.say(why.map_or_else(not_installed, refused));
                return ExitCode::FAILURE;
            }
        };
        match done {
            Done::Installed => {
                screen.say("A Bridge fica aberta neste computador.");
                let program = program.display();
                screen.say(&format!(
                    "O programa ficou em {program}: pode apagar o que baixou."
                ));
                screen.say("Para a tirar: bridge-host uninstall");
            }
            Done::AlreadyThere => screen.say("Esta versão já está instalada e aberta."),
            Done::WentBack => {
                screen
                    .say("A versão nova não abriu, e por isso voltou a anterior, que está aberta.");
                return ExitCode::FAILURE;
            }
        }
        if !service::stay_after_leaving(&service::Here, rustix::process::geteuid().as_raw()) {
            screen.say(NEEDS_SUDO);
        }
        ExitCode::SUCCESS
    }

    const fn refused(why: Refused) -> &'static str {
        match why {
            Refused::Busy => "Já há outra instalação rodando neste computador.",
            Refused::DoesNotRead => {
                "Esta versão não lê o que está guardado neste computador. A versão nova não entrou."
            }
            Refused::JournalTorn => {
                "O registro de uma mudança de agente está estragado, e sem o ler não atualizo. A versão nova não entrou."
            }
            Refused::Older => "Já está instalada uma versão mais nova. Esta não entrou.",
            Refused::Crossing => {
                "Um agente está mudando de computador, ou não deu para confirmar que não está. Espere que acabe e tente outra vez. A versão nova não entrou."
            }
            Refused::NotOurs => {
                "Já existe um bridge-host em ~/.local/bin que não fui eu que instalei. Não lhe toquei."
            }
            Refused::Unknown => {
                "O programa instalado não é nenhum dos que eu conheço. Não lhe toquei."
            }
            Refused::NotWritten => {
                "O disco não deixou gravar. Veja se há espaço e tente outra vez."
            }
            Refused::System => "A Bridge não abriu. Veja: journalctl --user -u bridge-host",
            Refused::NewStaysClosed | Refused::Cut => {
                "A versão nova não abriu, e já não dá para voltar à anterior. Veja: journalctl --user -u bridge-host"
            }
        }
    }

    fn asks(what: impl Future<Output = bool>) -> bool {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build();
        runtime.is_ok_and(|it| it.block_on(what))
    }

    fn uninstall(anyway: bool) -> ExitCode {
        let removed = with_installer(false, |installer| {
            let has_folder = installer.places.ours.exists();
            let alone = has_folder.then(|| updating::alone(installer.places));
            let _alone = alone.transpose().map_err(refused)?;
            let screen = Terminal::open();
            let mut moves = installer.what_moves();
            loop {
                if !asks(may_leave(&moves, anyway, &screen)) {
                    return Ok(None);
                }
                let since = installer.what_moves();
                if since.were_all_in(&moves) {
                    break;
                }
                moves = since;
            }
            let folder = service::folder().ok_or(not_installed(Failed::NoFolder))?;
            let had_service = service::uninstall(&service::Here, &folder).map_err(not_installed)?;
            let had_program = updating::remove(installer.places).map_err(refused)?;
            if !forgets_the_copy(installer.places) {
                return Err(refused(Refused::NotWritten));
            }
            Ok(Some(had_service || had_program))
        });
        match removed.unwrap_or(Err(not_installed(Failed::NoFolder))) {
            Ok(None) => ExitCode::FAILURE,
            Ok(Some(true)) => {
                println!(
                    "A Bridge saiu, e este computador já não responde. As pontes ficam guardadas, e os agentes abertos continuam."
                );
                ExitCode::SUCCESS
            }
            Ok(Some(false)) => {
                println!("Não havia nada para tirar.");
                ExitCode::SUCCESS
            }
            Err(why) => {
                eprintln!("bridge-host: {why}");
                ExitCode::FAILURE
            }
        }
    }

    pub fn asks_and_erases(ground: &Ground, outside: &Real) -> ExitCode {
        if !cfg!(target_os = "linux") {
            return by_the_bridge();
        }
        if !asks(agrees_to_erase(&Terminal::open())) {
            return ExitCode::FAILURE;
        }
        let told = with_the_service_stopped(|| here::erases(ground, outside, now()));
        here::says(&told, ground, false)
    }

    pub fn with_the_service_stopped(
        erases: impl FnOnce() -> Result<Erased, Stays>,
    ) -> Result<Erased, Stays> {
        let folder = service::folder().filter(|_| cfg!(target_os = "linux"));
        service::stopped_while(&service::Here, folder.as_deref(), erases)
    }

    const fn no_place(why: NoPlace) -> &'static str {
        match why {
            NoPlace::NotSet => {
                "não há uma pasta de sessão deste usuário (XDG_RUNTIME_DIR). Entre por SSH ou pela tela com o próprio usuário, sem su nem sudo."
            }
            NoPlace::NotOnlyOurs => {
                "a pasta de sessão (XDG_RUNTIME_DIR) não é só deste usuário, e por isso não a uso."
            }
        }
    }

    const fn not_installed(why: Failed) -> &'static str {
        match why {
            Failed::NoFolder => "Não achei a pasta dos serviços deste usuário. Nada mudou.",
            Failed::OddPath => {
                "O programa está numa pasta com um nome que o systemd leria mal. Mude-o de pasta e tente outra vez."
            }
            Failed::NotOurs => {
                "Já existe um bridge-host.service que não fui eu que escrevi. Não lhe toquei."
            }
            Failed::NotWritten => "Não consegui escrever ou apagar o arquivo do serviço.",
            Failed::System => "O systemd não aceitou. Veja: systemctl --user status bridge-host",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Mode, relays_for};

    #[test]
    fn without_an_accounts_server_no_relay_is_used() {
        for mode in [Mode::Serve, Mode::Join] {
            assert!(relays_for(mode, None).is_empty());
            let one = relays_for(mode, Some("https://contas.example"));
            let [only] = one.as_slice() else {
                panic!("one server, one relay: {one:?}");
            };
            assert_eq!(only.host_str(), Some("contas.example"));
        }
    }

    #[test]
    fn the_weighing_has_one_relay_and_alone_has_none() {
        assert_eq!(relays_for(Mode::Weigh, None).len(), 1);
        assert!(relays_for(Mode::WeighAlone, Some("https://contas.example")).is_empty());
    }
}
