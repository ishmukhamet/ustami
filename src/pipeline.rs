use crate::guardrails;
use crate::logstore::SessionRecord;
use crate::polish;

pub fn process_text(raw_text: &str, profile: &str) -> SessionRecord {
    let polished = polish::polish_text(raw_text, profile);
    let final_text = guardrails::guard_final_text(&polished);
    record_from_final_text(raw_text, &final_text, profile, "fake-text", "rules-v0")
}

pub fn record_from_final_text(
    raw_text: &str,
    final_text: &str,
    profile: &str,
    asr_backend: &str,
    polish_backend: &str,
) -> SessionRecord {
    let mut record = SessionRecord::new(profile, raw_text, final_text);
    record.asr_backend = asr_backend.to_string();
    record.polish_backend = polish_backend.to_string();
    record
}

pub fn failed_record(profile: &str, asr_backend: &str, error: String) -> SessionRecord {
    let mut record = SessionRecord::new(profile, "", "");
    record.asr_backend = asr_backend.to_string();
    record.polish_backend.clear();
    record.errors.push(error);
    record
}

pub fn failed_record_with_raw(
    profile: &str,
    raw_text: &str,
    asr_backend: &str,
    polish_backend: &str,
    error: String,
) -> SessionRecord {
    let mut record = SessionRecord::new(profile, raw_text, "");
    record.asr_backend = asr_backend.to_string();
    record.polish_backend = polish_backend.to_string();
    record.errors.push(error);
    record
}
