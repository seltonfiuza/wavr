use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;
use std::time::Duration;

use reqwest::header::{ACCEPT, AUTHORIZATION, HeaderMap, HeaderValue, USER_AGENT};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::domain::filter::build_watched_repos_queries;
use crate::domain::pr::{ChangedFile, PrAction, PrKey, PullRequestDetail, RepoId};
use crate::github::dto::{
    GraphQlResponse, PrDetailData, SearchPrsData, ViewerData, ViewerReposData, map_pr_detail,
    map_search_page,
};
use crate::github::queries::{
    APPROVE_PR_MUTATION, CLOSE_PR_MUTATION, CONVERT_PR_TO_DRAFT_MUTATION,
    FETCH_ACCESSIBLE_REPOS_QUERY, FETCH_PR_DETAIL_QUERY, FETCH_USER_PRS_QUERY,
    MARK_PR_READY_MUTATION, MERGE_PR_MUTATION, REOPEN_PR_MUTATION, VIEWER_LOGIN_QUERY,
};
use crate::github::server::GitHubServer;
use crate::github::{ApiError, PrListPage, RateLimitInfo, WatchedPrsPage};

const PAGE_SIZE: usize = 100;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

static SHARED_HTTP_CLIENT: OnceLock<Result<reqwest::Client, String>> = OnceLock::new();

fn shared_http_client() -> Result<reqwest::Client, ApiError> {
    SHARED_HTTP_CLIENT
        .get_or_init(|| {
            reqwest::Client::builder()
                .timeout(REQUEST_TIMEOUT)
                .connect_timeout(Duration::from_secs(10))
                .build()
                .map_err(|err| err.to_string())
        })
        .clone()
        .map_err(ApiError::Network)
}

#[derive(Debug, Clone)]
pub struct GitHubGraphQlClient {
    http: reqwest::Client,
    endpoint: String,
    rest_base: String,
    token: String,
}

#[derive(Serialize)]
struct GraphQlRequest<'a, V: Serialize> {
    query: &'a str,
    variables: V,
}

#[derive(Serialize)]
struct EmptyVars {}

#[derive(Serialize)]
struct SearchPrsVars<'a> {
    query: &'a str,
    first: usize,
    after: Option<&'a str>,
}

#[derive(Serialize)]
struct PrDetailVars<'a> {
    owner: &'a str,
    repo: &'a str,
    number: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PrIdVars<'a> {
    pull_request_id: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MergePrVars<'a> {
    pull_request_id: &'a str,
    merge_method: &'a str,
}

#[derive(Debug, Deserialize)]
struct RestPrFileDto {
    filename: String,
    previous_filename: Option<String>,
    #[serde(default)]
    status: String,
    #[serde(default)]
    additions: u64,
    #[serde(default)]
    deletions: u64,
    patch: Option<String>,
    blob_url: Option<String>,
}

impl GitHubGraphQlClient {
    pub fn for_server(server: &GitHubServer, token: impl Into<String>) -> Result<Self, ApiError> {
        let http = shared_http_client()?;
        Ok(Self {
            http,
            endpoint: server.graphql_endpoint(),
            rest_base: server.rest_api_base(),
            token: token.into(),
        })
    }

    pub async fn fetch_viewer_login(&self) -> Result<String, ApiError> {
        let (data, _warnings): (ViewerData, Vec<String>) =
            self.execute(VIEWER_LOGIN_QUERY, EmptyVars {}).await?;
        Ok(data.viewer.login)
    }

    pub async fn fetch_accessible_repos(&self) -> Result<Vec<RepoId>, ApiError> {
        let (data, _warnings): (ViewerReposData, Vec<String>) =
            self.execute(FETCH_ACCESSIBLE_REPOS_QUERY, EmptyVars {})
                .await?;

        let mut seen = HashSet::new();
        let mut repos = Vec::new();
        let sources = [
            data.viewer.repositories,
            data.viewer.repositories_contributed_to,
        ];
        for wrapper in sources.into_iter().flatten() {
            for node in wrapper.nodes.into_iter().flatten() {
                let lower = node.name_with_owner.to_lowercase();
                if seen.insert(lower) {
                    repos.push(RepoId::new(node.name_with_owner));
                }
            }
        }
        Ok(repos)
    }

    pub async fn fetch_user_prs(
        &self,
        search_query: &str,
        after: Option<&str>,
    ) -> Result<PrListPage, ApiError> {
        let vars = SearchPrsVars {
            query: search_query,
            first: PAGE_SIZE,
            after,
        };
        let (data, warnings): (SearchPrsData, Vec<String>) =
            self.execute(FETCH_USER_PRS_QUERY, vars).await?;
        Ok(map_search_page(data, warnings))
    }

    pub async fn fetch_watched_repos_prs(
        &self,
        repos: &[RepoId],
    ) -> Result<WatchedPrsPage, ApiError> {
        let queries = build_watched_repos_queries(repos);
        let mut all_prs = Vec::new();
        let mut seen = HashSet::new();
        let mut latest_rate_limit = None;
        let mut all_warnings = Vec::new();

        for query in queries {
            let page = self.fetch_user_prs(&query, None).await?;
            if page.rate_limit.is_some() {
                latest_rate_limit = page.rate_limit;
            }
            all_warnings.extend(page.warnings);
            for pr in page.prs {
                if seen.insert(pr.key.clone()) {
                    all_prs.push(pr);
                }
            }
        }

        // Newest opened PRs first for review triage
        all_prs.sort_by_key(|p| std::cmp::Reverse(p.created_at));
        Ok(WatchedPrsPage {
            prs: all_prs,
            rate_limit: latest_rate_limit,
            warnings: all_warnings,
        })
    }

    pub async fn fetch_pr_detail(
        &self,
        key: &PrKey,
    ) -> Result<(PullRequestDetail, Option<RateLimitInfo>), ApiError> {
        let vars = PrDetailVars {
            owner: &key.owner,
            repo: &key.repo,
            number: key.number,
        };

        let (gql_res, patches_res) = tokio::join!(
            self.execute::<_, PrDetailData>(FETCH_PR_DETAIL_QUERY, vars),
            self.fetch_pr_file_patches(key),
        );

        let (data, _warnings) = gql_res?;
        let rate_limit = data.rate_limit.map(Into::into);
        let pr_dto = data
            .repository
            .and_then(|r| r.pull_request)
            .ok_or(ApiError::NotFound)?;

        let mut detail = map_pr_detail(pr_dto).ok_or(ApiError::NotFound)?;

        match patches_res {
            Ok(rest_files) => merge_file_patches(&mut detail.files, rest_files),
            Err(err) => {
                detail.patches_error = Some(err.to_string());
            }
        }

        Ok((detail, rate_limit))
    }

    pub async fn perform_pr_action(
        &self,
        pull_request_id: &str,
        action: PrAction,
    ) -> Result<(), ApiError> {
        let (_data, errors): (serde_json::Value, Vec<String>) = match action {
            PrAction::Approve => {
                self.execute(
                    APPROVE_PR_MUTATION,
                    PrIdVars { pull_request_id },
                )
                .await?
            }
            PrAction::Merge(method) => {
                self.execute(
                    MERGE_PR_MUTATION,
                    MergePrVars {
                        pull_request_id,
                        merge_method: method.graphql_value(),
                    },
                )
                .await?
            }
            PrAction::Close => {
                self.execute(
                    CLOSE_PR_MUTATION,
                    PrIdVars { pull_request_id },
                )
                .await?
            }
            PrAction::Reopen => {
                self.execute(
                    REOPEN_PR_MUTATION,
                    PrIdVars { pull_request_id },
                )
                .await?
            }
            PrAction::MarkReady => {
                self.execute(
                    MARK_PR_READY_MUTATION,
                    PrIdVars { pull_request_id },
                )
                .await?
            }
            PrAction::ConvertToDraft => {
                self.execute(
                    CONVERT_PR_TO_DRAFT_MUTATION,
                    PrIdVars { pull_request_id },
                )
                .await?
            }
        };

        if !errors.is_empty() {
            return Err(ApiError::GraphQl(errors.join("; ")));
        }

        Ok(())
    }

    async fn fetch_pr_file_patches(&self, key: &PrKey) -> Result<Vec<RestPrFileDto>, ApiError> {
        let mut headers = self.auth_headers()?;
        headers.insert(
            ACCEPT,
            HeaderValue::from_static("application/vnd.github+json"),
        );
        headers.insert(
            "X-GitHub-Api-Version",
            HeaderValue::from_static("2022-11-28"),
        );

        let url = format!(
            "{}/repos/{}/{}/pulls/{}/files?per_page={}",
            self.rest_base.trim_end_matches('/'),
            key.owner,
            key.repo,
            key.number,
            PAGE_SIZE
        );

        let response = self
            .http
            .get(&url)
            .headers(headers)
            .send()
            .await
            .map_err(|err| ApiError::Network(err.to_string()))?;

        let status = response.status();
        let rate_limit_remaining = response
            .headers()
            .get("x-ratelimit-remaining")
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        let body = response
            .text()
            .await
            .map_err(|err| ApiError::Network(err.to_string()))?;

        check_http_status(status.as_u16(), rate_limit_remaining.as_deref(), &body)?;

        serde_json::from_str(&body).map_err(|err| ApiError::Decode(err.to_string()))
    }

    fn auth_headers(&self) -> Result<HeaderMap, ApiError> {
        let mut headers = HeaderMap::new();
        headers.insert(USER_AGENT, HeaderValue::from_static("wavr/0.1"));
        let auth_value = HeaderValue::from_str(&format!("Bearer {}", self.token.trim()))
            .map_err(|_| ApiError::Unauthorized)?;
        headers.insert(AUTHORIZATION, auth_value);
        Ok(headers)
    }

    async fn execute<V, T>(&self, query: &str, variables: V) -> Result<(T, Vec<String>), ApiError>
    where
        V: Serialize,
        T: DeserializeOwned,
    {
        let headers = self.auth_headers()?;

        let response = self
            .http
            .post(&self.endpoint)
            .headers(headers)
            .json(&GraphQlRequest { query, variables })
            .send()
            .await
            .map_err(|err| ApiError::Network(err.to_string()))?;

        let status = response.status();
        let rate_limit_remaining = response
            .headers()
            .get("x-ratelimit-remaining")
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        let body = response
            .text()
            .await
            .map_err(|err| ApiError::Network(err.to_string()))?;

        check_http_status(status.as_u16(), rate_limit_remaining.as_deref(), &body)?;

        let gql: GraphQlResponse<T> =
            serde_json::from_str(&body).map_err(|err| ApiError::Decode(err.to_string()))?;

        let warnings: Vec<String> = gql.errors.into_iter().map(|e| e.message).collect();

        match gql.data {
            Some(data) => Ok((data, warnings)),
            None => {
                let message = if warnings.is_empty() {
                    "Empty data returned by GitHub GraphQL API".to_string()
                } else {
                    warnings.join("; ")
                };
                Err(ApiError::GraphQl(message))
            }
        }
    }
}

fn check_http_status(
    status: u16,
    rate_limit_remaining: Option<&str>,
    body: &str,
) -> Result<(), ApiError> {
    if status == 401 {
        return Err(ApiError::Unauthorized);
    }
    if status == 429 {
        return Err(ApiError::RateLimited(extract_error_message(body)));
    }
    if status == 403 {
        let msg = extract_error_message(body);
        let is_rate_limited = rate_limit_remaining == Some("0")
            || msg.to_ascii_lowercase().contains("rate limit");
        return Err(if is_rate_limited {
            ApiError::RateLimited(msg)
        } else {
            ApiError::Forbidden(msg)
        });
    }
    if !(200..300).contains(&status) {
        return Err(ApiError::Http {
            status,
            message: extract_error_message(body),
        });
    }
    Ok(())
}

fn merge_file_patches(files: &mut Vec<ChangedFile>, rest_files: Vec<RestPrFileDto>) {
    let mut by_path: HashMap<String, RestPrFileDto> = rest_files
        .into_iter()
        .map(|f| (f.filename.clone(), f))
        .collect();

    for file in files.iter_mut() {
        if let Some(rest) = by_path.remove(&file.path) {
            file.patch = rest.patch;
            file.previous_path = rest.previous_filename;
            file.blob_url = rest.blob_url;
        }
    }

    // Preserve any files returned by REST if GraphQL files list was empty
    if files.is_empty() {
        for (_, rest) in by_path {
            files.push(ChangedFile {
                path: rest.filename,
                previous_path: rest.previous_filename,
                additions: rest.additions,
                deletions: rest.deletions,
                change_type: rest.status.to_ascii_uppercase(),
                patch: rest.patch,
                blob_url: rest.blob_url,
            });
        }
    }
}

fn extract_error_message(body: &str) -> String {
    #[derive(serde::Deserialize)]
    struct ErrorPayload {
        message: Option<String>,
    }

    if let Ok(parsed) = serde_json::from_str::<ErrorPayload>(body)
        && let Some(msg) = parsed.message
    {
        let trimmed = msg.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }

    let trimmed = body.trim();
    if trimmed.chars().count() > 240 {
        let preview: String = trimmed.chars().take(240).collect();
        format!("{preview}...")
    } else if trimmed.is_empty() {
        "Empty response body".to_string()
    } else {
        trimmed.to_string()
    }
}
