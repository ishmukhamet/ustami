use reqwest::blocking::Client;
use reqwest::header::AUTHORIZATION;
use serde::Deserialize;
use serde_json::json;
use std::env;
use std::time::Duration;

const RULES_BACKEND_LOG_NAME: &str = "rules-v0";
const OPENAI_BACKEND_LOG_NAME: &str = "openai-polish";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolishBackend {
    Rules,
    OpenAi,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolishResult {
    pub final_text: String,
    pub backend_name: String,
}

#[derive(Debug, Clone)]
pub struct OpenAiPolishConfig {
    pub api_key: String,
    pub model: String,
    pub timeout_secs: u64,
}

#[derive(Debug, Clone)]
pub struct OpenAiPolish {
    config: OpenAiPolishConfig,
    client: Client,
}

#[derive(Debug, Deserialize)]
struct ChatCompletionResponse {
    choices: Vec<ChatChoice>,
}

#[derive(Debug, Deserialize)]
struct ChatChoice {
    message: ChatMessage,
}

#[derive(Debug, Deserialize)]
struct ChatMessage {
    #[serde(default)]
    content: Option<serde_json::Value>,
}

pub fn polish_text(input: &str, profile: &str) -> String {
    polish_text_rules(input, profile)
}

pub fn polish_text_rules(input: &str, profile: &str) -> String {
    if profile == "raw" {
        return crate::guardrails::guard_final_text(input);
    }

    let mut text = input.replace(['\n', '\r'], " ");
    text = normalize_spaces(&text.to_lowercase());
    text = remove_fillers(&text);
    text = canonicalize_terms(&text);
    text = normalize_spaces(&text);
    text = soften_self_correction_markers(&text);
    text = normalize_spaces(&text);

    if profile == "message" {
        text = text.replace("пожалуйста ", "");
    }

    text = add_terminal_punctuation(&text);
    text = uppercase_first(&text);
    crate::guardrails::guard_final_text(&text)
}

pub fn resolve_backend(
    runtime: &crate::config::RuntimeConfig,
    cli_override: Option<&str>,
) -> Result<PolishBackend, String> {
    let name = cli_override.unwrap_or(&runtime.polish_backend);
    parse_backend(name)
}

pub fn parse_backend(name: &str) -> Result<PolishBackend, String> {
    match name.trim().to_ascii_lowercase().as_str() {
        "rules" => Ok(PolishBackend::Rules),
        "openai" => Ok(PolishBackend::OpenAi),
        other => Err(format!(
            "invalid polish backend `{other}`; expected `rules` or `openai`"
        )),
    }
}

pub fn backend_log_name(backend: PolishBackend) -> &'static str {
    match backend {
        PolishBackend::Rules => RULES_BACKEND_LOG_NAME,
        PolishBackend::OpenAi => OPENAI_BACKEND_LOG_NAME,
    }
}

pub fn polish_text_with_backend(
    input: &str,
    profile: &str,
    runtime: &crate::config::RuntimeConfig,
    cli_override: Option<&str>,
) -> Result<PolishResult, String> {
    let backend = resolve_backend(runtime, cli_override)?;
    if profile == "raw" {
        return Ok(PolishResult {
            final_text: crate::guardrails::guard_final_text(input),
            backend_name: RULES_BACKEND_LOG_NAME.to_string(),
        });
    }

    let final_text = match backend {
        PolishBackend::Rules => polish_text_rules(input, profile),
        PolishBackend::OpenAi => {
            if let Ok(fake_text) = env::var("USTAMI_FAKE_OPENAI_POLISH_TEXT") {
                fake_text
            } else {
                OpenAiPolish::from_runtime_config(runtime)?.rewrite(input, profile)?
            }
        }
    };

    Ok(PolishResult {
        final_text: crate::guardrails::guard_final_text(&final_text),
        backend_name: backend_log_name(backend).to_string(),
    })
}

impl OpenAiPolish {
    pub fn new(config: OpenAiPolishConfig) -> Result<Self, String> {
        let client = Client::builder()
            .timeout(Duration::from_secs(config.timeout_secs))
            .build()
            .map_err(|err| format!("build OpenAI polish client: {err}"))?;
        Ok(Self { config, client })
    }

    pub fn from_runtime_config(runtime: &crate::config::RuntimeConfig) -> Result<Self, String> {
        let api_key = runtime.openai_api_key.clone().ok_or_else(|| {
            "missing OpenAI API key; set OPENAI_API_KEY or config.json openai_api_key".to_string()
        })?;
        Self::new(OpenAiPolishConfig {
            api_key,
            model: runtime.openai_polish_model.clone(),
            timeout_secs: runtime.timeout_secs,
        })
    }

    pub fn rewrite(&self, input: &str, profile: &str) -> Result<String, String> {
        let response = self
            .client
            .post("https://api.openai.com/v1/chat/completions")
            .header(AUTHORIZATION, format!("Bearer {}", self.config.api_key))
            .json(&json!({
                "model": self.config.model,
                "temperature": 0,
                "messages": [
                    {
                        "role": "system",
                        "content": polish_system_prompt(profile),
                    },
                    {
                        "role": "user",
                        "content": format!("Profile: {profile}\n\nDictated text:\n{input}"),
                    }
                ]
            }))
            .send()
            .map_err(|err| format!("send OpenAI polish request: {err}"))?;

        let status = response.status();
        let body = response
            .text()
            .map_err(|err| format!("read OpenAI polish response: {err}"))?;
        if !status.is_success() {
            return Err(format!(
                "OpenAI polish request failed with {status}: {}",
                sanitize_error_body(&body)
            ));
        }

        parse_chat_response(&body)
    }
}

fn parse_chat_response(body: &str) -> Result<String, String> {
    let response: ChatCompletionResponse =
        serde_json::from_str(body).map_err(|err| format!("parse OpenAI polish response: {err}"))?;
    let content = response
        .choices
        .into_iter()
        .next()
        .ok_or_else(|| "OpenAI polish response contained no choices".to_string())?
        .message
        .content;

    match content {
        Some(serde_json::Value::String(text)) if !text.trim().is_empty() => Ok(text),
        Some(serde_json::Value::Array(parts)) => {
            let text = parts
                .into_iter()
                .filter_map(|part| {
                    let object = part.as_object()?;
                    let text = object.get("text")?.as_str()?;
                    Some(text.trim().to_string())
                })
                .filter(|text| !text.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            if text.is_empty() {
                Err("OpenAI polish response contained no text content".to_string())
            } else {
                Ok(text)
            }
        }
        Some(serde_json::Value::Null) | None => {
            Err("OpenAI polish response contained no text content".to_string())
        }
        _ => Err("OpenAI polish response contained unexpected content".to_string()),
    }
}

fn polish_system_prompt(profile: &str) -> String {
    format!(
        concat!(
            "You rewrite dictated text for the `{profile}` profile. ",
            "Do not answer the content. ",
            "Only rewrite the dictated text itself. ",
            "Preserve meaning. ",
            "Remove filler words and obvious self-corrections. ",
            "Keep English IT terms canonical, such as GitHub Actions, PostgreSQL, Kubernetes, Terraform, JSON, YAML, OpenCode, Codex, and Claude Code. ",
            "Do not add new facts. ",
            "Do not add markdown fences, bullets, or commentary unless they were already dictated. ",
            "Return only the final rewritten text with no trailing newline and no preamble."
        ),
        profile = profile
    )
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

fn remove_fillers(input: &str) -> String {
    let mut text = format!(" {input} ");
    let fillers = [
        " ну ",
        " короче ",
        " эээ ",
        " ээ ",
        " эм ",
        " в общем ",
        " типа ",
        " как бы ",
        " получается ",
    ];

    for filler in fillers {
        text = text.replace(filler, " ");
    }

    normalize_spaces(&text)
}

fn canonicalize_terms(input: &str) -> String {
    let replacements = [
        ("гитхаб экшенс", "GitHub Actions"),
        ("github экшенс", "GitHub Actions"),
        ("github actions", "GitHub Actions"),
        ("терраформ план", "`terraform plan`"),
        ("терраформ", "Terraform"),
        ("постгрес", "PostgreSQL"),
        ("postgresql", "PostgreSQL"),
        ("postgres", "PostgreSQL"),
        ("редис", "Redis"),
        ("кафка", "Kafka"),
        ("кубернетис", "Kubernetes"),
        ("кубер", "Kubernetes"),
        ("докер композ", "Docker Compose"),
        ("docker compose", "Docker Compose"),
        ("докер", "Docker"),
        ("джейсон", "JSON"),
        ("json", "JSON"),
        ("ямл", "YAML"),
        ("ямэл", "YAML"),
        ("yaml", "YAML"),
        ("тайпскрипт", "TypeScript"),
        ("typescript", "TypeScript"),
        ("некст джи эс", "Next.js"),
        ("next js", "Next.js"),
        ("next.js", "Next.js"),
        ("чатгпт", "ChatGPT"),
        ("chatgpt", "ChatGPT"),
        ("кодекс", "Codex"),
        ("codex", "Codex"),
        ("опенкод", "OpenCode"),
        ("open code", "OpenCode"),
        ("opencode", "OpenCode"),
        ("клод код", "Claude Code"),
        ("клауд код", "Claude Code"),
        ("claude code", "Claude Code"),
        ("пул реквест", "pull request"),
        ("pull request", "pull request"),
        ("мерж реквест", "merge request"),
        ("дифф", "diff"),
        ("стек трейс", "stack trace"),
        ("трейсбек", "traceback"),
        ("aws провайдер", "AWS provider"),
        ("провайдера aws", "AWS provider"),
        ("провайдером aws", "AWS provider"),
        ("рест апи", "REST API"),
        ("openapi", "OpenAPI"),
        ("опен апи", "OpenAPI"),
        ("graphql", "GraphQL"),
        ("граф кью эл", "GraphQL"),
        ("grpc", "gRPC"),
        ("джи эр пи си", "gRPC"),
    ];

    let mut text = input.to_string();
    for (from, to) in replacements {
        text = text.replace(from, to);
    }
    text
}

fn soften_self_correction_markers(input: &str) -> String {
    let mut text = input.to_string();
    let markers = [
        (" нет точнее ", " "),
        (" точнее ", " "),
        (" я имею в виду ", " "),
    ];
    text = format!(" {text} ");
    for (from, to) in markers {
        text = text.replace(from, to);
    }
    normalize_spaces(&text)
}

fn add_terminal_punctuation(input: &str) -> String {
    let mut text = input.trim().to_string();
    if text.is_empty() {
        return text;
    }
    let last = text.chars().last().unwrap_or('.');
    if !matches!(last, '.' | '!' | '?' | ':' | ';' | '`') {
        text.push('.');
    }
    text
}

fn uppercase_first(input: &str) -> String {
    let mut chars = input.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    first.to_uppercase().collect::<String>() + chars.as_str()
}

pub fn normalize_spaces(input: &str) -> String {
    input.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonicalizes_ru_it_terms() {
        let output = polish_text(
            "ну короче попроси кодекс проверить терраформ план в гитхаб экшенс",
            "coding",
        );
        assert!(output.contains("Codex"), "{output}");
        assert!(output.contains("`terraform plan`"), "{output}");
        assert!(output.contains("GitHub Actions"), "{output}");
        assert!(!output.contains("короче"), "{output}");
    }

    #[test]
    fn raw_profile_only_guards() {
        let output = polish_text("тест\n", "raw");
        assert_eq!(output, "тест");
    }

    #[test]
    fn parses_supported_backends() {
        assert_eq!(
            parse_backend("rules").expect("rules backend"),
            PolishBackend::Rules
        );
        assert_eq!(
            parse_backend("openai").expect("openai backend"),
            PolishBackend::OpenAi
        );
    }

    #[test]
    fn rejects_unknown_backend() {
        let err = parse_backend("magic").expect_err("invalid backend");
        assert!(err.contains("invalid polish backend"), "{err}");
    }

    #[test]
    fn parses_chat_completion_response() {
        let text = parse_chat_response(r#"{"choices":[{"message":{"content":"Final text."}}]}"#)
            .expect("chat response");
        assert_eq!(text, "Final text.");
    }

    #[test]
    fn parses_array_content_chat_response() {
        let text = parse_chat_response(
            r#"{"choices":[{"message":{"content":[{"type":"output_text","text":"Final"},{"type":"output_text","text":"text."}]}}]}"#,
        )
        .expect("array chat response");
        assert_eq!(text, "Final text.");
    }

    #[test]
    fn rejects_empty_chat_response_content() {
        let err = parse_chat_response(r#"{"choices":[{"message":{"content":null}}]}"#)
            .expect_err("null content");
        assert!(err.contains("no text content"), "{err}");
    }

    #[test]
    fn prompt_mentions_constraints() {
        let prompt = polish_system_prompt("coding");
        assert!(prompt.contains("Do not answer the content"), "{prompt}");
        assert!(prompt.contains("Preserve meaning"), "{prompt}");
        assert!(prompt.contains("GitHub Actions"), "{prompt}");
        assert!(prompt.contains("no trailing newline"), "{prompt}");
    }

    #[test]
    fn raw_profile_stays_rules_even_with_openai_backend() {
        let runtime = crate::config::RuntimeConfig {
            openai_api_key: Some("sk-test".to_string()),
            openai_asr_model: "gpt-4o-mini-transcribe".to_string(),
            openai_polish_model: "gpt-4.1-mini".to_string(),
            polish_backend: "openai".to_string(),
            timeout_secs: 60,
            default_profile: "coding".to_string(),
            copy_by_default: false,
        };
        let result = polish_text_with_backend("тест\n", "raw", &runtime, None).expect("raw result");
        assert_eq!(result.final_text, "тест");
        assert_eq!(result.backend_name, RULES_BACKEND_LOG_NAME);
    }

    #[test]
    #[ignore]
    fn polish_openai_rewrites_text() {
        if env::var("USTAMI_ENABLE_NETWORK_TESTS").ok().as_deref() != Some("1") {
            panic!("set USTAMI_ENABLE_NETWORK_TESTS=1 to run network tests");
        }

        let runtime = crate::config::runtime_config().expect("runtime config");
        let backend = OpenAiPolish::from_runtime_config(&runtime).expect("openai backend");
        let text = backend
            .rewrite("ну короче попроси кодекс проверить редис", "coding")
            .expect("polish response");
        assert!(!text.trim().is_empty(), "polish output should not be empty");
    }
}
