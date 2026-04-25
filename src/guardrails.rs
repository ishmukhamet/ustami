pub fn guard_final_text(input: &str) -> String {
    let mut text = input.trim().to_string();
    for prefix in [
        "Вот исправленный текст:",
        "Исправленный текст:",
        "Готовый текст:",
        "Final:",
    ] {
        if text.to_lowercase().starts_with(&prefix.to_lowercase()) {
            text = text[prefix.len()..].trim().to_string();
        }
    }
    text.trim_end_matches(['\n', '\r']).trim().to_string()
}

pub fn is_safe_to_paste(input: &str, allow_multiline: bool) -> bool {
    if input.ends_with('\n') || input.ends_with('\r') {
        return false;
    }
    if !allow_multiline && (input.contains('\n') || input.contains('\r')) {
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_trailing_newline() {
        assert_eq!(guard_final_text("hello\n"), "hello");
    }

    #[test]
    fn blocks_multiline_paste_by_default() {
        assert!(!is_safe_to_paste("a\nb", false));
        assert!(is_safe_to_paste("a\nb", true));
    }
}
