use std::env;
use std::io::Write;
use std::process::{Command, Stdio};

pub fn copy_to_clipboard(text: &str) -> Result<(), String> {
    if env::var("USTAMI_DRY_RUN").ok().as_deref() == Some("1") {
        if env::var("USTAMI_DRY_RUN_CLIPBOARD_FAIL").ok().as_deref() == Some("1") {
            return Err("dry-run clipboard failure".to_string());
        }
        return Ok(());
    }

    if env::consts::OS == "macos" {
        return run_stdin_with_env("pbcopy", &[], &[("LC_CTYPE", "UTF-8")], text);
    }

    if is_wayland_session() && command_exists("wl-copy") {
        return run_stdin("wl-copy", &[], text);
    }

    if command_exists("xclip") {
        return run_stdin("xclip", &["-selection", "clipboard"], text);
    }

    if command_exists("xsel") {
        return run_stdin("xsel", &["--clipboard", "--input"], text);
    }

    Err("no clipboard backend found".to_string())
}

fn is_wayland_session() -> bool {
    env::var("XDG_SESSION_TYPE").ok().as_deref() == Some("wayland")
        || env::var_os("WAYLAND_DISPLAY").is_some()
}

fn run_stdin(command: &str, args: &[&str], text: &str) -> Result<(), String> {
    run_stdin_with_env(command, args, &[], text)
}

fn run_stdin_with_env(
    command: &str,
    args: &[&str],
    envs: &[(&str, &str)],
    text: &str,
) -> Result<(), String> {
    let mut child = Command::new(command)
        .args(args)
        .envs(envs.iter().copied())
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|err| format!("spawn {command}: {err}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(text.as_bytes())
            .map_err(|err| format!("write to {command}: {err}"))?;
    }

    let status = child
        .wait()
        .map_err(|err| format!("wait for {command}: {err}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{command} exited with {status}"))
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
    fn wayland_session_detects_wayland_display_without_xdg_session_type() {
        let old_session = env::var_os("XDG_SESSION_TYPE");
        let old_display = env::var_os("WAYLAND_DISPLAY");

        unsafe {
            env::remove_var("XDG_SESSION_TYPE");
            env::set_var("WAYLAND_DISPLAY", "wayland-0");
        }

        assert!(is_wayland_session());

        unsafe {
            restore_var("XDG_SESSION_TYPE", old_session);
            restore_var("WAYLAND_DISPLAY", old_display);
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
