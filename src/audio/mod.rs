pub mod external;

use std::path::Path;

#[derive(Debug, Clone)]
pub struct AudioRecordingRequest {
    pub seconds: u32,
    pub output_path: String,
}

pub trait AudioRecorder {
    fn record(&self, request: &AudioRecordingRequest) -> Result<(), String>;
}

pub fn recorder_backend_name() -> Option<&'static str> {
    candidate_recorder_backends()
        .iter()
        .find(|command| external::recorder_backend_available(command))
        .copied()
}

pub fn candidate_recorder_backends() -> &'static [&'static str] {
    #[cfg(target_os = "macos")]
    {
        &["ffmpeg", "sox", "afrecord"]
    }

    #[cfg(not(target_os = "macos"))]
    {
        &["pw-record", "arecord", "parec", "sox", "ffmpeg", "afrecord"]
    }
}

pub fn ensure_output_parent(path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        crate::config::ensure_private_dir(parent)
            .map_err(|err| format!("create recording dir: {err}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recorder_candidates_are_non_empty() {
        assert!(!candidate_recorder_backends().is_empty());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_recorder_candidates_prefer_ffmpeg_then_sox() {
        assert_eq!(
            candidate_recorder_backends(),
            &["ffmpeg", "sox", "afrecord"]
        );
    }
}
