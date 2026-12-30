use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use bridge_core::instance::ClosingNotice;
use bridge_core::log::{AppLog, Area, Level};

pub struct Closing {
    log: Arc<AppLog>,
    notice: ClosingNotice,
    begun: AtomicBool,
}

impl Closing {
    pub const fn new(log: Arc<AppLog>, notice: ClosingNotice) -> Self {
        Self {
            log,
            notice,
            begun: AtomicBool::new(false),
        }
    }

    pub fn has_begun(&self) -> bool {
        self.begun.load(Ordering::SeqCst)
    }

    pub fn begin(&self, reason: &str, level: Level) {
        self.begun.store(true, Ordering::SeqCst);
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
