use crate::audio::external::command_exists;
use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::process::Command;

const APP_NAME: &str = "ustami";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotificationEvent {
    ToggleStarted,
    ProcessingStarted,
    Completed(CompletionOutcome),
    RetryableProcessingFailed,
    RecordingFailed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompletionOutcome {
    PastedFromClipboard,
    CopiedToClipboard,
    TextReady,
    TextReadyCopyFailed,
    CopiedToClipboardPasteFailed,
    PasteBlockedForSafety,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationSpec {
    pub summary: String,
    pub body: String,
    pub urgency: String,
    pub expire_timeout_ms: u32,
}

pub fn backend_name() -> Option<String> {
    if env::consts::OS == "macos" && command_exists("osascript") {
        Some("osascript".to_string())
    } else if env::consts::OS == "linux"
        && has_notification_session()
        && command_exists("notify-send")
    {
        Some("notify-send".to_string())
    } else {
        None
    }
}

pub fn send(event: NotificationEvent) -> Result<(), String> {
    let spec = event_spec(&event);

    if let Some(path) = env::var_os("USTAMI_NOTIFY_CAPTURE_PATH") {
        return append_capture(Path::new(&path), &spec);
    }

    let Some(backend) = backend_name() else {
        return Ok(());
    };

    let status = if backend == "osascript" {
        let script = format!(
            "display notification \"{}\" with title \"{}\"",
            applescript_escape(&spec.body),
            applescript_escape(&spec.summary)
        );
        Command::new(&backend)
            .args(["-e", &script])
            .status()
            .map_err(|err| format!("spawn {backend}: {err}"))?
    } else {
        Command::new(&backend)
            .args([
                "-a",
                APP_NAME,
                "-u",
                &spec.urgency,
                "-t",
                &spec.expire_timeout_ms.to_string(),
                &spec.summary,
                &spec.body,
            ])
            .status()
            .map_err(|err| format!("spawn {backend}: {err}"))?
    };
    if status.success() {
        Ok(())
    } else {
        Err(format!("{backend} exited with {status}"))
    }
}

pub fn completion_outcome(
    copy_requested: bool,
    copied: bool,
    paste_requested: bool,
    pasted: bool,
    paste_blocked: bool,
) -> CompletionOutcome {
    if paste_requested && pasted {
        CompletionOutcome::PastedFromClipboard
    } else if paste_requested && paste_blocked {
        CompletionOutcome::PasteBlockedForSafety
    } else if paste_requested && copied && !pasted {
        CompletionOutcome::CopiedToClipboardPasteFailed
    } else if copy_requested && !copied {
        CompletionOutcome::TextReadyCopyFailed
    } else if copied {
        CompletionOutcome::CopiedToClipboard
    } else {
        CompletionOutcome::TextReady
    }
}

pub fn event_spec(event: &NotificationEvent) -> NotificationSpec {
    let (body, urgency, expire_timeout_ms) = match event {
        NotificationEvent::ToggleStarted => ("Recording started", "low", 1500),
        NotificationEvent::ProcessingStarted => ("Recording stopped, processing", "low", 1500),
        NotificationEvent::Completed(CompletionOutcome::PastedFromClipboard) => {
            ("Pasted from clipboard", "low", 1500)
        }
        NotificationEvent::Completed(CompletionOutcome::CopiedToClipboard) => {
            ("Copied to clipboard", "low", 1500)
        }
        NotificationEvent::Completed(CompletionOutcome::TextReady) => {
            ("Text ready", "low", 1500)
        }
        NotificationEvent::Completed(CompletionOutcome::TextReadyCopyFailed) => {
            ("Text ready, copy failed", "normal", 3000)
        }
        NotificationEvent::Completed(CompletionOutcome::CopiedToClipboardPasteFailed) => {
            ("Copied to clipboard, paste failed", "normal", 3000)
        }
        NotificationEvent::Completed(CompletionOutcome::PasteBlockedForSafety) => {
            ("Paste blocked for safety", "normal", 3000)
        }
        NotificationEvent::RetryableProcessingFailed => (
            "Recording captured, processing failed. Press the shortcut again after fixing the issue.",
            "critical",
            5000,
        ),
        NotificationEvent::RecordingFailed => ("Recording failed", "critical", 5000),
    };

    NotificationSpec {
        summary: APP_NAME.to_string(),
        body: body.to_string(),
        urgency: urgency.to_string(),
        expire_timeout_ms,
    }
}

fn has_notification_session() -> bool {
    env::var_os("DBUS_SESSION_BUS_ADDRESS").is_some()
}

fn applescript_escape(input: &str) -> String {
    input.replace('\\', "\\\\").replace('"', "\\\"")
}

fn append_capture(path: &Path, spec: &NotificationSpec) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("create notification capture dir: {err}"))?;
    }
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|err| format!("open notification capture `{}`: {err}", path.display()))?;
    writeln!(
        file,
        "{}\t{}\t{}\t{}",
        spec.summary, spec.body, spec.urgency, spec.expire_timeout_ms
    )
    .map_err(|err| format!("write notification capture `{}`: {err}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completion_outcome_covers_copy_and_paste_branches() {
        assert_eq!(
            completion_outcome(true, true, true, true, false),
            CompletionOutcome::PastedFromClipboard
        );
        assert_eq!(
            completion_outcome(true, true, false, false, false),
            CompletionOutcome::CopiedToClipboard
        );
        assert_eq!(
            completion_outcome(false, false, false, false, false),
            CompletionOutcome::TextReady
        );
        assert_eq!(
            completion_outcome(true, false, false, false, false),
            CompletionOutcome::TextReadyCopyFailed
        );
        assert_eq!(
            completion_outcome(true, true, true, false, false),
            CompletionOutcome::CopiedToClipboardPasteFailed
        );
        assert_eq!(
            completion_outcome(true, true, true, false, true),
            CompletionOutcome::PasteBlockedForSafety
        );
    }

    #[test]
    fn event_spec_keeps_notifications_short_and_generic() {
        let spec = event_spec(&NotificationEvent::RetryableProcessingFailed);
        assert_eq!(spec.summary, APP_NAME);
        assert!(!spec.body.contains("Codex"), "{}", spec.body);
        assert_eq!(spec.urgency, "critical");
    }

    #[test]
    fn notification_session_requires_dbus_address() {
        let old_dbus = env::var_os("DBUS_SESSION_BUS_ADDRESS");

        unsafe {
            env::remove_var("DBUS_SESSION_BUS_ADDRESS");
        }
        assert!(!has_notification_session());

        unsafe {
            env::set_var("DBUS_SESSION_BUS_ADDRESS", "unix:path=/tmp/fake-bus");
        }
        assert!(has_notification_session());

        unsafe {
            restore_var("DBUS_SESSION_BUS_ADDRESS", old_dbus);
        }
    }

    unsafe fn restore_var(key: &str, value: Option<std::ffi::OsString>) {
        if let Some(value) = value {
            env::set_var(key, value);
        } else {
            env::remove_var(key);
        }
    }
}
