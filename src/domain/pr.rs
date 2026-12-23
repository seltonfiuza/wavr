use std::fmt;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RepoId(pub String);

impl RepoId {
    pub fn new(name_with_owner: impl Into<String>) -> Self {
        Self(name_with_owner.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn split_owner_repo(&self) -> Option<(&str, &str)> {
        self.0.split_once('/')
    }
}

impl fmt::Display for RepoId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PrKey {
    pub owner: String,
    pub repo: String,
    pub number: u64,
}

impl PrKey {
    pub fn from_repo_id(repo_id: &RepoId, number: u64) -> Option<Self> {
        let (owner, repo) = repo_id.split_owner_repo()?;
        Some(Self {
            owner: owner.to_string(),
            repo: repo.to_string(),
            number,
        })
    }
}

impl fmt::Display for PrKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}#{}", self.owner, self.repo, self.number)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrState {
    Open,
    Closed,
    Merged,
}

impl PrState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Open => "Open",
            Self::Closed => "Closed",
            Self::Merged => "Merged",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewDecision {
    Approved,
    ChangesRequested,
    ReviewRequired,
}

impl ReviewDecision {
    pub fn label(self) -> &'static str {
        match self {
            Self::Approved => "Approved",
            Self::ChangesRequested => "Changes Requested",
            Self::ReviewRequired => "Review Required",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckState {
    Success,
    Pending,
    Failure,
    Error,
    Expected,
}

impl CheckState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Success => "Passing",
            Self::Pending => "Pending",
            Self::Failure => "Failing",
            Self::Error => "Error",
            Self::Expected => "Expected",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeableState {
    Mergeable,
    Conflicting,
    Unknown,
}

impl MergeableState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Mergeable => "Mergeable",
            Self::Conflicting => "Conflicts",
            Self::Unknown => "Checking",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MergeMethod {
    #[default]
    Squash,
    Merge,
    Rebase,
}

impl MergeMethod {
    pub const ALL: &'static [Self] = &[Self::Squash, Self::Merge, Self::Rebase];

    pub fn graphql_value(self) -> &'static str {
        match self {
            Self::Squash => "SQUASH",
            Self::Merge => "MERGE",
            Self::Rebase => "REBASE",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Squash => "Squash",
            Self::Merge => "Merge",
            Self::Rebase => "Rebase",
        }
    }
}

impl fmt::Display for MergeMethod {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrAction {
    Approve,
    Merge(MergeMethod),
    Close,
    Reopen,
    MarkReady,
    ConvertToDraft,
}

impl PrAction {
    pub fn in_flight_label(self) -> &'static str {
        match self {
            Self::Approve => "Approving...",
            Self::Merge(_) => "Merging...",
            Self::Close => "Closing...",
            Self::Reopen => "Reopening...",
            Self::MarkReady => "Marking ready...",
            Self::ConvertToDraft => "Converting to draft...",
        }
    }

    pub fn success_message(self, key: &PrKey) -> String {
        match self {
            Self::Approve => format!("Approved {key}"),
            Self::Merge(method) => format!("Merged {key} ({})", method.label()),
            Self::Close => format!("Closed {key}"),
            Self::Reopen => format!("Reopened {key}"),
            Self::MarkReady => format!("Marked {key} ready for review"),
            Self::ConvertToDraft => format!("Converted {key} to draft"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    pub name: String,
    pub color: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PullRequestSummary {
    pub id: String,
    pub key: PrKey,
    pub repo: RepoId,
    pub number: u64,
    pub title: String,
    pub url: String,
    pub state: PrState,
    pub is_draft: bool,
    pub author: String,
    pub head_ref: String,
    pub base_ref: String,
    pub additions: u64,
    pub deletions: u64,
    pub changed_files: u64,
    pub review_decision: Option<ReviewDecision>,
    pub check_state: Option<CheckState>,
    pub labels: Vec<Label>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckItem {
    pub name: String,
    pub status: String,
    pub conclusion: Option<String>,
    pub url: Option<String>,
}

impl CheckItem {
    pub fn is_passing(&self) -> bool {
        matches!(
            self.conclusion.as_deref(),
            Some("SUCCESS" | "NEUTRAL" | "SKIPPED")
        ) || self.status.eq_ignore_ascii_case("SUCCESS")
    }

    pub fn is_failing(&self) -> bool {
        matches!(
            self.conclusion.as_deref(),
            Some("FAILURE" | "TIMED_OUT" | "CANCELLED" | "ACTION_REQUIRED" | "STARTUP_FAILURE")
        ) || matches!(self.status.as_str(), "FAILURE" | "ERROR")
    }

    pub fn sort_priority(&self) -> u8 {
        if self.is_failing() {
            0
        } else if !self.is_passing() {
            1
        } else {
            2
        }
    }

    pub fn display_state(&self) -> String {
        let raw = match &self.conclusion {
            Some(conclusion) if !conclusion.is_empty() => conclusion.as_str(),
            _ => self.status.as_str(),
        };
        match raw.to_ascii_uppercase().as_str() {
            "SUCCESS" => "Passed".to_string(),
            "FAILURE" => "Failed".to_string(),
            "ERROR" => "Error".to_string(),
            "PENDING" => "Pending".to_string(),
            "EXPECTED" => "Expected".to_string(),
            "QUEUED" => "Queued".to_string(),
            "IN_PROGRESS" => "In Progress".to_string(),
            "NEUTRAL" => "Neutral".to_string(),
            "SKIPPED" => "Skipped".to_string(),
            "CANCELLED" => "Cancelled".to_string(),
            "TIMED_OUT" => "Timed Out".to_string(),
            "ACTION_REQUIRED" => "Action Required".to_string(),
            "STARTUP_FAILURE" => "Startup Failure".to_string(),
            "STALE" => "Stale".to_string(),
            other => other.replace('_', " ").to_lowercase(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedFile {
    pub path: String,
    pub previous_path: Option<String>,
    pub additions: u64,
    pub deletions: u64,
    pub change_type: String,
    pub patch: Option<String>,
    pub blob_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrComment {
    pub author: String,
    pub body: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrReview {
    pub author: String,
    pub state: String,
    pub body: String,
    pub submitted_at: Option<DateTime<Utc>>,
}

impl PrReview {
    pub fn state_label(&self) -> &str {
        match self.state.as_str() {
            "APPROVED" => "Approved",
            "CHANGES_REQUESTED" => "Changes Requested",
            "COMMENTED" => "Commented",
            "DISMISSED" => "Dismissed",
            "PENDING" => "Pending",
            other => other,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PullRequestDetail {
    pub summary: PullRequestSummary,
    pub body: String,
    pub mergeable: MergeableState,
    pub reviews: Vec<PrReview>,
    pub comments: Vec<PrComment>,
    pub files: Vec<ChangedFile>,
    pub patches_error: Option<String>,
    pub checks: Vec<CheckItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoSummary {
    pub repo: RepoId,
    pub count: usize,
}

pub fn format_relative_time(timestamp: DateTime<Utc>, now: DateTime<Utc>) -> String {
    let delta = now.signed_duration_since(timestamp);
    let secs = delta.num_seconds();
    if secs < 0 {
        return "just now".to_string();
    }
    if secs < 60 {
        return format!("{secs}s ago");
    }
    let mins = secs / 60;
    if mins < 60 {
        return format!("{mins}m ago");
    }
    let hours = mins / 60;
    if hours < 24 {
        return format!("{hours}h ago");
    }
    let days = hours / 24;
    if days < 30 {
        return format!("{days}d ago");
    }
    let months = days / 30;
    if months < 12 {
        return format!("{months}mo ago");
    }
    format!("{}y ago", days / 365)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_check_states_and_sort_priority() {
        let failing = CheckItem {
            name: "build".to_string(),
            status: "COMPLETED".to_string(),
            conclusion: Some("TIMED_OUT".to_string()),
            url: None,
        };
        let pending = CheckItem {
            name: "lint".to_string(),
            status: "IN_PROGRESS".to_string(),
            conclusion: None,
            url: None,
        };
        let passing = CheckItem {
            name: "test".to_string(),
            status: "COMPLETED".to_string(),
            conclusion: Some("SUCCESS".to_string()),
            url: None,
        };

        assert_eq!(failing.display_state(), "Timed Out");
        assert_eq!(pending.display_state(), "In Progress");
        assert_eq!(passing.display_state(), "Passed");

        assert!(failing.sort_priority() < pending.sort_priority());
        assert!(pending.sort_priority() < passing.sort_priority());
    }

    #[test]
    fn formats_review_state_labels() {
        let review = PrReview {
            author: "alice".to_string(),
            state: "CHANGES_REQUESTED".to_string(),
            body: String::new(),
            submitted_at: None,
        };
        assert_eq!(review.state_label(), "Changes Requested");
    }
}
