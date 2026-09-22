#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileReference {
    pub raw_path: String,
    pub span: (usize, usize),
}

pub fn scan_file_references(buffer: &str, known_tags: &[&str]) -> Vec<FileReference> {
    let mut refs = Vec::new();
    let mut search_idx = 0;

    while let Some(pos) = buffer[search_idx..].find('@') {
        let abs_pos = search_idx + pos;

        // Ensure '@' is preceded by whitespace or start of line
        let is_start = if abs_pos == 0 {
            true
        } else {
            let prev = buffer[..abs_pos].chars().last().unwrap_or(' ');
            prev.is_whitespace()
        };

        if !is_start {
            search_idx = abs_pos + 1;
            continue;
        }

        // Extract token after '@' up to whitespace
        let rest = &buffer[abs_pos + 1..];
        let token_len = rest
            .find(|c: char| c.is_whitespace())
            .unwrap_or(rest.len());
        let token = &rest[..token_len];

        // Trim trailing prose punctuation
        let trimmed_token = token.trim_end_matches([',', '.', ';', ':', ')', ']', '}']);
        let full_tag = format!("@{}", trimmed_token);

        // If it matches a known tag like @coder, skip it
        if known_tags.iter().any(|t| t == &full_tag || t == &trimmed_token) {
            search_idx = abs_pos + 1 + token_len;
            continue;
        }

        // Candidate file path must contain a '/' or '.'
        if trimmed_token.contains('/') || trimmed_token.contains('.') {
            refs.push(FileReference {
                raw_path: trimmed_token.to_string(),
                span: (abs_pos, abs_pos + 1 + trimmed_token.len()),
            });
        }

        search_idx = abs_pos + 1 + token_len;
    }

    refs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scan_file_references() {
        let text = "Look at @src/main.rs (3.4 KB), @architecture/ and @card.md, but ignore @coder please.";
        let refs = scan_file_references(text, &["@coder"]);
        assert_eq!(refs.len(), 3);
        assert_eq!(refs[0].raw_path, "src/main.rs");
        assert_eq!(refs[1].raw_path, "architecture/");
        assert_eq!(refs[2].raw_path, "card.md");
    }
}
