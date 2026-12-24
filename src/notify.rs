use std::sync::OnceLock;

use iced::futures::{SinkExt, Stream};
use iced::stream;
#[cfg(any(target_os = "macos", target_os = "linux"))]
use tokio::process::Command;
use tokio::sync::broadcast;

use crate::domain::pr::{PrKey, PullRequestSummary};

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotificationClickAction {
    OpenPr(PrKey),
    OpenNeedReview,
}

static CLICK_BUS: OnceLock<broadcast::Sender<NotificationClickAction>> = OnceLock::new();

fn click_bus() -> &'static broadcast::Sender<NotificationClickAction> {
    CLICK_BUS.get_or_init(|| {
        let (tx, _) = broadcast::channel(32);
        tx
    })
}

#[cfg(target_os = "macos")]
fn emit_click(action: NotificationClickAction) {
    let _ = click_bus().send(action);
}

/// Parse `"owner/repo#123"` stored in notification `userInfo` back into a `PrKey`.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn parse_pr_key_payload(raw: &str) -> Option<PrKey> {
    let trimmed = raw.trim();
    let (repo_part, num_str) = trimmed.rsplit_once('#')?;
    let (owner, repo) = repo_part.split_once('/')?;
    if owner.is_empty() || repo.is_empty() {
        return None;
    }
    let number: u64 = num_str.parse().ok()?;
    Some(PrKey {
        owner: owner.to_string(),
        repo: repo.to_string(),
        number,
    })
}

/// Initialize native notification delegate & request permissions (macOS `.app` bundle).
pub fn init() {
    let _ = click_bus();
    #[cfg(target_os = "macos")]
    macos_un::init();
}

/// Stream of notification click events so Iced can bring Wavr forward and open the clicked PR.
pub fn click_stream() -> impl Stream<Item = NotificationClickAction> {
    stream::channel(16, async move |mut sender| {
        let mut rx = click_bus().subscribe();
        loop {
            match rx.recv().await {
                Ok(action) => {
                    if sender.send(action).await.is_err() {
                        break;
                    }
                }
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(broadcast::error::RecvError::Closed) => break,
            }
        }
    })
}

/// Send a native desktop notification.
/// On macOS inside `Wavr.app`, uses `UNUserNotificationCenter` so the notification shows
/// Wavr's app icon and clicking it activates Wavr and opens `pr_key` (or Need Review).
pub async fn send_notification(
    title: String,
    subtitle: String,
    body: String,
    pr_key: Option<PrKey>,
) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        if macos_un::is_running_in_app_bundle() {
            return macos_un::send_notification(title, subtitle, body, pr_key).await;
        }
        // Fallback when running via `cargo run` outside a `.app` bundle
        send_osascript_notification(&title, &subtitle, &body).await
    }

    #[cfg(target_os = "linux")]
    {
        let _ = pr_key;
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
        let _ = (title, subtitle, body, pr_key);
        Err("Desktop notifications are not supported on this OS yet.".to_string())
    }
}

#[cfg(target_os = "macos")]
async fn send_osascript_notification(
    title: &str,
    subtitle: &str,
    body: &str,
) -> Result<(), String> {
    let output = Command::new("osascript")
        .args([
            "-e",
            "on run argv",
            "-e",
            "display notification (item 3 of argv) with title (item 1 of argv) subtitle (item 2 of argv) sound name \"Glass\"",
            "-e",
            "end run",
            "--",
            title,
            subtitle,
            body,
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
            if let Err(err) = send_notification(title, subtitle, body, Some(pr.key)).await {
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
        send_notification(title, subtitle, body, Some(first.key.clone())).await
    }
}

#[cfg(target_os = "macos")]
mod macos_un {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{Mutex, Once};

    use block2::{Block, RcBlock};
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, Bool, ProtocolObject};
    use objc2::{AnyThread, define_class, msg_send};
    use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication};
    use objc2_foundation::{NSDictionary, NSError, NSObject, NSObjectProtocol, NSString};
    use objc2_user_notifications::{
        UNAuthorizationOptions, UNMutableNotificationContent, UNNotification,
        UNNotificationPresentationOptions, UNNotificationRequest, UNNotificationResponse,
        UNNotificationSound, UNUserNotificationCenter, UNUserNotificationCenterDelegate,
    };

    use super::{NotificationClickAction, emit_click, parse_pr_key_payload};
    use crate::domain::pr::PrKey;

    const PR_KEY_FIELD: &str = "wavr_pr_key";
    static INIT_ONCE: Once = Once::new();
    static NOTIF_SEQ: AtomicU64 = AtomicU64::new(1);

    pub fn is_running_in_app_bundle() -> bool {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.to_str().map(ToString::to_string))
            .is_some_and(|s| s.contains(".app/Contents/MacOS/"))
    }

    struct DelegateIvars;

    define_class!(
        #[unsafe(super(NSObject))]
        #[name = "WavrNotificationDelegate"]
        #[ivars = DelegateIvars]
        struct WavrNotificationDelegate;

        unsafe impl NSObjectProtocol for WavrNotificationDelegate {}

        unsafe impl UNUserNotificationCenterDelegate for WavrNotificationDelegate {
            #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
            fn will_present_notification(
                &self,
                _center: &UNUserNotificationCenter,
                _notification: &UNNotification,
                completion_handler: &Block<dyn Fn(UNNotificationPresentationOptions)>,
            ) {
                let options = UNNotificationPresentationOptions::Banner
                    | UNNotificationPresentationOptions::List
                    | UNNotificationPresentationOptions::Sound;
                completion_handler.call((options,));
            }

            #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
            fn did_receive_notification_response(
                &self,
                _center: &UNUserNotificationCenter,
                response: &UNNotificationResponse,
                completion_handler: &Block<dyn Fn()>,
            ) {
                let action = extract_action(response);
                activate_app();
                emit_click(action);
                completion_handler.call(());
            }
        }
    );

    impl WavrNotificationDelegate {
        fn new() -> Retained<Self> {
            let this = Self::alloc().set_ivars(DelegateIvars);
            unsafe { msg_send![super(this), init] }
        }
    }

    fn extract_action(response: &UNNotificationResponse) -> NotificationClickAction {
        let user_info = response.notification().request().content().userInfo();
        let key = NSString::from_str(PR_KEY_FIELD);
        if let Some(obj) = user_info.objectForKey(&key)
            && let Ok(ns_str) = obj.downcast::<NSString>()
            && let Some(pr_key) = parse_pr_key_payload(&ns_str.to_string())
        {
            return NotificationClickAction::OpenPr(pr_key);
        }
        NotificationClickAction::OpenNeedReview
    }

    fn activate_app() {
        let app = NSRunningApplication::currentApplication();
        #[allow(deprecated)]
        app.activateWithOptions(
            NSApplicationActivationOptions::ActivateAllWindows
                | NSApplicationActivationOptions::ActivateIgnoringOtherApps,
        );
    }

    pub fn init() {
        if !is_running_in_app_bundle() {
            return;
        }
        INIT_ONCE.call_once(|| {
            let center = UNUserNotificationCenter::currentNotificationCenter();
            let delegate = WavrNotificationDelegate::new();
            center.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
            // `UNUserNotificationCenter.delegate` is weak, so keep the singleton delegate alive
            // for the entire lifetime of the app process.
            std::mem::forget(delegate);

            let options = UNAuthorizationOptions::Alert
                | UNAuthorizationOptions::Sound
                | UNAuthorizationOptions::Badge;
            let auth_handler = RcBlock::new(|_granted: Bool, _err: *mut NSError| {});
            center.requestAuthorizationWithOptions_completionHandler(options, &auth_handler);
        });
    }

    pub async fn send_notification(
        title: String,
        subtitle: String,
        body: String,
        pr_key: Option<PrKey>,
    ) -> Result<(), String> {
        let rx = enqueue_notification(title, subtitle, body, pr_key);
        rx.await
            .map_err(|_| "macOS notification callback dropped".to_string())?
    }

    fn enqueue_notification(
        title: String,
        subtitle: String,
        body: String,
        pr_key: Option<PrKey>,
    ) -> tokio::sync::oneshot::Receiver<Result<(), String>> {
        init();

        let (tx, rx) = tokio::sync::oneshot::channel::<Result<(), String>>();
        let tx_cell = Mutex::new(Some(tx));

        let center = UNUserNotificationCenter::currentNotificationCenter();
        let content = UNMutableNotificationContent::new();
        content.setTitle(&NSString::from_str(&title));
        if !subtitle.is_empty() {
            content.setSubtitle(&NSString::from_str(&subtitle));
        }
        content.setBody(&NSString::from_str(&body));
        content.setSound(Some(&UNNotificationSound::defaultSound()));

        if let Some(pr_key) = &pr_key {
            let k = NSString::from_str(PR_KEY_FIELD);
            let v = NSString::from_str(&pr_key.to_string());
            let v_obj: &AnyObject = v.as_ref();
            let dict = NSDictionary::from_slices(&[&*k], &[v_obj]);
            // Objective-C NSDictionary is type-erased at runtime.
            unsafe {
                let erased: &NSDictionary<AnyObject, AnyObject> = &*Retained::as_ptr(&dict).cast();
                content.setUserInfo(erased);
            }
        }

        let seq = NOTIF_SEQ.fetch_add(1, Ordering::Relaxed);
        let id_str = match &pr_key {
            Some(k) => format!("wavr-pr-{k}-{seq}"),
            None => format!("wavr-alert-{seq}"),
        };
        let identifier = NSString::from_str(&id_str);
        let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
            &identifier,
            &content,
            None,
        );

        let handler = RcBlock::new(move |err: *mut NSError| {
            let res = if err.is_null() {
                Ok(())
            } else {
                let err_ref = unsafe { &*err };
                Err(format!(
                    "macOS notification failed: {}",
                    err_ref.localizedDescription()
                ))
            };
            if let Ok(mut guard) = tx_cell.lock()
                && let Some(sender) = guard.take()
            {
                let _ = sender.send(res);
            }
        });

        center.addNotificationRequest_withCompletionHandler(&request, Some(&handler));
        rx
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_pr_key_payload_from_notification_userinfo() {
        let key = parse_pr_key_payload("acme/gateway#482").unwrap();
        assert_eq!(key.owner, "acme");
        assert_eq!(key.repo, "gateway");
        assert_eq!(key.number, 482);

        assert!(parse_pr_key_payload("invalid").is_none());
        assert!(parse_pr_key_payload("owner/#12").is_none());
        assert!(parse_pr_key_payload("owner/repo#abc").is_none());
    }
}
