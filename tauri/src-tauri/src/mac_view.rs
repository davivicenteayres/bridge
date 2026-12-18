use std::sync::Arc;

use bridge_core::elo::EloLink;
use bridge_core::mac_view::{MacLink, MacView, mac_source};
use tauri::State;

pub fn link(demo: bool, elo: Arc<EloLink>) -> Arc<MacLink> {
    Arc::new(MacLink::new(mac_source(demo, elo)))
}

#[tauri::command]
pub fn mac_view(link: State<'_, Arc<MacLink>>) -> MacView {
    link.view()
}
