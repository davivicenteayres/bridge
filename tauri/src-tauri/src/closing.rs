use std::sync::Arc;

use bridge_core::instance::ClosingNotice;
use bridge_core::log::{AppLog, Area, Level};

pub struct Closing {
    log: Arc<AppLog>,
    notice: ClosingNotice,
}

impl Closing {
    pub const fn new(log: Arc<AppLog>, notice: ClosingNotice) -> Self {
        Self { log, notice }
    }

    pub fn begin(&self, reason: &str, level: Level) {
        let trouble = self.notice.tell();
        if self.log.closing(reason, level)
            && let Some(why) = trouble
        {
            self.log.log().write(Level::Error, Area::App, &why);
        }
    }

    pub fn end(&self) {
        self.log.closed();
    }
}
