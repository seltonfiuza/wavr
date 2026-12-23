use std::fmt;
use std::process::Stdio;

use iced::futures::{SinkExt, Stream};
use iced::stream;
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::Command;

use crate::config::{AgentConfig, DEFAULT_AGENT_PROMPT};
use crate::domain::pr::PullRequestSummary;

const MAX_FOLLOWUP_HISTORY_CHARS: usize = 20_000;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ModelChoice {
    #[default]
    Default,
    Preset(String),
    Custom,
}

impl fmt::Display for ModelChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Default => f.write_str("Agent default"),
            Self::Preset(model) => f.write_str(model),
            Self::Custom => f.write_str("Custom model..."),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModelOverride {
    pub choice: ModelChoice,
    pub custom_input: String,
}

impl ModelOverride {
    pub fn effective_model(&self) -> Option<&str> {
        match &self.choice {
            ModelChoice::Default => None,
            ModelChoice::Preset(m) => {
                let trimmed = m.trim();
                (!trimmed.is_empty()).then_some(trimmed)
            }
            ModelChoice::Custom => {
                let trimmed = self.custom_input.trim();
                (!trimmed.is_empty()).then_some(trimmed)
            }
        }
    }

    pub fn is_custom(&self) -> bool {
        matches!(self.choice, ModelChoice::Custom)
    }
}

#[derive(Debug, Clone)]
pub enum AgentStreamEvent {
    Stdout(String),
    Stderr(String),
    Finished { error: Option<String> },
}

pub fn shell_quote(value: &str) -> String {
    let escaped = value.replace('\'', "'\\''");
    format!("'{escaped}'")
}

pub fn render_review_prompt(template: &str, pr: &PullRequestSummary) -> String {
    let base_tpl = if template.trim().is_empty() {
        DEFAULT_AGENT_PROMPT
    } else {
        template.trim()
    };

    base_tpl
        .replace("{repo}", pr.repo.as_str())
        .replace("{number}", &pr.number.to_string())
        .replace("{title}", &pr.title)
        .replace("{url}", &pr.url)
        .replace("{branch}", &pr.head_ref)
        .replace("{base}", &pr.base_ref)
        .replace("{author}", &pr.author)
}

fn detect_binary_name(raw_cmd: &str) -> Option<String> {
    let tokens: Vec<&str> = raw_cmd.split_whitespace().collect();
    let cmd_idx = tokens.iter().position(|tok| !is_env_assignment(tok))?;
    let binary = tokens[cmd_idx]
        .rsplit('/')
        .next()
        .unwrap_or(tokens[cmd_idx])
        .to_ascii_lowercase();
    Some(binary)
}

pub fn model_choices_for_agent(agent: Option<&AgentConfig>) -> Vec<ModelChoice> {
    let mut choices = vec![ModelChoice::Default];

    // Only offer hardcoded shorthand presets for CLIs that resolve them across all backends.
    // Multi-provider CLIs like omp/pi resolve bare names like "haiku" to direct Anthropic,
    // which fails if the user uses another provider; for those, use Agent default or Custom.
    let presets: &[&str] = match agent
        .and_then(|a| detect_binary_name(&a.command))
        .as_deref()
    {
        Some("claude") => &[
            "sonnet",
            "opus",
            "haiku",
            "claude-sonnet-4-5",
            "claude-opus-4-1",
        ],
        Some("codex") => &["gpt-5.4", "gpt-5", "o3", "o4-mini"],
        _ => &[],
    };

    if let Some(configured) = agent
        .and_then(|a| a.model.as_deref())
        .map(str::trim)
        .filter(|m| !m.is_empty())
        && !presets.contains(&configured)
    {
        choices.push(ModelChoice::Preset(configured.to_string()));
    }

    for &preset in presets {
        choices.push(ModelChoice::Preset(preset.to_string()));
    }

    choices.push(ModelChoice::Custom);
    choices
}

pub fn custom_model_placeholder(agent: Option<&AgentConfig>) -> &'static str {
    match agent
        .and_then(|a| detect_binary_name(&a.command))
        .as_deref()
    {
        Some("omp" | "pi") => "provider/model (e.g. openai/gpt-5.2)...",
        Some("claude") => "Model ID (e.g. claude-sonnet-4-5)...",
        Some("codex") => "Model ID (e.g. o3, gpt-5.4)...",
        _ => "Model ID...",
    }
}

/// Ensure known interactive CLI agents run in non-interactive/print mode when invoked
/// inside Wavr's piped runner (e.g. bare `claude` -> `claude -p`, `codex` -> `codex exec`).
pub fn normalize_non_interactive_command(raw_cmd: &str) -> String {
    let trimmed = raw_cmd.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    let tokens: Vec<&str> = trimmed.split_whitespace().collect();
    if tokens.is_empty() {
        return String::new();
    }

    // Find the executable token, skipping leading KEY=VALUE environment assignments.
    let Some(cmd_idx) = tokens.iter().position(|tok| !is_env_assignment(tok)) else {
        return trimmed.to_string();
    };

    let binary = tokens[cmd_idx]
        .rsplit('/')
        .next()
        .unwrap_or(tokens[cmd_idx])
        .to_ascii_lowercase();
    let rest = &tokens[cmd_idx + 1..];

    let injected_flag = match binary.as_str() {
        "claude" | "cursor-agent" | "pi" | "omp" => {
            let has_print_flag = rest.iter().any(|t| *t == "-p" || *t == "--print");
            (!has_print_flag).then_some("-p")
        }
        "codex" => {
            let has_exec = rest.iter().any(|t| matches!(*t, "exec" | "review" | "e"));
            (!has_exec).then_some("exec")
        }
        _ => None,
    };

    let Some(flag) = injected_flag else {
        return trimmed.to_string();
    };

    let mut rebuilt = Vec::with_capacity(tokens.len() + 1);
    rebuilt.extend_from_slice(&tokens[..=cmd_idx]);
    rebuilt.push(flag);
    rebuilt.extend_from_slice(rest);
    rebuilt.join(" ")
}

/// Inject or replace a `--model` override in a normalized CLI command.
/// Supports explicit `{model}` placeholders or automatic `--model <value>` injection.
pub fn apply_model_override(cmd: &str, model: Option<&str>) -> String {
    let clean_model = model.map(str::trim).filter(|m| !m.is_empty());

    if cmd.contains("{model}") {
        if let Some(m) = clean_model {
            return cmd.replace("{model}", &shell_quote(m));
        }
        // Strip `--model {model}`, `-m {model}`, `--model={model}`, or bare `{model}` when using default
        let cleaned = cmd
            .replace("--model {model}", "")
            .replace("-m {model}", "")
            .replace("--model={model}", "")
            .replace("{model}", "");
        return cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    }

    let Some(m) = clean_model else {
        return cmd.to_string();
    };

    let tokens: Vec<&str> = cmd.split_whitespace().collect();
    if tokens.is_empty() {
        return cmd.to_string();
    }

    let quoted = shell_quote(m);

    // Replace existing --model / -m flag value if already present
    let mut replaced = Vec::with_capacity(tokens.len() + 2);
    let mut i = 0;
    let mut did_replace = false;
    while i < tokens.len() {
        let tok = tokens[i];
        if tok == "--model" || tok == "-m" {
            replaced.push(tok.to_string());
            replaced.push(quoted.clone());
            did_replace = true;
            // Skip the old model value if present
            if i + 1 < tokens.len() && !tokens[i + 1].starts_with('-') {
                i += 2;
            } else {
                i += 1;
            }
            continue;
        }
        if tok.starts_with("--model=") {
            replaced.push(format!("--model={quoted}"));
            did_replace = true;
            i += 1;
            continue;
        }
        replaced.push(tok.to_string());
        i += 1;
    }

    if did_replace {
        return replaced.join(" ");
    }

    // Otherwise inject `--model <quoted>` right after the binary (and subcommand like `exec` or `-p`)
    let Some(cmd_idx) = tokens.iter().position(|tok| !is_env_assignment(tok)) else {
        return cmd.to_string();
    };

    let mut insert_at = cmd_idx + 1;
    if let Some(&next) = tokens.get(insert_at)
        && matches!(next, "-p" | "--print" | "exec" | "review" | "e")
    {
        insert_at += 1;
    }

    let mut rebuilt: Vec<String> = Vec::with_capacity(tokens.len() + 2);
    rebuilt.extend(tokens[..insert_at].iter().map(|s| (*s).to_string()));
    rebuilt.push("--model".to_string());
    rebuilt.push(quoted);
    rebuilt.extend(tokens[insert_at..].iter().map(|s| (*s).to_string()));
    rebuilt.join(" ")
}

fn is_env_assignment(token: &str) -> bool {
    let Some((name, _val)) = token.split_once('=') else {
        return false;
    };
    !name.is_empty()
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !name.starts_with(|c: char| c.is_ascii_digit())
}

pub fn render_agent_command(
    agent: &AgentConfig,
    prompt: &str,
    pr: Option<&PullRequestSummary>,
    model_override: Option<&str>,
) -> String {
    let effective_model = model_override
        .map(str::trim)
        .filter(|m| !m.is_empty())
        .or_else(|| {
            agent
                .model
                .as_deref()
                .map(str::trim)
                .filter(|m| !m.is_empty())
        });

    let normalized = normalize_non_interactive_command(&agent.command);
    let cmd = apply_model_override(&normalized, effective_model);

    let has_placeholder = [
        "{prompt}", "{url}", "{repo}", "{number}", "{branch}", "{base}", "{title}", "{author}",
    ]
    .iter()
    .any(|ph| cmd.contains(ph));

    if has_placeholder {
        let mut out = cmd.replace("{prompt}", &shell_quote(prompt));
        if let Some(pr) = pr {
            out = out
                .replace("{url}", &shell_quote(&pr.url))
                .replace("{repo}", &shell_quote(pr.repo.as_str()))
                .replace("{number}", &pr.number.to_string())
                .replace("{branch}", &shell_quote(&pr.head_ref))
                .replace("{base}", &shell_quote(&pr.base_ref))
                .replace("{title}", &shell_quote(&pr.title))
                .replace("{author}", &shell_quote(&pr.author));
        }
        out
    } else {
        format!("{cmd} {}", shell_quote(prompt))
    }
}

/// Build a self-contained follow-up discussion prompt that works with every CLI agent
/// without relying on agent-specific session flags.
pub fn build_followup_prompt(
    pr: Option<&PullRequestSummary>,
    prior_turns: &[(String, String)],
    followup: &str,
) -> String {
    let mut prompt = String::new();
    prompt.push_str(
        "Continue this pull request review discussion concisely and directly answer the user's follow-up.\n\n",
    );

    if let Some(pr) = pr {
        prompt.push_str(&format!(
            "Pull Request: {}#{} — {}\nURL: {}\nBranch: {} -> {}\nAuthor: @{}\n\n",
            pr.repo.as_str(),
            pr.number,
            pr.title,
            pr.url,
            pr.head_ref,
            pr.base_ref,
            pr.author
        ));
    }

    if !prior_turns.is_empty() {
        // Keep the most recent turns within MAX_FOLLOWUP_HISTORY_CHARS so shell ARG_MAX is never exceeded.
        let mut selected: Vec<String> = Vec::new();
        let mut remaining_budget = MAX_FOLLOWUP_HISTORY_CHARS;

        for (user_msg, assistant_msg) in prior_turns.iter().rev() {
            let mut block = String::new();
            block.push_str("User:\n");
            block.push_str(user_msg.trim());
            block.push_str("\n\nAssistant:\n");
            let trimmed_reply = assistant_msg.trim();
            if trimmed_reply.is_empty() {
                block.push_str("(no response)");
            } else {
                block.push_str(trimmed_reply);
            }
            block.push('\n');

            let block_len = block.chars().count();
            if block_len <= remaining_budget {
                remaining_budget -= block_len;
                selected.push(block);
            } else if selected.is_empty() && remaining_budget > 200 {
                let truncated: String = block.chars().take(remaining_budget - 40).collect();
                selected.push(format!("{truncated}\n...[truncated]...\n"));
                break;
            } else {
                break;
            }
        }

        selected.reverse();
        prompt.push_str("Conversation so far:\n---\n");
        for (idx, block) in selected.iter().enumerate() {
            if idx > 0 {
                prompt.push_str("\n---\n");
            }
            prompt.push_str(block);
        }
        prompt.push_str("---\n\n");
    }

    prompt.push_str("User follow-up:\n");
    prompt.push_str(followup.trim());
    prompt
}

/// Detect known CLI startup diagnostic lines (such as Claude Code's `.claude/settings.local.json`
/// permission rule warnings) so they are routed to CLI logs even if emitted on stdout.
pub fn is_cli_diagnostic_line(line: &str) -> bool {
    let trimmed = line.trim_start();
    trimmed.starts_with("Permission allow rule (")
        || trimmed.starts_with("Permission deny rule (")
        || trimmed.starts_with("Permission ask rule (")
}

/// Split a stdout chunk into (clean_review_stdout, diagnostic_logs).
fn split_stdout_diagnostics(text: &str) -> (String, String) {
    if !text.contains("Permission ") {
        return (text.to_string(), String::new());
    }
    let mut clean_out = String::new();
    let mut diag_out = String::new();
    for segment in text.split_inclusive('\n') {
        if is_cli_diagnostic_line(segment) {
            diag_out.push_str(segment);
        } else {
            clean_out.push_str(segment);
        }
    }
    (clean_out, diag_out)
}

/// Strip ANSI CSI and OSC escape sequences so CLI agent output renders cleanly in the GUI.
pub fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();

    while let Some(ch) = chars.next() {
        if ch == '\x1b' {
            match chars.peek().copied() {
                // CSI sequence: ESC [ ... final_byte (0x40..=0x7E)
                Some('[') => {
                    chars.next();
                    for next in chars.by_ref() {
                        if ('@'..='~').contains(&next) {
                            break;
                        }
                    }
                }
                // OSC sequence: ESC ] ... BEL or ESC \
                Some(']') => {
                    chars.next();
                    while let Some(next) = chars.next() {
                        if next == '\x07' {
                            break;
                        }
                        if next == '\x1b' && chars.peek() == Some(&'\\') {
                            chars.next();
                            break;
                        }
                    }
                }
                // Two-byte escape
                Some(_) => {
                    chars.next();
                }
                None => {}
            }
        } else if ch != '\r' {
            out.push(ch);
        }
    }
    out
}

/// Decode complete UTF-8 prefixes from a byte buffer, keeping any trailing incomplete
/// multi-byte sequence in `pending` for the next read chunk.
fn drain_utf8_chunks(pending: &mut Vec<u8>) -> String {
    let mut out = String::new();
    loop {
        match std::str::from_utf8(pending) {
            Ok(valid) => {
                out.push_str(valid);
                pending.clear();
                break;
            }
            Err(err) => {
                let valid_up_to = err.valid_up_to();
                if valid_up_to > 0 {
                    out.push_str(&String::from_utf8_lossy(&pending[..valid_up_to]));
                    pending.drain(..valid_up_to);
                }
                match err.error_len() {
                    Some(invalid_len) => {
                        out.push('\u{FFFD}');
                        pending.drain(..invalid_len);
                    }
                    None => {
                        break;
                    }
                }
            }
        }
    }
    out
}

async fn pump_stream<R>(
    mut reader: R,
    tx: tokio::sync::mpsc::Sender<AgentStreamEvent>,
    is_stderr: bool,
) where
    R: AsyncRead + Unpin,
{
    let mut buf = [0u8; 4096];
    let mut pending = Vec::new();

    while let Ok(n) = reader.read(&mut buf).await {
        if n == 0 {
            break;
        }
        pending.extend_from_slice(&buf[..n]);
        let decoded = drain_utf8_chunks(&mut pending);
        if decoded.is_empty() {
            continue;
        }
        let clean = strip_ansi(&decoded);
        if clean.is_empty() {
            continue;
        }
        if is_stderr {
            if tx.send(AgentStreamEvent::Stderr(clean)).await.is_err() {
                return;
            }
        } else {
            let (out_part, diag_part) = split_stdout_diagnostics(&clean);
            if !diag_part.is_empty() && tx.send(AgentStreamEvent::Stderr(diag_part)).await.is_err()
            {
                return;
            }
            if !out_part.is_empty() && tx.send(AgentStreamEvent::Stdout(out_part)).await.is_err() {
                return;
            }
        }
    }

    if !pending.is_empty() {
        let tail = strip_ansi(&String::from_utf8_lossy(&pending));
        if !tail.is_empty() {
            if is_stderr {
                let _ = tx.send(AgentStreamEvent::Stderr(tail)).await;
            } else {
                let (out_part, diag_part) = split_stdout_diagnostics(&tail);
                if !diag_part.is_empty() {
                    let _ = tx.send(AgentStreamEvent::Stderr(diag_part)).await;
                }
                if !out_part.is_empty() {
                    let _ = tx.send(AgentStreamEvent::Stdout(out_part)).await;
                }
            }
        }
    }
}

/// Run a registered CLI agent inside Wavr and stream stdout/stderr chunks live.
pub fn stream_agent_run(
    agent: AgentConfig,
    rendered_command: String,
) -> impl Stream<Item = AgentStreamEvent> {
    stream::channel(64, async move |mut sender| {
        let mut cmd = build_shell_command(&rendered_command);
        cmd.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .env("NO_COLOR", "1")
            .env("CLICOLOR", "0")
            .env("TERM", "dumb")
            .kill_on_drop(true);

        if let Some(enriched_path) = enriched_unix_path() {
            cmd.env("PATH", enriched_path);
        }

        if let Some(dir) = agent.working_dir.as_deref()
            && !dir.trim().is_empty()
        {
            let expanded = expand_tilde(dir.trim());
            if std::path::Path::new(&expanded).is_dir() {
                cmd.current_dir(expanded);
            }
        }

        let mut child = match cmd.spawn() {
            Ok(child) => child,
            Err(err) => {
                let _ = sender
                    .send(AgentStreamEvent::Finished {
                        error: Some(format!("Failed to start '{}': {err}", agent.name)),
                    })
                    .await;
                return;
            }
        };

        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        let (tx, mut rx) = tokio::sync::mpsc::channel::<AgentStreamEvent>(128);

        if let Some(out) = stdout {
            tokio::spawn(pump_stream(out, tx.clone(), false));
        }

        if let Some(err_stream) = stderr {
            tokio::spawn(pump_stream(err_stream, tx.clone(), true));
        }

        drop(tx);

        while let Some(event) = rx.recv().await {
            if sender.send(event).await.is_err() {
                return;
            }
        }

        match child.wait().await {
            Ok(status) => {
                let code = status.code();
                let error = if status.success() {
                    None
                } else {
                    Some(format!(
                        "{} exited with status {}",
                        agent.name,
                        code.map(|c| c.to_string())
                            .unwrap_or_else(|| "terminated".to_string())
                    ))
                };
                let _ = sender.send(AgentStreamEvent::Finished { error }).await;
            }
            Err(err) => {
                let _ = sender
                    .send(AgentStreamEvent::Finished {
                        error: Some(format!("Failed waiting on {}: {err}", agent.name)),
                    })
                    .await;
            }
        }
    })
}

fn enriched_unix_path() -> Option<String> {
    #[cfg(unix)]
    {
        let current = std::env::var("PATH").unwrap_or_default();
        let mut parts: Vec<String> = current
            .split(':')
            .filter(|p| !p.is_empty())
            .map(ToString::to_string)
            .collect();

        let mut extras = vec![
            "/opt/homebrew/bin".to_string(),
            "/usr/local/bin".to_string(),
        ];
        if let Ok(home) = std::env::var("HOME") {
            extras.push(format!("{home}/.local/bin"));
            extras.push(format!("{home}/.cargo/bin"));
        }

        for extra in extras {
            if !parts.iter().any(|p| p == &extra) {
                parts.push(extra);
            }
        }

        Some(parts.join(":"))
    }
    #[cfg(not(unix))]
    {
        None
    }
}

fn build_shell_command(rendered_command: &str) -> Command {
    #[cfg(target_os = "macos")]
    {
        let mut cmd = Command::new("/bin/zsh");
        cmd.args(["-lc", rendered_command]);
        cmd
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let mut cmd = Command::new("/bin/sh");
        cmd.args(["-lc", rendered_command]);
        cmd
    }

    #[cfg(windows)]
    {
        let mut cmd = Command::new("cmd");
        cmd.args(["/C", rendered_command]);
        cmd
    }
}

fn expand_tilde(path: &str) -> String {
    if let Some(rest) = path.strip_prefix("~/")
        && let Ok(home) = std::env::var("HOME")
    {
        return format!("{home}/{rest}");
    }
    if path == "~"
        && let Ok(home) = std::env::var("HOME")
    {
        return home;
    }
    path.to_string()
}

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::*;
    use crate::domain::pr::{PrKey, PrState, RepoId};

    fn sample_pr() -> PullRequestSummary {
        let repo = RepoId::new("acme/gateway");
        let key = PrKey::from_repo_id(&repo, 42).unwrap();
        PullRequestSummary {
            id: "PR_42".to_string(),
            key,
            repo,
            number: 42,
            title: "Fix 'quotes' & $(shell) bug".to_string(),
            url: "https://github.com/acme/gateway/pull/42".to_string(),
            state: PrState::Open,
            is_draft: false,
            author: "maya".to_string(),
            head_ref: "fix/quotes".to_string(),
            base_ref: "main".to_string(),
            additions: 10,
            deletions: 2,
            changed_files: 1,
            review_decision: None,
            check_state: None,
            labels: Vec::new(),
            created_at: Utc::now(),
            updated_at: Utc::now(),
        }
    }

    #[test]
    fn safely_quotes_shell_strings_and_appends_prompt_for_bare_command() {
        let pr = sample_pr();
        let prompt = render_review_prompt(DEFAULT_AGENT_PROMPT, &pr);
        assert!(prompt.contains("acme/gateway#42"));
        assert!(prompt.contains("Fix 'quotes' & $(shell) bug"));

        let bare = AgentConfig::new("OMP", "omp", "", "").unwrap();
        let rendered = render_agent_command(&bare, &prompt, Some(&pr), None);
        assert!(rendered.starts_with("omp -p '"));
        assert!(rendered.contains("'\\''quotes'\\''"));

        let custom = AgentConfig::new("Claude", "claude -p {prompt}", "", "").unwrap();
        let rendered_custom = render_agent_command(&custom, &prompt, Some(&pr), None);
        assert!(rendered_custom.starts_with("claude -p '"));
    }

    #[test]
    fn injects_non_interactive_flags_for_bare_cli_agents() {
        assert_eq!(normalize_non_interactive_command("claude"), "claude -p");
        assert_eq!(
            normalize_non_interactive_command("claude {prompt}"),
            "claude -p {prompt}"
        );
        assert_eq!(
            normalize_non_interactive_command("claude --model sonnet {prompt}"),
            "claude -p --model sonnet {prompt}"
        );
        assert_eq!(
            normalize_non_interactive_command("/opt/homebrew/bin/claude"),
            "/opt/homebrew/bin/claude -p"
        );
        assert_eq!(
            normalize_non_interactive_command("CLAUDE_CODE_USE_BEDROCK=1 claude"),
            "CLAUDE_CODE_USE_BEDROCK=1 claude -p"
        );
        assert_eq!(
            normalize_non_interactive_command("claude -p {prompt}"),
            "claude -p {prompt}"
        );
        assert_eq!(
            normalize_non_interactive_command("claude --print {prompt}"),
            "claude --print {prompt}"
        );
        assert_eq!(normalize_non_interactive_command("codex"), "codex exec");
        assert_eq!(
            normalize_non_interactive_command("codex exec {prompt}"),
            "codex exec {prompt}"
        );
        assert_eq!(
            normalize_non_interactive_command("cursor-agent"),
            "cursor-agent -p"
        );
        assert_eq!(normalize_non_interactive_command("pi"), "pi -p");
        assert_eq!(normalize_non_interactive_command("omp"), "omp -p");
        assert_eq!(normalize_non_interactive_command("agy"), "agy");
    }

    #[test]
    fn applies_and_replaces_model_override_cleanly() {
        let pr = sample_pr();

        // Bare claude + override injects -p and --model
        let bare_claude = AgentConfig::new("Claude", "claude", "", "").unwrap();
        let with_opus = render_agent_command(&bare_claude, "review", Some(&pr), Some("opus"));
        assert_eq!(with_opus, "claude -p --model 'opus' 'review'");

        // Default model on AgentConfig is used when override is None, and overridden when Some
        let claude_sonnet = AgentConfig::new("Claude", "claude", "", "sonnet").unwrap();
        let default_run = render_agent_command(&claude_sonnet, "review", Some(&pr), None);
        assert_eq!(default_run, "claude -p --model 'sonnet' 'review'");
        let overridden_run =
            render_agent_command(&claude_sonnet, "review", Some(&pr), Some("opus"));
        assert_eq!(overridden_run, "claude -p --model 'opus' 'review'");

        // Existing --model flag in command template gets replaced by user override
        let fixed_flag =
            AgentConfig::new("Claude", "claude -p --model haiku {prompt}", "", "").unwrap();
        let replaced = render_agent_command(&fixed_flag, "review", Some(&pr), Some("opus"));
        assert_eq!(replaced, "claude -p --model 'opus' 'review'");

        // Explicit {model} placeholder works both with and without override
        let placeholder_agent =
            AgentConfig::new("Custom", "my-cli --model {model} {prompt}", "", "").unwrap();
        assert_eq!(
            render_agent_command(&placeholder_agent, "review", Some(&pr), Some("gpt-5")),
            "my-cli --model 'gpt-5' 'review'"
        );
        assert_eq!(
            render_agent_command(&placeholder_agent, "review", Some(&pr), None),
            "my-cli 'review'"
        );

        // Codex injects exec before --model
        let codex = AgentConfig::new("Codex", "codex", "", "").unwrap();
        assert_eq!(
            render_agent_command(&codex, "review", Some(&pr), Some("o3")),
            "codex exec --model 'o3' 'review'"
        );
    }

    #[test]
    fn routes_claude_permission_warnings_out_of_stdout() {
        let mixed = "Permission allow rule (.claude/settings.local.json): Bash(find /foo*) has a wildcard\n## Review Summary\nLooks good!\n";
        let (out, diag) = split_stdout_diagnostics(mixed);
        assert_eq!(out, "## Review Summary\nLooks good!\n");
        assert!(diag.contains("Permission allow rule"));
    }

    #[test]
    fn builds_followup_prompt_with_pr_and_history() {
        let pr = sample_pr();
        let history = vec![(
            "Review PR acme/gateway#42".to_string(),
            "Found a nil pointer dereference in handler.go:42.".to_string(),
        )];
        let prompt = build_followup_prompt(
            Some(&pr),
            &history,
            "How would you fix handler.go:42 cleanly?",
        );
        assert!(prompt.contains("acme/gateway#42"));
        assert!(prompt.contains("nil pointer dereference"));
        assert!(prompt.contains("How would you fix handler.go:42 cleanly?"));
    }

    #[test]
    fn strips_ansi_escape_sequences() {
        let raw = "\x1b[1;32mPASS\x1b[0m \x1b]0;window title\x07looks good!\r\n";
        assert_eq!(strip_ansi(raw), "PASS looks good!\n");
    }

    #[test]
    fn decodes_split_utf8_across_chunks() {
        let bytes = "hello 🌊 world".as_bytes();
        let mut pending = bytes[..8].to_vec();
        let first = drain_utf8_chunks(&mut pending);
        assert_eq!(first, "hello ");
        assert_eq!(pending.len(), 2);

        pending.extend_from_slice(&bytes[8..]);
        let second = drain_utf8_chunks(&mut pending);
        assert_eq!(second, "🌊 world");
        assert!(pending.is_empty());
    }
}
