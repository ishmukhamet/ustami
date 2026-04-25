use std::env;
use std::process::Command;

pub fn paste_clipboard() -> Result<(), String> {
    if env::var("USTAMI_DRY_RUN").ok().as_deref() == Some("1") {
        if env::var("USTAMI_DRY_RUN_PASTE_FAIL").ok().as_deref() == Some("1") {
            return Err("dry-run paste failure".to_string());
        }
        return Ok(());
    }

    if env::consts::OS == "macos" {
        return run_macos_osascript(
            "osascript",
            &[
                "-e",
                "tell application \"System Events\" to keystroke \"v\" using command down",
            ],
        );
    }

    if is_wayland_session() && command_exists("wtype") {
        return run("wtype", &["-M", "ctrl", "v", "-m", "ctrl"]);
    }

    if command_exists("xdotool") {
        return run("xdotool", &["key", "ctrl+v"]);
    }

    Err("no paste backend found".to_string())
}

fn is_wayland_session() -> bool {
    env::var("XDG_SESSION_TYPE").ok().as_deref() == Some("wayland")
        || env::var_os("WAYLAND_DISPLAY").is_some()
}

fn run(command: &str, args: &[&str]) -> Result<(), String> {
    let status = Command::new(command)
        .args(args)
        .status()
        .map_err(|err| format!("spawn {command}: {err}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{command} exited with {status}"))
    }
}

fn run_macos_osascript(command: &str, args: &[&str]) -> Result<(), String> {
    let output = Command::new(command)
        .args(args)
        .output()
        .map_err(|err| format!("spawn {command}: {err}"))?;
    if output.status.success() {
        return Ok(());
    }

    let stderr = String::from_utf8_lossy(&output.stderr);
    Err(decorate_macos_paste_error(output.status, &stderr))
}

fn decorate_macos_paste_error(status: std::process::ExitStatus, stderr: &str) -> String {
    let trimmed = stderr.trim();
    let detail = if trimmed.is_empty() {
        format!("osascript exited with {status}")
    } else {
        format!("osascript exited with {status}: {trimmed}")
    };
    let lowercase = trimmed.to_ascii_lowercase();
    if lowercase.contains("-1743")
        || lowercase.contains("not authorized")
        || lowercase.contains("not permitted")
        || lowercase.contains("assistive access")
    {
        format!(
            "{detail}. Grant Accessibility and Automation permission for System Events to your terminal or shortcut host."
        )
    } else {
        detail
    }
}

fn command_exists(command: &str) -> bool {
    Command::new("sh")
        .arg("-c")
        .arg(format!("command -v {command} >/dev/null 2>&1"))
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macos_paste_error_adds_permission_hint_for_tcc_failures() {
        let status = Command::new("sh")
            .arg("-c")
            .arg("exit 1")
            .status()
            .expect("status");
        let err = decorate_macos_paste_error(
            status,
            "execution error: Not authorized to send Apple events to System Events. (-1743)",
        );
        assert!(err.contains("Accessibility and Automation"), "{err}");
    }
}
