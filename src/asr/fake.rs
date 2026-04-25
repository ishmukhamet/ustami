use super::AsrBackend;
use std::path::Path;

#[derive(Debug, Default, Clone)]
pub struct FakeAsr {
    transcript: Option<String>,
}

impl FakeAsr {
    pub fn from_transcript(transcript: impl Into<String>) -> Self {
        Self {
            transcript: Some(transcript.into()),
        }
    }
}

impl AsrBackend for FakeAsr {
    fn backend_name(&self) -> &str {
        "fake-asr"
    }

    fn transcribe_text_mode(&self, input: &str) -> Result<String, String> {
        Ok(input.to_string())
    }

    fn transcribe_file(&self, _audio_path: &Path) -> Result<String, String> {
        self.transcript
            .clone()
            .ok_or_else(|| "fake ASR transcript is not configured".to_string())
    }
}
