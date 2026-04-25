use super::AsrBackend;
use reqwest::blocking::{multipart, Client};
use reqwest::header::AUTHORIZATION;
use serde::Deserialize;
use std::env;
use std::path::Path;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct OpenAiAsrConfig {
    pub api_key: String,
    pub model: String,
    pub language: String,
    pub timeout_secs: u64,
}

#[derive(Debug, Clone)]
pub struct OpenAiAsr {
    config: OpenAiAsrConfig,
    client: Client,
}

#[derive(Debug, Deserialize)]
struct TranscriptionResponse {
    text: String,
}

impl OpenAiAsr {
    pub fn new(config: OpenAiAsrConfig) -> Result<Self, String> {
        let client = Client::builder()
            .timeout(Duration::from_secs(config.timeout_secs))
            .build()
            .map_err(|err| format!("build OpenAI client: {err}"))?;
        Ok(Self { config, client })
    }

    pub fn from_runtime_config(runtime: &crate::config::RuntimeConfig) -> Result<Self, String> {
        let api_key = runtime.openai_api_key.clone().ok_or_else(|| {
            "missing OpenAI API key; set OPENAI_API_KEY or config.json openai_api_key".to_string()
        })?;
        Self::new(OpenAiAsrConfig {
            api_key,
            model: runtime.openai_asr_model.clone(),
            language: "ru".to_string(),
            timeout_secs: runtime.timeout_secs,
        })
    }

    fn transcribe_file_inner(&self, audio_path: &Path) -> Result<String, String> {
        let audio_part = multipart::Part::file(audio_path)
            .map_err(|err| format!("attach audio file `{}`: {err}", audio_path.display()))?;
        let form = multipart::Form::new()
            .text("model", self.config.model.clone())
            .text("language", self.config.language.clone())
            .text("prompt", transcription_prompt())
            .part("file", audio_part);

        let response = self
            .client
            .post("https://api.openai.com/v1/audio/transcriptions")
            .header(AUTHORIZATION, format!("Bearer {}", self.config.api_key))
            .multipart(form)
            .send()
            .map_err(|err| format!("send OpenAI transcription request: {err}"))?;
        let status = response.status();
        let body = response
            .text()
            .map_err(|err| format!("read OpenAI transcription response: {err}"))?;
        if !status.is_success() {
            return Err(format!(
                "OpenAI transcription request failed with {status}: {}",
                sanitize_error_body(&body)
            ));
        }

        parse_transcription_response(&body)
    }
}

impl AsrBackend for OpenAiAsr {
    fn backend_name(&self) -> &str {
        "openai-asr"
    }

    fn transcribe_text_mode(&self, input: &str) -> Result<String, String> {
        Ok(input.to_string())
    }

    fn transcribe_file(&self, audio_path: &Path) -> Result<String, String> {
        if let Ok(fake_text) = env::var("USTAMI_FAKE_ASR_TEXT") {
            return Ok(fake_text);
        }
        self.transcribe_file_inner(audio_path)
    }
}

pub fn parse_transcription_response(body: &str) -> Result<String, String> {
    let response: TranscriptionResponse = serde_json::from_str(body)
        .map_err(|err| format!("parse OpenAI transcription response: {err}"))?;
    Ok(response.text)
}

fn sanitize_error_body(body: &str) -> String {
    const LIMIT: usize = 240;
    let mut sanitized = body.replace(['\n', '\r'], " ");
    if let Some(index) = sanitized.find("sk-") {
        let end = (index + 16).min(sanitized.len());
        sanitized.replace_range(index..end, "[redacted]");
    }
    if sanitized.len() > LIMIT {
        sanitized.truncate(LIMIT);
        sanitized.push('…');
    }
    sanitized
}

fn transcription_prompt() -> String {
    [
        "Transcribe Russian speech with English IT terms.",
        "The text is intended for coding agents and developer tools.",
        "Prefer canonical spellings such as GitHub Actions, PostgreSQL, Kubernetes, Terraform, JSON, YAML, OpenCode, Codex, and Claude Code.",
    ]
    .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    #[test]
    #[ignore]
    fn openai_transcribes_fixture_audio() {
        if env::var("USTAMI_ENABLE_NETWORK_TESTS").ok().as_deref() != Some("1") {
            panic!("set USTAMI_ENABLE_NETWORK_TESTS=1 to run network tests");
        }

        let api_key = env::var("OPENAI_API_KEY")
            .ok()
            .or_else(|| {
                crate::config::runtime_config()
                    .ok()
                    .and_then(|config| config.openai_api_key)
            })
            .expect("set OPENAI_API_KEY or config.json openai_api_key for network test");
        let audio_path = env::var("USTAMI_OPENAI_TEST_AUDIO")
            .expect("set USTAMI_OPENAI_TEST_AUDIO to a short audio fixture");
        let asr = OpenAiAsr::new(OpenAiAsrConfig {
            api_key,
            model: "gpt-4o-mini-transcribe".to_string(),
            language: "ru".to_string(),
            timeout_secs: 60,
        })
        .expect("client");

        let text = asr
            .transcribe_file(Path::new(&audio_path))
            .expect("transcription");
        assert!(!text.trim().is_empty(), "transcription should not be empty");
    }

    #[test]
    fn parses_transcription_response() {
        let text = parse_transcription_response(r#"{"text":"hello world"}"#).expect("response");
        assert_eq!(text, "hello world");
    }

    #[test]
    fn prompt_mentions_target_language_and_terms() {
        let prompt = transcription_prompt();
        assert!(prompt.contains("Russian speech"), "{prompt}");
        assert!(prompt.contains("English IT terms"), "{prompt}");
        assert!(prompt.contains("GitHub Actions"), "{prompt}");
        assert!(prompt.contains("PostgreSQL"), "{prompt}");
    }

    #[test]
    fn redacts_api_like_tokens_in_error_body() {
        let body = sanitize_error_body("bad request sk-secret-token-value");
        assert!(!body.contains("sk-secret"), "{body}");
        assert!(body.contains("[redacted]"), "{body}");
    }
}
