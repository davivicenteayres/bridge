use std::sync::Arc;

use bridge_core::demo::{DemoAnswered, DemoMac, wants_no_channels};
use bridge_core::elo::EloLink;
use bridge_core::mac_view::{MacLink, MacView, mac_source};
use tauri::State;

pub fn link(demo: bool, stuck: bool, answered: DemoAnswered, elo: Arc<EloLink>) -> Arc<MacLink> {
    Arc::new(MacLink::new(mac_source(
        demo.then(|| DemoMac {
            stuck,
            no_channels: wants_no_channels(std::env::args()),
            answered,
        }),
        elo,
    )))
}

#[tauri::command]
pub fn mac_view(link: State<'_, Arc<MacLink>>) -> MacView {
    link.view()
}

#[tauri::command]
pub async fn look_at_mac(link: State<'_, Arc<MacLink>>) -> Result<MacView, String> {
    Ok(link.look_now().await)
}
