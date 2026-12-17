use std::sync::Arc;

use bridge_core::demo::DemoMac;
use bridge_core::mac_view::{MacLink, MacSource, MacView, NoElo};
use tauri::State;

pub fn link(demo: bool, stuck: bool) -> Arc<MacLink> {
    let source: Arc<dyn MacSource> = if demo {
        Arc::new(DemoMac { stuck })
    } else {
        Arc::new(NoElo)
    };
    Arc::new(MacLink::new(source))
}

#[tauri::command]
pub fn mac_view(link: State<'_, Arc<MacLink>>) -> MacView {
    link.view()
}
