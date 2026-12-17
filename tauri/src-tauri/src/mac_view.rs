use std::sync::Arc;

use bridge_core::demo::DemoMac;
use bridge_core::mac_view::{MacLink, MacSource, MacView, NoElo};
use tauri::State;

pub fn link(demo: bool) -> Arc<MacLink> {
    let source: Arc<dyn MacSource> = if demo {
        Arc::new(DemoMac)
    } else {
        Arc::new(NoElo)
    };
    Arc::new(MacLink::new(source))
}

#[tauri::command]
pub fn mac_view(link: State<'_, Arc<MacLink>>) -> MacView {
    link.view()
}

#[tauri::command]
pub async fn look_at_mac(link: State<'_, Arc<MacLink>>) -> Result<MacView, String> {
    Ok(link.look_now().await)
}
