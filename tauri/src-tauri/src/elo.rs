use std::sync::Arc;

use bridge_core::elo::{EloLink, EloLinkState};
use tauri::{AppHandle, Emitter, State};

#[derive(Clone, Default)]
pub struct Elo(Arc<EloLink>);

impl Elo {
    pub fn demo() -> Self {
        Self(Arc::new(EloLink::for_demo()))
    }
}

#[tauri::command]
pub fn elo_state(elo: State<'_, Elo>) -> EloLinkState {
    elo.0.state()
}

pub fn start(app: &AppHandle, elo: &Elo, demo: bool) {
    let mut watching = elo.0.watch();
    let screen = app.clone();
    tauri::async_runtime::spawn(async move {
        while watching.changed().await.is_ok() {
            let state = *watching.borrow_and_update();
            if let Err(error) = screen.emit("elo-state", state) {
                eprintln!("o estado do elo não chegou à tela: {error}");
            }
        }
    });
    if !demo {
        open_pipe(Arc::clone(&elo.0));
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
            Ok(server) => {
                let stopped = link.run(Server(server), env!("CARGO_PKG_VERSION")).await;
                eprintln!("o pipe do elo parou: {stopped}");
            }
            Err(PipeError::Taken) => eprintln!("outro programa já tem o pipe do elo"),
            Err(error) => eprintln!("o pipe do elo não abriu: {error:?}"),
        }
    }
}
