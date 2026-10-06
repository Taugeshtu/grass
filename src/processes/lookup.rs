use std::path::{Path, PathBuf};
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct LookupArgs {
    pub target: String,
    pub query: Option<String>,
    pub radius: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LookupOutcome {
    File {
        target: String,
        is_dir: bool,
        size: u64,
    },
    Search {
        directive: String,
        output: String,
    },
    Fail {
        directive: String,
        reason: String,
    },
}

impl LookupOutcome {
    pub fn to_sheet_replacement(&self) -> String {
        match self {
            LookupOutcome::File { target, is_dir, size } => {
                if *is_dir {
                    if target.ends_with('/') {
                        format!("@{}", target)
                    } else {
                        format!("@{}/", target)
                    }
                } else {
                    format!("@{} ({})", target, format_size(*size))
                }
            }
            LookupOutcome::Search { directive, output } => {
                let trimmed = output.trim();
                let body = if trimmed.is_empty() { "[NOTHING FOUND]" } else { trimmed };
                format!("@lookup_done {}\n{}", directive, body)
            }
            LookupOutcome::Fail { directive, reason } => {
                format!("@lookup_fail {}\n{}", directive, reason)
            }
        }
    }

    pub fn is_success(&self) -> bool {
        !matches!(self, LookupOutcome::Fail { .. })
    }
}

pub fn format_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{} B", bytes)
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else if bytes < 1024 * 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.1} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}

fn expand_tilde(path: &Path) -> PathBuf {
    if let Ok(path_str) = path.to_str().ok_or(()) {
        if path_str == "~" {
            if let Ok(home) = std::env::var("HOME") {
                return PathBuf::from(home);
            }
        } else if let Some(stripped) = path_str.strip_prefix("~/") {
            if let Ok(home) = std::env::var("HOME") {
                return PathBuf::from(home).join(stripped);
            }
        }
    }
    path.to_path_buf()
}

pub fn parse_directive(input: &str) -> Result<LookupArgs, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("missing target path".to_string());
    }

    let mut query = None;
    let mut rest = trimmed;

    // Check for quoted query: "query"
    if let Some(first_quote) = trimmed.find('"') {
        let after_first = &trimmed[first_quote + 1..];
        let Some(second_quote) = after_first.find('"') else {
            return Err("unclosed quote in query".to_string());
        };
        query = Some(after_first[..second_quote].to_string());
        rest = after_first[second_quote + 1..].trim();
    }

    let mut radius = None;
    let mut target = String::new();

    for token in rest.split_whitespace() {
        if let Some(r_str) = token.strip_prefix("radius=") {
            match r_str.parse::<usize>() {
                Ok(r) => radius = Some(r),
                Err(_) => return Err(format!("invalid radius '{}'", r_str)),
            }
        } else if target.is_empty() {
            target = token.to_string();
        } else {
            // Space in path or extra tokens
            target.push(' ');
            target.push_str(token);
        }
    }

    if target.is_empty() {
        return Err("missing target path".to_string());
    }

    Ok(LookupArgs {
        target,
        query,
        radius,
    })
}

pub async fn run_lookup(
    directive: &str,
    args_override: Option<LookupArgs>,
    workspace: &Path,
    resource_roots: &[PathBuf],
) -> LookupOutcome {
    let args = match args_override {
        Some(a) => a,
        None => match parse_directive(directive) {
            Ok(a) => a,
            Err(e) => {
                return LookupOutcome::Fail {
                    directive: directive.to_string(),
                    reason: format!("malformed arguments: {}. Expected: @lookup [\"query\"] [radius=N] <path>", e),
                };
            }
        },
    };

    // Heavy path: search query or web URL -> delegate to Bondage
    if args.query.is_some() || args.target.starts_with("http://") || args.target.starts_with("https://") {
        let bondage_args = bondage::tools::tool_lookup::LookupArgs {
            target: args.target.clone(),
            query: args.query.clone(),
            radius: args.radius,
        };
        return match bondage::tools::tool_lookup::execute(bondage_args, workspace).await {
            Ok(output) => LookupOutcome::Search {
                directive: directive.to_string(),
                output,
            },
            Err(e) => LookupOutcome::Fail {
                directive: directive.to_string(),
                reason: e.to_string(),
            },
        };
    }

    // Fast path: file or directory check without Bondage
    let expanded = expand_tilde(Path::new(&args.target));
    let resolved = if expanded.is_absolute() {
        if expanded.exists() {
            Some(expanded)
        } else {
            None
        }
    } else {
        let in_ws = workspace.join(&expanded);
        if in_ws.exists() {
            Some(in_ws)
        } else {
            resource_roots.iter().map(|r| r.join(&expanded)).find(|p| p.exists())
        }
    };

    match resolved {
        Some(path) => {
            let is_dir = path.is_dir();
            let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            LookupOutcome::File {
                target: args.target,
                is_dir,
                size,
            }
        }
        None => {
            let reason = if args.target.ends_with('/') {
                "directory not found in workspace or resource roots".to_string()
            } else {
                "file not found in workspace or resource roots".to_string()
            };
            LookupOutcome::Fail {
                directive: directive.to_string(),
                reason,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_plain_target() {
        let parsed = parse_directive("src/main.rs").unwrap();
        assert_eq!(parsed.target, "src/main.rs");
        assert_eq!(parsed.query, None);
        assert_eq!(parsed.radius, None);
    }

    #[test]
    fn test_parse_query_and_target() {
        let parsed = parse_directive("\"fn main\" src/main.rs").unwrap();
        assert_eq!(parsed.target, "src/main.rs");
        assert_eq!(parsed.query, Some("fn main".to_string()));
        assert_eq!(parsed.radius, None);
    }

    #[test]
    fn test_parse_query_radius_target() {
        let parsed = parse_directive("\"margin\" radius=5 src/main.rs").unwrap();
        assert_eq!(parsed.target, "src/main.rs");
        assert_eq!(parsed.query, Some("margin".to_string()));
        assert_eq!(parsed.radius, Some(5));
    }

    #[test]
    fn test_parse_errors() {
        assert!(parse_directive("").is_err());
        assert!(parse_directive("\"unclosed quote").is_err());
        assert!(parse_directive("\"query\" radius=xyz src/").is_err());
    }

    #[tokio::test]
    async fn test_fast_file_resolver() {
        let temp_dir = std::env::temp_dir().join("grass_test_lookup");
        let _ = std::fs::create_dir_all(&temp_dir);
        let test_file = temp_dir.join("sample.txt");
        let _ = std::fs::write(&test_file, "hello world");

        let outcome = run_lookup("sample.txt", None, &temp_dir, &[]).await;
        match outcome {
            LookupOutcome::File { target, is_dir, size } => {
                assert_eq!(target, "sample.txt");
                assert!(!is_dir);
                assert_eq!(size, 11);
            }
            _ => panic!("Expected File outcome"),
        }

        let fail_outcome = run_lookup("nonexistent.txt", None, &temp_dir, &[]).await;
        match fail_outcome {
            LookupOutcome::Fail { reason, .. } => {
                assert!(reason.contains("file not found"));
            }
            _ => panic!("Expected Fail outcome"),
        }

        let _ = std::fs::remove_dir_all(temp_dir);
    }
}
