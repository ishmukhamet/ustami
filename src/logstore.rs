use crate::config;
use crate::json;
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug)]
pub struct SessionRecord {
    pub id: String,
    pub created_at_ms: String,
    pub profile: String,
    pub raw: String,
    pub final_text: String,
    pub asr_backend: String,
    pub polish_backend: String,
    pub audio_path: String,
    pub copied: bool,
    pub pasted: bool,
    pub errors: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct SessionSummary {
    pub id: String,
    pub created_at_ms: String,
    pub profile: String,
    pub final_preview: String,
}

impl SessionRecord {
    pub fn new(profile: &str, raw: &str, final_text: &str) -> Self {
        let created_at_ms = now_ms().to_string();
        let id = format!("{}-{}", created_at_ms, std::process::id());
        Self {
            id,
            created_at_ms,
            profile: profile.to_string(),
            raw: raw.to_string(),
            final_text: final_text.to_string(),
            asr_backend: "fake-text".to_string(),
            polish_backend: "rules-v0".to_string(),
            audio_path: String::new(),
            copied: false,
            pasted: false,
            errors: Vec::new(),
        }
    }

    pub fn to_json_line(&self) -> String {
        let errors = self
            .errors
            .iter()
            .map(|err| format!("\"{}\"", json::escape(err)))
            .collect::<Vec<_>>()
            .join(",");
        format!(
            "{{\"id\":\"{}\",\"created_at_ms\":\"{}\",\"profile\":\"{}\",\"raw\":\"{}\",\"final\":\"{}\",\"asr_backend\":\"{}\",\"polish_backend\":\"{}\",\"audio_path\":\"{}\",\"copied\":{},\"pasted\":{},\"errors\":[{}]}}",
            json::escape(&self.id),
            json::escape(&self.created_at_ms),
            json::escape(&self.profile),
            json::escape(&self.raw),
            json::escape(&self.final_text),
            json::escape(&self.asr_backend),
            json::escape(&self.polish_backend),
            json::escape(&self.audio_path),
            self.copied,
            self.pasted,
            errors
        )
    }

    pub fn from_json_line(line: &str) -> Option<Self> {
        Some(Self {
            id: json::extract_string(line, "id")?,
            created_at_ms: json::extract_string(line, "created_at_ms")?,
            profile: json::extract_string(line, "profile")?,
            raw: json::extract_string(line, "raw")?,
            final_text: json::extract_string(line, "final")?,
            asr_backend: json::extract_string(line, "asr_backend").unwrap_or_default(),
            polish_backend: json::extract_string(line, "polish_backend").unwrap_or_default(),
            audio_path: json::extract_string(line, "audio_path").unwrap_or_default(),
            copied: line.contains("\"copied\":true"),
            pasted: line.contains("\"pasted\":true"),
            errors: json::extract_string_array(line, "errors").unwrap_or_default(),
        })
    }
}

pub fn append(record: &SessionRecord) -> Result<PathBuf, String> {
    let path = config::sessions_path();
    if let Some(parent) = path.parent() {
        config::ensure_private_dir(parent).map_err(|err| format!("create state dir: {err}"))?;
    }
    let mut options = OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(&path)
        .map_err(|err| format!("open sessions log: {err}"))?;
    writeln!(file, "{}", record.to_json_line())
        .map_err(|err| format!("write sessions log: {err}"))?;
    Ok(path)
}

pub fn read_recent(limit: usize) -> Result<Vec<SessionSummary>, String> {
    let mut records = read_all()?;
    records.reverse();
    records.truncate(limit);
    Ok(records
        .into_iter()
        .map(|record| SessionSummary {
            id: record.id,
            created_at_ms: record.created_at_ms,
            profile: record.profile,
            final_preview: preview(&record.final_text, 96),
        })
        .collect())
}

pub fn find_by_id(id: &str) -> Result<Option<SessionRecord>, String> {
    Ok(read_all()?.into_iter().find(|record| record.id == id))
}

fn read_all() -> Result<Vec<SessionRecord>, String> {
    let path = config::sessions_path();
    if !path.exists() {
        return Ok(Vec::new());
    }
    let file = File::open(&path).map_err(|err| format!("open sessions log: {err}"))?;
    let reader = BufReader::new(file);
    let mut records = Vec::new();
    for line in reader.lines() {
        let line = line.map_err(|err| format!("read sessions log: {err}"))?;
        if let Some(record) = SessionRecord::from_json_line(&line) {
            records.push(record);
        }
    }
    Ok(records)
}

fn preview(input: &str, max_chars: usize) -> String {
    let mut out = String::new();
    for (idx, ch) in input.chars().enumerate() {
        if idx >= max_chars {
            out.push('…');
            break;
        }
        if ch == '\n' || ch == '\r' {
            out.push(' ');
        } else {
            out.push(ch);
        }
    }
    out
}

fn now_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_round_trip_preserves_raw_and_final() {
        let mut record = SessionRecord::new("coding", "сырой текст", "Финальный текст.");
        record.errors.push("clipboard failed".to_string());
        let line = record.to_json_line();
        let parsed = SessionRecord::from_json_line(&line).expect("parse");
        assert_eq!(parsed.raw, "сырой текст");
        assert_eq!(parsed.final_text, "Финальный текст.");
        assert_eq!(parsed.errors, vec!["clipboard failed".to_string()]);
    }
}
