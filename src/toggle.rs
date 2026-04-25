use crate::config;
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;

const STOP_POLL_INTERVAL_MS: u64 = 100;
const STOP_GRACE_MS: u64 = 5_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToggleState {
    pub pid: u32,
    pub recorder_backend: String,
    #[serde(default)]
    pub process_started_at: String,
    #[serde(default = "default_true")]
    pub recording_active: bool,
    pub audio_path: String,
    pub profile: String,
    #[serde(default = "default_rules_backend")]
    pub polish_backend: String,
    pub copy: bool,
    pub paste_after_copy: bool,
    pub allow_multiline_paste: bool,
    pub dry_run: bool,
    pub started_at_ms: u128,
}

pub struct ToggleLock {
    path: PathBuf,
    token: String,
}

impl Drop for ToggleLock {
    fn drop(&mut self) {
        if let Ok(content) = fs::read_to_string(&self.path) {
            if content.trim() == self.token {
                let _ = fs::remove_file(&self.path);
            }
        }
    }
}

pub fn acquire_lock() -> Result<ToggleLock, String> {
    let path = config::toggle_lock_path();
    if let Some(parent) = path.parent() {
        config::ensure_private_dir(parent).map_err(|err| format!("create state dir: {err}"))?;
    }

    for _ in 0..2 {
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        options.mode(0o600);
        match options.open(&path) {
            Ok(mut file) => {
                let token = lock_owner_token(std::process::id())?;
                if let Err(err) = writeln!(file, "{token}") {
                    let _ = fs::remove_file(&path);
                    return Err(format!("write toggle lock `{}`: {err}", path.display()));
                }
                return Ok(ToggleLock { path, token });
            }
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {
                if cleanup_stale_lock(&path)? {
                    continue;
                }
                return Err("toggle is already running".to_string());
            }
            Err(err) => return Err(format!("create toggle lock `{}`: {err}", path.display())),
        }
    }

    Err("toggle is already running".to_string())
}

pub fn load_state() -> Result<Option<ToggleState>, String> {
    let path = config::toggle_state_path();
    if !path.exists() {
        return Ok(None);
    }

    let content = fs::read_to_string(&path)
        .map_err(|err| format!("read toggle state `{}`: {err}", path.display()))?;
    let state = serde_json::from_str(&content)
        .map_err(|err| format!("parse toggle state `{}`: {err}", path.display()))?;
    Ok(Some(state))
}

pub fn store_state(state: &ToggleState) -> Result<(), String> {
    let path = config::toggle_state_path();
    if let Some(parent) = path.parent() {
        config::ensure_private_dir(parent).map_err(|err| format!("create state dir: {err}"))?;
    }
    let temp_path = path.with_extension(format!("{}.tmp", std::process::id()));
    let json = serde_json::to_string(state)
        .map_err(|err| format!("serialize toggle state `{}`: {err}", path.display()))?;
    config::write_private_file(&temp_path, json.as_bytes())?;
    fs::rename(&temp_path, &path).map_err(|err| {
        format!(
            "replace toggle state `{}` with `{}`: {err}",
            temp_path.display(),
            path.display()
        )
    })
}

pub fn clear_state() -> Result<(), String> {
    let path = config::toggle_state_path();
    if !path.exists() {
        return Ok(());
    }
    fs::remove_file(&path).map_err(|err| format!("remove toggle state `{}`: {err}", path.display()))
}

pub fn has_retryable_audio(state: &ToggleState) -> bool {
    validated_audio_path(&state.audio_path)
        .map(|path| path.exists())
        .unwrap_or(false)
}

pub fn state_is_stale(state: &ToggleState) -> bool {
    let Ok(audio_path) = validated_audio_path(&state.audio_path) else {
        return true;
    };

    if state.dry_run {
        return !audio_path.exists();
    }

    !process_matches_state(
        state.pid,
        &state.recorder_backend,
        &state.process_started_at,
    )
}

pub fn cleanup_stale_state(state: &ToggleState) -> Result<(), String> {
    if let Ok(audio_path) = validated_audio_path(&state.audio_path) {
        if audio_path.exists() {
            fs::remove_file(&audio_path).map_err(|err| {
                format!("remove stale recording `{}`: {err}", audio_path.display())
            })?;
        }
    }
    clear_state()
}

pub fn stop_recording(state: &ToggleState) -> Result<(), String> {
    if state.dry_run || state.pid == 0 {
        return Ok(());
    }

    if !process_matches_state(
        state.pid,
        &state.recorder_backend,
        &state.process_started_at,
    ) {
        return Ok(());
    }

    stop_pid(state.pid)
}

pub fn stop_spawned_recording(pid: u32, dry_run: bool) -> Result<(), String> {
    if dry_run || pid == 0 {
        return Ok(());
    }

    let _ = send_signal(pid, "INT");
    if wait_for_exit(pid, STOP_GRACE_MS) {
        return Ok(());
    }

    let _ = send_signal(pid, "TERM");
    Ok(())
}

fn stop_pid(pid: u32) -> Result<(), String> {
    send_signal(pid, "INT")?;
    if wait_for_exit(pid, STOP_GRACE_MS) {
        return Ok(());
    }

    send_signal(pid, "TERM")?;
    if wait_for_exit(pid, STOP_GRACE_MS) {
        Ok(())
    } else {
        Err(format!("recorder PID {} did not exit after INT/TERM", pid))
    }
}

pub fn validated_audio_path(audio_path: &str) -> Result<PathBuf, String> {
    let path = PathBuf::from(audio_path);
    if !is_managed_audio_path(&path) {
        return Err(format!(
            "toggle audio path `{}` is outside the managed state dir",
            path.display()
        ));
    }
    Ok(path)
}

pub fn process_start_signature(pid: u32) -> Result<String, String> {
    let Some((_, started_at)) = process_identity(pid) else {
        return Err(format!("inspect recorder PID {pid} via ps"));
    };
    Ok(started_at)
}

fn send_signal(pid: u32, signal: &str) -> Result<(), String> {
    let status = Command::new("kill")
        .arg(format!("-{signal}"))
        .arg(pid.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|err| format!("send SIG{signal} to PID {pid}: {err}"))?;
    if status.success() || !process_is_running(pid) {
        Ok(())
    } else {
        Err(format!("kill -{signal} {pid} exited with {status}"))
    }
}

fn wait_for_exit(pid: u32, timeout_ms: u64) -> bool {
    let mut waited_ms = 0;
    while waited_ms < timeout_ms {
        if !process_is_running(pid) {
            return true;
        }
        thread::sleep(Duration::from_millis(STOP_POLL_INTERVAL_MS));
        waited_ms += STOP_POLL_INTERVAL_MS;
    }
    !process_is_running(pid)
}

fn process_is_running(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }

    Command::new("kill")
        .arg("-0")
        .arg(pid.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

fn process_matches_state(pid: u32, backend: &str, started_at: &str) -> bool {
    let Some((command_name, current_started_at)) = process_identity(pid) else {
        return false;
    };
    command_name == backend && current_started_at == started_at
}

fn process_identity(pid: u32) -> Option<(String, String)> {
    let output = Command::new("ps")
        .arg("-p")
        .arg(pid.to_string())
        .arg("-o")
        .arg("comm=,lstart=")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let raw = String::from_utf8(output.stdout).ok()?;
    let trimmed = raw.trim();
    let (command_raw, started_at) = trimmed.split_once(' ')?;
    let basename = Path::new(command_raw)
        .file_name()?
        .to_string_lossy()
        .to_string();
    let started_at = started_at.trim().to_string();
    if basename.is_empty() || started_at.is_empty() {
        None
    } else {
        Some((basename, started_at))
    }
}

fn is_managed_audio_path(path: &Path) -> bool {
    let Some(parent) = path.parent() else {
        return false;
    };
    if parent != config::state_dir().as_path() {
        return false;
    }
    let Some(file_name) = path.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    file_name.starts_with("recording-") && file_name.ends_with(".wav")
}

fn cleanup_stale_lock(path: &Path) -> Result<bool, String> {
    let Ok(content) = fs::read_to_string(path) else {
        fs::remove_file(path)
            .map_err(|err| format!("remove stale toggle lock `{}`: {err}", path.display()))?;
        return Ok(true);
    };
    let trimmed = content.trim();
    let is_live = trimmed
        .split_once('\t')
        .and_then(|(pid_raw, _)| pid_raw.parse::<u32>().ok())
        .and_then(|pid| lock_owner_token(pid).ok())
        .is_some_and(|current_token| current_token == trimmed);
    if is_live {
        return Ok(false);
    }
    fs::remove_file(path)
        .map_err(|err| format!("remove stale toggle lock `{}`: {err}", path.display()))?;
    Ok(true)
}

fn default_true() -> bool {
    true
}

fn default_rules_backend() -> String {
    "rules".to_string()
}

fn lock_owner_token(pid: u32) -> Result<String, String> {
    let Some((command_name, started_at)) = process_identity(pid) else {
        return Err(format!("inspect process identity for PID {pid}"));
    };
    Ok(format!("{pid}\t{command_name}\t{started_at}"))
}

pub fn now_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_state_round_trip() {
        let state = ToggleState {
            pid: 123,
            recorder_backend: "ffmpeg".to_string(),
            process_started_at: "Mon Apr 21 12:00:00 2026".to_string(),
            recording_active: true,
            audio_path: "/tmp/recording.wav".to_string(),
            profile: "coding".to_string(),
            polish_backend: "rules".to_string(),
            copy: true,
            paste_after_copy: false,
            allow_multiline_paste: false,
            dry_run: false,
            started_at_ms: 1,
        };
        let json = serde_json::to_string(&state).expect("serialize toggle state");
        let parsed: ToggleState = serde_json::from_str(&json).expect("parse toggle state");
        assert_eq!(parsed, state);
    }

    #[test]
    fn dry_run_state_without_audio_is_stale() {
        let state = ToggleState {
            pid: 0,
            recorder_backend: "dry-run".to_string(),
            process_started_at: String::new(),
            recording_active: true,
            audio_path: "/tmp/does-not-exist.wav".to_string(),
            profile: "coding".to_string(),
            polish_backend: "rules".to_string(),
            copy: false,
            paste_after_copy: false,
            allow_multiline_paste: false,
            dry_run: true,
            started_at_ms: 1,
        };
        assert!(state_is_stale(&state));
    }

    #[test]
    fn current_process_with_wrong_backend_is_stale() {
        let state = ToggleState {
            pid: std::process::id(),
            recorder_backend: "ffmpeg".to_string(),
            process_started_at: "Mon Apr 21 12:00:00 2026".to_string(),
            recording_active: true,
            audio_path: config::state_dir()
                .join("recording-test.wav")
                .to_string_lossy()
                .to_string(),
            profile: "coding".to_string(),
            polish_backend: "rules".to_string(),
            copy: false,
            paste_after_copy: false,
            allow_multiline_paste: false,
            dry_run: false,
            started_at_ms: 1,
        };
        assert!(state_is_stale(&state));
    }

    #[test]
    fn rejects_audio_path_outside_state_dir() {
        let err = validated_audio_path("/tmp/not-managed.wav").expect_err("outside state dir");
        assert!(err.contains("outside the managed state dir"), "{err}");
    }

    #[test]
    fn older_state_without_process_started_at_parses_and_is_stale() {
        let state: ToggleState = serde_json::from_str(
            r#"{"pid":123,"recorder_backend":"ffmpeg","audio_path":"/tmp/recording.wav","profile":"coding","copy":false,"paste_after_copy":false,"allow_multiline_paste":false,"dry_run":false,"started_at_ms":1}"#,
        )
        .expect("parse old toggle state");
        assert!(state.process_started_at.is_empty());
        assert!(state.recording_active);
        assert!(state_is_stale(&state));
    }

    #[test]
    fn stop_spawned_recording_stops_pid_without_state_fingerprint() {
        let mut child = Command::new("sleep")
            .arg("30")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn sleep");

        stop_spawned_recording(child.id(), false).expect("stop spawned recording");
        let _ = child.wait();
        assert!(!process_is_running(child.id()));
    }
}
