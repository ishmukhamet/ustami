pub fn escape(input: &str) -> String {
    let mut out = String::new();
    for ch in input.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if ch.is_control() => out.push_str(&format!("\\u{:04x}", ch as u32)),
            ch => out.push(ch),
        }
    }
    out
}

pub fn extract_string(line: &str, key: &str) -> Option<String> {
    let pattern = format!("\"{key}\"");
    let start = line.find(&pattern)? + pattern.len();
    let after_key = &line[start..];
    let colon = after_key.find(':')?;
    let mut chars = after_key[colon + 1..].chars().peekable();
    while matches!(chars.peek(), Some(ch) if ch.is_whitespace()) {
        chars.next();
    }
    if chars.next()? != '"' {
        return None;
    }

    let mut out = String::new();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                other => out.push(other),
            },
            other => out.push(other),
        }
    }
    None
}

pub fn extract_string_array(line: &str, key: &str) -> Option<Vec<String>> {
    let pattern = format!("\"{key}\"");
    let start = line.find(&pattern)? + pattern.len();
    let after_key = &line[start..];
    let colon = after_key.find(':')?;
    let rest = after_key[colon + 1..].trim_start();
    if !rest.starts_with('[') {
        return None;
    }

    let mut values = Vec::new();
    let mut chars = rest[1..].chars().peekable();
    loop {
        while matches!(chars.peek(), Some(ch) if ch.is_whitespace() || *ch == ',') {
            chars.next();
        }
        match chars.peek() {
            Some(']') => return Some(values),
            Some('"') => {
                chars.next();
                let mut value = String::new();
                while let Some(ch) = chars.next() {
                    match ch {
                        '"' => break,
                        '\\' => match chars.next()? {
                            'n' => value.push('\n'),
                            'r' => value.push('\r'),
                            't' => value.push('\t'),
                            '"' => value.push('"'),
                            '\\' => value.push('\\'),
                            other => value.push(other),
                        },
                        other => value.push(other),
                    }
                }
                values.push(value);
            }
            _ => return None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_escaped_string() {
        let line = "{\"raw\":\"hello\\nworld\"}";
        assert_eq!(
            extract_string(line, "raw"),
            Some("hello\nworld".to_string())
        );
    }

    #[test]
    fn extracts_array() {
        let line = "{\"expected_contains\":[\"A\",\"B\\nC\"]}";
        assert_eq!(
            extract_string_array(line, "expected_contains"),
            Some(vec!["A".to_string(), "B\nC".to_string()])
        );
    }
}
