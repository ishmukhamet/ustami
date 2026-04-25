use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};
use std::{fs, path::Path};

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

#[test]
fn polish_command_outputs_canonical_terms() {
    let output = Command::new(env!("CARGO_BIN_EXE_ustami"))
        .args([
            "polish",
            "--profile",
            "coding",
            "--text",
            "ну короче попроси кодекс проверить терраформ план в гитхаб экшенс",
        ])
        .output()
        .expect("run ustami");

    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Codex"), "{stdout}");
    assert!(stdout.contains("`terraform plan`"), "{stdout}");
    assert!(stdout.contains("GitHub Actions"), "{stdout}");
}

#[test]
fn polish_command_accepts_openai_backend_with_fake_text() {
    let output = Command::new(env!("CARGO_BIN_EXE_ustami"))
        .env("USTAMI_FAKE_OPENAI_POLISH_TEXT", "Final polished text.")
        .args([
            "polish",
            "--profile",
            "coding",
            "--polish-backend",
            "openai",
            "--text",
            "попроси кодекс проверить редис",
        ])
        .output()
        .expect("run ustami polish");

    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Final polished text."), "{stdout}");
}

#[test]
fn run_command_writes_isolated_history() {
    let state_dir = temp_state_dir();
    let output = Command::new(env!("CARGO_BIN_EXE_ustami"))
        .env("USTAMI_STATE_DIR", &state_dir)
        .env("USTAMI_DRY_RUN", "1")
        .args([
            "run",
            "--profile",
            "coding",
            "--text",
            "попроси кодекс проверить редис",
            "--copy",
        ])
        .output()
        .expect("run ustami");

    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );

    let history = Command::new(env!("CARGO_BIN_EXE_ustami"))
        .env("USTAMI_STATE_DIR", &state_dir)
        .args(["history", "--limit", "1"])
        .output()
        .expect("run history");

    assert!(
        history.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&history.stderr)
    );
    let stdout = String::from_utf8_lossy(&history.stdout);
    assert!(stdout.contains("Codex"), "{stdout}");
    assert!(stdout.contains("Redis"), "{stdout}");
}

#[test]
fn run_command_records_openai_polish_backend_with_fake_text() {
    let state_dir = temp_state_dir();
    let output = Command::new(env!("CARGO_BIN_EXE_ustami"))
        .env("USTAMI_STATE_DIR", &state_dir)
        .env("USTAMI_DRY_RUN", "1")
        .env("USTAMI_FAKE_OPENAI_POLISH_TEXT", "OpenAI polished output.")
        .args([
            "run",
            "--profile",
            "coding",
            "--polish-backend",
            "openai",
            "--text",
            "попроси кодекс проверить редис",
            "--no-copy",
        ])
        .output()
        .expect("run ustami");

    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let sessions =
        fs::read_to_string(Path::new(&state_dir).join("sessions.jsonl")).expect("sessions log");
    assert!(
        sessions.contains("\"final\":\"OpenAI polished output.\""),
        "{sessions}"
    );
    assert!(
        sessions.contains("\"polish_backend\":\"openai-polish\""),
        "{sessions}"
    );
}

#[test]
fn run_command_does_not_paste_when_no_copy_overrides_paste() {
    let state_dir = temp_state_dir();
    let output = Command::new(env!("CARGO_BIN_EXE_ustami"))
        .env("USTAMI_STATE_DIR", &state_dir)
        .env("USTAMI_DRY_RUN", "1")
        .args([
            "run",
            "--text",
            "попроси кодекс проверить редис",
            "--paste",
            "--no-copy",
        ])
        .output()
        .expect("run ustami");

    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );

    let sessions =
        fs::read_to_string(Path::new(&state_dir).join("sessions.jsonl")).expect("sessions log");
    assert!(sessions.contains("\"copied\":false"), "{sessions}");
    assert!(sessions.contains("\"pasted\":false"), "{sessions}");
}

#[test]
fn once_command_uses_config_defaults_and_no_copy_override() {
    let state_dir = temp_state_dir();
    let config_path = temp_file_path("config.json");
    fs::write(
        &config_path,
        r#"{
  "default_profile": "message",
  "copy_by_default": true
}"#,
    )
    .expect("write config");

    let output = Command::new(env!("CARGO_BIN_EXE_ustami"))
        .env("USTAMI_STATE_DIR", &state_dir)
        .env("USTAMI_CONFIG_PATH", &config_path)
        .env("USTAMI_DRY_RUN", "1")
        .env(
            "USTAMI_FAKE_ASR_TEXT",
            "пожалуйста попроси кодекс проверить редис",
        )
        .args(["once", "--seconds", "1", "--no-copy"])
        .output()
        .expect("run once");

    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("Попроси Codex проверить Redis."),
        "{stdout}"
    );

    let sessions =
        fs::read_to_string(Path::new(&state_dir).join("sessions.jsonl")).expect("sessions log");
    assert!(sessions.contains("\"profile\":\"message\""), "{sessions}");
    assert!(sessions.contains("\"copied\":false"), "{sessions}");
}

#[test]
fn once_command_emits_text_ready_notification_without_start_popup() {
    let state_dir = temp_state_dir();
    let notifications = temp_file_path("notifications.log");

    let output = Command::new(env!("CARGO_BIN_EXE_ustami"))
        .env("USTAMI_STATE_DIR", &state_dir)
        .env("USTAMI_NOTIFY_CAPTURE_PATH", &notifications)
        .env("USTAMI_DRY_RUN", "1")
        .env("USTAMI_FAKE_ASR_TEXT", "попроси кодекс проверить редис")
        .args(["once", "--seconds", "1", "--no-copy"])
        .output()
        .expect("run once");

    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        notification_bodies(&notifications),
        vec!["Recording stopped, processing", "Text ready"]
    );
}

#[test]
fn once_command_uses_openai_polish_backend_with_fake_text() {
    let state_dir = temp_state_dir();
    let notifications = temp_file_path("notifications.log");

    let output = Command::new(env!("CARGO_BIN_EXE_ustami"))
        .env("USTAMI_STATE_DIR", &state_dir)
        .env("USTAMI_NOTIFY_CAPTURE_PATH", &notifications)
        .env("USTAMI_DRY_RUN", "1")
        .env("USTAMI_FAKE_ASR_TEXT", "попроси кодекс проверить редис")
        .env(
            "USTAMI_FAKE_OPENAI_POLISH_TEXT",
            "OpenAI polished once output.",
        )
        .args([
            "once",
            "--seconds",
            "1",
            "--polish-backend",
            "openai",
            "--no-copy",
        ])
        .output()
        .expect("run once");

    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("OpenAI polished once output."), "{stdout}");

    let sessions =
        fs::read_to_string(Path::new(&state_dir).join("sessions.jsonl")).expect("sessions log");
    assert!(
        sessions.contains("\"polish_backend\":\"openai-polish\""),
        "{sessions}"
    );
}

#[test]
fn once_command_preserves_raw_text_when_openai_polish_fails() {
    let state_dir = temp_state_dir();
    let config_path = temp_file_path("polish-no-key.json");
    fs::write(
        &config_path,
        r#"{
  "polish_backend": "rules",
  "copy_by_default": false
}"#,
    )
    .expect("write config without api key");
    let output = Command::new(env!("CARGO_BIN_EXE_ustami"))
        .env("USTAMI_STATE_DIR", &state_dir)
        .env("USTAMI_CONFIG_PATH", &config_path)
        .env("USTAMI_DRY_RUN", "1")
        .env("USTAMI_FAKE_ASR_TEXT", "попроси кодекс проверить редис")
        .args([
            "once",
            "--seconds",
            "1",
            "--polish-backend",
            "openai",
            "--no-copy",
        ])
        .output()
        .expect("run once");

    assert!(
        !output.status.success(),
        "stdout={}",
        String::from_utf8_lossy(&output.stdout)
    );
    let sessions =
        fs::read_to_string(Path::new(&state_dir).join("sessions.jsonl")).expect("sessions log");
    assert!(
        sessions.contains("\"raw\":\"попроси кодекс проверить редис\""),
        "{sessions}"
    );
    assert!(
        sessions.contains("\"polish_backend\":\"openai-polish\""),
        "{sessions}"
    );
}

#[test]
fn once_command_emits_copy_failed_notification() {
    let state_dir = temp_state_dir();
    let notifications = temp_file_path("notifications.log");

    let output = Command::new(env!("CARGO_BIN_EXE_ustami"))
        .env("USTAMI_STATE_DIR", &state_dir)
        .env("USTAMI_NOTIFY_CAPTURE_PATH", &notifications)
        .env("USTAMI_DRY_RUN", "1")
        .env("USTAMI_DRY_RUN_CLIPBOARD_FAIL", "1")
        .env("USTAMI_FAKE_ASR_TEXT", "попроси кодекс проверить редис")
        .args(["once", "--seconds", "1", "--copy"])
        .output()
        .expect("run once");

    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        notification_bodies(&notifications),
        vec!["Recording stopped, processing", "Text ready, copy failed"]
    );
}

#[test]
fn once_command_emits_paste_failed_notification() {
    let state_dir = temp_state_dir();
    let notifications = temp_file_path("notifications.log");

    let output = Command::new(env!("CARGO_BIN_EXE_ustami"))
        .env("USTAMI_STATE_DIR", &state_dir)
        .env("USTAMI_NOTIFY_CAPTURE_PATH", &notifications)
        .env("USTAMI_DRY_RUN", "1")
        .env("USTAMI_DRY_RUN_PASTE_FAIL", "1")
        .env("USTAMI_FAKE_ASR_TEXT", "попроси кодекс проверить редис")
        .args(["once", "--seconds", "1", "--paste"])
        .output()
        .expect("run once");

    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        notification_bodies(&notifications),
        vec![
            "Recording stopped, processing",
            "Copied to clipboard, paste failed",
        ]
    );
}

#[test]
fn once_command_emits_successful_paste_notification() {
    let state_dir = temp_state_dir();
    let notifications = temp_file_path("notifications.log");

    let output = Command::new(env!("CARGO_BIN_EXE_ustami"))
        .env("USTAMI_STATE_DIR", &state_dir)
        .env("USTAMI_NOTIFY_CAPTURE_PATH", &notifications)
        .env("USTAMI_DRY_RUN", "1")
        .env("USTAMI_FAKE_ASR_TEXT", "попроси кодекс проверить редис")
        .args(["once", "--seconds", "1", "--paste"])
        .output()
        .expect("run once");

    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        notification_bodies(&notifications),
        vec!["Recording stopped, processing", "Pasted from clipboard"]
    );
}

#[test]
fn once_command_emits_paste_blocked_notification() {
    let state_dir = temp_state_dir();
    let notifications = temp_file_path("notifications.log");

    let output = Command::new(env!("CARGO_BIN_EXE_ustami"))
        .env("USTAMI_STATE_DIR", &state_dir)
        .env("USTAMI_NOTIFY_CAPTURE_PATH", &notifications)
        .env("USTAMI_DRY_RUN", "1")
        .env("USTAMI_FAKE_ASR_TEXT", "первая строка\nвторая строка")
        .args(["once", "--seconds", "1", "--profile", "raw", "--paste"])
        .output()
        .expect("run once");

    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        notification_bodies(&notifications),
        vec!["Recording stopped, processing", "Paste blocked for safety"]
    );
}

#[test]
fn once_command_dry_run_does_not_require_real_recorder_backend() {
    let state_dir = temp_state_dir();

    let output = Command::new(env!("CARGO_BIN_EXE_ustami"))
        .env("USTAMI_STATE_DIR", &state_dir)
        .env("PATH", "")
        .env("USTAMI_DRY_RUN", "1")
        .env("USTAMI_FAKE_ASR_TEXT", "попроси кодекс проверить редис")
        .args(["once", "--seconds", "1", "--no-copy"])
        .output()
        .expect("run once");

    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn once_command_does_not_paste_when_no_copy_overrides_paste() {
    let state_dir = temp_state_dir();

    let output = Command::new(env!("CARGO_BIN_EXE_ustami"))
        .env("USTAMI_STATE_DIR", &state_dir)
        .env("USTAMI_DRY_RUN", "1")
        .env("USTAMI_FAKE_ASR_TEXT", "попроси кодекс проверить редис")
        .args(["once", "--seconds", "1", "--paste", "--no-copy"])
        .output()
        .expect("run once");

    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );

    let sessions =
        fs::read_to_string(Path::new(&state_dir).join("sessions.jsonl")).expect("sessions log");
    assert!(sessions.contains("\"copied\":false"), "{sessions}");
    assert!(sessions.contains("\"pasted\":false"), "{sessions}");
}

#[test]
fn once_command_fails_for_invalid_explicit_config_path_before_side_effects() {
    let state_dir = temp_state_dir();
    let missing_config = temp_file_path("missing-config.json");

    let output = Command::new(env!("CARGO_BIN_EXE_ustami"))
        .env("USTAMI_STATE_DIR", &state_dir)
        .env("USTAMI_CONFIG_PATH", &missing_config)
        .env("USTAMI_DRY_RUN", "1")
        .args(["once", "--seconds", "1"])
        .output()
        .expect("run once");

    assert!(
        !output.status.success(),
        "stdout={}",
        String::from_utf8_lossy(&output.stdout)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("does not exist"), "{stderr}");
    assert!(!Path::new(&state_dir).join("sessions.jsonl").exists());
}

#[test]
fn once_command_reports_missing_recorder_before_openai_key_lookup() {
    let state_dir = temp_state_dir();

    let output = Command::new(env!("CARGO_BIN_EXE_ustami"))
        .env("USTAMI_STATE_DIR", &state_dir)
        .env("PATH", "")
        .env("USTAMI_FAKE_ASR_TEXT", "попроси кодекс проверить редис")
        .args(["once", "--seconds", "1"])
        .output()
        .expect("run once");

    assert!(
        !output.status.success(),
        "stdout={}",
        String::from_utf8_lossy(&output.stdout)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("no recorder backend found"), "{stderr}");
    assert!(!stderr.contains("OpenAI API key"), "{stderr}");
}

#[test]
fn once_command_fails_for_malformed_config_before_side_effects() {
    let state_dir = temp_state_dir();
    let config_path = temp_file_path("bad-config.json");
    fs::write(&config_path, "{not json").expect("write malformed config");

    let output = Command::new(env!("CARGO_BIN_EXE_ustami"))
        .env("USTAMI_STATE_DIR", &state_dir)
        .env("USTAMI_CONFIG_PATH", &config_path)
        .env("USTAMI_DRY_RUN", "1")
        .args(["once", "--seconds", "1"])
        .output()
        .expect("run once");

    assert!(
        !output.status.success(),
        "stdout={}",
        String::from_utf8_lossy(&output.stdout)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("parse config"), "{stderr}");
    assert!(!Path::new(&state_dir).join("sessions.jsonl").exists());
}

#[test]
fn once_command_cleans_up_audio_after_recorder_failure() {
    let state_dir = temp_state_dir();

    let output = Command::new(env!("CARGO_BIN_EXE_ustami"))
        .env("USTAMI_STATE_DIR", &state_dir)
        .env("USTAMI_DRY_RUN", "1")
        .env("USTAMI_DRY_RUN_RECORDER_FAIL", "1")
        .env("USTAMI_FAKE_ASR_TEXT", "попроси кодекс проверить редис")
        .args(["once", "--seconds", "1"])
        .output()
        .expect("run once");

    assert!(
        !output.status.success(),
        "stdout={}",
        String::from_utf8_lossy(&output.stdout)
    );

    let entries = fs::read_dir(&state_dir)
        .expect("state dir entries")
        .map(|entry| {
            entry
                .expect("entry")
                .file_name()
                .to_string_lossy()
                .to_string()
        })
        .collect::<Vec<_>>();
    assert_eq!(entries, vec!["sessions.jsonl".to_string()], "{entries:?}");

    let sessions =
        fs::read_to_string(Path::new(&state_dir).join("sessions.jsonl")).expect("sessions log");
    assert!(sessions.contains("dry-run recorder failure"), "{sessions}");
}

#[test]
fn toggle_command_start_and_stop_use_stored_start_options() {
    let state_dir = temp_state_dir();

    let start = Command::new(env!("CARGO_BIN_EXE_ustami"))
        .env("USTAMI_STATE_DIR", &state_dir)
        .env("USTAMI_DRY_RUN", "1")
        .args(["toggle", "--profile", "message", "--no-copy"])
        .output()
        .expect("start toggle");

    assert!(
        start.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&start.stderr)
    );
    assert!(Path::new(&state_dir).join("toggle-state.json").exists());
    assert!(!Path::new(&state_dir).join("sessions.jsonl").exists());

    let stop = Command::new(env!("CARGO_BIN_EXE_ustami"))
        .env("USTAMI_STATE_DIR", &state_dir)
        .env("USTAMI_DRY_RUN", "1")
        .env("USTAMI_FAKE_ASR_TEXT", "попроси кодекс проверить редис")
        .args(["toggle", "--profile", "coding", "--paste"])
        .output()
        .expect("stop toggle");

    assert!(
        stop.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&stop.stderr)
    );
    assert!(!Path::new(&state_dir).join("toggle-state.json").exists());

    let sessions =
        fs::read_to_string(Path::new(&state_dir).join("sessions.jsonl")).expect("sessions log");
    assert!(sessions.contains("\"profile\":\"message\""), "{sessions}");
    assert!(sessions.contains("\"copied\":false"), "{sessions}");
    assert!(sessions.contains("\"pasted\":false"), "{sessions}");
}

#[test]
fn toggle_command_emits_start_and_completion_notifications() {
    let state_dir = temp_state_dir();
    let notifications = temp_file_path("notifications.log");

    let start = Command::new(env!("CARGO_BIN_EXE_ustami"))
        .env("USTAMI_STATE_DIR", &state_dir)
        .env("USTAMI_NOTIFY_CAPTURE_PATH", &notifications)
        .env("USTAMI_DRY_RUN", "1")
        .args(["toggle", "--profile", "coding", "--copy"])
        .output()
        .expect("start toggle");

    assert!(
        start.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&start.stderr)
    );

    let stop = Command::new(env!("CARGO_BIN_EXE_ustami"))
        .env("USTAMI_STATE_DIR", &state_dir)
        .env("USTAMI_NOTIFY_CAPTURE_PATH", &notifications)
        .env("USTAMI_DRY_RUN", "1")
        .env("USTAMI_FAKE_ASR_TEXT", "попроси кодекс проверить редис")
        .args(["toggle"])
        .output()
        .expect("stop toggle");

    assert!(
        stop.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&stop.stderr)
    );
    assert_eq!(
        notification_bodies(&notifications),
        vec![
            "Recording started",
            "Recording stopped, processing",
            "Copied to clipboard",
        ]
    );
}

#[test]
fn toggle_command_cleans_up_after_startup_failure() {
    let state_dir = temp_state_dir();
    let output = Command::new(env!("CARGO_BIN_EXE_ustami"))
        .env("USTAMI_STATE_DIR", &state_dir)
        .env("USTAMI_DRY_RUN", "1")
        .env("USTAMI_DRY_RUN_START_FAIL", "1")
        .args(["toggle", "--profile", "coding", "--copy"])
        .output()
        .expect("start toggle with failure");

    assert!(
        !output.status.success(),
        "stdout={}",
        String::from_utf8_lossy(&output.stdout)
    );
    assert!(!Path::new(&state_dir).join("toggle-state.json").exists());

    let entries = fs::read_dir(&state_dir)
        .expect("state dir entries")
        .map(|entry| {
            entry
                .expect("entry")
                .file_name()
                .to_string_lossy()
                .to_string()
        })
        .collect::<Vec<_>>();
    assert!(entries.is_empty(), "{entries:?}");
}

#[test]
fn toggle_command_fails_for_malformed_state_file() {
    let state_dir = temp_state_dir();
    fs::create_dir_all(&state_dir).expect("create state dir");
    fs::write(Path::new(&state_dir).join("toggle-state.json"), "{not json")
        .expect("write malformed toggle state");

    let output = Command::new(env!("CARGO_BIN_EXE_ustami"))
        .env("USTAMI_STATE_DIR", &state_dir)
        .env("USTAMI_DRY_RUN", "1")
        .args(["toggle", "--profile", "message", "--no-copy"])
        .output()
        .expect("toggle with malformed state");

    assert!(
        !output.status.success(),
        "stdout={}",
        String::from_utf8_lossy(&output.stdout)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("parse toggle state"), "{stderr}");
}

#[test]
fn toggle_command_persists_allow_multiline_paste_across_stop() {
    let state_dir = temp_state_dir();

    let start = Command::new(env!("CARGO_BIN_EXE_ustami"))
        .env("USTAMI_STATE_DIR", &state_dir)
        .env("USTAMI_DRY_RUN", "1")
        .args(["toggle", "--paste", "--allow-multiline-paste"])
        .output()
        .expect("start toggle");

    assert!(
        start.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&start.stderr)
    );

    let stop = Command::new(env!("CARGO_BIN_EXE_ustami"))
        .env("USTAMI_STATE_DIR", &state_dir)
        .env("USTAMI_DRY_RUN", "1")
        .env("USTAMI_FAKE_ASR_TEXT", "первая строка\nвторая строка")
        .args(["toggle"])
        .output()
        .expect("stop toggle");

    assert!(
        stop.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&stop.stderr)
    );
    let sessions =
        fs::read_to_string(Path::new(&state_dir).join("sessions.jsonl")).expect("sessions log");
    assert!(sessions.contains("\"copied\":true"), "{sessions}");
    assert!(sessions.contains("\"pasted\":true"), "{sessions}");
}

#[test]
fn toggle_command_preserves_state_when_stop_processing_is_blocked_by_bad_config() {
    let state_dir = temp_state_dir();
    let config_path = temp_file_path("bad-toggle-config.json");

    let start = Command::new(env!("CARGO_BIN_EXE_ustami"))
        .env("USTAMI_STATE_DIR", &state_dir)
        .env("USTAMI_DRY_RUN", "1")
        .args(["toggle", "--profile", "coding", "--no-copy"])
        .output()
        .expect("start toggle");

    assert!(
        start.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&start.stderr)
    );

    fs::write(&config_path, "{not json").expect("write malformed config");

    let stop = Command::new(env!("CARGO_BIN_EXE_ustami"))
        .env("USTAMI_STATE_DIR", &state_dir)
        .env("USTAMI_DRY_RUN", "1")
        .env("USTAMI_CONFIG_PATH", &config_path)
        .args(["toggle"])
        .output()
        .expect("stop toggle with bad config");

    assert!(
        !stop.status.success(),
        "stdout={}",
        String::from_utf8_lossy(&stop.stdout)
    );
    let stderr = String::from_utf8_lossy(&stop.stderr);
    assert!(stderr.contains("parse config"), "{stderr}");
    assert!(Path::new(&state_dir).join("toggle-state.json").exists());
}

#[test]
fn toggle_command_clears_state_after_paste_failure_and_keeps_copy() {
    let state_dir = temp_state_dir();

    let start = Command::new(env!("CARGO_BIN_EXE_ustami"))
        .env("USTAMI_STATE_DIR", &state_dir)
        .env("USTAMI_DRY_RUN", "1")
        .args(["toggle", "--profile", "coding", "--paste"])
        .output()
        .expect("start toggle");

    assert!(
        start.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&start.stderr)
    );

    let stop = Command::new(env!("CARGO_BIN_EXE_ustami"))
        .env("USTAMI_STATE_DIR", &state_dir)
        .env("USTAMI_DRY_RUN", "1")
        .env("USTAMI_DRY_RUN_PASTE_FAIL", "1")
        .env("USTAMI_FAKE_ASR_TEXT", "попроси кодекс проверить редис")
        .args(["toggle"])
        .output()
        .expect("stop toggle");

    assert!(
        stop.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&stop.stderr)
    );
    assert!(!Path::new(&state_dir).join("toggle-state.json").exists());

    let sessions =
        fs::read_to_string(Path::new(&state_dir).join("sessions.jsonl")).expect("sessions log");
    assert!(sessions.contains("\"copied\":true"), "{sessions}");
    assert!(sessions.contains("\"pasted\":false"), "{sessions}");
    assert!(
        sessions.contains("paste: dry-run paste failure"),
        "{sessions}"
    );
}

#[test]
fn toggle_command_reuses_retryable_processing_failure_notification() {
    let state_dir = temp_state_dir();
    let config_path = temp_file_path("bad-toggle-config.json");
    let notifications = temp_file_path("notifications.log");

    let start = Command::new(env!("CARGO_BIN_EXE_ustami"))
        .env("USTAMI_STATE_DIR", &state_dir)
        .env("USTAMI_NOTIFY_CAPTURE_PATH", &notifications)
        .env("USTAMI_DRY_RUN", "1")
        .args(["toggle", "--profile", "coding", "--no-copy"])
        .output()
        .expect("start toggle");

    assert!(
        start.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&start.stderr)
    );

    fs::write(&config_path, "{not json").expect("write malformed config");

    for _ in 0..2 {
        let stop = Command::new(env!("CARGO_BIN_EXE_ustami"))
            .env("USTAMI_STATE_DIR", &state_dir)
            .env("USTAMI_NOTIFY_CAPTURE_PATH", &notifications)
            .env("USTAMI_DRY_RUN", "1")
            .env("USTAMI_CONFIG_PATH", &config_path)
            .args(["toggle"])
            .output()
            .expect("stop toggle with bad config");

        assert!(
            !stop.status.success(),
            "stdout={}",
            String::from_utf8_lossy(&stop.stdout)
        );
    }

    assert_eq!(
        notification_bodies(&notifications),
        vec![
            "Recording started",
            "Recording stopped, processing",
            "Recording captured, processing failed. Press the shortcut again after fixing the issue.",
            "Recording stopped, processing",
            "Recording captured, processing failed. Press the shortcut again after fixing the issue.",
        ]
    );
}

#[test]
fn toggle_command_cleans_stale_state_and_starts_fresh_recording() {
    let state_dir = temp_state_dir();
    fs::create_dir_all(&state_dir).expect("create state dir");
    let stale_audio = Path::new(&state_dir).join("recording-stale.wav");
    fs::write(
        Path::new(&state_dir).join("toggle-state.json"),
        format!(
            "{{\"pid\":999999,\"recorder_backend\":\"ffmpeg\",\"process_started_at\":\"Mon Apr 21 12:00:00 2026\",\"recording_active\":true,\"audio_path\":\"{}\",\"profile\":\"coding\",\"copy\":false,\"paste_after_copy\":false,\"allow_multiline_paste\":false,\"dry_run\":false,\"started_at_ms\":1}}",
            stale_audio.display()
        ),
    )
    .expect("write stale state");

    let output = Command::new(env!("CARGO_BIN_EXE_ustami"))
        .env("USTAMI_STATE_DIR", &state_dir)
        .env("USTAMI_DRY_RUN", "1")
        .args(["toggle", "--profile", "message", "--no-copy"])
        .output()
        .expect("toggle after stale state");

    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("stale toggle state cleaned"), "{stdout}");
    assert!(Path::new(&state_dir).join("toggle-state.json").exists());

    let state =
        fs::read_to_string(Path::new(&state_dir).join("toggle-state.json")).expect("toggle state");
    assert!(state.contains("\"profile\":\"message\""), "{state}");
    assert!(state.contains("\"dry_run\":true"), "{state}");
}

#[test]
fn toggle_command_cleans_inactive_state_when_audio_is_missing() {
    let state_dir = temp_state_dir();
    fs::create_dir_all(&state_dir).expect("create state dir");
    fs::write(
        Path::new(&state_dir).join("toggle-state.json"),
        format!(
            "{{\"pid\":0,\"recorder_backend\":\"dry-run\",\"process_started_at\":\"\",\"recording_active\":false,\"audio_path\":\"{}\",\"profile\":\"coding\",\"copy\":false,\"paste_after_copy\":false,\"allow_multiline_paste\":false,\"dry_run\":true,\"started_at_ms\":1}}",
            Path::new(&state_dir).join("recording-missing.wav").display()
        ),
    )
    .expect("write inactive state");

    let output = Command::new(env!("CARGO_BIN_EXE_ustami"))
        .env("USTAMI_STATE_DIR", &state_dir)
        .env("USTAMI_DRY_RUN", "1")
        .args(["toggle", "--profile", "message", "--no-copy"])
        .output()
        .expect("toggle after inactive missing audio");

    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("stale toggle state cleaned"), "{stdout}");

    let state =
        fs::read_to_string(Path::new(&state_dir).join("toggle-state.json")).expect("toggle state");
    assert!(state.contains("\"recording_active\":true"), "{state}");
    assert!(state.contains("\"profile\":\"message\""), "{state}");
}

#[test]
fn doctor_reports_notification_backend_in_text_and_json_modes() {
    let text = Command::new(env!("CARGO_BIN_EXE_ustami"))
        .env("PATH", "")
        .arg("doctor")
        .output()
        .expect("run doctor");
    assert!(
        text.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&text.stderr)
    );
    let stdout = String::from_utf8_lossy(&text.stdout);
    assert!(stdout.contains("notification_backend: none"), "{stdout}");

    let json = Command::new(env!("CARGO_BIN_EXE_ustami"))
        .env("PATH", "")
        .args(["doctor", "--json"])
        .output()
        .expect("run doctor --json");
    assert!(
        json.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&json.stderr)
    );
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(stdout.contains("\"notification_backend\":null"), "{stdout}");
}

#[test]
fn repolish_command_reuses_raw_text_and_logs_new_session() {
    let state_dir = temp_state_dir();
    let original = Command::new(env!("CARGO_BIN_EXE_ustami"))
        .env("USTAMI_STATE_DIR", &state_dir)
        .env("USTAMI_DRY_RUN", "1")
        .args([
            "run",
            "--profile",
            "coding",
            "--text",
            "попроси кодекс проверить редис",
            "--no-copy",
        ])
        .output()
        .expect("run original session");

    assert!(
        original.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&original.stderr)
    );
    let original_id = extract_id(&String::from_utf8_lossy(&original.stdout));

    let repolish = Command::new(env!("CARGO_BIN_EXE_ustami"))
        .env("USTAMI_STATE_DIR", &state_dir)
        .env("USTAMI_FAKE_OPENAI_POLISH_TEXT", "Repolished output.")
        .args(["repolish", &original_id, "--polish-backend", "openai"])
        .output()
        .expect("run repolish");

    assert!(
        repolish.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&repolish.stderr)
    );
    let stdout = String::from_utf8_lossy(&repolish.stdout);
    assert!(stdout.contains("Repolished output."), "{stdout}");

    let sessions =
        fs::read_to_string(Path::new(&state_dir).join("sessions.jsonl")).expect("sessions log");
    assert!(
        sessions.contains("\"raw\":\"попроси кодекс проверить редис\""),
        "{sessions}"
    );
    assert!(
        sessions.contains("\"polish_backend\":\"openai-polish\""),
        "{sessions}"
    );
}

#[test]
fn doctor_reports_notification_backend_when_notify_send_and_session_are_present() {
    let tools_dir = temp_state_dir();
    fs::create_dir_all(&tools_dir).expect("create tools dir");
    write_executable(
        &Path::new(&tools_dir).join("notify-send"),
        "#!/usr/bin/env bash\nexit 0\n",
    );

    let path = format!("{}:/usr/bin:/bin", tools_dir);

    let text = Command::new(env!("CARGO_BIN_EXE_ustami"))
        .env("PATH", &path)
        .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/tmp/fake-bus")
        .arg("doctor")
        .output()
        .expect("run doctor");
    assert!(
        text.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&text.stderr)
    );
    let stdout = String::from_utf8_lossy(&text.stdout);
    assert!(
        stdout.contains("notification_backend: notify-send"),
        "{stdout}"
    );

    let json = Command::new(env!("CARGO_BIN_EXE_ustami"))
        .env("PATH", &path)
        .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/tmp/fake-bus")
        .args(["doctor", "--json"])
        .output()
        .expect("run doctor --json");
    assert!(
        json.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&json.stderr)
    );
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert!(
        stdout.contains("\"notification_backend\":\"notify-send\""),
        "{stdout}"
    );
}

#[test]
fn once_command_ignores_notification_backend_failure() {
    let state_dir = temp_state_dir();
    let tools_dir = temp_state_dir();
    fs::create_dir_all(&tools_dir).expect("create tools dir");
    write_executable(
        &Path::new(&tools_dir).join("notify-send"),
        "#!/usr/bin/env bash\nexit 1\n",
    );

    let output = Command::new(env!("CARGO_BIN_EXE_ustami"))
        .env("USTAMI_STATE_DIR", &state_dir)
        .env("PATH", format!("{}:/usr/bin:/bin", tools_dir))
        .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/tmp/fake-bus")
        .env("USTAMI_DRY_RUN", "1")
        .env("USTAMI_FAKE_ASR_TEXT", "попроси кодекс проверить редис")
        .args(["once", "--seconds", "1", "--no-copy"])
        .output()
        .expect("run once");

    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn temp_state_dir() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    std::env::temp_dir()
        .join(format!("ustami-test-{}-{now}", std::process::id()))
        .to_string_lossy()
        .to_string()
}

fn temp_file_path(name: &str) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    std::env::temp_dir()
        .join(format!("ustami-test-{name}-{now}-{}", std::process::id()))
        .to_string_lossy()
        .to_string()
}

fn notification_bodies(path: &str) -> Vec<String> {
    fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter_map(|line| {
            let mut parts = line.splitn(4, '\t');
            let _summary = parts.next()?;
            let body = parts.next()?;
            Some(body.to_string())
        })
        .collect()
}

fn extract_id(stdout: &str) -> String {
    stdout
        .lines()
        .find_map(|line| line.strip_prefix("id: ").map(ToString::to_string))
        .expect("stdout contains session id")
}

fn write_executable(path: &Path, content: &str) {
    fs::write(path, content).expect("write executable file");
    #[cfg(unix)]
    {
        let permissions = fs::Permissions::from_mode(0o755);
        fs::set_permissions(path, permissions).expect("set executable permissions");
    }
}
