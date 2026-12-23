use chrono::{DateTime, Utc};
use serde::Deserialize;

use crate::domain::pr::{
    ChangedFile, CheckItem, CheckState, Label, MergeableState, PrComment, PrKey, PrReview, PrState,
    PullRequestDetail, PullRequestSummary, RepoId, ReviewDecision,
};
use crate::github::{PrListPage, RateLimitInfo};

#[derive(Debug, Deserialize)]
pub struct GraphQlResponse<T> {
    pub data: Option<T>,
    #[serde(default)]
    pub errors: Vec<GraphQlError>,
}

#[derive(Debug, Deserialize)]
pub struct GraphQlError {
    pub message: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RateLimitDto {
    pub limit: u32,
    pub cost: u32,
    pub remaining: u32,
    pub reset_at: Option<DateTime<Utc>>,
}

impl From<RateLimitDto> for RateLimitInfo {
    fn from(dto: RateLimitDto) -> Self {
        Self {
            limit: dto.limit,
            cost: dto.cost,
            remaining: dto.remaining,
            reset_at: dto.reset_at,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct ViewerData {
    pub viewer: ViewerDto,
}

#[derive(Debug, Deserialize)]
pub struct ViewerDto {
    pub login: String,
}

#[derive(Debug, Deserialize)]
pub struct ViewerReposData {
    pub viewer: ViewerReposDto,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewerReposDto {
    pub repositories: Option<NodesWrapper<RepositoryRefDto>>,
    pub repositories_contributed_to: Option<NodesWrapper<RepositoryRefDto>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchPrsData {
    pub rate_limit: Option<RateLimitDto>,
    pub search: SearchConnectionDto,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchConnectionDto {
    pub issue_count: usize,
    pub page_info: PageInfoDto,
    #[serde(default)]
    pub nodes: Vec<Option<SearchNodeDto>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageInfoDto {
    pub has_next_page: bool,
    pub end_cursor: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchNodeDto {
    #[serde(rename = "__typename")]
    pub typename: Option<String>,
    pub id: Option<String>,
    pub number: Option<u64>,
    pub title: Option<String>,
    pub url: Option<String>,
    pub state: Option<String>,
    #[serde(default)]
    pub is_draft: bool,
    pub created_at: Option<DateTime<Utc>>,
    pub updated_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub additions: u64,
    #[serde(default)]
    pub deletions: u64,
    #[serde(default)]
    pub changed_files: u64,
    pub review_decision: Option<String>,
    #[serde(default)]
    pub head_ref_name: String,
    #[serde(default)]
    pub base_ref_name: String,
    pub author: Option<ActorDto>,
    pub repository: Option<RepositoryRefDto>,
    pub labels: Option<NodesWrapper<LabelDto>>,
    pub commits: Option<NodesWrapper<CommitNodeDto>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrDetailData {
    pub rate_limit: Option<RateLimitDto>,
    pub repository: Option<RepoDetailWrapperDto>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoDetailWrapperDto {
    pub pull_request: Option<PullRequestDetailDto>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PullRequestDetailDto {
    pub id: String,
    pub number: u64,
    pub title: String,
    #[serde(default)]
    pub body: String,
    pub url: String,
    pub state: String,
    #[serde(default)]
    pub is_draft: bool,
    pub mergeable: Option<String>,
    #[serde(default)]
    pub head_ref_name: String,
    #[serde(default)]
    pub base_ref_name: String,
    #[serde(default)]
    pub additions: u64,
    #[serde(default)]
    pub deletions: u64,
    #[serde(default)]
    pub changed_files: u64,
    pub review_decision: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub author: Option<ActorDto>,
    pub repository: RepositoryRefDto,
    pub labels: Option<NodesWrapper<LabelDto>>,
    pub reviews: Option<NodesWrapper<ReviewDto>>,
    pub comments: Option<NodesWrapper<CommentDto>>,
    pub files: Option<NodesWrapper<ChangedFileDto>>,
    pub commits: Option<NodesWrapper<CommitDetailNodeDto>>,
}

#[derive(Debug, Deserialize)]
pub struct ActorDto {
    pub login: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepositoryRefDto {
    pub name_with_owner: String,
}

#[derive(Debug, Deserialize)]
#[serde(bound(deserialize = "T: Deserialize<'de>"))]
pub struct NodesWrapper<T> {
    #[serde(default = "Vec::new")]
    pub nodes: Vec<Option<T>>,
}

#[derive(Debug, Deserialize)]
pub struct LabelDto {
    pub name: String,
    pub color: String,
}

#[derive(Debug, Deserialize)]
pub struct CommitNodeDto {
    pub commit: CommitRollupOnlyDto,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitRollupOnlyDto {
    pub status_check_rollup: Option<StatusRollupStateDto>,
}

#[derive(Debug, Deserialize)]
pub struct StatusRollupStateDto {
    pub state: String,
}

#[derive(Debug, Deserialize)]
pub struct CommitDetailNodeDto {
    pub commit: CommitRollupDetailDto,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitRollupDetailDto {
    pub status_check_rollup: Option<StatusRollupDetailDto>,
}

#[derive(Debug, Deserialize)]
pub struct StatusRollupDetailDto {
    pub state: String,
    pub contexts: Option<NodesWrapper<StatusContextNodeDto>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusContextNodeDto {
    #[serde(rename = "__typename")]
    pub typename: Option<String>,
    // CheckRun fields
    pub name: Option<String>,
    pub status: Option<String>,
    pub conclusion: Option<String>,
    pub details_url: Option<String>,
    // StatusContext fields
    pub context: Option<String>,
    pub state: Option<String>,
    pub target_url: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewDto {
    pub author: Option<ActorDto>,
    pub state: String,
    #[serde(default)]
    pub body: String,
    pub submitted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommentDto {
    pub author: Option<ActorDto>,
    #[serde(default)]
    pub body: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangedFileDto {
    pub path: String,
    #[serde(default)]
    pub additions: u64,
    #[serde(default)]
    pub deletions: u64,
    #[serde(default)]
    pub change_type: String,
}

pub fn map_search_page(data: SearchPrsData, warnings: Vec<String>) -> PrListPage {
    let prs = data
        .search
        .nodes
        .into_iter()
        .flatten()
        .filter_map(map_search_node)
        .collect();

    PrListPage {
        total_count: data.search.issue_count,
        prs,
        has_next_page: data.search.page_info.has_next_page,
        end_cursor: data.search.page_info.end_cursor,
        rate_limit: data.rate_limit.map(Into::into),
        warnings,
    }
}

fn map_search_node(node: SearchNodeDto) -> Option<PullRequestSummary> {
    if let Some(typename) = node.typename.as_deref()
        && typename != "PullRequest"
    {
        return None;
    }

    let id = node.id?;
    let number = node.number?;
    let title = node.title?;
    let url = node.url?;
    let state = parse_pr_state(node.state.as_deref()?);
    let created_at = node.created_at?;
    let updated_at = node.updated_at?;
    let repo = RepoId::new(node.repository?.name_with_owner);
    let key = PrKey::from_repo_id(&repo, number)?;

    let check_state = node
        .commits
        .and_then(|c| c.nodes.into_iter().flatten().last())
        .and_then(|n| n.commit.status_check_rollup)
        .and_then(|r| parse_check_state(&r.state));

    let labels = map_labels(node.labels);

    Some(PullRequestSummary {
        id,
        key,
        repo,
        number,
        title,
        url,
        state,
        is_draft: node.is_draft,
        author: node
            .author
            .map(|a| a.login)
            .unwrap_or_else(|| "ghost".to_string()),
        head_ref: node.head_ref_name,
        base_ref: node.base_ref_name,
        additions: node.additions,
        deletions: node.deletions,
        changed_files: node.changed_files,
        review_decision: node
            .review_decision
            .as_deref()
            .and_then(parse_review_decision),
        check_state,
        labels,
        created_at,
        updated_at,
    })
}

pub fn map_pr_detail(dto: PullRequestDetailDto) -> Option<PullRequestDetail> {
    let repo = RepoId::new(dto.repository.name_with_owner);
    let key = PrKey::from_repo_id(&repo, dto.number)?;

    let rollup = dto
        .commits
        .and_then(|c| c.nodes.into_iter().flatten().last())
        .and_then(|n| n.commit.status_check_rollup);

    let check_state = rollup.as_ref().and_then(|r| parse_check_state(&r.state));

    let checks = rollup
        .and_then(|r| r.contexts)
        .map(|ctx| {
            ctx.nodes
                .into_iter()
                .flatten()
                .filter_map(map_check_item)
                .collect()
        })
        .unwrap_or_default();

    let summary = PullRequestSummary {
        id: dto.id,
        key,
        repo,
        number: dto.number,
        title: dto.title,
        url: dto.url,
        state: parse_pr_state(&dto.state),
        is_draft: dto.is_draft,
        author: dto
            .author
            .map(|a| a.login)
            .unwrap_or_else(|| "ghost".to_string()),
        head_ref: dto.head_ref_name,
        base_ref: dto.base_ref_name,
        additions: dto.additions,
        deletions: dto.deletions,
        changed_files: dto.changed_files,
        review_decision: dto
            .review_decision
            .as_deref()
            .and_then(parse_review_decision),
        check_state,
        labels: map_labels(dto.labels),
        created_at: dto.created_at,
        updated_at: dto.updated_at,
    };

    let reviews = dto
        .reviews
        .map(|w| {
            w.nodes
                .into_iter()
                .flatten()
                .map(|r| PrReview {
                    author: r
                        .author
                        .map(|a| a.login)
                        .unwrap_or_else(|| "ghost".to_string()),
                    state: r.state,
                    body: r.body,
                    submitted_at: r.submitted_at,
                })
                .collect()
        })
        .unwrap_or_default();

    let comments = dto
        .comments
        .map(|w| {
            w.nodes
                .into_iter()
                .flatten()
                .map(|c| PrComment {
                    author: c
                        .author
                        .map(|a| a.login)
                        .unwrap_or_else(|| "ghost".to_string()),
                    body: c.body,
                    created_at: c.created_at,
                })
                .collect()
        })
        .unwrap_or_default();

    let files = dto
        .files
        .map(|w| {
            w.nodes
                .into_iter()
                .flatten()
                .map(|f| ChangedFile {
                    path: f.path,
                    previous_path: None,
                    additions: f.additions,
                    deletions: f.deletions,
                    change_type: f.change_type,
                    patch: None,
                    blob_url: None,
                })
                .collect()
        })
        .unwrap_or_default();

    Some(PullRequestDetail {
        summary,
        body: dto.body,
        mergeable: parse_mergeable(dto.mergeable.as_deref()),
        reviews,
        comments,
        files,
        patches_error: None,
        checks,
    })
}

fn map_labels(wrapper: Option<NodesWrapper<LabelDto>>) -> Vec<Label> {
    wrapper
        .map(|w| {
            w.nodes
                .into_iter()
                .flatten()
                .map(|l| Label {
                    name: l.name,
                    color: l.color,
                })
                .collect()
        })
        .unwrap_or_default()
}

fn map_check_item(node: StatusContextNodeDto) -> Option<CheckItem> {
    match node.typename.as_deref() {
        Some("CheckRun") => Some(CheckItem {
            name: node.name?,
            status: node.status.unwrap_or_else(|| "UNKNOWN".to_string()),
            conclusion: node.conclusion,
            url: node.details_url,
        }),
        Some("StatusContext") => Some(CheckItem {
            name: node.context?,
            status: node.state.unwrap_or_else(|| "UNKNOWN".to_string()),
            conclusion: None,
            url: node.target_url,
        }),
        _ => None,
    }
}

fn parse_pr_state(raw: &str) -> PrState {
    match raw {
        "OPEN" => PrState::Open,
        "MERGED" => PrState::Merged,
        _ => PrState::Closed,
    }
}

fn parse_review_decision(raw: &str) -> Option<ReviewDecision> {
    match raw {
        "APPROVED" => Some(ReviewDecision::Approved),
        "CHANGES_REQUESTED" => Some(ReviewDecision::ChangesRequested),
        "REVIEW_REQUIRED" => Some(ReviewDecision::ReviewRequired),
        _ => None,
    }
}

fn parse_check_state(raw: &str) -> Option<CheckState> {
    match raw {
        "SUCCESS" => Some(CheckState::Success),
        "PENDING" => Some(CheckState::Pending),
        "FAILURE" => Some(CheckState::Failure),
        "ERROR" => Some(CheckState::Error),
        "EXPECTED" => Some(CheckState::Expected),
        _ => None,
    }
}

fn parse_mergeable(raw: Option<&str>) -> MergeableState {
    match raw {
        Some("MERGEABLE") => MergeableState::Mergeable,
        Some("CONFLICTING") => MergeableState::Conflicting,
        _ => MergeableState::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_search_prs_response_and_ignores_non_pr_nodes() {
        let json = r#"{
            "data": {
                "rateLimit": {
                    "limit": 5000,
                    "cost": 1,
                    "remaining": 4999,
                    "resetAt": "2026-12-23T01:00:00Z"
                },
                "search": {
                    "issueCount": 2,
                    "pageInfo": { "hasNextPage": false, "endCursor": "Y3Vyc29yOjI=" },
                    "nodes": [
                        {
                            "__typename": "PullRequest",
                            "id": "PR_123",
                            "number": 42,
                            "title": "Add GraphQL client",
                            "url": "https://github.com/acme/ggui/pull/42",
                            "state": "OPEN",
                            "isDraft": true,
                            "createdAt": "2026-12-20T10:00:00Z",
                            "updatedAt": "2026-12-22T12:00:00Z",
                            "additions": 120,
                            "deletions": 15,
                            "changedFiles": 4,
                            "reviewDecision": "APPROVED",
                            "headRefName": "feat/graphql",
                            "baseRefName": "main",
                            "author": { "login": "selton" },
                            "repository": { "nameWithOwner": "acme/ggui" },
                            "labels": { "nodes": [{ "name": "enhancement", "color": "a2eeef" }] },
                            "commits": {
                                "nodes": [{
                                    "commit": { "statusCheckRollup": { "state": "SUCCESS" } }
                                }]
                            }
                        },
                        {
                            "__typename": "Issue"
                        }
                    ]
                }
            }
        }"#;

        let parsed: GraphQlResponse<SearchPrsData> = serde_json::from_str(json).unwrap();
        let page = map_search_page(parsed.data.unwrap(), vec![]);

        assert_eq!(page.total_count, 2);
        assert_eq!(page.prs.len(), 1);
        let pr = &page.prs[0];
        assert_eq!(pr.repo.as_str(), "acme/ggui");
        assert_eq!(pr.number, 42);
        assert!(pr.is_draft);
        assert_eq!(pr.review_decision, Some(ReviewDecision::Approved));
        assert_eq!(pr.check_state, Some(CheckState::Success));
        assert_eq!(pr.labels.len(), 1);
        assert_eq!(page.rate_limit.unwrap().remaining, 4999);
    }

    #[test]
    fn decodes_pr_detail_with_checks_files_and_comments() {
        let json = r###"{
            "data": {
                "rateLimit": { "limit": 5000, "cost": 1, "remaining": 4998, "resetAt": "2026-12-23T01:00:00Z" },
                "repository": {
                    "pullRequest": {
                        "id": "PR_123",
                        "number": 42,
                        "title": "Add GraphQL client",
                        "body": "## Summary\n- Works great",
                        "url": "https://github.com/acme/ggui/pull/42",
                        "state": "OPEN",
                        "isDraft": false,
                        "mergeable": "MERGEABLE",
                        "headRefName": "feat/graphql",
                        "baseRefName": "main",
                        "additions": 120,
                        "deletions": 15,
                        "changedFiles": 2,
                        "reviewDecision": "REVIEW_REQUIRED",
                        "createdAt": "2026-12-20T10:00:00Z",
                        "updatedAt": "2026-12-22T12:00:00Z",
                        "author": null,
                        "repository": { "nameWithOwner": "acme/ggui" },
                        "labels": { "nodes": [] },
                        "reviews": {
                            "nodes": [{
                                "author": { "login": "alice" },
                                "state": "COMMENTED",
                                "body": "Looks promising",
                                "submittedAt": "2026-12-22T11:00:00Z"
                            }]
                        },
                        "comments": {
                            "nodes": [{
                                "author": { "login": "bob" },
                                "body": "Nice work!",
                                "createdAt": "2026-12-22T11:30:00Z"
                            }]
                        },
                        "files": {
                            "nodes": [{
                                "path": "src/github/graphql.rs",
                                "additions": 100,
                                "deletions": 0,
                                "changeType": "ADDED"
                            }]
                        },
                        "commits": {
                            "nodes": [{
                                "commit": {
                                    "statusCheckRollup": {
                                        "state": "FAILURE",
                                        "contexts": {
                                            "nodes": [
                                                {
                                                    "__typename": "CheckRun",
                                                    "name": "cargo test",
                                                    "status": "COMPLETED",
                                                    "conclusion": "SUCCESS",
                                                    "detailsUrl": "https://github.com/acme/ggui/runs/1"
                                                },
                                                {
                                                    "__typename": "StatusContext",
                                                    "context": "ci/lint",
                                                    "state": "FAILURE",
                                                    "targetUrl": "https://ci.example.com/1"
                                                }
                                            ]
                                        }
                                    }
                                }
                            }]
                        }
                    }
                }
            }
        }"###;

        let parsed: GraphQlResponse<PrDetailData> = serde_json::from_str(json).unwrap();
        let detail_dto = parsed
            .data
            .unwrap()
            .repository
            .unwrap()
            .pull_request
            .unwrap();
        let detail = map_pr_detail(detail_dto).unwrap();

        assert_eq!(detail.summary.author, "ghost");
        assert_eq!(detail.mergeable, MergeableState::Mergeable);
        assert_eq!(detail.reviews.len(), 1);
        assert_eq!(detail.comments.len(), 1);
        assert_eq!(detail.files.len(), 1);
        assert_eq!(detail.checks.len(), 2);
        assert!(detail.checks[0].is_passing());
        assert!(detail.checks[1].is_failing());
    }
}
