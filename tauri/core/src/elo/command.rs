use serde::{Deserialize, Deserializer, Serialize};
use sha2::{Digest, Sha256};

use super::message::Message;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NoArgs {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Start {
    pub preset: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<Message>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Park {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub now: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Session {
    pub session: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Said {
    pub session: String,
    pub message: Message,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Sessions {
    pub sessions: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Request {
    pub request: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Pair {
    pub key: String,
    #[serde(rename = "publicKey")]
    pub public_key: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "action", content = "args")]
pub enum Command {
    #[serde(rename = "mac.status")]
    MacStatus(NoArgs),
    #[serde(rename = "mac.sessions")]
    MacSessions(NoArgs),
    #[serde(rename = "mac.seats")]
    MacSeats(NoArgs),
    #[serde(rename = "mac.presets")]
    MacPresets(NoArgs),
    #[serde(rename = "mac.history")]
    MacHistory(NoArgs),
    #[serde(rename = "mac.settings")]
    MacSettings(NoArgs),
    #[serde(rename = "build.pending")]
    BuildPending(NoArgs),
    #[serde(rename = "mac.stuck")]
    MacStuck(NoArgs),
    #[serde(rename = "elo.challenge")]
    EloChallenge(Box<Command>),
    #[serde(rename = "elo.ping")]
    EloPing(NoArgs),
    #[serde(rename = "elo.computer")]
    EloComputer(OfComputer),
    #[serde(rename = "elo.pair")]
    EloPair(Pair),
    #[serde(rename = "session.start")]
    SessionStart(Start),
    #[serde(rename = "session.stop")]
    SessionStop(Session),
    #[serde(rename = "session.message")]
    SessionMessage(Said),
    #[serde(rename = "mac.park")]
    MacPark(Park),
    #[serde(rename = "mac.resume")]
    MacResume(NoArgs),
    #[serde(rename = "crossing.toWindows")]
    CrossingToWindows(Session),
    #[serde(rename = "crossing.toMac")]
    CrossingToMac(Session),
    #[serde(rename = "crossing.toWindowsBatch")]
    CrossingToWindowsBatch(Sessions),
    #[serde(rename = "build.approve")]
    BuildApprove(Request),
    #[serde(rename = "build.deny")]
    BuildDeny(Request),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OfComputer {
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "said"
    )]
    pub computer: Option<Option<String>>,
}

fn said<'de, D: Deserializer<'de>>(from: D) -> Result<Option<Option<String>>, D::Error> {
    Option::deserialize(from).map(Some)
}

impl OfComputer {
    pub fn checked(self) -> Option<Option<String>> {
        self.computer
            .map(|it| it.filter(|it| crate::mac_view::is_digest(it)))
    }
}

impl Command {
    pub fn action(&self) -> &'static str {
        match self {
            Self::MacStatus(_) => "mac.status",
            Self::MacSessions(_) => "mac.sessions",
            Self::MacSeats(_) => "mac.seats",
            Self::MacPresets(_) => "mac.presets",
            Self::MacHistory(_) => "mac.history",
            Self::MacSettings(_) => "mac.settings",
            Self::BuildPending(_) => "build.pending",
            Self::MacStuck(_) => "mac.stuck",
            Self::EloChallenge(_) => "elo.challenge",
            Self::EloPing(_) => "elo.ping",
            Self::EloComputer(_) => "elo.computer",
            Self::EloPair(_) => "elo.pair",
            Self::SessionStart(_) => "session.start",
            Self::SessionStop(_) => "session.stop",
            Self::SessionMessage(_) => "session.message",
            Self::MacPark(_) => "mac.park",
            Self::MacResume(_) => "mac.resume",
            Self::CrossingToWindows(_) => "crossing.toWindows",
            Self::CrossingToMac(_) => "crossing.toMac",
            Self::CrossingToWindowsBatch(_) => "crossing.toWindowsBatch",
            Self::BuildApprove(_) => "build.approve",
            Self::BuildDeny(_) => "build.deny",
        }
    }

    pub fn changes_the_mac(&self) -> bool {
        matches!(
            self,
            Self::SessionStart(_)
                | Self::SessionStop(_)
                | Self::SessionMessage(_)
                | Self::MacPark(_)
                | Self::MacResume(_)
                | Self::CrossingToWindows(_)
                | Self::CrossingToMac(_)
                | Self::CrossingToWindowsBatch(_)
                | Self::BuildApprove(_)
                | Self::BuildDeny(_)
        )
    }

    pub fn signed_args(&self) -> Vec<(String, String)> {
        let mut lines = match self {
            Self::SessionStart(start) => {
                let mut lines = vec![
                    ("preset".to_owned(), start.preset.clone()),
                    start.project.as_ref().map_or_else(
                        || ("folder".to_owned(), "default".to_owned()),
                        |project| ("project".to_owned(), project.clone()),
                    ),
                ];
                lines.push(start.message.as_ref().map_or_else(
                    || ("message".to_owned(), "none".to_owned()),
                    |message| ("message.sha256".to_owned(), sha256_hex(message.text())),
                ));
                if let Some(name) = &start.name {
                    lines.push(("name".to_owned(), name.clone()));
                }
                lines
            }
            Self::SessionStop(s) | Self::CrossingToWindows(s) | Self::CrossingToMac(s) => {
                vec![("session".to_owned(), s.session.clone())]
            }
            Self::SessionMessage(said) => vec![
                ("session".to_owned(), said.session.clone()),
                ("message.sha256".to_owned(), sha256_hex(said.message.text())),
            ],
            Self::BuildApprove(r) | Self::BuildDeny(r) => {
                vec![("request".to_owned(), r.request.clone())]
            }
            Self::MacPark(Park { now: Some(now) }) => vec![("now".to_owned(), now.to_string())],
            Self::CrossingToWindowsBatch(s) => {
                vec![("sessions".to_owned(), s.sessions.join(","))]
            }
            _ => Vec::new(),
        };
        lines.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
        lines
    }
}

pub fn sha256_hex(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
