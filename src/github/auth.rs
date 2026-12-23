use tokio::process::Command;

use crate::github::server::GitHubServer;
use crate::github::{AuthSource, ResolvedAuth};

const KEYRING_SERVICE: &str = "dev.wavr.github";
const LEGACY_KEYRING_SERVICE: &str = "dev.ggui.github";

/// Resolve a GitHub token scoped to the selected server:
/// - For `github.com`: `GITHUB_TOKEN` / `GH_TOKEN` -> `gh auth token --hostname github.com` -> Keychain
/// - For private/local servers: `GH_ENTERPRISE_TOKEN` -> `gh auth token --hostname <host>` -> Keychain
pub async fn resolve_auth(server: GitHubServer) -> Option<ResolvedAuth> {
    if let Some(token) = token_from_env(&server) {
        return Some(ResolvedAuth {
            token,
            source: AuthSource::Env,
        });
    }

    if let Some(token) = token_from_gh_cli(&server).await {
        return Some(ResolvedAuth {
            token,
            source: AuthSource::GhCli,
        });
    }

    if let Some(token) = token_from_keychain(&server) {
        return Some(ResolvedAuth {
            token,
            source: AuthSource::Keychain,
        });
    }

    None
}

fn token_from_env(server: &GitHubServer) -> Option<String> {
    let vars: &[&str] = if server.is_github_com() {
        &["GITHUB_TOKEN", "GH_TOKEN"]
    } else {
        &["GH_ENTERPRISE_TOKEN"]
    };

    for var in vars {
        if let Ok(val) = std::env::var(var) {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

async fn token_from_gh_cli(server: &GitHubServer) -> Option<String> {
    let gh_bin = resolve_gh_binary();
    let mut cmd = Command::new(gh_bin);
    cmd.args(["auth", "token"]);
    if let Some(host) = server.hostname() {
        cmd.args(["--hostname", &host]);
    }
    let output = cmd.output().await.ok()?;
    if !output.status.success() {
        return None;
    }
    let token = String::from_utf8(output.stdout).ok()?;
    let trimmed = token.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

/// macOS `.app` bundles launched from Finder/Spotlight inherit a minimal `PATH`
/// without Homebrew directories, so check common `gh` install locations.
fn resolve_gh_binary() -> std::path::PathBuf {
    use std::path::PathBuf;

    let candidates = [
        "/opt/homebrew/bin/gh",
        "/usr/local/bin/gh",
        "/usr/bin/gh",
    ];
    for candidate in candidates {
        let path = PathBuf::from(candidate);
        if path.is_file() {
            return path;
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        let local = PathBuf::from(home).join(".local/bin/gh");
        if local.is_file() {
            return local;
        }
    }
    PathBuf::from("gh")
}

fn token_from_keychain(server: &GitHubServer) -> Option<String> {
    let account = server.keyring_account();
    for service in [KEYRING_SERVICE, LEGACY_KEYRING_SERVICE] {
        if let Ok(entry) = keyring::Entry::new(service, &account)
            && let Ok(secret) = entry.get_password()
        {
            let trimmed = secret.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

pub fn save_token_to_keychain(server: &GitHubServer, token: &str) -> Result<(), String> {
    let account = server.keyring_account();
    let entry = keyring::Entry::new(KEYRING_SERVICE, &account)
        .map_err(|err| format!("Keychain unavailable: {err}"))?;
    entry
        .set_password(token.trim())
        .map_err(|err| format!("Failed to store token in keychain: {err}"))
}

pub fn clear_keychain_token(server: &GitHubServer) -> Result<(), String> {
    let account = server.keyring_account();
    for service in [KEYRING_SERVICE, LEGACY_KEYRING_SERVICE] {
        let entry = keyring::Entry::new(service, &account)
            .map_err(|err| format!("Keychain unavailable: {err}"))?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => {}
            Err(err) => return Err(format!("Failed to delete keychain token: {err}")),
        }
    }
    Ok(())
}
