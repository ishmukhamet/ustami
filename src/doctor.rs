use crate::config;
use crate::json;
use crate::notify;
use std::env;

pub fn run(as_json: bool) -> Result<(), String> {
    let report = DoctorReport::collect()?;
    if as_json {
        println!("{}", report.to_json());
    } else {
        println!("os: {}", report.os);
        println!("openai_api_key_present: {}", report.openai_api_key_present);
        println!(
            "clipboard_backend: {}",
            report.clipboard_backend.as_deref().unwrap_or("none")
        );
        println!(
            "paste_backend: {}",
            report.paste_backend.as_deref().unwrap_or("none")
        );
        println!(
            "recorder_backend: {}",
            report.recorder_backend.as_deref().unwrap_or("none")
        );
        println!(
            "notification_backend: {}",
            report.notification_backend.as_deref().unwrap_or("none")
        );
        if let Some(hint) = &report.microphone_permission_hint {
            println!("microphone_permission_hint: {hint}");
        }
        if let Some(hint) = &report.paste_permission_hint {
            println!("paste_permission_hint: {hint}");
        }
        if let Some(hint) = &report.shortcut_env_hint {
            println!("shortcut_env_hint: {hint}");
        }
        println!("state_dir: {}", crate::config::state_dir().display());
    }
    Ok(())
}

#[derive(Debug, Clone)]
struct DoctorReport {
    os: String,
    openai_api_key_present: bool,
    clipboard_backend: Option<String>,
    paste_backend: Option<String>,
    recorder_backend: Option<String>,
    notification_backend: Option<String>,
    microphone_permission_hint: Option<String>,
    paste_permission_hint: Option<String>,
    shortcut_env_hint: Option<String>,
}

impl DoctorReport {
    fn collect() -> Result<Self, String> {
        let runtime = config::runtime_config()?;
        Ok(Self {
            os: env::consts::OS.to_string(),
            openai_api_key_present: runtime.openai_api_key.is_some(),
            clipboard_backend: detect_clipboard(),
            paste_backend: detect_paste(),
            recorder_backend: crate::audio::recorder_backend_name().map(str::to_string),
            notification_backend: notify::backend_name(),
            microphone_permission_hint: microphone_permission_hint(env::consts::OS),
            paste_permission_hint: paste_permission_hint(env::consts::OS),
            shortcut_env_hint: shortcut_env_hint(env::consts::OS),
        })
    }

    fn to_json(&self) -> String {
        format!(
            "{{\"os\":\"{}\",\"openai_api_key_present\":{},\"clipboard_backend\":{},\"paste_backend\":{},\"recorder_backend\":{},\"notification_backend\":{},\"microphone_permission_hint\":{},\"paste_permission_hint\":{},\"shortcut_env_hint\":{}}}",
            json::escape(&self.os),
            self.openai_api_key_present,
            opt_json(&self.clipboard_backend),
            opt_json(&self.paste_backend),
            opt_json(&self.recorder_backend),
            opt_json(&self.notification_backend),
            opt_json(&self.microphone_permission_hint),
            opt_json(&self.paste_permission_hint),
            opt_json(&self.shortcut_env_hint)
        )
    }
}

fn opt_json(value: &Option<String>) -> String {
    match value {
        Some(value) => format!("\"{}\"", json::escape(value)),
        None => "null".to_string(),
    }
}

fn detect_clipboard() -> Option<String> {
    if env::consts::OS == "macos" && crate::audio::external::command_exists("pbcopy") {
        return Some("pbcopy".to_string());
    }
    if is_wayland_session() && crate::audio::external::command_exists("wl-copy") {
        return Some("wl-copy".to_string());
    }
    if crate::audio::external::command_exists("xclip") {
        return Some("xclip".to_string());
    }
    if crate::audio::external::command_exists("xsel") {
        return Some("xsel".to_string());
    }
    None
}

fn detect_paste() -> Option<String> {
    if env::consts::OS == "macos" && crate::audio::external::command_exists("osascript") {
        return Some("osascript".to_string());
    }
    if is_wayland_session() && crate::audio::external::command_exists("wtype") {
        return Some("wtype".to_string());
    }
    if crate::audio::external::command_exists("xdotool") {
        return Some("xdotool".to_string());
    }
    None
}

fn microphone_permission_hint(os: &str) -> Option<String> {
    (os == "macos").then(|| {
        "grant Microphone access to your terminal or shortcut host in Privacy & Security"
            .to_string()
    })
}

fn paste_permission_hint(os: &str) -> Option<String> {
    (os == "macos").then(|| {
        "grant Accessibility and Automation permission for System Events to your terminal or shortcut host".to_string()
    })
}

fn shortcut_env_hint(os: &str) -> Option<String> {
    (os == "macos").then(|| {
        "launchers may need a wrapper script to provide PATH and proxy environment variables"
            .to_string()
    })
}

fn is_wayland_session() -> bool {
    env::var("XDG_SESSION_TYPE").ok().as_deref() == Some("wayland")
        || env::var_os("WAYLAND_DISPLAY").is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macos_hints_exist_only_for_macos() {
        assert!(microphone_permission_hint("macos").is_some());
        assert!(paste_permission_hint("macos").is_some());
        assert!(shortcut_env_hint("macos").is_some());

        assert!(microphone_permission_hint("linux").is_none());
        assert!(paste_permission_hint("linux").is_none());
        assert!(shortcut_env_hint("linux").is_none());
    }

    #[test]
    fn macos_doctor_json_keeps_hint_fields_stable() {
        let report = DoctorReport {
            os: "macos".to_string(),
            openai_api_key_present: true,
            clipboard_backend: Some("pbcopy".to_string()),
            paste_backend: Some("osascript".to_string()),
            recorder_backend: Some("ffmpeg".to_string()),
            notification_backend: Some("osascript".to_string()),
            microphone_permission_hint: microphone_permission_hint("macos"),
            paste_permission_hint: paste_permission_hint("macos"),
            shortcut_env_hint: shortcut_env_hint("macos"),
        };

        let json = report.to_json();
        assert!(json.contains("\"microphone_permission_hint\":"), "{json}");
        assert!(json.contains("\"paste_permission_hint\":"), "{json}");
        assert!(json.contains("\"shortcut_env_hint\":"), "{json}");
    }
}
