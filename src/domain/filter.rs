use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::domain::pr::{PullRequestSummary, RepoId, RepoSummary};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PrScope {
    #[default]
    Author,
    Involved,
    ReviewRequested,
    Assigned,
}

impl PrScope {
    pub const ALL: &'static [Self] = &[
        Self::Author,
        Self::Involved,
        Self::ReviewRequested,
        Self::Assigned,
    ];

    pub fn qualifier(self) -> &'static str {
        match self {
            Self::Author => "author",
            Self::Involved => "involves",
            Self::ReviewRequested => "review-requested",
            Self::Assigned => "assignee",
        }
    }
}

impl fmt::Display for PrScope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Author => "Author",
            Self::Involved => "Involved",
            Self::ReviewRequested => "Review Requested",
            Self::Assigned => "Assigned",
        };
        f.write_str(label)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum StateFilter {
    #[default]
    Open,
    Closed,
    Merged,
    All,
}

impl StateFilter {
    pub const ALL: &'static [Self] = &[Self::Open, Self::Closed, Self::Merged, Self::All];

    pub fn qualifier(self) -> Option<&'static str> {
        match self {
            Self::Open => Some("is:open"),
            Self::Closed => Some("is:closed"),
            Self::Merged => Some("is:merged"),
            Self::All => None,
        }
    }
}

impl fmt::Display for StateFilter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Open => "Open",
            Self::Closed => "Closed",
            Self::Merged => "Merged",
            Self::All => "All",
        };
        f.write_str(label)
    }
}

pub fn build_search_query(username: &str, scope: PrScope, state: StateFilter) -> String {
    let trimmed = username.trim().trim_start_matches('@');
    let mut parts = vec![
        "is:pr".to_string(),
        format!("{}:{trimmed}", scope.qualifier()),
    ];
    if let Some(state_qual) = state.qualifier() {
        parts.push(state_qual.to_string());
    }
    parts.push("sort:updated-desc".to_string());
    parts.join(" ")
}

/// Parse a user-entered repository identifier or URL into `owner/repo`.
/// Accepts `owner/repo`, `https://github.com/owner/repo`, or `https://host/owner/repo/pulls`.
pub fn normalize_repo_input(raw: &str) -> Result<RepoId, String> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err("Enter a repository in owner/repo format.".to_string());
    }

    let candidate = if let Some(rest) = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
    {
        // Strip scheme + host -> take first two path segments
        let path = rest
            .split_once('/')
            .map(|(_, p)| p)
            .ok_or_else(|| "URL must include owner/repo path.".to_string())?;
        let mut segs = path.split('/').filter(|s| !s.is_empty());
        let owner = segs
            .next()
            .ok_or_else(|| "URL must include owner/repo path.".to_string())?;
        let repo = segs
            .next()
            .ok_or_else(|| "URL must include owner/repo path.".to_string())?;
        format!("{owner}/{repo}")
    } else {
        trimmed.trim_start_matches('/').to_string()
    };

    let clean = candidate.strip_suffix(".git").unwrap_or(&candidate);
    let Some((owner, repo)) = clean.split_once('/') else {
        return Err("Repository must be in owner/repo format (e.g. acme/backend).".to_string());
    };

    let valid_part = |s: &str| {
        !s.is_empty()
            && !s.contains('/')
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };

    if !valid_part(owner) || !valid_part(repo) {
        return Err(format!(
            "Invalid repository name '{clean}'. Expected owner/repo."
        ));
    }

    Ok(RepoId::new(format!("{owner}/{repo}")))
}

/// Build one or more GitHub search queries for open PRs across watched repositories.
/// Batches repos to stay well within GitHub's search query length limits.
pub fn build_watched_repos_queries(repos: &[RepoId]) -> Vec<String> {
    const MAX_QUERY_LEN: usize = 210;
    const PREFIX: &str = "is:pr is:open";
    const SUFFIX: &str = "sort:created-desc";

    if repos.is_empty() {
        return Vec::new();
    }

    let mut queries = Vec::new();
    let mut current: Vec<String> = Vec::new();
    let mut current_len = PREFIX.len() + 1 + SUFFIX.len();

    for repo in repos {
        let term = format!("repo:{}", repo.as_str());
        if !current.is_empty() && current_len + 1 + term.len() > MAX_QUERY_LEN {
            queries.push(format!("{PREFIX} {} {SUFFIX}", current.join(" ")));
            current.clear();
            current_len = PREFIX.len() + 1 + SUFFIX.len();
        }
        current_len += 1 + term.len();
        current.push(term);
    }

    if !current.is_empty() {
        queries.push(format!("{PREFIX} {} {SUFFIX}", current.join(" ")));
    }

    queries
}

/// Group PRs by repository, sorted by PR count descending then repo name ascending.
pub fn group_by_repo(prs: &[PullRequestSummary]) -> Vec<RepoSummary> {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for pr in prs {
        *counts.entry(pr.repo.as_str()).or_insert(0) += 1;
    }

    let mut repos: Vec<RepoSummary> = counts
        .into_iter()
        .map(|(repo, count)| RepoSummary {
            repo: RepoId::new(repo),
            count,
        })
        .collect();

    repos.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.repo.cmp(&b.repo)));
    repos
}

/// Compute a fuzzy match score for `query` against `candidate` (case-insensitive subsequence).
/// Higher scores indicate stronger matches; returns `None` if `query` is not a subsequence.
pub fn fuzzy_match_score(query: &str, candidate: &str) -> Option<i32> {
    let q_chars: Vec<char> = query
        .trim()
        .to_lowercase()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    if q_chars.is_empty() {
        return Some(0);
    }

    let cand_lower = candidate.to_lowercase();
    let c_chars: Vec<char> = cand_lower.chars().collect();
    let q_str: String = q_chars.iter().collect();

    // Find best subsequence match greedily with boundary preference
    let mut score: i32 = 0;
    let mut qi = 0;
    let mut last_match: Option<usize> = None;
    let slash_pos = c_chars.iter().position(|&c| c == '/');

    for (ci, &ch) in c_chars.iter().enumerate() {
        if qi < q_chars.len() && ch == q_chars[qi] {
            score += 10;
            if ci == 0 {
                score += 24;
            } else if slash_pos.is_some_and(|sp| ci == sp + 1) {
                // Start of repo name right after `owner/`
                score += 36;
            } else if matches!(c_chars[ci - 1], '/' | '-' | '_' | '.') {
                score += 18;
            }

            if let Some(prev) = last_match {
                if ci == prev + 1 {
                    score += 16;
                } else {
                    let gap = (ci - prev - 1) as i32;
                    score -= gap.min(12) * 2;
                }
            }

            last_match = Some(ci);
            qi += 1;
        }
    }

    if qi != q_chars.len() {
        return None;
    }

    // Bonus for contiguous substring matches, especially on the repo name portion
    let repo_part = cand_lower
        .split_once('/')
        .map(|(_, r)| r)
        .unwrap_or(&cand_lower);

    if repo_part == q_str || cand_lower == q_str {
        score += 500;
    } else if repo_part.starts_with(&q_str) {
        score += 220;
    } else if repo_part.contains(&q_str) {
        score += 140;
    } else if cand_lower.contains(&q_str) {
        score += 75;
    }

    score -= (c_chars.len() as i32) / 4;
    Some(score)
}

/// Filter and rank candidate repositories using fuzzy matching.
pub fn fuzzy_filter_repo_ids<'a>(
    candidates: &'a [RepoId],
    query: &str,
    limit: usize,
) -> Vec<&'a RepoId> {
    if query.trim().is_empty() {
        return candidates.iter().take(limit).collect();
    }

    let mut scored: Vec<(i32, &'a RepoId)> = candidates
        .iter()
        .filter_map(|repo| fuzzy_match_score(query, repo.as_str()).map(|s| (s, repo)))
        .collect();

    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(b.1)));
    scored.into_iter().take(limit).map(|(_, r)| r).collect()
}

/// Filter repository sidebar entries using fuzzy matching.
pub fn filter_repos<'a>(repos: &'a [RepoSummary], repo_search: &str) -> Vec<&'a RepoSummary> {
    if repo_search.trim().is_empty() {
        return repos.iter().collect();
    }
    let mut scored: Vec<(i32, &'a RepoSummary)> = repos
        .iter()
        .filter_map(|entry| fuzzy_match_score(repo_search, entry.repo.as_str()).map(|s| (s, entry)))
        .collect();
    scored.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| b.1.count.cmp(&a.1.count))
            .then_with(|| a.1.repo.cmp(&b.1.repo))
    });
    scored.into_iter().map(|(_, entry)| entry).collect()
}

/// Filter PRs in-memory by selected repository and free-text search query.
pub fn filter_prs<'a>(
    prs: &'a [PullRequestSummary],
    selected_repo: Option<&RepoId>,
    search_query: &str,
) -> Vec<&'a PullRequestSummary> {
    let needle = search_query.trim().to_lowercase();
    let num_needle = needle.strip_prefix('#').unwrap_or(&needle);
    let author_needle = needle.strip_prefix('@').unwrap_or(&needle);

    prs.iter()
        .filter(|pr| {
            if let Some(repo) = selected_repo
                && !pr.repo.as_str().eq_ignore_ascii_case(repo.as_str())
            {
                return false;
            }
            if needle.is_empty() {
                return true;
            }
            pr.title.to_lowercase().contains(&needle)
                || pr.repo.as_str().to_lowercase().contains(&needle)
                || (!num_needle.is_empty() && pr.number.to_string().contains(num_needle))
                || (!author_needle.is_empty() && pr.author.to_lowercase().contains(author_needle))
                || pr.head_ref.to_lowercase().contains(&needle)
                || pr.base_ref.to_lowercase().contains(&needle)
                || pr
                    .labels
                    .iter()
                    .any(|label| label.name.to_lowercase().contains(&needle))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::*;
    use crate::domain::pr::{Label, PrKey, PrState};

    fn sample_pr(repo: &str, number: u64, title: &str, labels: &[&str]) -> PullRequestSummary {
        let repo_id = RepoId::new(repo);
        let key = PrKey::from_repo_id(&repo_id, number).unwrap();
        PullRequestSummary {
            id: format!("{repo}#{number}"),
            key,
            repo: repo_id,
            number,
            title: title.to_string(),
            url: format!("https://github.com/{repo}/pull/{number}"),
            state: PrState::Open,
            is_draft: false,
            author: "selton".to_string(),
            head_ref: "feat/demo".to_string(),
            base_ref: "main".to_string(),
            additions: 10,
            deletions: 2,
            changed_files: 1,
            review_decision: None,
            check_state: None,
            labels: labels
                .iter()
                .map(|name| Label {
                    name: (*name).to_string(),
                    color: "0e8a16".to_string(),
                })
                .collect(),
            created_at: Utc::now(),
            updated_at: Utc::now(),
        }
    }

    #[test]
    fn builds_github_search_query_correctly() {
        assert_eq!(
            build_search_query("@octocat", PrScope::Author, StateFilter::Open),
            "is:pr author:octocat is:open sort:updated-desc"
        );
        assert_eq!(
            build_search_query("octocat", PrScope::ReviewRequested, StateFilter::All),
            "is:pr review-requested:octocat sort:updated-desc"
        );
    }

    #[test]
    fn groups_by_repo_count_desc_then_name_asc() {
        let prs = vec![
            sample_pr("acme/web", 1, "UI fix", &[]),
            sample_pr("acme/api", 2, "Rate limit", &[]),
            sample_pr("acme/api", 3, "GraphQL", &[]),
            sample_pr("acme/cli", 4, "Init", &[]),
        ];

        let grouped = group_by_repo(&prs);
        assert_eq!(
            grouped,
            vec![
                RepoSummary {
                    repo: RepoId::new("acme/api"),
                    count: 2
                },
                RepoSummary {
                    repo: RepoId::new("acme/cli"),
                    count: 1
                },
                RepoSummary {
                    repo: RepoId::new("acme/web"),
                    count: 1
                },
            ]
        );
    }

    #[test]
    fn filters_by_repo_and_search_text() {
        let prs = vec![
            sample_pr("acme/api", 101, "Fix retry logic", &["bug"]),
            sample_pr("acme/api", 102, "Add dark mode", &["ui"]),
            sample_pr("acme/web", 205, "Fix retry button", &[]),
        ];

        let api = RepoId::new("acme/api");
        let filtered = filter_prs(&prs, Some(&api), "retry");
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].number, 101);

        let by_label = filter_prs(&prs, None, "bug");
        assert_eq!(by_label.len(), 1);
        assert_eq!(by_label[0].number, 101);

        let by_number = filter_prs(&prs, None, "205");
        assert_eq!(by_number.len(), 1);
        assert_eq!(by_number[0].repo.as_str(), "acme/web");

        let by_hash_number = filter_prs(&prs, None, "#205");
        assert_eq!(by_hash_number.len(), 1);
        assert_eq!(by_hash_number[0].number, 205);

        let by_author = filter_prs(&prs, None, "@selton");
        assert_eq!(by_author.len(), 3);

        let by_base = filter_prs(&prs, None, "main");
        assert_eq!(by_base.len(), 3);
    }

    #[test]
    fn normalizes_repo_input_from_slug_or_url() {
        assert_eq!(
            normalize_repo_input("acme/backend").unwrap(),
            RepoId::new("acme/backend")
        );
        assert_eq!(
            normalize_repo_input("https://github.com/acme/backend/pulls").unwrap(),
            RepoId::new("acme/backend")
        );
        assert_eq!(
            normalize_repo_input("https://github.acme.internal/acme/backend.git/").unwrap(),
            RepoId::new("acme/backend")
        );
        assert!(normalize_repo_input("just-a-repo").is_err());
        assert!(normalize_repo_input("acme/bad repo").is_err());
    }

    #[test]
    fn builds_batched_watched_repo_queries() {
        let repos = vec![RepoId::new("acme/api"), RepoId::new("acme/web")];
        assert_eq!(
            build_watched_repos_queries(&repos),
            vec!["is:pr is:open repo:acme/api repo:acme/web sort:created-desc"]
        );

        // Many long repo names should split cleanly across multiple queries
        let many: Vec<RepoId> = (0..12)
            .map(|i| RepoId::new(format!("organization-name/service-repository-{i:02}")))
            .collect();
        let batched = build_watched_repos_queries(&many);
        assert!(batched.len() >= 2);
        assert!(batched.iter().all(|q| q.starts_with("is:pr is:open ")));
    }

    #[test]
    fn fuzzy_matches_and_ranks_repositories() {
        let candidates = vec![
            RepoId::new("acme/frontend-web"),
            RepoId::new("acme/backend-api"),
            RepoId::new("selton/ggui"),
            RepoId::new("other/api-gateway"),
        ];

        // Subsequence across owner/repo
        let hits = fuzzy_filter_repo_ids(&candidates, "acbk", 5);
        assert_eq!(hits, vec![&RepoId::new("acme/backend-api")]);

        // Repo-name prefix match outranks mid-string match
        let api_hits = fuzzy_filter_repo_ids(&candidates, "api", 5);
        assert_eq!(api_hits[0], &RepoId::new("other/api-gateway"));
        assert!(api_hits.contains(&&RepoId::new("acme/backend-api")));

        // Exact repo match
        let ggui_hits = fuzzy_filter_repo_ids(&candidates, "ggui", 5);
        assert_eq!(ggui_hits, vec![&RepoId::new("selton/ggui")]);

        // Non-matching returns empty
        assert!(fuzzy_filter_repo_ids(&candidates, "zzzz", 5).is_empty());
    }
}
