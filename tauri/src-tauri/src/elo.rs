use std::sync::Arc;

use std::time::Duration;

use bridge_core::elo::{DEMO_CODE, EloLink, EloLinkState, KeyState};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};

#[derive(Clone, Default)]
pub struct Elo {
    link: Arc<EloLink>,
    demo: bool,
}

impl Elo {
    pub fn demo() -> Self {
        Self {
            link: Arc::new(EloLink::for_demo()),
            demo: true,
        }
    }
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
        return Ok(KeyState {
            supported: true,
            has_key: false,
        });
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

fn to_front(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    if let Err(why) = window.unminimize().and_then(|()| window.set_focus()) {
        eprintln!("não trouxe a janela pra frente antes do Windows Hello: {why}");
    }
}

pub fn start(elo: &Elo, demo: bool) {
    if !demo {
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
    use bridge_win_sys::{ELO_PIPE, PipeError, create_owner_only_pipe};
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
        match create_owner_only_pipe(ELO_PIPE) {
            Ok(server) => link.run(Server(server), env!("CARGO_PKG_VERSION")).await,
            Err(PipeError::Taken) => eprintln!("outro programa já tem o pipe do elo"),
            Err(error) => eprintln!("o pipe do elo não abriu: {error:?}"),
        }
    }
}

#[cfg(windows)]
mod hello {
    use std::sync::Arc;

    use bridge_core::elo::{EloClient, HelloKeys, KeyState, PairProblem};
    use bridge_win_sys::HelloError;

    struct WindowsHello;

    impl HelloKeys for WindowsHello {
        type Error = HelloError;

        fn supported(&self) -> bool {
            bridge_win_sys::hello_supported().unwrap_or(false)
        }

        fn public_key(&self) -> Option<Vec<u8>> {
            bridge_win_sys::public_key().ok().flatten()
        }

        fn create_key(&self) -> Result<Vec<u8>, HelloError> {
            bridge_win_sys::create_key()
        }

        fn delete_key(&self) -> Result<(), HelloError> {
            match bridge_win_sys::delete_key() {
                Err(HelloError::NoKey) => Ok(()),
                done => done,
            }
        }
    }

    pub async fn key_state() -> KeyState {
        bridge_core::elo::key_state(&Arc::new(WindowsHello)).await
    }

    pub async fn register(client: Option<EloClient>, again: bool) -> Result<String, PairProblem> {
        bridge_core::elo::register(client, &Arc::new(WindowsHello), again).await
    }
}

#[cfg(not(windows))]
mod hello {
    use bridge_core::elo::{EloClient, KeyState, PairProblem};

    pub async fn key_state() -> KeyState {
        KeyState {
            supported: false,
            has_key: false,
        }
    }

    pub async fn register(_client: Option<EloClient>, _again: bool) -> Result<String, PairProblem> {
        Err(PairProblem::NoHello)
    }
}
