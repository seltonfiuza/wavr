#[cfg(any(target_os = "macos", target_os = "linux"))]
use tokio::process::Command;

use crate::domain::pr::PullRequestSummary;

/// Send a native desktop notification (macOS Notification Center via `osascript`,
/// Linux via `notify-send`).
pub async fn send_notification(
    title: String,
    subtitle: String,
    body: String,
) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        // Pass values via `on run argv` so quotes, backslashes, and newlines cannot break AppleScript.
        let output = Command::new("osascript")
            .args([
                "-e",
                "on run argv",
                "-e",
                "display notification (item 3 of argv) with title (item 1 of argv) subtitle (item 2 of argv) sound name \"Glass\"",
                "-e",
                "end run",
                "--",
                &title,
                &subtitle,
                &body,
            ])
            .output()
            .await
            .map_err(|err| format!("Failed to launch osascript: {err}"))?;

        if output.status.success() {
            Ok(())
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            Err(format!("macOS notification failed: {}", stderr.trim()))
        }
    }

    #[cfg(target_os = "linux")]
    {
        let full_body = if subtitle.is_empty() {
            body
        } else {
            format!("{subtitle}\n{body}")
        };
        let output = Command::new("notify-send")
            .args([&title, &full_body])
            .output()
            .await
            .map_err(|err| format!("Failed to launch notify-send: {err}"))?;

        if output.status.success() {
            Ok(())
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            Err(format!("Linux notification failed: {}", stderr.trim()))
        }
    }

    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        let _ = (title, subtitle, body);
        Err("Desktop notifications are not supported on this OS yet.".to_string())
    }
}

/// Notify the user about newly opened PRs in watched repositories.
/// Sends individual notifications up to 3 PRs, or a single summary if more opened at once.
pub async fn notify_new_prs(new_prs: Vec<PullRequestSummary>) -> Result<(), String> {
    if new_prs.is_empty() {
        return Ok(());
    }

    if new_prs.len() <= 3 {
        let mut last_err = None;
        for pr in new_prs {
            let title = "New PR Needs Review".to_string();
            let subtitle = format!("{} #{}", pr.repo.as_str(), pr.number);
            let body = format!("{} — by @{}", pr.title, pr.author);
            if let Err(err) = send_notification(title, subtitle, body).await {
                last_err = Some(err);
            }
        }
        match last_err {
            Some(err) => Err(err),
            None => Ok(()),
        }
    } else {
        let count = new_prs.len();
        let first = &new_prs[0];
        let title = format!("{count} New PRs Need Review");
        let subtitle = format!("Latest: {} #{}", first.repo.as_str(), first.number);
        let body = format!("{} (+{} more in watched repos)", first.title, count - 1);
        send_notification(title, subtitle, body).await
    }
}
