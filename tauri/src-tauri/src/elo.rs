use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use std::time::Duration;

use bridge_core::HomeRoad;
use bridge_core::autostart::{FIRST_REPORT_LIMIT, NO_REPORT_LINE, PageWaiter, starts_in_the_tray};
use bridge_core::elo::{
    ApprovalCard, Approvals, Approver, DEMO_CODE, DemoHello, DemoMover, EloLink, EloLinkState,
    KeyState, MacMover, demo_ask, demo_message_ask, demo_start_ask,
};
use bridge_core::log::{self, Area, Level};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};

type CardChannel = Channel<Option<ApprovalCard>>;

#[derive(Clone)]
pub struct Elo {
    link: Arc<EloLink>,
    approvals: Arc<Approvals>,
    screen: Arc<Mutex<Option<CardChannel>>>,
    demo: bool,
    road: Arc<OnceLock<HomeRoad>>,
}

impl Elo {
    pub fn road(&self) -> Option<&HomeRoad> {
        self.road.get()
    }

    pub fn is_home_closed(&self) -> bool {
        self.link.is_closed()
    }

    pub fn follow_road(&self) {
        match self.road() {
            Some(road) if !road.is_open() => self.link.close(),
            _ => self.link.open(),
        }
    }

    pub fn mover(&self) -> Option<Arc<dyn MacMover>> {
        if self.demo {
            return Some(Arc::new(DemoMover {
                fails: bridge_core::demo::wants_demo_fail(std::env::args()),
            }));
        }
        self.link
            .client()
            .map(|client| Arc::new(client) as Arc<dyn MacMover>)
    }

    pub fn link(&self) -> Arc<EloLink> {
        Arc::clone(&self.link)
    }

    pub fn approver(&self) -> Arc<Approvals> {
        Arc::clone(&self.approvals)
    }

    pub fn real() -> Self {
        Self {
            link: Arc::new(EloLink::default()),
            approvals: Arc::new(Approvals::new(Arc::new(hello::Hello))),
            screen: Arc::default(),
            demo: false,
            road: Arc::default(),
        }
    }

    pub fn demo() -> Self {
        Self {
            link: Arc::new(EloLink::for_demo()),
            approvals: Arc::new(Approvals::new(Arc::new(DemoHello))),
            screen: Arc::default(),
            demo: true,
            road: Arc::default(),
        }
    }
}

fn send_card(approvals: &Approvals, screen: &Mutex<Option<CardChannel>>) {
    let screen = screen.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(channel) = screen.as_ref()
        && let Err(error) = channel.send(approvals.card())
    {
        eprintln!("o cartão de aprovação não chegou à tela: {error}");
    }
}

#[tauri::command]
pub fn elo_approvals(elo: State<'_, Elo>, on_card: CardChannel) {
    *elo.screen.lock().unwrap_or_else(PoisonError::into_inner) = Some(on_card);
    send_card(&elo.approvals, &elo.screen);
}

#[tauri::command]
pub fn elo_answer(elo: State<'_, Elo>, id: u64, yes: bool) -> bool {
    elo.approvals.answer(id, yes)
}

#[tauri::command]
pub fn elo_state(elo: State<'_, Elo>, on_state: Channel<EloLinkState>) {
    let mut watching = elo.link.watch();
    tauri::async_runtime::spawn(async move {
        loop {
            let state = *watching.borrow_and_update();
            if let Err(error) = on_state.send(state) {
                eprintln!("o estado do elo não chegou à tela: {error}");
                return;
            }
            if watching.changed().await.is_err() {
                return;
            }
        }
    });
}

#[tauri::command]
pub async fn elo_key_state(elo: State<'_, Elo>) -> Result<KeyState, String> {
    if elo.demo {
        return Ok(KeyState::without_key(true));
    }
    Ok(hello::key_state().await)
}

#[tauri::command]
pub async fn elo_register(
    app: AppHandle,
    elo: State<'_, Elo>,
    again: bool,
) -> Result<String, String> {
    if elo.demo {
        tokio::time::sleep(Duration::from_secs(1)).await;
        return Ok(DEMO_CODE.to_owned());
    }
    to_front(&app);
    let client = elo.link.client();
    hello::register(client, again)
        .await
        .map_err(|problem| problem.to_string())
}

#[tauri::command]
pub async fn elo_remove_key(elo: State<'_, Elo>) -> Result<KeyState, String> {
    if elo.demo {
        return Ok(KeyState::without_key(true));
    }
    remove_key().await
}

pub async fn remove_key() -> Result<KeyState, String> {
    hello::remove_key()
        .await
        .map_err(|problem| problem.to_string())
}

pub async fn drop_key() -> Result<(), String> {
    let key = hello::key_state().await;
    if key.has_key || key.problem.is_some() {
        remove_key().await?;
    }
    Ok(())
}

fn to_front(app: &AppHandle) {
    crate::tray::show(app);
}

fn watch_approvals(app: &AppHandle, elo: &Elo) {
    let approvals = Arc::clone(&elo.approvals);
    let screen = Arc::clone(&elo.screen);
    let mut changes = approvals.changes();
    let window = app.clone();
    tauri::async_runtime::spawn(async move {
        while changes.changed().await {
            if approvals.card().is_some() {
                to_front(&window);
            }
            send_card(&approvals, &screen);
        }
    });
}

fn show_demo_approval(elo: &Elo, page: Option<PageWaiter>) {
    let approvals = Arc::clone(&elo.approvals);
    tauri::async_runtime::spawn(async move {
        if let Some(page) = page
            && !page.heard_within(FIRST_REPORT_LIMIT).await
        {
            log::write(Level::Info, Area::App, NO_REPORT_LINE);
        }
        let deadline = tokio::time::Instant::now() + Duration::from_secs(600);
        let ask = if bridge_core::demo::wants_demo_approval_message(std::env::args()) {
            demo_start_ask(deadline)
        } else if bridge_core::demo::wants_demo_approval_agent(std::env::args()) {
            demo_message_ask(deadline)
        } else {
            demo_ask(deadline)
        };
        approvals.approve(ask).await;
    });
}

pub fn start(app: &AppHandle, elo: &Elo, data: &Path, demo: bool, demo_approval: bool) {
    watch_approvals(app, elo);
    if demo && demo_approval {
        let page = starts_in_the_tray(std::env::args())
            .then(|| app.try_state::<crate::tray::PageHidden>())
            .flatten()
            .map(|seen| seen.waiter());
        show_demo_approval(elo, page);
    }
    if !demo {
        let road = elo.road.get_or_init(|| HomeRoad::at(data));
        if let Err(why) = road.finish() {
            log::write(
                Level::Error,
                Area::Elo,
                &format!("O acesso de casa não fechou: {why}"),
            );
        }
        elo.follow_road();
        open_pipe(Arc::clone(&elo.link));
    }
}

#[cfg(windows)]
fn open_pipe(link: Arc<EloLink>) {
    tauri::async_runtime::spawn(async move { pipe::serve(&link).await });
}

#[cfg(not(windows))]
fn open_pipe(_link: Arc<EloLink>) {}

#[cfg(windows)]
mod pipe {
    use std::io;
    use std::pin::Pin;
    use std::task::{Context, Poll};

    use bridge_core::elo::{EloLink, Pipe};
    use bridge_win_sys::{ELO_PIPE, PipeError, add_owner_only_instance, create_owner_only_pipe};
    use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
    use tokio::net::windows::named_pipe::NamedPipeServer;

    struct Server(NamedPipeServer);

    impl Pipe for Server {
        async fn wait(&mut self) -> io::Result<()> {
            self.0.connect().await
        }

        fn release(&mut self) -> io::Result<()> {
            self.0.disconnect()
        }
    }

    impl AsyncRead for Server {
        fn poll_read(
            self: Pin<&mut Self>,
            cx: &mut Context<'_>,
            buf: &mut ReadBuf<'_>,
        ) -> Poll<io::Result<()>> {
            Pin::new(&mut self.get_mut().0).poll_read(cx, buf)
        }
    }

    impl AsyncWrite for Server {
        fn poll_write(
            self: Pin<&mut Self>,
            cx: &mut Context<'_>,
            data: &[u8],
        ) -> Poll<io::Result<usize>> {
            Pin::new(&mut self.get_mut().0).poll_write(cx, data)
        }

        fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
            Pin::new(&mut self.get_mut().0).poll_flush(cx)
        }

        fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
            Pin::new(&mut self.get_mut().0).poll_shutdown(cx)
        }
    }

    pub async fn serve(link: &EloLink) {
        loop {
            link.until(false).await;
            serve_while_open(link).await;
            link.until(true).await;
        }
    }

    async fn serve_while_open(link: &EloLink) {
        let first = match create_owner_only_pipe(ELO_PIPE) {
            Ok(server) => server,
            Err(PipeError::Taken) => return eprintln!("outro programa já tem o pipe do elo"),
            Err(error) => return eprintln!("o pipe do elo não abriu: {error:?}"),
        };
        match add_owner_only_instance(ELO_PIPE) {
            Ok(second) => {
                link.run(Server(first), Server(second), bridge_core::VERSION)
                    .await;
            }
            Err(error) => eprintln!("a segunda instância do pipe do elo não abriu: {error:?}"),
        }
    }
}

#[cfg(windows)]
mod hello {
    use std::sync::Arc;

    use bridge_core::elo::{EloClient, HelloKeys, KeyState, PairProblem, SignFailure};
    use bridge_core::words::asking::{hello_errors, hello_went};
    use bridge_win_sys::HelloError;

    struct WindowsHello;

    pub struct Told(HelloError);

    impl std::fmt::Display for Told {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            match &self.0 {
                HelloError::Unsupported => f.write_str(hello_errors::unsupported()),
                HelloError::Exists => f.write_str(hello_errors::exists()),
                HelloError::NoKey => f.write_str(hello_errors::no_key()),
                HelloError::Canceled => f.write_str(hello_errors::canceled()),
                HelloError::Locked => f.write_str(hello_errors::locked()),
                HelloError::Failed(why) => f.write_str(&hello_errors::failed(why)),
            }
        }
    }

    fn what_happened(why: &HelloError) -> String {
        match why {
            HelloError::Unsupported => hello_went::unsupported().to_owned(),
            HelloError::Exists => hello_went::exists().to_owned(),
            HelloError::NoKey => hello_went::no_key().to_owned(),
            HelloError::Canceled => hello_went::canceled().to_owned(),
            HelloError::Locked => hello_went::locked().to_owned(),
            HelloError::Failed(why) => hello_went::failed(why),
        }
    }

    pub struct Hello;

    impl bridge_core::elo::Signer for Hello {
        fn sign(&self, text: &[u8]) -> Result<Vec<u8>, SignFailure> {
            bridge_win_sys::sign(text).map_err(|why| match why {
                HelloError::Canceled => SignFailure::Canceled,
                other => SignFailure::Failed(what_happened(&other)),
            })
        }
    }

    impl HelloKeys for WindowsHello {
        type Error = Told;

        fn supported(&self) -> bool {
            bridge_win_sys::hello_supported().unwrap_or(false)
        }

        fn public_key(&self) -> Result<Option<Vec<u8>>, Told> {
            bridge_win_sys::public_key().map_err(Told)
        }

        fn create_key(&self) -> Result<Vec<u8>, Told> {
            bridge_win_sys::create_key().map_err(Told)
        }

        fn delete_key(&self) -> Result<(), Told> {
            match bridge_win_sys::delete_key() {
                Err(HelloError::NoKey) => Ok(()),
                done => done.map_err(Told),
            }
        }
    }

    pub async fn key_state() -> KeyState {
        bridge_core::elo::key_state(&Arc::new(WindowsHello)).await
    }

    pub async fn register(client: Option<EloClient>, again: bool) -> Result<String, PairProblem> {
        bridge_core::elo::register(client, &Arc::new(WindowsHello), again).await
    }

    pub async fn remove_key() -> Result<KeyState, PairProblem> {
        bridge_core::elo::remove_key(&Arc::new(WindowsHello)).await
    }
}

#[cfg(not(windows))]
mod hello {
    use bridge_core::elo::{EloClient, KeyState, PairProblem, SignFailure};

    pub struct Hello;

    impl bridge_core::elo::Signer for Hello {
        fn sign(&self, _text: &[u8]) -> Result<Vec<u8>, SignFailure> {
            Err(SignFailure::Failed(
                "não existe neste computador".to_owned(),
            ))
        }
    }

    pub async fn key_state() -> KeyState {
        KeyState::without_key(false)
    }

    pub async fn register(_client: Option<EloClient>, _again: bool) -> Result<String, PairProblem> {
        Err(PairProblem::NoHello)
    }

    pub async fn remove_key() -> Result<KeyState, PairProblem> {
        Err(PairProblem::NoHello)
    }
}
