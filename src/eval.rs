use crate::json;
use crate::polish;
use std::fs::File;
use std::io::{BufRead, BufReader};

#[derive(Debug, Clone)]
pub struct EvalReport {
    pub total: usize,
    pub passed: usize,
    pub failed: usize,
}

pub fn run_cases(path: &str) -> Result<EvalReport, String> {
    let file = File::open(path).map_err(|err| format!("open cases `{path}`: {err}"))?;
    let reader = BufReader::new(file);

    let mut report = EvalReport {
        total: 0,
        passed: 0,
        failed: 0,
    };

    for (line_no, line) in reader.lines().enumerate() {
        let line = line.map_err(|err| format!("read cases `{path}`: {err}"))?;
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        report.total += 1;
        let case = EvalCase::from_line(line).ok_or_else(|| {
            format!(
                "invalid case at {path}:{}; expected flat JSONL case",
                line_no + 1
            )
        })?;
        let output = polish::polish_text(&case.input, &case.profile);
        let mut errors = Vec::new();
        for needle in &case.expected_contains {
            if !output.contains(needle) {
                errors.push(format!("missing `{needle}`"));
            }
        }
        for needle in &case.forbid_contains {
            if output.contains(needle) {
                errors.push(format!("forbidden `{needle}` present"));
            }
        }
        if errors.is_empty() {
            report.passed += 1;
            println!("PASS {}", case.id);
        } else {
            report.failed += 1;
            println!("FAIL {}: {}", case.id, errors.join("; "));
            println!("  input:  {}", case.input);
            println!("  output: {}", output);
        }
    }

    println!(
        "summary: total={} passed={} failed={}",
        report.total, report.passed, report.failed
    );
    Ok(report)
}

#[derive(Debug, Clone)]
struct EvalCase {
    id: String,
    profile: String,
    input: String,
    expected_contains: Vec<String>,
    forbid_contains: Vec<String>,
}

impl EvalCase {
    fn from_line(line: &str) -> Option<Self> {
        Some(Self {
            id: json::extract_string(line, "id")?,
            profile: json::extract_string(line, "profile").unwrap_or_else(|| "coding".to_string()),
            input: json::extract_string(line, "input")?,
            expected_contains: json::extract_string_array(line, "expected_contains")
                .unwrap_or_default(),
            forbid_contains: json::extract_string_array(line, "forbid_contains")
                .unwrap_or_default(),
        })
    }
}
