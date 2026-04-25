use serde::Deserialize;
use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};

const DEFAULT_OPENAI_ASR_MODEL: &str = "gpt-4o-mini-transcribe";
const DEFAULT_OPENAI_POLISH_MODEL: &str = "gpt-4.1-mini";
const DEFAULT_POLISH_BACKEND: &str = "rules";
const DEFAULT_TIMEOUT_SECS: u64 = 60;
const DEFAULT_PROFILE: &str = "coding";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeConfig {
    pub openai_api_key: Option<String>,
    pub openai_asr_model: String,
    pub openai_polish_model: String,
    pub polish_backend: String,
    pub timeout_secs: u64,
    pub default_profile: String,
    pub copy_by_default: bool,
}

#[derive(Debug, Default, Clone, Deserialize)]
struct FileConfig {
    openai_api_key: Option<String>,
    openai_asr_model: Option<String>,
    openai_polish_model: Option<String>,
    polish_backend: Option<String>,
    timeout_secs: Option<u64>,
    default_profile: Option<String>,
    copy_by_default: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ConfigLookup {
    path: Option<PathBuf>,
    explicit: bool,
}

pub fn state_dir() -> PathBuf {
    if let Ok(dir) = env::var("USTAMI_STATE_DIR") {
        return PathBuf::from(dir);
    }

    if let Ok(xdg) = env::var("XDG_STATE_HOME") {
        return PathBuf::from(xdg).join("ustami");
    }
    if let Ok(home) = env::var("HOME") {
        return PathBuf::from(home).join(".local/state/ustami");
    }

    PathBuf::from(".ustami-state")
}

pub fn config_path() -> Option<PathBuf> {
    resolve_config_lookup(
        env::var_os("USTAMI_CONFIG_PATH"),
        env::var_os("XDG_CONFIG_HOME"),
        env::var_os("HOME"),
    )
    .path
}

pub fn runtime_config() -> Result<RuntimeConfig, String> {
    runtime_config_from_lookup(
        env::var_os("USTAMI_CONFIG_PATH"),
        env::var_os("XDG_CONFIG_HOME"),
        env::var_os("HOME"),
        |key| env::var(key).ok(),
    )
}

pub fn sessions_path() -> PathBuf {
    state_dir().join("sessions.jsonl")
}

pub fn toggle_state_path() -> PathBuf {
    state_dir().join("toggle-state.json")
}

pub fn toggle_lock_path() -> PathBuf {
    state_dir().join("toggle-state.lock")
}

pub fn recording_path() -> PathBuf {
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    state_dir().join(format!("recording-{timestamp}-{}.wav", std::process::id()))
}

pub fn ensure_private_dir(path: &Path) -> Result<(), String> {
    #[cfg(unix)]
    {
        let mut builder = fs::DirBuilder::new();
        builder.recursive(true).mode(0o700);
        builder
            .create(path)
            .map_err(|err| format!("create private dir `{}`: {err}", path.display()))
    }

    #[cfg(not(unix))]
    {
        fs::create_dir_all(path).map_err(|err| format!("create dir `{}`: {err}", path.display()))
    }
}

pub fn create_private_file(path: &Path) -> Result<File, String> {
    ensure_private_parent(path)?;
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    options.mode(0o600);

    options
        .open(path)
        .map_err(|err| format!("create private file `{}`: {err}", path.display()))
}

pub fn write_private_file(path: &Path, contents: &[u8]) -> Result<(), String> {
    let mut file = create_private_file(path)?;
    file.write_all(contents)
        .map_err(|err| format!("write private file `{}`: {err}", path.display()))
}

pub fn set_private_file_permissions(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Ok(());
    }

    #[cfg(unix)]
    {
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))
            .map_err(|err| format!("set private permissions `{}`: {err}", path.display()))?;
    }
    Ok(())
}

fn ensure_private_parent(path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        ensure_private_dir(parent)?;
    }
    Ok(())
}

fn runtime_config_from_lookup<F>(
    config_override: Option<std::ffi::OsString>,
    xdg_config_home: Option<std::ffi::OsString>,
    home: Option<std::ffi::OsString>,
    env_lookup: F,
) -> Result<RuntimeConfig, String>
where
    F: Fn(&str) -> Option<String>,
{
    let lookup = resolve_config_lookup(config_override, xdg_config_home, home);
    let file_config = load_file_config(&lookup)?;
    Ok(RuntimeConfig {
        openai_api_key: env_lookup("OPENAI_API_KEY").or(file_config.openai_api_key),
        openai_asr_model: env_lookup("USTAMI_OPENAI_ASR_MODEL")
            .or(file_config.openai_asr_model)
            .unwrap_or_else(|| DEFAULT_OPENAI_ASR_MODEL.to_string()),
        openai_polish_model: env_lookup("USTAMI_OPENAI_POLISH_MODEL")
            .or(file_config.openai_polish_model)
            .unwrap_or_else(|| DEFAULT_OPENAI_POLISH_MODEL.to_string()),
        polish_backend: env_lookup("USTAMI_POLISH_BACKEND")
            .or(file_config.polish_backend)
            .unwrap_or_else(|| DEFAULT_POLISH_BACKEND.to_string()),
        timeout_secs: parse_env_u64(env_lookup("USTAMI_TIMEOUT_SECS"), "USTAMI_TIMEOUT_SECS")?
            .or(file_config.timeout_secs)
            .unwrap_or(DEFAULT_TIMEOUT_SECS),
        default_profile: env_lookup("USTAMI_DEFAULT_PROFILE")
            .or(file_config.default_profile)
            .unwrap_or_else(|| DEFAULT_PROFILE.to_string()),
        copy_by_default: parse_env_bool(
            env_lookup("USTAMI_COPY_BY_DEFAULT"),
            "USTAMI_COPY_BY_DEFAULT",
        )?
        .or(file_config.copy_by_default)
        .unwrap_or(false),
    })
}

fn resolve_config_lookup(
    config_override: Option<std::ffi::OsString>,
    xdg_config_home: Option<std::ffi::OsString>,
    home: Option<std::ffi::OsString>,
) -> ConfigLookup {
    if let Some(path) = config_override {
        return ConfigLookup {
            path: Some(PathBuf::from(path)),
            explicit: true,
        };
    }

    if let Some(xdg) = xdg_config_home {
        return ConfigLookup {
            path: Some(PathBuf::from(xdg).join("ustami/config.json")),
            explicit: false,
        };
    }
    if let Some(home) = home {
        return ConfigLookup {
            path: Some(PathBuf::from(home).join(".config/ustami/config.json")),
            explicit: false,
        };
    }

    ConfigLookup {
        path: None,
        explicit: false,
    }
}

fn load_file_config(lookup: &ConfigLookup) -> Result<FileConfig, String> {
    let Some(path) = &lookup.path else {
        return Ok(FileConfig::default());
    };

    if !path.exists() {
        if lookup.explicit {
            return Err(format!("config path `{}` does not exist", path.display()));
        }
        return Ok(FileConfig::default());
    }

    let content = fs::read_to_string(path)
        .map_err(|err| format!("read config `{}`: {err}", path.display()))?;
    parse_file_config(&content, path)
}

fn parse_file_config(content: &str, path: &Path) -> Result<FileConfig, String> {
    serde_json::from_str(content).map_err(|err| format!("parse config `{}`: {err}", path.display()))
}

fn parse_env_bool(value: Option<String>, name: &str) -> Result<Option<bool>, String> {
    let Some(value) = value else {
        return Ok(None);
    };

    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Ok(Some(true)),
        "0" | "false" | "no" | "off" => Ok(Some(false)),
        _ => Err(format!("invalid {name} `{value}`; expected true/false")),
    }
}

fn parse_env_u64(value: Option<String>, name: &str) -> Result<Option<u64>, String> {
    let Some(value) = value else {
        return Ok(None);
    };

    value
        .trim()
        .parse::<u64>()
        .map(Some)
        .map_err(|_| format!("invalid {name} `{value}`; expected unsigned integer"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn runtime_config_prefers_env_over_config_file() {
        let path = write_config(
            r#"{
                "openai_api_key": "file-key",
                "openai_asr_model": "file-model",
                "openai_polish_model": "file-polish-model",
                "polish_backend": "rules",
                "timeout_secs": 10,
                "default_profile": "message",
                "copy_by_default": false
            }"#,
        );
        let env = HashMap::from([
            ("OPENAI_API_KEY", "env-key".to_string()),
            ("USTAMI_OPENAI_ASR_MODEL", "env-model".to_string()),
            ("USTAMI_OPENAI_POLISH_MODEL", "env-polish-model".to_string()),
            ("USTAMI_POLISH_BACKEND", "openai".to_string()),
            ("USTAMI_TIMEOUT_SECS", "42".to_string()),
            ("USTAMI_DEFAULT_PROFILE", "coding".to_string()),
            ("USTAMI_COPY_BY_DEFAULT", "true".to_string()),
        ]);

        let config =
            runtime_config_from_lookup(Some(path.into()), None, None, |key| env.get(key).cloned())
                .expect("config");

        assert_eq!(
            config,
            RuntimeConfig {
                openai_api_key: Some("env-key".to_string()),
                openai_asr_model: "env-model".to_string(),
                openai_polish_model: "env-polish-model".to_string(),
                polish_backend: "openai".to_string(),
                timeout_secs: 42,
                default_profile: "coding".to_string(),
                copy_by_default: true,
            }
        );
    }

    #[test]
    fn missing_default_config_is_not_an_error() {
        let config = runtime_config_from_lookup(None, None, None, |_| None).expect("config");

        assert_eq!(config.openai_api_key, None);
        assert_eq!(config.openai_asr_model, DEFAULT_OPENAI_ASR_MODEL);
        assert_eq!(config.openai_polish_model, DEFAULT_OPENAI_POLISH_MODEL);
        assert_eq!(config.polish_backend, DEFAULT_POLISH_BACKEND);
        assert_eq!(config.timeout_secs, DEFAULT_TIMEOUT_SECS);
        assert_eq!(config.default_profile, DEFAULT_PROFILE);
        assert!(!config.copy_by_default);
    }

    #[test]
    fn explicit_missing_config_is_an_error() {
        let err =
            runtime_config_from_lookup(Some("/tmp/does-not-exist.json".into()), None, None, |_| {
                None
            })
            .expect_err("missing explicit config should fail");

        assert!(err.contains("does not exist"), "{err}");
    }

    #[test]
    fn malformed_config_fails() {
        let path = write_config("{not-json");
        let err = runtime_config_from_lookup(Some(path.into()), None, None, |_| None)
            .expect_err("invalid json");

        assert!(err.contains("parse config"), "{err}");
    }

    #[test]
    fn invalid_bool_env_fails() {
        let err = runtime_config_from_lookup(None, None, None, |key| {
            if key == "USTAMI_COPY_BY_DEFAULT" {
                Some("maybe".to_string())
            } else {
                None
            }
        })
        .expect_err("invalid bool");

        assert!(err.contains("USTAMI_COPY_BY_DEFAULT"), "{err}");
    }

    #[cfg(unix)]
    #[test]
    fn private_file_helpers_use_restrictive_permissions() {
        let dir = PathBuf::from(temp_file_path("private-state-dir"));
        let path = dir.join("sessions.jsonl");

        write_private_file(&path, b"{}\n").expect("write private file");

        let dir_mode = fs::metadata(&dir)
            .expect("dir metadata")
            .permissions()
            .mode()
            & 0o777;
        let file_mode = fs::metadata(&path)
            .expect("file metadata")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(dir_mode, 0o700);
        assert_eq!(file_mode, 0o600);
    }

    fn write_config(content: &str) -> String {
        let path = temp_file_path("config.json");
        fs::write(&path, content).expect("write config");
        path
    }

    fn temp_file_path(name: &str) -> String {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        std::env::temp_dir()
            .join(format!("ustami-{name}-{now}-{}", std::process::id()))
            .to_string_lossy()
            .to_string()
    }
}
