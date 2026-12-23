pub mod auth;
pub mod dto;
pub mod graphql;
pub mod queries;
pub mod server;

use chrono::{DateTime, Utc};
use thiserror::Error;

use crate::domain::pr::PullRequestSummary;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RateLimitInfo {
    pub limit: u32,
    pub cost: u32,
    pub remaining: u32,
    pub reset_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrListPage {
    pub total_count: usize,
    pub prs: Vec<PullRequestSummary>,
    pub has_next_page: bool,
    pub end_cursor: Option<String>,
    pub rate_limit: Option<RateLimitInfo>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchedPrsPage {
    pub prs: Vec<PullRequestSummary>,
    pub rate_limit: Option<RateLimitInfo>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthSource {
    Env,
    GhCli,
    Keychain,
    Session,
}

impl AuthSource {
    pub fn label(self) -> &'static str {
        match self {
            Self::Env => "env",
            Self::GhCli => "gh CLI",
            Self::Keychain => "keychain",
            Self::Session => "token",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedAuth {
    pub token: String,
    pub source: AuthSource,
}

#[derive(Debug, Error, Clone)]
pub enum ApiError {
    #[error("GitHub token is missing or invalid (401 Unauthorized).")]
    Unauthorized,

    #[error("GitHub API rate limit exceeded. {0}")]
    RateLimited(String),

    #[error("GitHub access forbidden (403): {0}")]
    Forbidden(String),

    #[error("GitHub GraphQL error: {0}")]
    GraphQl(String),

    #[error("Pull request not found or inaccessible.")]
    NotFound,

    #[error("HTTP error ({status}): {message}")]
    Http { status: u16, message: String },

    #[error("Network request failed: {0}")]
    Network(String),

    #[error("Failed to decode GitHub response: {0}")]
    Decode(String),
}
