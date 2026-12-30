use std::sync::Arc;

use bridge_core::demo::{DemoAnswered, DemoMac, wants_no_channels};
use bridge_core::elo::EloLink;
use bridge_core::mac_view::{MacLink, MacView, mac_source};
use tauri::State;

use crate::elo::Elo;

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
pub fn mac_view(link: State<'_, Arc<MacLink>>, elo: State<'_, Elo>) -> MacView {
    if elo.is_home_closed() {
        return MacView::home_closed();
    }
    link.view()
}

#[tauri::command]
pub async fn look_at_mac(
    link: State<'_, Arc<MacLink>>,
    elo: State<'_, Elo>,
) -> Result<MacView, String> {
    if elo.is_home_closed() {
        return Ok(MacView::home_closed());
    }
    Ok(link.look_now().await)
}
