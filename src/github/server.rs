use std::fmt;

use reqwest::Url;
use serde::{Deserialize, Serialize};

pub const GITHUB_COM_BASE_URL: &str = "https://github.com";
const GITHUB_COM_GRAPHQL: &str = "https://api.github.com/graphql";
const GITHUB_COM_REST: &str = "https://api.github.com";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitHubServer {
    pub name: String,
    pub base_url: String,
}

impl GitHubServer {
    pub fn github_com() -> Self {
        Self {
            name: "GitHub.com".to_string(),
            base_url: GITHUB_COM_BASE_URL.to_string(),
        }
    }

    /// Parse and normalize user-entered server input.
    ///
    /// Accepts inputs like:
    /// - `github.company.com` -> `https://github.company.com`
    /// - `https://github.company.com/` -> `https://github.company.com`
    /// - `localhost:8080` -> `http://localhost:8080`
    /// - `http://127.0.0.1:4000/graphql` -> `http://127.0.0.1:4000/graphql`
    pub fn from_input(name: &str, raw_url: &str) -> Result<Self, String> {
        let trimmed = raw_url.trim().trim_end_matches('/');
        if trimmed.is_empty() {
            return Err("Please enter a server URL or hostname.".to_string());
        }

        let with_scheme = if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
            trimmed.to_string()
        } else if is_local_address(trimmed) {
            format!("http://{trimmed}")
        } else {
            format!("https://{trimmed}")
        };

        let parsed = Url::parse(&with_scheme)
            .map_err(|err| format!("Invalid server URL '{trimmed}': {err}"))?;

        if !matches!(parsed.scheme(), "http" | "https") {
            return Err("Server URL must use http:// or https://.".to_string());
        }

        let host = parsed
            .host_str()
            .filter(|h| !h.is_empty())
            .ok_or_else(|| "Server URL must include a hostname.".to_string())?;

        let normalized = parsed.as_str().trim_end_matches('/').to_string();

        if is_github_com_host(host) {
            return Ok(Self::github_com());
        }

        let display_name = if name.trim().is_empty() {
            match parsed.port() {
                Some(port) => format!("{host}:{port}"),
                None => host.to_string(),
            }
        } else {
            name.trim().to_string()
        };

        Ok(Self {
            name: display_name,
            base_url: normalized,
        })
    }

    pub fn is_github_com(&self) -> bool {
        self.hostname()
            .is_some_and(|host| is_github_com_host(&host))
    }

    pub fn hostname(&self) -> Option<String> {
        Url::parse(&self.base_url)
            .ok()
            .and_then(|u| u.host_str().map(str::to_lowercase))
    }

    /// Resolve the GraphQL endpoint for this server:
    /// - `github.com` / `api.github.com` -> `https://api.github.com/graphql`
    /// - URLs already ending in `/graphql` -> kept as-is (useful for local mocks)
    /// - GitHub Enterprise Server / self-hosted -> `<base_url>/api/graphql`
    pub fn graphql_endpoint(&self) -> String {
        if self.is_github_com() {
            return GITHUB_COM_GRAPHQL.to_string();
        }

        let base = self.base_url.trim_end_matches('/');
        if base.ends_with("/graphql") {
            base.to_string()
        } else if base.ends_with("/api") {
            format!("{base}/graphql")
        } else {
            format!("{base}/api/graphql")
        }
    }

    /// Resolve the REST API base URL for this server (used for PR file diff patches):
    /// - `github.com` / `api.github.com` -> `https://api.github.com`
    /// - GitHub Enterprise Server / self-hosted -> `<origin>/api/v3`
    pub fn rest_api_base(&self) -> String {
        if self.is_github_com() {
            return GITHUB_COM_REST.to_string();
        }

        let base = self.base_url.trim_end_matches('/');
        if base.ends_with("/api/v3") {
            base.to_string()
        } else if let Some(prefix) = base.strip_suffix("/api/graphql") {
            format!("{prefix}/api/v3")
        } else if let Some(prefix) = base.strip_suffix("/graphql") {
            format!("{prefix}/api/v3")
        } else if let Some(prefix) = base.strip_suffix("/api") {
            format!("{prefix}/api/v3")
        } else {
            format!("{base}/api/v3")
        }
    }

    pub fn keyring_account(&self) -> String {
        if self.is_github_com() {
            "personal_access_token".to_string()
        } else {
            format!("token:{}", self.base_url.trim_end_matches('/'))
        }
    }
}

impl fmt::Display for GitHubServer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name)
    }
}

fn is_github_com_host(host: &str) -> bool {
    host.eq_ignore_ascii_case("github.com") || host.eq_ignore_ascii_case("api.github.com")
}

fn is_local_address(input: &str) -> bool {
    let lower = input.to_ascii_lowercase();
    lower.starts_with("localhost")
        || lower.starts_with("127.0.0.1")
        || lower.starts_with("[::1]")
        || lower.starts_with("0.0.0.0")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn github_com_resolves_to_api_graphql() {
        let server = GitHubServer::from_input("", "github.com").unwrap();
        assert!(server.is_github_com());
        assert_eq!(server.graphql_endpoint(), "https://api.github.com/graphql");
        assert_eq!(server.rest_api_base(), "https://api.github.com");
        assert_eq!(server.hostname().as_deref(), Some("github.com"));
    }

    #[test]
    fn enterprise_host_defaults_to_https_and_api_graphql() {
        let server = GitHubServer::from_input("Work", "github.acme.internal/").unwrap();
        assert!(!server.is_github_com());
        assert_eq!(server.name, "Work");
        assert_eq!(server.base_url, "https://github.acme.internal");
        assert_eq!(
            server.graphql_endpoint(),
            "https://github.acme.internal/api/graphql"
        );
        assert_eq!(
            server.rest_api_base(),
            "https://github.acme.internal/api/v3"
        );
        assert_eq!(server.hostname().as_deref(), Some("github.acme.internal"));
    }

    #[test]
    fn local_server_defaults_to_http_and_preserves_explicit_graphql_path() {
        let local_root = GitHubServer::from_input("", "localhost:8080").unwrap();
        assert_eq!(local_root.name, "localhost:8080");
        assert_eq!(local_root.base_url, "http://localhost:8080");
        assert_eq!(
            local_root.graphql_endpoint(),
            "http://localhost:8080/api/graphql"
        );

        let local_gql = GitHubServer::from_input("Mock", "http://127.0.0.1:4000/graphql").unwrap();
        assert_eq!(
            local_gql.graphql_endpoint(),
            "http://127.0.0.1:4000/graphql"
        );
    }

    #[test]
    fn rejects_empty_url() {
        assert!(GitHubServer::from_input("Bad", "   ").is_err());
    }
}
