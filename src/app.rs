use std::collections::{HashMap, HashSet};
use std::time::Duration;

use chrono::{DateTime, Utc};
use iced::keyboard::{self, Key, key::Named};
use iced::widget::operation::{self, RelativeOffset};
use iced::widget::{Id, column, container, markdown, row, rule};
use iced::{Element, Event, Length, Subscription, Task, Theme, event, time};

use crate::config::{AppConfig, PollInterval, Session, ThemePreset, config_dir_path};
use crate::domain::diff::{DiffLine, parse_unified_patch};
use crate::domain::filter::{
    PrScope, StateFilter, build_search_query, filter_prs, fuzzy_filter_repo_ids, group_by_repo,
    normalize_repo_input,
};
use crate::domain::pr::{
    MergeMethod, PrAction, PrKey, PullRequestDetail, PullRequestSummary, RepoId, RepoSummary,
};
use crate::github::auth::{clear_keychain_token, resolve_auth, save_token_to_keychain};
use crate::github::graphql::GitHubGraphQlClient;
use crate::github::server::GitHubServer;
use crate::github::{ApiError, AuthSource, PrListPage, RateLimitInfo, ResolvedAuth, WatchedPrsPage};
use crate::notify;
use crate::ui;

pub fn pr_list_scroll_id() -> Id {
    Id::new("pr_list_scroll")
}

pub fn pr_detail_scroll_id() -> Id {
    Id::new("pr_detail_scroll")
}

pub fn search_input_id() -> Id {
    Id::new("pr_search_input")
}

pub fn username_input_id() -> Id {
    Id::new("username_input")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadStatus {
    Idle,
    Loading,
    Error(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarSection {
    Repositories,
    NeedReview,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetailTab {
    Overview,
    Checks,
    Files,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PendingPrConfirm {
    Merge,
    Close,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeKind {
    Info,
    Success,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub message: String,
    pub kind: NoticeKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyCommand {
    Escape,
    Refresh,
    FocusSearch,
    FocusUsername,
    ToggleSidebar,
    SelectNextPr,
    SelectPrevPr,
    OpenHighlightedPr,
    SelectTab(DetailTab),
    ToggleExpandPr,
    PrevSession,
    NextSession,
    ToggleSettings,
}

pub struct OpenedPrState {
    pub key: PrKey,
    pub active_tab: DetailTab,
    pub expanded: bool,
    pub loading: bool,
    pub error: Option<String>,
    pub detail: Option<PullRequestDetail>,
    pub files_filter: String,
    pub expanded_files: HashSet<String>,
    pub file_diffs: Vec<Vec<DiffLine>>,
    pub action_in_flight: Option<PrAction>,
    pub pending_confirm: Option<PendingPrConfirm>,
    pub merge_method: MergeMethod,
    pub action_error: Option<String>,
    pub body_md: Vec<markdown::Item>,
    pub comment_md: Vec<Vec<markdown::Item>>,
    pub review_md: Vec<Vec<markdown::Item>>,
}

impl OpenedPrState {
    fn loading(key: PrKey) -> Self {
        Self {
            key,
            active_tab: DetailTab::Overview,
            expanded: false,
            loading: true,
            error: None,
            detail: None,
            files_filter: String::new(),
            expanded_files: HashSet::new(),
            file_diffs: Vec::new(),
            action_in_flight: None,
            pending_confirm: None,
            merge_method: MergeMethod::default(),
            action_error: None,
            body_md: Vec::new(),
            comment_md: Vec::new(),
            review_md: Vec::new(),
        }
    }

    fn from_detail(
        mut detail: PullRequestDetail,
        active_tab: DetailTab,
        expanded: bool,
        files_filter: String,
        mut expanded_files: HashSet<String>,
        merge_method: MergeMethod,
    ) -> Self {
        detail.checks.sort_by(|a, b| {
            a.sort_priority()
                .cmp(&b.sort_priority())
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });

        let file_diffs = detail
            .files
            .iter()
            .map(|f| {
                f.patch
                    .as_deref()
                    .map(parse_unified_patch)
                    .unwrap_or_default()
            })
            .collect();

        // Auto-expand when there's just 1 changed file so its diff is visible immediately
        if expanded_files.is_empty() && detail.files.len() == 1 {
            expanded_files.insert(detail.files[0].path.clone());
        }

        let body_md = parse_markdown(&detail.body);
        let comment_md = detail
            .comments
            .iter()
            .map(|c| parse_markdown(&c.body))
            .collect();
        let review_md = detail
            .reviews
            .iter()
            .map(|r| parse_markdown(&r.body))
            .collect();

        Self {
            key: detail.summary.key.clone(),
            active_tab,
            expanded,
            loading: false,
            error: None,
            detail: Some(detail),
            files_filter,
            expanded_files,
            file_diffs,
            action_in_flight: None,
            pending_confirm: None,
            merge_method,
            action_error: None,
            body_md,
            comment_md,
            review_md,
        }
    }
}

fn parse_markdown(input: &str) -> Vec<markdown::Item> {
    if input.trim().is_empty() {
        Vec::new()
    } else {
        markdown::parse(input).collect()
    }
}

pub struct App {
    pub config: AppConfig,

    // Servers
    pub servers: Vec<GitHubServer>,
    pub active_server: GitHubServer,
    pub show_server_panel: bool,
    pub server_name_input: String,
    pub server_url_input: String,
    pub server_error: Option<String>,

    // Sessions (user + server)
    pub sessions: Vec<Session>,
    pub active_session_id: Option<String>,
    pub show_session_panel: bool,
    pub session_label_input: String,
    pub session_username_input: String,
    pub session_server: GitHubServer,
    pub session_error: Option<String>,

    // Settings & Theme
    pub show_settings_panel: bool,
    pub theme_preset: ThemePreset,
    pub default_merge_method: MergeMethod,
    pub watch_poll_interval: PollInterval,

    // Auth
    pub auth: Option<ResolvedAuth>,
    pub viewer_login: Option<String>,
    pub auth_resolving: bool,
    pub show_auth_panel: bool,
    pub token_input: String,
    pub save_token_to_keychain: bool,
    pub auth_error: Option<String>,

    // Navigation & User PR Explorer
    pub sidebar_visible: bool,
    pub active_section: SidebarSection,
    pub username_input: String,
    pub active_query_signature: Option<String>,
    pub scope: PrScope,
    pub state_filter: StateFilter,
    pub search_query: String,
    pub repo_search_query: String,

    pub all_prs: Vec<PullRequestSummary>,
    pub repos: Vec<RepoSummary>,
    pub total_count: usize,
    pub has_next_page: bool,
    pub end_cursor: Option<String>,
    pub selected_repo: Option<RepoId>,
    pub highlighted_pr: Option<PrKey>,

    // Need Review / Watched Repos
    pub accessible_repos: Vec<RepoId>,
    pub accessible_repos_loading: bool,
    pub watched_repos: Vec<RepoId>,
    pub watch_repo_input: String,
    pub watch_repo_error: Option<String>,
    pub watch_prs: Vec<PullRequestSummary>,
    pub watch_status: LoadStatus,
    pub watch_request_id: u64,
    pub watch_last_checked: Option<DateTime<Utc>>,
    pub watch_initialized_repos: HashSet<RepoId>,
    pub seen_watch_prs: HashSet<PrKey>,
    pub unseen_watch_prs: HashSet<PrKey>,
    pub notify_on_new_pr: bool,
    pub watch_exclude_drafts: bool,

    // Opened PR Detail
    pub opened_pr: Option<OpenedPrState>,
    pub detail_cache: HashMap<PrKey, PullRequestDetail>,

    pub auth_request_id: u64,
    pub list_request_id: u64,
    pub detail_request_id: u64,
    pub status: LoadStatus,
    pub rate_limit: Option<RateLimitInfo>,
    pub notice_banner: Option<Notice>,
}

#[derive(Debug, Clone)]
pub enum Message {
    // Servers
    ToggleServerPanel,
    ServerSelected(GitHubServer),
    ServerNameInputChanged(String),
    ServerUrlInputChanged(String),
    AddServer,
    RemoveServer(String),

    // Sessions
    ToggleSessionPanel,
    SessionSelected(Session),
    SaveCurrentSession,
    SessionLabelChanged(String),
    SessionUsernameChanged(String),
    SessionServerSelected(GitHubServer),
    AddSession,
    RemoveSession(String),

    // Settings & Theme
    ToggleSettingsPanel,
    ThemeChanged(ThemePreset),
    DefaultMergeMethodChanged(MergeMethod),
    WatchPollIntervalChanged(PollInterval),
    SetSidebarVisible(bool),
    OpenConfigFolder,
    ResetPreferences,

    // Auth
    AuthResolved {
        request_id: u64,
        auth: Option<ResolvedAuth>,
    },
    RetryAutoAuth,
    ToggleAuthPanel,
    TokenInputChanged(String),
    ToggleSaveToken(bool),
    SubmitToken,
    ClearKeychainToken,

    ViewerLoaded {
        request_id: u64,
        result: Result<String, ApiError>,
    },
    AccessibleReposLoaded {
        request_id: u64,
        result: Result<Vec<RepoId>, ApiError>,
    },

    // Sidebar & Filters
    ToggleSidebar,
    SelectSidebarSection(SidebarSection),
    UseViewerLogin,
    UsernameChanged(String),
    ScopeChanged(PrScope),
    StateFilterChanged(StateFilter),
    SearchChanged(String),
    RepoSearchChanged(String),
    RepoSelected(Option<RepoId>),
    ClearFilters,

    // User PR Fetching
    FetchPrs,
    LoadMorePrs,
    PrsLoaded {
        request_id: u64,
        append: bool,
        result: Result<PrListPage, ApiError>,
    },

    // Need Review / Watched Repos
    WatchRepoInputChanged(String),
    AddWatchedRepo,
    QuickWatchRepo(RepoId),
    RemoveWatchedRepo(RepoId),
    ToggleNotifyOnNewPr(bool),
    ToggleWatchExcludeDrafts(bool),
    PollWatchedRepos,
    WatchedPrsLoaded {
        request_id: u64,
        polled_repos: Vec<RepoId>,
        result: Result<WatchedPrsPage, ApiError>,
    },
    MarkAllWatchedSeen,
    SendTestNotification,
    NotificationFinished {
        is_test: bool,
        result: Result<(), String>,
    },

    // Opened PR Detail & Diffs
    OpenPr(PrKey),
    RefreshOpenedPr,
    ClosePr,
    ToggleExpandPr,
    DetailTabSelected(DetailTab),
    FilesFilterChanged(String),
    ToggleFileDiff(String),
    ExpandAllFiles,
    CollapseAllFiles,
    RequestPrAction(PrAction),
    PromptPrConfirm(PendingPrConfirm),
    CancelPrConfirm,
    MergeMethodSelected(MergeMethod),
    ConfirmPrAction,
    PrActionCompleted {
        key: PrKey,
        action: PrAction,
        result: Result<(), ApiError>,
    },
    PrDetailLoaded {
        request_id: u64,
        key: PrKey,
        result: Result<(Box<PullRequestDetail>, Option<RateLimitInfo>), ApiError>,
    },

    MarkdownLinkClicked(markdown::Uri),
    OpenExternalUrl(String),
    CopyText {
        label: String,
        value: String,
    },
    DismissNotice,
    KeyCommand(KeyCommand),
}

impl App {
    pub fn boot() -> (Self, Task<Message>) {
        let config = AppConfig::load();
        let servers = config.resolved_servers();
        let sessions = config.sessions.clone();

        // Restore active session if one is saved and its server still exists
        let restored_session = config
            .active_session_id
            .as_deref()
            .and_then(|id| sessions.iter().find(|s| s.id == id))
            .cloned();

        let active_server = restored_session
            .as_ref()
            .and_then(|sess| {
                servers
                    .iter()
                    .find(|s| s.base_url == sess.server_base_url)
                    .cloned()
            })
            .unwrap_or_else(|| config.active_server());

        let initial_username = restored_session
            .as_ref()
            .map(|s| s.username.clone())
            .or_else(|| config.username_for_server(&active_server))
            .unwrap_or_default();

        let initial_scope = restored_session
            .as_ref()
            .and_then(|s| s.scope)
            .or(config.default_scope)
            .unwrap_or_default();

        let initial_state = restored_session
            .as_ref()
            .and_then(|s| s.state)
            .or(config.default_state)
            .unwrap_or_default();

        let active_session_id = restored_session.map(|s| s.id);
        let watched_repos = config.watched_repos_for_server(&active_server);
        let notify_on_new_pr = config.notify_on_new_pr;
        let watch_exclude_drafts = config.watch_exclude_drafts;
        let theme_preset = config.theme;
        let default_merge_method = config.default_merge_method;
        let watch_poll_interval = PollInterval::from_seconds(config.watch_poll_seconds);
        let sidebar_visible = config.sidebar_visible;
        let session_server = active_server.clone();

        ui::theme::set_active_theme(theme_preset);

        let mut app = Self {
            username_input: initial_username,
            active_query_signature: None,
            scope: initial_scope,
            state_filter: initial_state,
            config,
            servers,
            active_server,
            show_server_panel: false,
            server_name_input: String::new(),
            server_url_input: String::new(),
            server_error: None,
            sessions,
            active_session_id,
            show_session_panel: false,
            session_label_input: String::new(),
            session_username_input: String::new(),
            session_server,
            session_error: None,
            show_settings_panel: false,
            theme_preset,
            default_merge_method,
            watch_poll_interval,
            auth: None,
            viewer_login: None,
            auth_resolving: true,
            show_auth_panel: false,
            token_input: String::new(),
            save_token_to_keychain: true,
            auth_error: None,
            sidebar_visible,
            active_section: SidebarSection::Repositories,
            search_query: String::new(),
            repo_search_query: String::new(),
            all_prs: Vec::new(),
            repos: Vec::new(),
            total_count: 0,
            has_next_page: false,
            end_cursor: None,
            selected_repo: None,
            highlighted_pr: None,
            accessible_repos: Vec::new(),
            accessible_repos_loading: false,
            watched_repos,
            watch_repo_input: String::new(),
            watch_repo_error: None,
            watch_prs: Vec::new(),
            watch_status: LoadStatus::Idle,
            watch_request_id: 0,
            watch_last_checked: None,
            watch_initialized_repos: HashSet::new(),
            seen_watch_prs: HashSet::new(),
            unseen_watch_prs: HashSet::new(),
            notify_on_new_pr,
            watch_exclude_drafts,
            opened_pr: None,
            detail_cache: HashMap::new(),
            auth_request_id: 0,
            list_request_id: 0,
            detail_request_id: 0,
            status: LoadStatus::Idle,
            rate_limit: None,
            notice_banner: None,
        };

        app.sync_active_session_id();
        let task = app.start_resolve_auth();
        (app, task)
    }

    pub fn active_session(&self) -> Option<&Session> {
        let id = self.active_session_id.as_deref()?;
        self.sessions.iter().find(|s| s.id == id)
    }

    pub fn current_user_login(&self) -> Option<&str> {
        self.viewer_login
            .as_deref()
            .or_else(|| {
                let trimmed = self.username_input.trim().trim_start_matches('@');
                (!trimmed.is_empty()).then_some(trimmed)
            })
    }

    pub fn is_my_pr(&self, pr: &PullRequestSummary) -> bool {
        self.current_user_login()
            .is_some_and(|me| pr.author.eq_ignore_ascii_case(me))
    }

    pub fn watch_repo_candidates(&self) -> Vec<RepoId> {
        let mut seen: HashSet<String> = self
            .watched_repos
            .iter()
            .map(|r| r.as_str().to_lowercase())
            .collect();
        let mut candidates = Vec::new();

        for summary in &self.repos {
            let lower = summary.repo.as_str().to_lowercase();
            if seen.insert(lower) {
                candidates.push(summary.repo.clone());
            }
        }
        for repo in &self.accessible_repos {
            let lower = repo.as_str().to_lowercase();
            if seen.insert(lower) {
                candidates.push(repo.clone());
            }
        }
        candidates
    }

    pub fn fuzzy_watch_suggestions(&self, limit: usize) -> Vec<RepoId> {
        let candidates = self.watch_repo_candidates();
        fuzzy_filter_repo_ids(&candidates, &self.watch_repo_input, limit)
            .into_iter()
            .cloned()
            .collect()
    }

    pub fn visible_watch_prs(&self) -> Vec<&PullRequestSummary> {
        let filtered: Vec<&PullRequestSummary> = self
            .watch_prs
            .iter()
            .filter(|pr| {
                // Need Review only shows PRs created by other folks
                if self.is_my_pr(pr) {
                    return false;
                }
                if self.watch_exclude_drafts && pr.is_draft {
                    return false;
                }
                true
            })
            .collect();

        let needle = self.search_query.trim().to_lowercase();
        if needle.is_empty() {
            return filtered;
        }
        let num_needle = needle.strip_prefix('#').unwrap_or(&needle);
        let author_needle = needle.strip_prefix('@').unwrap_or(&needle);

        filtered
            .into_iter()
            .filter(|pr| {
                pr.title.to_lowercase().contains(&needle)
                    || pr.repo.as_str().to_lowercase().contains(&needle)
                    || (!num_needle.is_empty() && pr.number.to_string().contains(num_needle))
                    || (!author_needle.is_empty()
                        && pr.author.to_lowercase().contains(author_needle))
                    || pr.head_ref.to_lowercase().contains(&needle)
                    || pr.base_ref.to_lowercase().contains(&needle)
                    || pr
                        .labels
                        .iter()
                        .any(|label| label.name.to_lowercase().contains(&needle))
            })
            .collect()
    }

    pub fn title(&self) -> String {
        let prefix = if let Some(sess) = self.active_session() {
            format!("Wavr ({})", sess.label)
        } else if self.active_server.is_github_com() {
            "Wavr".to_string()
        } else {
            format!("Wavr ({})", self.active_server.name)
        };

        match &self.opened_pr {
            Some(opened) => format!("{prefix} — {}", opened.key),
            None if self.active_section == SidebarSection::NeedReview => {
                format!("{prefix} — Need Review")
            }
            None => format!("{prefix} — GitHub PR Explorer"),
        }
    }

    pub fn theme(&self) -> Theme {
        ui::theme::app_theme()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let keyboard_sub = event::listen_with(|evt, status, _window| {
            let Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) = evt else {
                return None;
            };

            if matches!(key.as_ref(), Key::Named(Named::Escape)) {
                return Some(Message::KeyCommand(KeyCommand::Escape));
            }

            if modifiers.command() {
                if let Key::Character(c) = key.as_ref() {
                    return match c.to_ascii_lowercase().as_str() {
                        "r" => Some(Message::KeyCommand(KeyCommand::Refresh)),
                        "f" | "k" => Some(Message::KeyCommand(KeyCommand::FocusSearch)),
                        "l" => Some(Message::KeyCommand(KeyCommand::FocusUsername)),
                        "b" => Some(Message::KeyCommand(KeyCommand::ToggleSidebar)),
                        "[" => Some(Message::KeyCommand(KeyCommand::PrevSession)),
                        "]" => Some(Message::KeyCommand(KeyCommand::NextSession)),
                        "," => Some(Message::KeyCommand(KeyCommand::ToggleSettings)),
                        _ => None,
                    };
                }
                return None;
            }

            if status != event::Status::Ignored || modifiers.alt() || modifiers.control() {
                return None;
            }

            match key.as_ref() {
                Key::Named(Named::ArrowDown) => Some(Message::KeyCommand(KeyCommand::SelectNextPr)),
                Key::Named(Named::ArrowUp) => Some(Message::KeyCommand(KeyCommand::SelectPrevPr)),
                Key::Named(Named::Enter) => {
                    Some(Message::KeyCommand(KeyCommand::OpenHighlightedPr))
                }
                Key::Character(c) => match c {
                    "j" | "J" => Some(Message::KeyCommand(KeyCommand::SelectNextPr)),
                    "k" | "K" => Some(Message::KeyCommand(KeyCommand::SelectPrevPr)),
                    "/" => Some(Message::KeyCommand(KeyCommand::FocusSearch)),
                    "1" => Some(Message::KeyCommand(KeyCommand::SelectTab(
                        DetailTab::Overview,
                    ))),
                    "2" => Some(Message::KeyCommand(KeyCommand::SelectTab(
                        DetailTab::Checks,
                    ))),
                    "3" => Some(Message::KeyCommand(KeyCommand::SelectTab(DetailTab::Files))),
                    "e" | "E" => Some(Message::KeyCommand(KeyCommand::ToggleExpandPr)),
                    _ => None,
                },
                _ => None,
            }
        });

        // Poll watched repositories on the configured interval when authenticated and watching repos
        if self.auth.is_some() && !self.watched_repos.is_empty() {
            let interval = Duration::from_secs(self.watch_poll_interval.seconds());
            let poll_sub = time::every(interval).map(|_| Message::PollWatchedRepos);
            Subscription::batch([keyboard_sub, poll_sub])
        } else {
            keyboard_sub
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            // === Servers ===
            Message::ToggleServerPanel => {
                self.show_server_panel = !self.show_server_panel;
                self.show_session_panel = false;
                self.show_settings_panel = false;
                self.server_error = None;
                Task::none()
            }
            Message::ServerSelected(server) => {
                self.show_server_panel = false;
                self.server_error = None;
                if server.base_url == self.active_server.base_url {
                    return Task::none();
                }
                self.switch_server(server, None)
            }
            Message::ServerNameInputChanged(val) => {
                self.server_name_input = val;
                self.server_error = None;
                Task::none()
            }
            Message::ServerUrlInputChanged(val) => {
                self.server_url_input = val;
                self.server_error = None;
                Task::none()
            }
            Message::AddServer => {
                match GitHubServer::from_input(&self.server_name_input, &self.server_url_input) {
                    Ok(server) => {
                        if let Some(existing) = self
                            .servers
                            .iter_mut()
                            .find(|s| s.base_url == server.base_url)
                        {
                            if !existing.is_github_com() {
                                existing.name = server.name.clone();
                            }
                        } else {
                            self.servers.push(server.clone());
                        }
                        self.server_name_input.clear();
                        self.server_url_input.clear();
                        self.server_error = None;
                        self.show_server_panel = false;
                        self.switch_server(server, None)
                    }
                    Err(err) => {
                        self.server_error = Some(err);
                        Task::none()
                    }
                }
            }
            Message::RemoveServer(base_url) => {
                self.servers
                    .retain(|s| s.is_github_com() || s.base_url != base_url);
                self.sessions.retain(|s| s.server_base_url != base_url);
                if self
                    .active_session_id
                    .as_deref()
                    .is_some_and(|id| !self.sessions.iter().any(|s| s.id == id))
                {
                    self.active_session_id = None;
                }
                if self.session_server.base_url == base_url {
                    self.session_server = GitHubServer::github_com();
                }

                let switching_away = self.active_server.base_url == base_url;
                self.persist_config();

                if switching_away {
                    self.switch_server(GitHubServer::github_com(), None)
                } else {
                    Task::none()
                }
            }

            // === Sessions ===
            Message::ToggleSessionPanel => {
                self.show_session_panel = !self.show_session_panel;
                self.show_server_panel = false;
                self.show_auth_panel = false;
                self.show_settings_panel = false;
                self.session_error = None;
                if self.show_session_panel {
                    self.session_server = self.active_server.clone();
                }
                Task::none()
            }
            Message::SessionSelected(session) => {
                self.show_session_panel = false;
                self.session_error = None;
                self.activate_session(session)
            }
            Message::SaveCurrentSession => {
                match Session::new(
                    "",
                    &self.active_server,
                    &self.username_input,
                    Some(self.scope),
                    Some(self.state_filter),
                ) {
                    Ok(session) => {
                        let label = session.label.clone();
                        self.upsert_session(session.clone());
                        self.active_session_id = Some(session.id);
                        self.persist_config();
                        self.set_notice(NoticeKind::Success, format!("Saved session: {label}"));
                    }
                    Err(err) => {
                        self.set_notice(NoticeKind::Warning, err);
                    }
                }
                Task::none()
            }
            Message::SessionLabelChanged(val) => {
                self.session_label_input = val;
                self.session_error = None;
                Task::none()
            }
            Message::SessionUsernameChanged(val) => {
                self.session_username_input = val;
                self.session_error = None;
                Task::none()
            }
            Message::SessionServerSelected(server) => {
                self.session_server = server;
                self.session_error = None;
                Task::none()
            }
            Message::AddSession => {
                match Session::new(
                    &self.session_label_input,
                    &self.session_server,
                    &self.session_username_input,
                    Some(self.scope),
                    Some(self.state_filter),
                ) {
                    Ok(session) => {
                        self.upsert_session(session.clone());
                        self.session_label_input.clear();
                        self.session_username_input.clear();
                        self.session_error = None;
                        self.show_session_panel = false;
                        self.persist_config();
                        self.activate_session(session)
                    }
                    Err(err) => {
                        self.session_error = Some(err);
                        Task::none()
                    }
                }
            }
            Message::RemoveSession(id) => {
                self.sessions.retain(|s| s.id != id);
                if self.active_session_id.as_deref() == Some(id.as_str()) {
                    self.active_session_id = None;
                }
                self.persist_config();
                Task::none()
            }

            // === Settings & Theme ===
            Message::ToggleSettingsPanel => {
                self.show_settings_panel = !self.show_settings_panel;
                self.show_server_panel = false;
                self.show_session_panel = false;
                self.show_auth_panel = false;
                Task::none()
            }
            Message::ThemeChanged(preset) => {
                self.theme_preset = preset;
                ui::theme::set_active_theme(preset);
                self.persist_config();
                Task::none()
            }
            Message::DefaultMergeMethodChanged(method) => {
                self.default_merge_method = method;
                if let Some(opened) = &mut self.opened_pr
                    && opened.pending_confirm.is_none()
                {
                    opened.merge_method = method;
                }
                self.persist_config();
                Task::none()
            }
            Message::WatchPollIntervalChanged(interval) => {
                self.watch_poll_interval = interval;
                self.persist_config();
                Task::none()
            }
            Message::SetSidebarVisible(visible) => {
                self.sidebar_visible = visible;
                self.persist_config();
                Task::none()
            }
            Message::OpenConfigFolder => {
                if let Some(dir) = config_dir_path() {
                    let _ = std::fs::create_dir_all(&dir);
                    if let Err(err) = open::that_detached(&dir) {
                        self.set_notice(
                            NoticeKind::Warning,
                            format!("Could not open config folder: {err}"),
                        );
                    }
                }
                Task::none()
            }
            Message::ResetPreferences => {
                self.theme_preset = ThemePreset::default();
                ui::theme::set_active_theme(self.theme_preset);
                self.default_merge_method = MergeMethod::default();
                self.watch_poll_interval = PollInterval::Sec60;
                self.scope = PrScope::default();
                self.state_filter = StateFilter::default();
                self.sidebar_visible = true;
                self.notify_on_new_pr = true;
                self.watch_exclude_drafts = false;
                self.persist_config();
                self.set_notice(
                    NoticeKind::Success,
                    "Reset theme and preferences to defaults.",
                );
                Task::none()
            }

            // === Auth ===
            Message::AuthResolved { request_id, auth } => {
                if request_id != self.auth_request_id {
                    return Task::none();
                }
                self.auth_resolving = false;
                self.auth_error = None;
                match auth {
                    Some(resolved) => {
                        self.auth = Some(resolved);
                        self.show_auth_panel = false;
                        self.accessible_repos_loading = true;
                        let mut tasks = vec![
                            self.fetch_viewer_task(),
                            self.fetch_accessible_repos_task(),
                        ];
                        if !self.username_input.trim().is_empty() {
                            tasks.push(self.start_fetch_prs(false));
                        }
                        if !self.watched_repos.is_empty() {
                            tasks.push(self.start_poll_watched_repos());
                        }
                        Task::batch(tasks)
                    }
                    None => {
                        self.auth = None;
                        self.show_auth_panel = true;
                        Task::none()
                    }
                }
            }
            Message::RetryAutoAuth => {
                self.auth_error = None;
                self.start_resolve_auth()
            }
            Message::ToggleAuthPanel => {
                self.show_auth_panel = !self.show_auth_panel;
                self.show_server_panel = false;
                self.show_session_panel = false;
                self.show_settings_panel = false;
                self.auth_error = None;
                Task::none()
            }
            Message::TokenInputChanged(val) => {
                self.token_input = val;
                Task::none()
            }
            Message::ToggleSaveToken(save) => {
                self.save_token_to_keychain = save;
                Task::none()
            }
            Message::SubmitToken => {
                let token = self.token_input.trim().to_string();
                if token.is_empty() {
                    self.auth_error = Some("Please enter a GitHub token.".to_string());
                    return Task::none();
                }

                let source = if self.save_token_to_keychain {
                    match save_token_to_keychain(&self.active_server, &token) {
                        Ok(()) => AuthSource::Keychain,
                        Err(err) => {
                            self.set_notice(
                                NoticeKind::Warning,
                                format!("Using token for this session only ({err})"),
                            );
                            AuthSource::Session
                        }
                    }
                } else {
                    AuthSource::Session
                };

                self.auth = Some(ResolvedAuth { token, source });
                self.token_input.clear();
                self.auth_error = None;
                self.show_auth_panel = false;
                self.accessible_repos_loading = true;

                let mut tasks = vec![
                    self.fetch_viewer_task(),
                    self.fetch_accessible_repos_task(),
                ];
                if !self.username_input.trim().is_empty() {
                    tasks.push(self.start_fetch_prs(false));
                }
                if !self.watched_repos.is_empty() {
                    tasks.push(self.start_poll_watched_repos());
                }
                Task::batch(tasks)
            }
            Message::ClearKeychainToken => {
                match clear_keychain_token(&self.active_server) {
                    Ok(()) => {
                        if self
                            .auth
                            .as_ref()
                            .is_some_and(|a| a.source == AuthSource::Keychain)
                        {
                            self.auth = None;
                            self.viewer_login = None;
                        }
                        self.set_notice(
                            NoticeKind::Info,
                            format!(
                                "Removed saved token for {} from OS Keychain.",
                                self.active_server.name
                            ),
                        );
                    }
                    Err(err) => {
                        self.auth_error = Some(err);
                    }
                }
                Task::none()
            }
            Message::ViewerLoaded { request_id, result } => {
                if request_id != self.auth_request_id {
                    return Task::none();
                }
                match result {
                    Ok(login) => {
                        self.viewer_login = Some(login.clone());
                        // Drop any unseen badge for our own PRs if watched poll finished before viewer lookup
                        let own_keys: HashSet<PrKey> = self
                            .watch_prs
                            .iter()
                            .filter(|p| p.author.eq_ignore_ascii_case(&login))
                            .map(|p| p.key.clone())
                            .collect();
                        self.unseen_watch_prs.retain(|k| !own_keys.contains(k));

                        if self.username_input.trim().is_empty() {
                            self.username_input = login;
                            self.sync_active_session_id();
                            self.persist_config();
                            self.start_fetch_prs(false)
                        } else {
                            Task::none()
                        }
                    }
                    Err(ApiError::Unauthorized) => {
                        self.auth_error = Some(ApiError::Unauthorized.to_string());
                        self.show_auth_panel = true;
                        Task::none()
                    }
                    Err(err) => {
                        if self.username_input.trim().is_empty() {
                            self.set_notice(
                                NoticeKind::Warning,
                                format!("Could not auto-detect GitHub login: {err}"),
                            );
                        }
                        Task::none()
                    }
                }
            }
            Message::AccessibleReposLoaded { request_id, result } => {
                if request_id != self.auth_request_id {
                    return Task::none();
                }
                self.accessible_repos_loading = false;
                if let Ok(repos) = result {
                    self.accessible_repos = repos;
                }
                Task::none()
            }

            // === Navigation & Filters ===
            Message::ToggleSidebar => {
                self.sidebar_visible = !self.sidebar_visible;
                self.persist_config();
                Task::none()
            }
            Message::SelectSidebarSection(section) => {
                self.active_section = section;
                let scroll_reset =
                    operation::snap_to(pr_list_scroll_id(), RelativeOffset::START);
                if section == SidebarSection::NeedReview
                    && !self.watched_repos.is_empty()
                    && self.watch_last_checked.is_none()
                    && !matches!(self.watch_status, LoadStatus::Loading)
                {
                    Task::batch([scroll_reset, self.start_poll_watched_repos()])
                } else {
                    scroll_reset
                }
            }
            Message::UseViewerLogin => {
                if let Some(login) = self.viewer_login.clone() {
                    self.username_input = login;
                    self.sync_active_session_id();
                    self.persist_config();
                    self.detail_cache.clear();
                    return self.start_fetch_prs(false);
                }
                Task::none()
            }
            Message::UsernameChanged(val) => {
                self.username_input = val;
                self.sync_active_session_id();
                Task::none()
            }
            Message::ScopeChanged(scope) => {
                self.scope = scope;
                self.update_active_session_filters();
                self.persist_config();
                if !self.username_input.trim().is_empty() && self.auth.is_some() {
                    self.start_fetch_prs(false)
                } else {
                    Task::none()
                }
            }
            Message::StateFilterChanged(state) => {
                self.state_filter = state;
                self.update_active_session_filters();
                self.persist_config();
                if !self.username_input.trim().is_empty() && self.auth.is_some() {
                    self.start_fetch_prs(false)
                } else {
                    Task::none()
                }
            }
            Message::SearchChanged(query) => {
                self.search_query = query;
                operation::snap_to(pr_list_scroll_id(), RelativeOffset::START)
            }
            Message::RepoSearchChanged(query) => {
                self.repo_search_query = query;
                Task::none()
            }
            Message::RepoSelected(repo) => {
                self.active_section = SidebarSection::Repositories;
                self.selected_repo = repo;
                operation::snap_to(pr_list_scroll_id(), RelativeOffset::START)
            }
            Message::ClearFilters => {
                self.selected_repo = None;
                self.search_query.clear();
                self.repo_search_query.clear();
                operation::snap_to(pr_list_scroll_id(), RelativeOffset::START)
            }

            // === User PR Fetching ===
            Message::FetchPrs => {
                self.sync_active_session_id();
                self.persist_config();
                self.detail_cache.clear();
                if self.active_section == SidebarSection::NeedReview
                    && !self.watched_repos.is_empty()
                {
                    Task::batch([
                        self.start_fetch_prs(false),
                        self.start_poll_watched_repos(),
                    ])
                } else {
                    self.start_fetch_prs(false)
                }
            }
            Message::LoadMorePrs => self.start_fetch_prs(true),
            Message::PrsLoaded {
                request_id,
                append,
                result,
            } => {
                if request_id != self.list_request_id {
                    return Task::none();
                }

                match result {
                    Ok(page) => {
                        self.rate_limit = page.rate_limit;
                        self.total_count = page.total_count;
                        self.has_next_page = page.has_next_page;
                        self.end_cursor = page.end_cursor;

                        if append {
                            let existing_keys: HashSet<PrKey> =
                                self.all_prs.iter().map(|p| p.key.clone()).collect();
                            for pr in page.prs {
                                if !existing_keys.contains(&pr.key) {
                                    self.all_prs.push(pr);
                                }
                            }
                        } else {
                            self.all_prs = page.prs;
                        }
                        self.repos = group_by_repo(&self.all_prs);

                        if !page.warnings.is_empty() {
                            self.set_notice(
                                NoticeKind::Warning,
                                format!(
                                    "Partial GitHub GraphQL warning: {}",
                                    page.warnings.join("; ")
                                ),
                            );
                        } else if self
                            .notice_banner
                            .as_ref()
                            .is_some_and(|n| n.kind == NoticeKind::Warning)
                        {
                            self.notice_banner = None;
                        }

                        if let Some(selected) = &self.selected_repo
                            && !self.all_prs.iter().any(|pr| &pr.repo == selected)
                        {
                            self.selected_repo = None;
                        }

                        self.status = LoadStatus::Idle;
                    }
                    Err(ApiError::Unauthorized) => {
                        self.status = LoadStatus::Error(ApiError::Unauthorized.to_string());
                        self.auth_error = Some(ApiError::Unauthorized.to_string());
                        self.show_auth_panel = true;
                    }
                    Err(err) => {
                        self.status = LoadStatus::Error(err.to_string());
                        if !self.all_prs.is_empty() {
                            self.set_notice(NoticeKind::Warning, err.to_string());
                        }
                    }
                }
                Task::none()
            }

            // === Need Review / Watched Repos ===
            Message::WatchRepoInputChanged(val) => {
                self.watch_repo_input = val;
                self.watch_repo_error = None;
                Task::none()
            }
            Message::AddWatchedRepo => {
                let raw = self.watch_repo_input.trim().to_string();
                if raw.is_empty() {
                    return Task::none();
                }
                match normalize_repo_input(&raw) {
                    Ok(repo) => {
                        self.watch_repo_input.clear();
                        self.watch_repo_error = None;
                        self.register_watched_repo(repo)
                    }
                    Err(err) => {
                        if let Some(best_match) = self.fuzzy_watch_suggestions(1).into_iter().next()
                        {
                            self.watch_repo_input.clear();
                            self.watch_repo_error = None;
                            self.register_watched_repo(best_match)
                        } else {
                            self.watch_repo_error = Some(err);
                            Task::none()
                        }
                    }
                }
            }
            Message::QuickWatchRepo(repo) => {
                self.watch_repo_input.clear();
                self.watch_repo_error = None;
                self.register_watched_repo(repo)
            }
            Message::RemoveWatchedRepo(repo) => {
                self.watched_repos
                    .retain(|r| !r.as_str().eq_ignore_ascii_case(repo.as_str()));
                self.watch_initialized_repos
                    .retain(|r| !r.as_str().eq_ignore_ascii_case(repo.as_str()));
                self.watch_prs
                    .retain(|pr| !pr.repo.as_str().eq_ignore_ascii_case(repo.as_str()));
                self.seen_watch_prs.retain(|k| {
                    !format!("{}/{}", k.owner, k.repo).eq_ignore_ascii_case(repo.as_str())
                });
                self.unseen_watch_prs.retain(|k| {
                    !format!("{}/{}", k.owner, k.repo).eq_ignore_ascii_case(repo.as_str())
                });
                if self.watched_repos.is_empty() {
                    self.watch_status = LoadStatus::Idle;
                    self.watch_last_checked = None;
                }
                self.persist_config();
                Task::none()
            }
            Message::ToggleNotifyOnNewPr(enabled) => {
                self.notify_on_new_pr = enabled;
                self.persist_config();
                Task::none()
            }
            Message::ToggleWatchExcludeDrafts(exclude) => {
                self.watch_exclude_drafts = exclude;
                self.persist_config();
                Task::none()
            }
            Message::PollWatchedRepos => {
                if self.auth.is_some()
                    && !self.watched_repos.is_empty()
                    && !matches!(self.watch_status, LoadStatus::Loading)
                {
                    self.start_poll_watched_repos()
                } else {
                    Task::none()
                }
            }
            Message::WatchedPrsLoaded {
                request_id,
                polled_repos,
                result,
            } => {
                if request_id != self.watch_request_id {
                    return Task::none();
                }
                match result {
                    Ok(WatchedPrsPage {
                        prs,
                        rate_limit,
                        warnings,
                    }) => {
                        if rate_limit.is_some() {
                            self.rate_limit = rate_limit;
                        }
                        self.watch_last_checked = Some(Utc::now());
                        self.watch_status = LoadStatus::Idle;

                        let mut newly_opened = Vec::new();

                        for pr in &prs {
                            let repo_initialized = self
                                .watch_initialized_repos
                                .iter()
                                .any(|r| r.as_str().eq_ignore_ascii_case(pr.repo.as_str()));
                            if repo_initialized && !self.seen_watch_prs.contains(&pr.key) {
                                let skip_mine = self.is_my_pr(pr);
                                let skip_draft = self.watch_exclude_drafts && pr.is_draft;
                                if !skip_mine && !skip_draft {
                                    newly_opened.push(pr.clone());
                                    self.unseen_watch_prs.insert(pr.key.clone());
                                }
                            }
                            self.seen_watch_prs.insert(pr.key.clone());
                        }

                        // Drop unseen badges for PRs that are no longer open or belong to us
                        let open_other_keys: HashSet<PrKey> = prs
                            .iter()
                            .filter(|p| !self.is_my_pr(p))
                            .map(|p| p.key.clone())
                            .collect();
                        self.unseen_watch_prs
                            .retain(|k| open_other_keys.contains(k));

                        for repo in polled_repos {
                            self.watch_initialized_repos.insert(repo);
                        }

                        self.watch_prs = prs;

                        if !warnings.is_empty() {
                            self.set_notice(
                                NoticeKind::Warning,
                                format!("Watched repos warning: {}", warnings.join("; ")),
                            );
                        }

                        if !newly_opened.is_empty() {
                            let banner_msg = if newly_opened.len() == 1 {
                                let p = &newly_opened[0];
                                format!(
                                    "New PR opened in {} #{}: {} (@{})",
                                    p.repo.as_str(),
                                    p.number,
                                    p.title,
                                    p.author
                                )
                            } else {
                                format!(
                                    "{} new PRs opened in your watched repositories!",
                                    newly_opened.len()
                                )
                            };
                            self.set_notice(NoticeKind::Info, banner_msg);

                            if self.notify_on_new_pr {
                                return Task::perform(
                                    notify::notify_new_prs(newly_opened),
                                    |result| Message::NotificationFinished {
                                        is_test: false,
                                        result,
                                    },
                                );
                            }
                        }
                        Task::none()
                    }
                    Err(ApiError::Unauthorized) => {
                        self.watch_status = LoadStatus::Error(ApiError::Unauthorized.to_string());
                        self.auth_error = Some(ApiError::Unauthorized.to_string());
                        self.show_auth_panel = true;
                        Task::none()
                    }
                    Err(err) => {
                        self.watch_status = LoadStatus::Error(err.to_string());
                        Task::none()
                    }
                }
            }
            Message::MarkAllWatchedSeen => {
                self.unseen_watch_prs.clear();
                Task::none()
            }
            Message::SendTestNotification => Task::perform(
                notify::send_notification(
                    "Wavr — Need Review".to_string(),
                    format!(
                        "Watching {} {}",
                        self.watched_repos.len(),
                        if self.watched_repos.len() == 1 {
                            "repository"
                        } else {
                            "repositories"
                        }
                    ),
                    "You will receive a Mac notification whenever a new PR opens.".to_string(),
                ),
                |result| Message::NotificationFinished {
                    is_test: true,
                    result,
                },
            ),
            Message::NotificationFinished { is_test, result } => {
                match result {
                    Ok(()) if is_test => {
                        self.set_notice(
                            NoticeKind::Success,
                            "Test notification sent to macOS Notification Center.",
                        );
                    }
                    Err(err) => {
                        self.set_notice(NoticeKind::Warning, err);
                    }
                    Ok(()) => {}
                }
                Task::none()
            }

            // === Opened PR Detail & Diffs ===
            Message::OpenPr(key) => {
                self.highlighted_pr = Some(key.clone());
                self.unseen_watch_prs.remove(&key);
                let same_pr = self.opened_pr.as_ref().is_some_and(|o| o.key == key);
                if same_pr {
                    return Task::none();
                }

                let scroll_reset =
                    operation::snap_to(pr_detail_scroll_id(), RelativeOffset::START);

                if let Some(cached) = self.detail_cache.get(&key).cloned() {
                    let expanded = self
                        .opened_pr
                        .as_ref()
                        .map(|o| o.expanded)
                        .unwrap_or(false);
                    self.opened_pr = Some(OpenedPrState::from_detail(
                        cached,
                        DetailTab::Overview,
                        expanded,
                        String::new(),
                        HashSet::new(),
                        self.default_merge_method,
                    ));
                    return scroll_reset;
                }

                let mut state = OpenedPrState::loading(key.clone());
                state.merge_method = self.default_merge_method;
                if let Some(prev) = &self.opened_pr {
                    state.expanded = prev.expanded;
                }
                self.opened_pr = Some(state);
                Task::batch([scroll_reset, self.start_fetch_pr_detail(key)])
            }
            Message::RefreshOpenedPr => {
                let Some(opened) = &mut self.opened_pr else {
                    return Task::none();
                };
                let key = opened.key.clone();
                self.detail_cache.remove(&key);
                opened.loading = true;
                opened.error = None;
                self.start_fetch_pr_detail(key)
            }
            Message::ClosePr => {
                self.detail_request_id = self.detail_request_id.wrapping_add(1);
                self.opened_pr = None;
                Task::none()
            }
            Message::ToggleExpandPr => {
                if let Some(opened) = &mut self.opened_pr {
                    opened.expanded = !opened.expanded;
                }
                Task::none()
            }
            Message::DetailTabSelected(tab) => {
                if let Some(opened) = &mut self.opened_pr {
                    if opened.active_tab == tab {
                        return Task::none();
                    }
                    opened.active_tab = tab;
                    return operation::snap_to(pr_detail_scroll_id(), RelativeOffset::START);
                }
                Task::none()
            }
            Message::FilesFilterChanged(query) => {
                if let Some(opened) = &mut self.opened_pr {
                    opened.files_filter = query;
                }
                Task::none()
            }
            Message::ToggleFileDiff(path) => {
                if let Some(opened) = &mut self.opened_pr
                    && !opened.expanded_files.remove(&path)
                {
                    opened.expanded_files.insert(path);
                }
                Task::none()
            }
            Message::ExpandAllFiles => {
                if let Some(opened) = &mut self.opened_pr
                    && let Some(detail) = &opened.detail
                {
                    let needle = opened.files_filter.trim().to_lowercase();
                    for file in &detail.files {
                        if needle.is_empty() || file.path.to_lowercase().contains(&needle) {
                            opened.expanded_files.insert(file.path.clone());
                        }
                    }
                }
                Task::none()
            }
            Message::CollapseAllFiles => {
                if let Some(opened) = &mut self.opened_pr {
                    opened.expanded_files.clear();
                }
                Task::none()
            }
            Message::PromptPrConfirm(confirm) => {
                if let Some(opened) = &mut self.opened_pr
                    && opened.action_in_flight.is_none()
                {
                    opened.pending_confirm = Some(confirm);
                    opened.action_error = None;
                }
                Task::none()
            }
            Message::CancelPrConfirm => {
                if let Some(opened) = &mut self.opened_pr {
                    opened.pending_confirm = None;
                }
                Task::none()
            }
            Message::MergeMethodSelected(method) => {
                if let Some(opened) = &mut self.opened_pr {
                    opened.merge_method = method;
                }
                Task::none()
            }
            Message::ConfirmPrAction => {
                let Some(opened) = &self.opened_pr else {
                    return Task::none();
                };
                let action = match opened.pending_confirm {
                    Some(PendingPrConfirm::Merge) => PrAction::Merge(opened.merge_method),
                    Some(PendingPrConfirm::Close) => PrAction::Close,
                    None => return Task::none(),
                };
                self.start_pr_action(action)
            }
            Message::RequestPrAction(action) => self.start_pr_action(action),
            Message::PrActionCompleted {
                key,
                action,
                result,
            } => {
                match result {
                    Ok(()) => {
                        self.set_notice(NoticeKind::Success, action.success_message(&key));
                        self.detail_cache.remove(&key);

                        if matches!(action, PrAction::Merge(_) | PrAction::Close) {
                            self.watch_prs.retain(|p| p.key != key);
                            self.unseen_watch_prs.remove(&key);
                        }

                        if let Some(opened) = &mut self.opened_pr
                            && opened.key == key
                        {
                            opened.action_in_flight = None;
                            opened.pending_confirm = None;
                            opened.action_error = None;
                            opened.loading = true;
                            return self.start_fetch_pr_detail(key);
                        }
                    }
                    Err(ApiError::Unauthorized) => {
                        if let Some(opened) = &mut self.opened_pr
                            && opened.key == key
                        {
                            opened.action_in_flight = None;
                        }
                        self.auth_error = Some(ApiError::Unauthorized.to_string());
                        self.show_auth_panel = true;
                    }
                    Err(err) => {
                        if let Some(opened) = &mut self.opened_pr
                            && opened.key == key
                        {
                            opened.action_in_flight = None;
                            opened.pending_confirm = None;
                            opened.action_error = Some(err.to_string());
                        } else {
                            self.set_notice(NoticeKind::Warning, err.to_string());
                        }
                    }
                }
                Task::none()
            }
            Message::PrDetailLoaded {
                request_id,
                key,
                result,
            } => {
                if request_id != self.detail_request_id {
                    return Task::none();
                }
                let Some(opened) = &mut self.opened_pr else {
                    return Task::none();
                };
                if opened.key != key {
                    return Task::none();
                }

                match result {
                    Ok((detail, rate_limit)) => {
                        let detail = *detail;
                        if rate_limit.is_some() {
                            self.rate_limit = rate_limit;
                        }
                        if let Some(existing) = self.all_prs.iter_mut().find(|p| p.key == key) {
                            *existing = detail.summary.clone();
                        }
                        if let Some(existing) = self.watch_prs.iter_mut().find(|p| p.key == key) {
                            *existing = detail.summary.clone();
                        }
                        self.detail_cache.insert(key, detail.clone());
                        let active_tab = opened.active_tab;
                        let expanded = opened.expanded;
                        let files_filter = opened.files_filter.clone();
                        let expanded_files = opened.expanded_files.clone();
                        let merge_method = opened.merge_method;
                        self.opened_pr = Some(OpenedPrState::from_detail(
                            detail,
                            active_tab,
                            expanded,
                            files_filter,
                            expanded_files,
                            merge_method,
                        ));
                    }
                    Err(err) => {
                        opened.loading = false;
                        opened.error = Some(err.to_string());
                    }
                }
                Task::none()
            }
            Message::MarkdownLinkClicked(uri) => {
                self.open_external_url(&uri);
                Task::none()
            }
            Message::OpenExternalUrl(url) => {
                self.open_external_url(&url);
                Task::none()
            }
            Message::CopyText { label, value } => {
                self.set_notice(NoticeKind::Success, format!("Copied {label}: {value}"));
                iced::clipboard::write(value)
            }
            Message::DismissNotice => {
                self.notice_banner = None;
                Task::none()
            }
            Message::KeyCommand(cmd) => self.handle_key_command(cmd),
        }
    }

    fn handle_key_command(&mut self, cmd: KeyCommand) -> Task<Message> {
        if cmd == KeyCommand::ToggleSettings && self.auth.is_some() {
            return self.update(Message::ToggleSettingsPanel);
        }
        if self.show_settings_panel {
            if cmd == KeyCommand::Escape {
                self.show_settings_panel = false;
            }
            return Task::none();
        }
        if self.show_session_panel {
            if cmd == KeyCommand::Escape {
                self.show_session_panel = false;
                self.session_error = None;
            }
            return Task::none();
        }
        if self.show_server_panel {
            if cmd == KeyCommand::Escape {
                self.show_server_panel = false;
                self.server_error = None;
            }
            return Task::none();
        }
        if self.show_auth_panel || self.auth.is_none() {
            if cmd == KeyCommand::Escape && self.auth.is_some() {
                self.show_auth_panel = false;
                self.auth_error = None;
            }
            return Task::none();
        }

        match cmd {
            KeyCommand::Escape => {
                if let Some(opened) = &mut self.opened_pr
                    && opened.pending_confirm.is_some()
                {
                    opened.pending_confirm = None;
                    Task::none()
                } else if self.opened_pr.is_some() {
                    self.update(Message::ClosePr)
                } else if !self.search_query.is_empty() {
                    self.search_query.clear();
                    Task::none()
                } else if self.notice_banner.is_some() {
                    self.notice_banner = None;
                    Task::none()
                } else {
                    Task::none()
                }
            }
            KeyCommand::Refresh => {
                if self.active_section == SidebarSection::NeedReview {
                    self.update(Message::PollWatchedRepos)
                } else if !matches!(self.status, LoadStatus::Loading)
                    && !self.username_input.trim().is_empty()
                {
                    self.update(Message::FetchPrs)
                } else {
                    Task::none()
                }
            }
            KeyCommand::FocusSearch => operation::focus(search_input_id()),
            KeyCommand::FocusUsername => Task::batch([
                operation::focus(username_input_id()),
                operation::select_all(username_input_id()),
            ]),
            KeyCommand::ToggleSidebar => {
                self.sidebar_visible = !self.sidebar_visible;
                Task::none()
            }
            KeyCommand::PrevSession => self.cycle_session(-1),
            KeyCommand::NextSession => self.cycle_session(1),
            KeyCommand::ToggleSettings => self.update(Message::ToggleSettingsPanel),
            KeyCommand::SelectNextPr | KeyCommand::SelectPrevPr => {
                let visible_keys: Vec<PrKey> = match self.active_section {
                    SidebarSection::Repositories => filter_prs(
                        &self.all_prs,
                        self.selected_repo.as_ref(),
                        &self.search_query,
                    )
                    .into_iter()
                    .map(|pr| pr.key.clone())
                    .collect(),
                    SidebarSection::NeedReview => self
                        .visible_watch_prs()
                        .into_iter()
                        .map(|pr| pr.key.clone())
                        .collect(),
                };

                if visible_keys.is_empty() {
                    return Task::none();
                }

                let current = self
                    .highlighted_pr
                    .as_ref()
                    .or_else(|| self.opened_pr.as_ref().map(|o| &o.key));

                let next_idx = match current.and_then(|k| visible_keys.iter().position(|v| v == k))
                {
                    Some(idx) => {
                        if cmd == KeyCommand::SelectNextPr {
                            (idx + 1).min(visible_keys.len() - 1)
                        } else {
                            idx.saturating_sub(1)
                        }
                    }
                    None => 0,
                };

                let target_key = visible_keys[next_idx].clone();
                self.highlighted_pr = Some(target_key.clone());

                if self.opened_pr.is_some() {
                    self.update(Message::OpenPr(target_key))
                } else {
                    Task::none()
                }
            }
            KeyCommand::OpenHighlightedPr => {
                if let Some(key) = self.highlighted_pr.clone() {
                    self.update(Message::OpenPr(key))
                } else {
                    let first = match self.active_section {
                        SidebarSection::Repositories => filter_prs(
                            &self.all_prs,
                            self.selected_repo.as_ref(),
                            &self.search_query,
                        )
                        .first()
                        .map(|pr| pr.key.clone()),
                        SidebarSection::NeedReview => {
                            self.visible_watch_prs().first().map(|pr| pr.key.clone())
                        }
                    };
                    if let Some(key) = first {
                        self.update(Message::OpenPr(key))
                    } else {
                        Task::none()
                    }
                }
            }
            KeyCommand::SelectTab(tab) => {
                if self.opened_pr.is_some() {
                    self.update(Message::DetailTabSelected(tab))
                } else {
                    Task::none()
                }
            }
            KeyCommand::ToggleExpandPr => {
                if self.opened_pr.is_some() {
                    self.update(Message::ToggleExpandPr)
                } else {
                    Task::none()
                }
            }
        }
    }

    pub fn view(&self) -> Element<'_, Message> {
        if self.show_settings_panel {
            return ui::settings_view::view(self);
        }

        if self.show_session_panel {
            return ui::session_view::view(self);
        }

        if self.show_server_panel {
            return ui::server_view::view(self);
        }

        if self.auth_resolving && self.auth.is_none() {
            return container(
                column![
                    iced::widget::text("wavr")
                        .size(22)
                        .color(ui::theme::palette().color_accent),
                    iced::widget::text(format!(
                        "Connecting to {}...",
                        self.active_server.name
                    ))
                    .size(14)
                    .color(ui::theme::palette().text_muted),
                ]
                .spacing(8)
                .align_x(iced::Alignment::Center),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(ui::theme::workspace_style)
            .into();
        }

        if self.show_auth_panel || self.auth.is_none() {
            return ui::auth_view::view(self);
        }

        let top = ui::top_bar::view(self);

        let left_pane: Element<'_, Message> = match self.active_section {
            SidebarSection::Repositories => {
                let visible_prs = filter_prs(
                    &self.all_prs,
                    self.selected_repo.as_ref(),
                    &self.search_query,
                );
                ui::pr_list::view(self, visible_prs)
            }
            SidebarSection::NeedReview => {
                let visible_watch = self.visible_watch_prs();
                ui::need_review::view(self, visible_watch)
            }
        };

        let find_fallback = |key: &PrKey| {
            self.all_prs
                .iter()
                .find(|pr| &pr.key == key)
                .or_else(|| self.watch_prs.iter().find(|pr| &pr.key == key))
        };

        let center_right: Element<'_, Message> = match &self.opened_pr {
            Some(opened) if opened.expanded => {
                let fallback = find_fallback(&opened.key);
                let is_mine = opened
                    .detail
                    .as_ref()
                    .map(|d| self.is_my_pr(&d.summary))
                    .or_else(|| fallback.map(|s| self.is_my_pr(s)))
                    .unwrap_or(false);
                container(ui::pr_detail::view(opened, fallback, is_mine))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .clip(true)
                    .into()
            }
            Some(opened) => {
                let fallback = find_fallback(&opened.key);
                let is_mine = opened
                    .detail
                    .as_ref()
                    .map(|d| self.is_my_pr(&d.summary))
                    .or_else(|| fallback.map(|s| self.is_my_pr(s)))
                    .unwrap_or(false);
                row![
                    container(left_pane)
                        .width(Length::FillPortion(5))
                        .height(Length::Fill)
                        .clip(true),
                    container(ui::pr_detail::view(opened, fallback, is_mine))
                        .width(Length::FillPortion(6))
                        .height(Length::Fill)
                        .clip(true),
                ]
                .spacing(12)
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
            }
            None => container(left_pane)
                .width(Length::Fill)
                .height(Length::Fill)
                .clip(true)
                .into(),
        };

        let workspace = container(center_right)
            .padding(14)
            .width(Length::Fill)
            .height(Length::Fill)
            .clip(true)
            .style(ui::theme::workspace_style);

        let main_area = if self.sidebar_visible {
            row![
                ui::repo_sidebar::view(self),
                rule::vertical(1).style(ui::theme::rule_style),
                workspace,
            ]
            .width(Length::Fill)
            .height(Length::Fill)
        } else {
            row![workspace].width(Length::Fill).height(Length::Fill)
        };

        column![
            top,
            rule::horizontal(1).style(ui::theme::rule_style),
            main_area,
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    fn set_notice(&mut self, kind: NoticeKind, message: impl Into<String>) {
        self.notice_banner = Some(Notice {
            message: message.into(),
            kind,
        });
    }

    fn upsert_session(&mut self, session: Session) {
        if let Some(existing) = self.sessions.iter_mut().find(|s| s.id == session.id) {
            *existing = session;
        } else {
            self.sessions.push(session);
        }
    }

    fn sync_active_session_id(&mut self) {
        let trimmed = self.username_input.trim().trim_start_matches('@');
        if trimmed.is_empty() {
            self.active_session_id = None;
            return;
        }
        let expected_id = Session::make_id(&self.active_server.base_url, trimmed);
        if self.sessions.iter().any(|s| s.id == expected_id) {
            self.active_session_id = Some(expected_id);
        } else {
            self.active_session_id = None;
        }
    }

    fn update_active_session_filters(&mut self) {
        if let Some(id) = self.active_session_id.as_deref()
            && let Some(sess) = self.sessions.iter_mut().find(|s| s.id == id)
        {
            sess.scope = Some(self.scope);
            sess.state = Some(self.state_filter);
        }
    }

    fn cycle_session(&mut self, delta: i8) -> Task<Message> {
        if self.sessions.is_empty() {
            return Task::none();
        }
        let len = self.sessions.len();
        let next_idx = match self
            .active_session_id
            .as_deref()
            .and_then(|id| self.sessions.iter().position(|s| s.id == id))
        {
            Some(idx) => {
                if delta >= 0 {
                    (idx + 1) % len
                } else {
                    (idx + len - 1) % len
                }
            }
            None => 0,
        };
        let target = self.sessions[next_idx].clone();
        self.activate_session(target)
    }

    fn activate_session(&mut self, session: Session) -> Task<Message> {
        let Some(target_server) = self
            .servers
            .iter()
            .find(|s| s.base_url == session.server_base_url)
            .cloned()
        else {
            self.set_notice(
                NoticeKind::Warning,
                format!(
                    "Server '{}' for session '{}' is no longer configured.",
                    session.server_base_url, session.label
                ),
            );
            return Task::none();
        };

        // Fast path: switching user on the SAME server reuses existing auth token & watched repos
        if target_server.base_url == self.active_server.base_url {
            self.active_session_id = Some(session.id.clone());
            self.username_input = session.username;
            if let Some(scope) = session.scope {
                self.scope = scope;
            }
            if let Some(state) = session.state {
                self.state_filter = state;
            }
            self.selected_repo = None;
            self.highlighted_pr = None;
            self.opened_pr = None;
            self.detail_cache.clear();
            self.persist_config();
            return self.start_fetch_prs(false);
        }

        // Cross-server switch
        self.switch_server(target_server, Some(session))
    }

    fn switch_server(&mut self, server: GitHubServer, session: Option<Session>) -> Task<Message> {
        self.active_server = server;
        self.auth = None;
        self.viewer_login = None;
        self.auth_error = None;
        self.token_input.clear();

        if let Some(sess) = session {
            self.active_session_id = Some(sess.id);
            self.username_input = sess.username;
            if let Some(scope) = sess.scope {
                self.scope = scope;
            }
            if let Some(state) = sess.state {
                self.state_filter = state;
            }
        } else {
            self.username_input = self
                .config
                .username_for_server(&self.active_server)
                .unwrap_or_default();
            self.sync_active_session_id();
        }

        self.active_query_signature = None;
        self.all_prs.clear();
        self.repos.clear();
        self.total_count = 0;
        self.has_next_page = false;
        self.end_cursor = None;
        self.selected_repo = None;
        self.highlighted_pr = None;
        self.opened_pr = None;
        self.detail_cache.clear();
        self.rate_limit = None;
        self.notice_banner = None;
        self.status = LoadStatus::Idle;

        // Swap watched repos for the new server
        self.accessible_repos.clear();
        self.accessible_repos_loading = false;
        self.watched_repos = self.config.watched_repos_for_server(&self.active_server);
        self.watch_prs.clear();
        self.watch_status = LoadStatus::Idle;
        self.watch_last_checked = None;
        self.watch_initialized_repos.clear();
        self.seen_watch_prs.clear();
        self.unseen_watch_prs.clear();

        // Invalidate in-flight requests from the previous server
        self.list_request_id = self.list_request_id.wrapping_add(1);
        self.detail_request_id = self.detail_request_id.wrapping_add(1);
        self.watch_request_id = self.watch_request_id.wrapping_add(1);

        self.persist_config();
        self.start_resolve_auth()
    }

    fn register_watched_repo(&mut self, repo: RepoId) -> Task<Message> {
        if self
            .watched_repos
            .iter()
            .any(|existing| existing.as_str().eq_ignore_ascii_case(repo.as_str()))
        {
            self.set_notice(
                NoticeKind::Info,
                format!("Already watching {}.", repo.as_str()),
            );
            return Task::none();
        }

        self.watched_repos.push(repo.clone());
        self.persist_config();
        self.set_notice(
            NoticeKind::Success,
            format!(
                "Watching {} — you'll get a Mac notification when new PRs open.",
                repo.as_str()
            ),
        );

        if self.auth.is_some() {
            self.start_poll_watched_repos()
        } else {
            Task::none()
        }
    }

    fn start_resolve_auth(&mut self) -> Task<Message> {
        self.auth_resolving = true;
        self.auth_request_id = self.auth_request_id.wrapping_add(1);
        let request_id = self.auth_request_id;
        let server = self.active_server.clone();
        Task::perform(resolve_auth(server), move |auth| Message::AuthResolved {
            request_id,
            auth,
        })
    }

    fn fetch_viewer_task(&self) -> Task<Message> {
        let Some(auth) = &self.auth else {
            return Task::none();
        };
        let request_id = self.auth_request_id;
        let server = self.active_server.clone();
        let token = auth.token.clone();
        Task::perform(
            async move {
                let client = GitHubGraphQlClient::for_server(&server, token)?;
                client.fetch_viewer_login().await
            },
            move |result| Message::ViewerLoaded { request_id, result },
        )
    }

    fn fetch_accessible_repos_task(&self) -> Task<Message> {
        let Some(auth) = &self.auth else {
            return Task::none();
        };
        let request_id = self.auth_request_id;
        let server = self.active_server.clone();
        let token = auth.token.clone();
        Task::perform(
            async move {
                let client = GitHubGraphQlClient::for_server(&server, token)?;
                client.fetch_accessible_repos().await
            },
            move |result| Message::AccessibleReposLoaded { request_id, result },
        )
    }

    fn start_fetch_prs(&mut self, append: bool) -> Task<Message> {
        let Some(auth) = &self.auth else {
            self.show_auth_panel = true;
            return Task::none();
        };
        let username = self.username_input.trim();
        if username.is_empty() {
            return Task::none();
        }

        let search_query = build_search_query(username, self.scope, self.state_filter);
        let cursor = if append {
            self.end_cursor.clone()
        } else {
            None
        };

        let mut scroll_reset = Task::none();
        if !append && self.active_query_signature.as_deref() != Some(search_query.as_str()) {
            self.all_prs.clear();
            self.repos.clear();
            self.total_count = 0;
            self.has_next_page = false;
            self.end_cursor = None;
            self.selected_repo = None;
            self.highlighted_pr = None;
            self.opened_pr = None;
            self.active_query_signature = Some(search_query.clone());
            scroll_reset = operation::snap_to(pr_list_scroll_id(), RelativeOffset::START);
        }

        self.list_request_id = self.list_request_id.wrapping_add(1);
        let request_id = self.list_request_id;
        self.status = LoadStatus::Loading;

        let server = self.active_server.clone();
        let token = auth.token.clone();
        let fetch = Task::perform(
            async move {
                let client = GitHubGraphQlClient::for_server(&server, token)?;
                client.fetch_user_prs(&search_query, cursor.as_deref()).await
            },
            move |result| Message::PrsLoaded {
                request_id,
                append,
                result,
            },
        );

        Task::batch([scroll_reset, fetch])
    }

    fn start_poll_watched_repos(&mut self) -> Task<Message> {
        let Some(auth) = &self.auth else {
            return Task::none();
        };
        if self.watched_repos.is_empty() {
            return Task::none();
        }

        self.watch_request_id = self.watch_request_id.wrapping_add(1);
        let request_id = self.watch_request_id;
        self.watch_status = LoadStatus::Loading;

        let server = self.active_server.clone();
        let token = auth.token.clone();
        let repos = self.watched_repos.clone();
        let polled_repos = repos.clone();

        Task::perform(
            async move {
                let client = GitHubGraphQlClient::for_server(&server, token)?;
                client.fetch_watched_repos_prs(&repos).await
            },
            move |result| Message::WatchedPrsLoaded {
                request_id,
                polled_repos,
                result,
            },
        )
    }

    fn start_fetch_pr_detail(&mut self, key: PrKey) -> Task<Message> {
        let Some(auth) = &self.auth else {
            self.show_auth_panel = true;
            return Task::none();
        };

        self.detail_request_id = self.detail_request_id.wrapping_add(1);
        let request_id = self.detail_request_id;
        let server = self.active_server.clone();
        let token = auth.token.clone();
        let req_key = key.clone();

        Task::perform(
            async move {
                let client = GitHubGraphQlClient::for_server(&server, token)?;
                let (detail, rate_limit) = client.fetch_pr_detail(&req_key).await?;
                Ok((Box::new(detail), rate_limit))
            },
            move |result| Message::PrDetailLoaded {
                request_id,
                key,
                result,
            },
        )
    }

    fn start_pr_action(&mut self, action: PrAction) -> Task<Message> {
        let Some(auth) = &self.auth else {
            self.show_auth_panel = true;
            return Task::none();
        };

        let Some(opened) = &self.opened_pr else {
            return Task::none();
        };
        if opened.action_in_flight.is_some() {
            return Task::none();
        }

        let key = opened.key.clone();
        let pr_id = opened
            .detail
            .as_ref()
            .map(|d| d.summary.id.clone())
            .or_else(|| {
                self.all_prs
                    .iter()
                    .chain(self.watch_prs.iter())
                    .find(|p| p.key == key)
                    .map(|p| p.id.clone())
            });

        let Some(pull_request_id) = pr_id else {
            if let Some(opened) = &mut self.opened_pr {
                opened.action_error =
                    Some("Pull request ID not loaded yet. Wait for details to finish loading.".to_string());
            }
            return Task::none();
        };

        if let Some(opened) = &mut self.opened_pr {
            opened.action_in_flight = Some(action);
            opened.pending_confirm = None;
            opened.action_error = None;
        }

        let server = self.active_server.clone();
        let token = auth.token.clone();

        Task::perform(
            async move {
                let client = GitHubGraphQlClient::for_server(&server, token)?;
                client.perform_pr_action(&pull_request_id, action).await
            },
            move |result| Message::PrActionCompleted {
                key,
                action,
                result,
            },
        )
    }

    fn open_external_url(&mut self, url: &str) {
        if !(url.starts_with("https://") || url.starts_with("http://")) {
            self.set_notice(NoticeKind::Warning, format!("Blocked non-HTTP URL: {url}"));
            return;
        }
        if let Err(err) = open::that_detached(url) {
            self.set_notice(NoticeKind::Warning, format!("Could not open browser: {err}"));
        }
    }

    fn persist_config(&mut self) {
        let trimmed = self.username_input.trim();
        if trimmed.is_empty() {
            self.config
                .server_usernames
                .remove(&self.active_server.base_url);
            if self.active_server.is_github_com() {
                self.config.last_username = None;
            }
        } else {
            self.config
                .server_usernames
                .insert(self.active_server.base_url.clone(), trimmed.to_string());
            if self.active_server.is_github_com() {
                self.config.last_username = Some(trimmed.to_string());
            }
        }
        self.config.default_scope = Some(self.scope);
        self.config.default_state = Some(self.state_filter);
        self.config.servers = self
            .servers
            .iter()
            .filter(|s| !s.is_github_com())
            .cloned()
            .collect();
        self.config.active_server_url = Some(self.active_server.base_url.clone());

        self.config.sessions = self.sessions.clone();
        self.config.active_session_id = self.active_session_id.clone();

        if self.watched_repos.is_empty() {
            self.config
                .watched_repos
                .remove(&self.active_server.base_url);
        } else {
            self.config.watched_repos.insert(
                self.active_server.base_url.clone(),
                self.watched_repos
                    .iter()
                    .map(|r| r.as_str().to_string())
                    .collect(),
            );
        }
        self.config.notify_on_new_pr = self.notify_on_new_pr;
        self.config.watch_exclude_drafts = self.watch_exclude_drafts;
        self.config.watch_poll_seconds = self.watch_poll_interval.seconds();
        self.config.theme = self.theme_preset;
        self.config.default_merge_method = self.default_merge_method;
        self.config.sidebar_visible = self.sidebar_visible;

        let _ = self.config.save();
    }
}
