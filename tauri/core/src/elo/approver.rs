use std::future::Future;
use std::pin::Pin;

use tokio::time::Instant;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApprovalAsk {
    pub action: &'static str,
    pub what: String,
    pub summary: Vec<String>,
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
}
