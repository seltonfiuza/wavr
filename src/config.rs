use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::path::PathBuf;

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

use crate::domain::filter::{PrScope, StateFilter};
use crate::domain::pr::{MergeMethod, RepoId};
use crate::github::server::GitHubServer;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ThemePreset {
    #[default]
    Midnight,
    TokyoNight,
    CatppuccinMocha,
    Nord,
    GruvboxDark,
    GitHubLight,
}

impl ThemePreset {
    pub const ALL: &'static [Self] = &[
        Self::Midnight,
        Self::TokyoNight,
        Self::CatppuccinMocha,
        Self::Nord,
        Self::GruvboxDark,
        Self::GitHubLight,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Midnight => "Midnight Dark",
            Self::TokyoNight => "Tokyo Night",
            Self::CatppuccinMocha => "Catppuccin Mocha",
            Self::Nord => "Nord",
            Self::GruvboxDark => "Gruvbox Dark",
            Self::GitHubLight => "GitHub Light",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Midnight => "Deep slate dark palette inspired by GitHub Dark",
            Self::TokyoNight => "Rich indigo night sky with electric blue & violet",
            Self::CatppuccinMocha => "Soothing warm dark tones with pastel accents",
            Self::Nord => "Cool arctic slate with frost-blue highlights",
            Self::GruvboxDark => "Warm retro dark theme with earthy contrast",
            Self::GitHubLight => "Crisp daylight theme with high-contrast ink",
        }
    }

    pub fn to_u8(self) -> u8 {
        match self {
            Self::Midnight => 0,
            Self::TokyoNight => 1,
            Self::CatppuccinMocha => 2,
            Self::Nord => 3,
            Self::GruvboxDark => 4,
            Self::GitHubLight => 5,
        }
    }

    pub fn from_u8(val: u8) -> Self {
        match val {
            1 => Self::TokyoNight,
            2 => Self::CatppuccinMocha,
            3 => Self::Nord,
            4 => Self::GruvboxDark,
            5 => Self::GitHubLight,
            _ => Self::Midnight,
        }
    }
}

impl fmt::Display for ThemePreset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PollInterval {
    Sec30,
    Sec60,
    Sec120,
    Sec300,
}

impl PollInterval {
    pub const ALL: &'static [Self] = &[Self::Sec30, Self::Sec60, Self::Sec120, Self::Sec300];

    pub fn seconds(self) -> u64 {
        match self {
            Self::Sec30 => 30,
            Self::Sec60 => 60,
            Self::Sec120 => 120,
            Self::Sec300 => 300,
        }
    }

    pub fn from_seconds(secs: u64) -> Self {
        match secs {
            0..=45 => Self::Sec30,
            46..=90 => Self::Sec60,
            91..=210 => Self::Sec120,
            _ => Self::Sec300,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Sec30 => "Every 30 seconds",
            Self::Sec60 => "Every 60 seconds",
            Self::Sec120 => "Every 2 minutes",
            Self::Sec300 => "Every 5 minutes",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Sec30 => "30s",
            Self::Sec60 => "60s",
            Self::Sec120 => "2m",
            Self::Sec300 => "5m",
        }
    }
}

impl fmt::Display for PollInterval {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AutoRefreshInterval {
    #[default]
    Off,
    Sec30,
    Sec60,
    Sec120,
    Sec300,
}

impl AutoRefreshInterval {
    pub const ALL: &'static [Self] = &[
        Self::Off,
        Self::Sec30,
        Self::Sec60,
        Self::Sec120,
        Self::Sec300,
    ];

    pub fn seconds(self) -> Option<u64> {
        match self {
            Self::Off => None,
            Self::Sec30 => Some(30),
            Self::Sec60 => Some(60),
            Self::Sec120 => Some(120),
            Self::Sec300 => Some(300),
        }
    }

    pub fn stored_seconds(self) -> u64 {
        self.seconds().unwrap_or(0)
    }

    pub fn from_seconds(secs: u64) -> Self {
        match secs {
            0 => Self::Off,
            1..=45 => Self::Sec30,
            46..=90 => Self::Sec60,
            91..=210 => Self::Sec120,
            _ => Self::Sec300,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Sec30 => "Every 30 seconds",
            Self::Sec60 => "Every 60 seconds",
            Self::Sec120 => "Every 2 minutes",
            Self::Sec300 => "Every 5 minutes",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Sec30 => "30s",
            Self::Sec60 => "60s",
            Self::Sec120 => "2m",
            Self::Sec300 => "5m",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::Sec30,
            Self::Sec30 => Self::Sec60,
            Self::Sec60 => Self::Sec120,
            Self::Sec120 => Self::Sec300,
            Self::Sec300 => Self::Off,
        }
    }
}

impl fmt::Display for AutoRefreshInterval {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

pub const DEFAULT_AGENT_PROMPT: &str = "Review PR {repo}#{number}: {title} ({url}). Branch {branch} -> {base}. Focus on bugs, edge cases, security issues, and missing tests.";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentConfig {
    pub id: String,
    pub name: String,
    pub command: String,
    #[serde(default)]
    pub working_dir: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
}

impl AgentConfig {
    pub const PRESETS: &'static [(&'static str, &'static str)] = &[
        ("Claude Code", "claude -p {prompt}"),
        ("Agy", "agy {prompt}"),
        ("OMP", "omp {prompt}"),
        ("Cursor", "cursor-agent -p {prompt}"),
        ("Pi", "pi -p {prompt}"),
        ("Codex", "codex exec {prompt}"),
    ];

    pub fn make_id(name: &str) -> String {
        let slug: String = name
            .trim()
            .to_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        slug.trim_matches('-').to_string()
    }

    pub fn new(name: &str, command: &str, working_dir: &str, model: &str) -> Result<Self, String> {
        let clean_name = name.trim();
        let clean_cmd = command.trim();
        if clean_name.is_empty() {
            return Err("Please enter an agent name (e.g. Claude Code, omp, agy).".to_string());
        }
        if clean_cmd.is_empty() {
            return Err("Please enter the CLI command to launch this agent.".to_string());
        }
        let id = Self::make_id(clean_name);
        if id.is_empty() {
            return Err("Agent name must include letters or numbers.".to_string());
        }
        let dir = working_dir.trim();
        let clean_model = model.trim();
        Ok(Self {
            id,
            name: clean_name.to_string(),
            command: clean_cmd.to_string(),
            working_dir: (!dir.is_empty()).then(|| dir.to_string()),
            model: (!clean_model.is_empty()).then(|| clean_model.to_string()),
        })
    }
}

impl fmt::Display for AgentConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    pub id: String,
    pub label: String,
    pub server_base_url: String,
    pub username: String,
    #[serde(default)]
    pub scope: Option<PrScope>,
    #[serde(default)]
    pub state: Option<StateFilter>,
}

impl Session {
    pub fn make_id(server_base_url: &str, username: &str) -> String {
        format!(
            "{}::{}",
            server_base_url.trim().trim_end_matches('/').to_lowercase(),
            username.trim().trim_start_matches('@').to_lowercase()
        )
    }

    pub fn new(
        label: &str,
        server: &GitHubServer,
        username: &str,
        scope: Option<PrScope>,
        state: Option<StateFilter>,
    ) -> Result<Self, String> {
        let clean_user = username.trim().trim_start_matches('@').to_string();
        if clean_user.is_empty() {
            return Err("Please enter a GitHub username for the session.".to_string());
        }

        let display_label = if label.trim().is_empty() {
            format!("@{clean_user} · {}", server.name)
        } else {
            label.trim().to_string()
        };

        Ok(Self {
            id: Self::make_id(&server.base_url, &clean_user),
            label: display_label,
            server_base_url: server.base_url.clone(),
            username: clean_user,
            scope,
            state,
        })
    }
}

impl fmt::Display for Session {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.label)
    }
}

fn default_true() -> bool {
    true
}

fn default_poll_seconds() -> u64 {
    60
}

fn default_agent_prompt() -> String {
    DEFAULT_AGENT_PROMPT.to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub last_username: Option<String>,
    #[serde(default)]
    pub server_usernames: HashMap<String, String>,
    pub default_scope: Option<PrScope>,
    pub default_state: Option<StateFilter>,
    #[serde(default)]
    pub servers: Vec<GitHubServer>,
    pub active_server_url: Option<String>,

    #[serde(default)]
    pub sessions: Vec<Session>,
    pub active_session_id: Option<String>,

    #[serde(default)]
    pub watched_repos: HashMap<String, Vec<String>>,
    #[serde(default)]
    pub starred_repos: HashMap<String, Vec<String>>,
    #[serde(default = "default_true")]
    pub notify_on_new_pr: bool,
    #[serde(default)]
    pub watch_exclude_drafts: bool,
    #[serde(default = "default_poll_seconds")]
    pub watch_poll_seconds: u64,
    #[serde(default)]
    pub auto_refresh_seconds: u64,

    #[serde(default)]
    pub theme: ThemePreset,
    #[serde(default)]
    pub default_merge_method: MergeMethod,
    #[serde(default = "default_true")]
    pub sidebar_visible: bool,

    #[serde(default)]
    pub agents: Vec<AgentConfig>,
    pub default_agent_id: Option<String>,
    #[serde(default = "default_agent_prompt")]
    pub agent_prompt_template: String,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            last_username: None,
            server_usernames: HashMap::new(),
            default_scope: None,
            default_state: None,
            servers: Vec::new(),
            active_server_url: None,
            sessions: Vec::new(),
            active_session_id: None,
            watched_repos: HashMap::new(),
            starred_repos: HashMap::new(),
            notify_on_new_pr: true,
            watch_exclude_drafts: false,
            watch_poll_seconds: default_poll_seconds(),
            auto_refresh_seconds: 0,
            theme: ThemePreset::default(),
            default_merge_method: MergeMethod::default(),
            sidebar_visible: true,
            agents: Vec::new(),
            default_agent_id: None,
            agent_prompt_template: default_agent_prompt(),
        }
    }
}

impl AppConfig {
    pub fn load() -> Self {
        if let Some(path) = config_file_path()
            && let Ok(contents) = fs::read_to_string(&path)
        {
            return toml::from_str(&contents).unwrap_or_default();
        }

        // One-time migration from legacy `ggui` config so saved sessions & watched repos carry over
        if let Some(legacy_path) = legacy_ggui_config_path()
            && let Ok(contents) = fs::read_to_string(&legacy_path)
            && let Ok(migrated) = toml::from_str::<Self>(&contents)
        {
            let _ = migrated.save();
            return migrated;
        }

        Self::default()
    }

    pub fn resolved_servers(&self) -> Vec<GitHubServer> {
        let mut list = vec![GitHubServer::github_com()];
        for server in &self.servers {
            if !server.is_github_com()
                && !list
                    .iter()
                    .any(|existing| existing.base_url == server.base_url)
            {
                list.push(server.clone());
            }
        }
        list
    }

    pub fn active_server(&self) -> GitHubServer {
        let servers = self.resolved_servers();
        if let Some(url) = &self.active_server_url
            && let Some(found) = servers.into_iter().find(|s| &s.base_url == url)
        {
            return found;
        }
        GitHubServer::github_com()
    }

    pub fn username_for_server(&self, server: &GitHubServer) -> Option<String> {
        if let Some(saved) = self.server_usernames.get(&server.base_url)
            && !saved.trim().is_empty()
        {
            return Some(saved.clone());
        }
        if server.is_github_com() {
            return self.last_username.clone();
        }
        None
    }

    pub fn watched_repos_for_server(&self, server: &GitHubServer) -> Vec<RepoId> {
        self.watched_repos
            .get(&server.base_url)
            .map(|list| list.iter().cloned().map(RepoId::new).collect())
            .unwrap_or_default()
    }

    pub fn starred_repos_for_server(&self, server: &GitHubServer) -> Vec<RepoId> {
        self.starred_repos
            .get(&server.base_url)
            .map(|list| list.iter().cloned().map(RepoId::new).collect())
            .unwrap_or_default()
    }

    pub fn save(&self) -> Result<(), String> {
        let Some(path) = config_file_path() else {
            return Err("Could not determine config directory".to_string());
        };
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|err| format!("Failed to create config directory: {err}"))?;
        }
        let body = toml::to_string_pretty(self)
            .map_err(|err| format!("Failed to serialize config: {err}"))?;
        fs::write(&path, body).map_err(|err| format!("Failed to write config: {err}"))
    }
}

pub fn config_dir_path() -> Option<PathBuf> {
    ProjectDirs::from("dev", "wavr", "wavr").map(|dirs| dirs.config_dir().to_path_buf())
}

pub fn config_file_path() -> Option<PathBuf> {
    config_dir_path().map(|dir| dir.join("config.toml"))
}

fn legacy_ggui_config_path() -> Option<PathBuf> {
    ProjectDirs::from("dev", "ggui", "ggui").map(|dirs| dirs.config_dir().join("config.toml"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_session_with_default_label_and_normalized_id() {
        let server = GitHubServer::github_com();
        let session = Session::new("", &server, "@OctoCat", Some(PrScope::Author), None).unwrap();
        assert_eq!(session.username, "OctoCat");
        assert_eq!(session.label, "@OctoCat · GitHub.com");
        assert_eq!(session.id, "https://github.com::octocat");
    }

    #[test]
    fn rejects_empty_session_username() {
        let server = GitHubServer::github_com();
        assert!(Session::new("Work", &server, "   ", None, None).is_err());
    }

    #[test]
    fn round_trips_theme_preset_and_poll_interval() {
        for preset in ThemePreset::ALL {
            assert_eq!(ThemePreset::from_u8(preset.to_u8()), *preset);
        }
        assert_eq!(PollInterval::from_seconds(30), PollInterval::Sec30);
        assert_eq!(PollInterval::from_seconds(60), PollInterval::Sec60);
        assert_eq!(PollInterval::from_seconds(120), PollInterval::Sec120);
        assert_eq!(PollInterval::from_seconds(300), PollInterval::Sec300);

        assert_eq!(
            AutoRefreshInterval::from_seconds(0),
            AutoRefreshInterval::Off
        );
        assert_eq!(
            AutoRefreshInterval::from_seconds(30),
            AutoRefreshInterval::Sec30
        );
        assert_eq!(
            AutoRefreshInterval::from_seconds(60),
            AutoRefreshInterval::Sec60
        );
        assert_eq!(
            AutoRefreshInterval::from_seconds(120),
            AutoRefreshInterval::Sec120
        );
        assert_eq!(
            AutoRefreshInterval::from_seconds(300),
            AutoRefreshInterval::Sec300
        );
        assert_eq!(AutoRefreshInterval::Off.next(), AutoRefreshInterval::Sec30);
        assert_eq!(AutoRefreshInterval::Sec300.next(), AutoRefreshInterval::Off);
    }

    #[test]
    fn validates_and_creates_agent_config() {
        let agent =
            AgentConfig::new("Claude Code", "claude {prompt}", "  ~/work  ", " sonnet ").unwrap();
        assert_eq!(agent.id, "claude-code");
        assert_eq!(agent.working_dir.as_deref(), Some("~/work"));
        assert_eq!(agent.model.as_deref(), Some("sonnet"));
        assert!(AgentConfig::new("", "claude", "", "").is_err());
        assert!(AgentConfig::new("omp", "   ", "", "").is_err());
    }
}
