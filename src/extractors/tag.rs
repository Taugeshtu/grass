#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagMatch {
    pub prefix: String,
    pub span: (usize, usize),
    pub payload: String,
}

pub fn scan_tags(buffer: &str, prefix: &str, terminators: &[String]) -> Vec<TagMatch> {
    let mut matches = Vec::new();
    let default_terminators = vec![
        "\n\n".to_string(),
        "\n#".to_string(),
        "\n@".to_string(),
        "\n!!".to_string(),
        "\n??".to_string(),
    ];
    let terms = if terminators.is_empty() {
        &default_terminators
    } else {
        terminators
    };

    let mut search_idx = 0;
    while let Some(pos) = buffer[search_idx..].find(prefix) {
        let abs_pos = search_idx + pos;

        // Ensure prefix is preceded by whitespace or start of buffer
        let is_word_start = if abs_pos == 0 {
            true
        } else {
            let prev_char = buffer[..abs_pos].chars().last().unwrap_or(' ');
            prev_char.is_whitespace()
        };

        if !is_word_start {
            search_idx = abs_pos + prefix.len();
            continue;
        }

        let payload_start = abs_pos + prefix.len();
        let rest = &buffer[payload_start..];

        // Ensure prefix is not followed by alphanumeric or underscore (e.g. @coder_done must not match @coder)
        if let Some(next_char) = rest.chars().next() {
            if next_char.is_alphanumeric() || next_char == '_' {
                search_idx = abs_pos + prefix.len();
                continue;
            }
        }

        // Find the earliest terminator in rest
        let mut term_offset = rest.len();
        for t in terms {
            if let Some(t_pos) = rest.find(t.as_str()) {
                if t_pos < term_offset {
                    term_offset = t_pos;
                }
            }
        }

        let abs_end = payload_start + term_offset;
        let payload = rest[..term_offset].trim().to_string();

        matches.push(TagMatch {
            prefix: prefix.to_string(),
            span: (abs_pos, abs_end),
            payload,
        });

        search_idx = abs_end;
    }

    matches
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scan_tags() {
        let text = "Hello world\n\n@coder please fix port 8081\n\nSome other text";
        let matches = scan_tags(text, "@coder", &["\n\n".to_string()]);
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].prefix, "@coder");
        assert_eq!(matches[0].payload, "please fix port 8081");
    }

    #[test]
    fn test_scan_tags_ignores_done() {
        let text = "@coder_done this is already finished\n\n@coder this is active";
        let matches = scan_tags(text, "@coder", &["\n\n".to_string()]);
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].payload, "this is active");
    }

    #[test]
    fn test_scan_tags_terminates_on_at_and_markers() {
        let text = "@coder please check files\n@lookup foo.rs\n!!qwen: note\n??qwen: question";
        let matches = scan_tags(text, "@coder", &[]);
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].payload, "please check files");
    }
}
