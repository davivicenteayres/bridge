use std::io;
use std::time::Duration;

use bridge_core::{ForgottenBy, HomeRoad, HomeView, Leaving};
use tauri::State;

use crate::elo::{Elo, drop_key};
use crate::mac_moves::Moves;

fn view(elo: &Elo) -> HomeView {
    HomeView::of(elo.is_home_closed(), elo.road().and_then(HomeRoad::kept))
}

fn change(elo: &Elo, act: impl FnOnce(&HomeRoad) -> io::Result<()>) -> Result<HomeView, String> {
    let done = elo.road().map_or(Ok(()), act);
    elo.follow_road();
    done.map(|()| view(elo)).map_err(|why| why.to_string())
}

async fn without_the_key(elo: &Elo) -> Result<(), String> {
    if elo.road().is_some_and(HomeRoad::drops_the_key) {
        drop_key().await?;
    }
    Ok(())
}

#[tauri::command]
pub fn home_road(elo: State<'_, Elo>) -> HomeView {
    view(&elo)
}

#[tauri::command]
pub async fn home_ends(
    elo: State<'_, Elo>,
    moves: State<'_, Moves>,
    gone: String,
    home: Option<String>,
    name: Option<String>,
    by: ForgottenBy,
) -> Result<HomeView, String> {
    let turn = moves.try_start();
    let waits = turn.is_none();
    let leaving = Leaving {
        gone,
        home,
        name,
        by,
        waits,
    };
    let now = change(&elo, |road| road.ends(leaving))?;
    without_the_key(&elo).await?;
    Ok(now)
}

#[tauri::command]
pub async fn home_settles(
    elo: State<'_, Elo>,
    moves: State<'_, Moves>,
) -> Result<HomeView, String> {
    let _turn = loop {
        if let Some(turn) = moves.try_start() {
            break turn;
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
    };
    let now = change(&elo, HomeRoad::finish)?;
    without_the_key(&elo).await?;
    Ok(now)
}

#[tauri::command]
pub fn home_joined(elo: State<'_, Elo>, machines: Vec<String>) -> Result<HomeView, String> {
    change(&elo, |road| road.joined(&machines))
}

#[tauri::command]
pub async fn home_reopen(elo: State<'_, Elo>) -> Result<HomeView, String> {
    without_the_key(&elo).await?;
    change(&elo, HomeRoad::reopen)
}

#[tauri::command]
pub fn home_stop_telling(elo: State<'_, Elo>) -> Result<HomeView, String> {
    change(&elo, HomeRoad::stop_telling)
}

#[tauri::command]
pub fn home_is_busy(moves: State<'_, Moves>) -> bool {
    moves.busy()
}
