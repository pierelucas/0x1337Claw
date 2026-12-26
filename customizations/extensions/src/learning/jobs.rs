//! Learning job types and state machine.

use serde::{Deserialize, Serialize};

/// Kind of learning job.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobKind {
    /// Deterministic indexing, no LLM.
    Light,
    /// Free-time micro-job with optional utility model.
    Rem,
    /// Nightly deep consolidation.
    Deep,
    /// Post-turn evidence emission.
    PostTurn,
}

impl JobKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Rem => "rem",
            Self::Deep => "deep",
            Self::PostTurn => "post_turn",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "light" => Some(Self::Light),
            "rem" => Some(Self::Rem),
            "deep" => Some(Self::Deep),
            "post_turn" => Some(Self::PostTurn),
            _ => None,
        }
    }
}

/// State of a learning job.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobState {
    Pending,
    Running,
    Deferred,
    Succeeded,
    Failed,
    Cancelled,
}

impl JobState {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Running => "running",
            Self::Deferred => "deferred",
            Self::Succeeded => "succeeded",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "pending" => Some(Self::Pending),
            "running" => Some(Self::Running),
            "deferred" => Some(Self::Deferred),
            "succeeded" => Some(Self::Succeeded),
            "failed" => Some(Self::Failed),
            "cancelled" => Some(Self::Cancelled),
            _ => None,
        }
    }

    /// Whether this is a terminal state.
    pub fn is_terminal(&self) -> bool {
        matches!(self, Self::Succeeded | Self::Failed | Self::Cancelled)
    }
}

/// A learning job record.
#[derive(Debug, Clone)]
pub struct LearningJob {
    pub id: i64,
    pub kind: JobKind,
    pub scope: String,
    pub evidence_hash: String,
    pub state: JobState,
    pub priority: i32,
    pub attempts: u32,
    pub not_before: Option<String>,
    pub lease_owner: Option<String>,
    pub lease_until: Option<String>,
    pub cursor: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub error_code: Option<String>,
}
