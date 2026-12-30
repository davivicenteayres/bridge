use std::future::Future;
use std::pin::Pin;

use tokio::time::Instant;

use super::message::Message;
use crate::log::Level;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApprovalAsk {
    pub action: &'static str,
    pub agents: usize,
    pub what: String,
    pub summary: Vec<String>,
    pub confirms: Vec<String>,
    pub message: Option<Message>,
    pub text: String,
    pub deadline: Instant,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApprovalAnswer {
    Signed { key: String, signature: Vec<u8> },
    Refused,
    Failed(String),
}

pub type ApproverFuture<'a> = Pin<Box<dyn Future<Output = ApprovalAnswer> + Send + 'a>>;

pub trait Approver: Send + Sync {
    fn approve(&self, ask: ApprovalAsk) -> ApproverFuture<'_>;
    fn note(&self, level: Level, line: &str);
}
