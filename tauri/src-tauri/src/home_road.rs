use std::io;

use bridge_core::{ForgottenBy, HomeRoad, HomeView};
use tauri::State;

use crate::elo::{Elo, has_key, remove_key};
use crate::mac_moves::Moves;

fn view(elo: &Elo) -> HomeView {
    HomeView::of(elo.is_home_closed(), elo.road().and_then(HomeRoad::kept))
}

fn change<T: Default>(
    elo: &Elo,
    act: impl FnOnce(&HomeRoad) -> io::Result<T>,
) -> Result<T, String> {
    let done = elo.road().map_or_else(|| Ok(T::default()), act);
    elo.follow_road();
    done.map_err(|why| why.to_string())
}

#[tauri::command]
pub fn home_road(elo: State<'_, Elo>) -> HomeView {
    view(&elo)
}

#[tauri::command]
pub async fn home_ends(
    elo: State<'_, Elo>,
    gone: String,
    home: Option<String>,
    name: Option<String>,
    by: ForgottenBy,
) -> Result<HomeView, String> {
    let ended = change(&elo, |road| road.ends(&gone, home.as_deref(), name, by))?;
    if ended && by == ForgottenBy::Us && has_key().await {
        remove_key().await?;
    }
    Ok(view(&elo))
}

#[tauri::command]
pub fn home_joined(elo: State<'_, Elo>, machine: String) -> Result<HomeView, String> {
    change(&elo, |road| road.joined(&machine))?;
    Ok(view(&elo))
}

#[tauri::command]
pub fn home_reopen(elo: State<'_, Elo>) -> Result<HomeView, String> {
    change(&elo, HomeRoad::reopen)?;
    Ok(view(&elo))
}

#[tauri::command]
pub fn home_stop_telling(elo: State<'_, Elo>) -> Result<HomeView, String> {
    change(&elo, HomeRoad::stop_telling)?;
    Ok(view(&elo))
}

#[tauri::command]
pub fn home_is_busy(moves: State<'_, Moves>) -> bool {
    moves.busy()
}
