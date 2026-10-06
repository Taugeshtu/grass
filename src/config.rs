use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    #[serde(default = "default_snippets_dir")]
    pub snippets_dir: PathBuf,
    #[serde(default)]
    pub extractors: Vec<ExtractorConfig>,
    #[serde(default)]
    pub wires: Vec<WireConfig>,
    #[serde(default)]
    pub processes: Vec<ProcessBlueprint>,
}

fn default_snippets_dir() -> PathBuf {
    if let Ok(home) = std::env::var("HOME") {
        PathBuf::from(home).join(".config/grass/snippets")
    } else {
        PathBuf::from(".config/grass/snippets")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractorConfig {
    pub name: String,
    pub prefix: String,
    #[serde(default)]
    pub terminators: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WireConfig {
    pub trigger: String, // exact marker, e.g. "@coder"
    pub shaper: String,  // template string with insertion holes
    pub process: String, // process handle to invoke
    #[serde(default)]
    pub autorun: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessBlueprint {
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub parameters: serde_json::Value,
    #[serde(default)]
    pub example: Option<String>,
    #[serde(default)]
    pub can_call: Vec<String>,
    #[serde(default)]
    pub autorun_limit: Option<u32>,
    pub kind: ProcessKind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProcessKind {
    Llm {
        endpoint: String,
        model: String,
        #[serde(default)]
        stop_tokens: Vec<String>,
        #[serde(default = "default_temperature")]
        temperature: f32,
    },
    Lookup,
    Patch,
    Bash {
        #[serde(default)]
        command: Option<String>,
    },
}

fn default_temperature() -> f32 {
    0.7
}

impl Config {
    pub fn load_from_file(path: impl AsRef<Path>) -> Result<Self, Box<dyn std::error::Error>> {
        let content = std::fs::read_to_string(&path)?;
        let mut config: Config = toml::from_str(&content)?;
        config.resolve_paths();
        Ok(config)
    }

    pub fn default_config_path() -> PathBuf {
        if let Ok(home) = std::env::var("HOME") {
            PathBuf::from(home).join(".config/grass/config.toml")
        } else {
            PathBuf::from(".config/grass/config.toml")
        }
    }

    pub fn resolve_paths(&mut self) {
        if let Ok(path_str) = self.snippets_dir.to_str().ok_or(()) {
            if path_str.starts_with("~/") {
                if let Ok(home) = std::env::var("HOME") {
                    self.snippets_dir = PathBuf::from(home).join(&path_str[2..]);
                }
            }
        }
    }

    pub fn install_defaults(overwrite: bool) -> Result<PathBuf, Box<dyn std::error::Error>> {
        let config_path = Self::default_config_path();
        let config_dir = config_path.parent().ok_or("Cannot resolve config dir")?;
        let snippets_dir = config_dir.join("snippets");

        std::fs::create_dir_all(&snippets_dir)?;

        if overwrite || !config_path.exists() {
            std::fs::write(&config_path, DEFAULT_CONFIG_TOML)?;
        }

        for (filename, content) in DEFAULT_SNIPPETS {
            let file_path = snippets_dir.join(filename);
            if overwrite || !file_path.exists() {
                std::fs::write(&file_path, content)?;
            }
        }

        Ok(config_path)
    }
}

pub static DEFAULT_CONFIG_TOML: &str = include_str!("../config.default.toml");

pub static DEFAULT_SNIPPETS: &[(&str, &str)] = &[
    ("exploration_protocol.snippet", include_str!("../snippets/exploration_protocol.snippet")),
    ("identity.snippet", include_str!("../snippets/identity.snippet")),
    ("mandates.snippet", include_str!("../snippets/mandates.snippet")),
    ("operating_procedure.snippet", include_str!("../snippets/operating_procedure.snippet")),
    ("turn_protocol.snippet", include_str!("../snippets/turn_protocol.snippet")),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_config() {
        let raw = r#"
system_prompts_dir = "prompts"

[[extractors]]
name = "coder_tags"
prefix = "@coder"
terminators = ["\n\n"]

[[wires]]
trigger = "@coder"
shaper = "coder.prompt"
process = "coder"
autorun = true

[[processes]]
name = "coder"
description = "Coding agent"
can_call = ["lookup", "patch"]

[processes.kind.llm]
endpoint = "http://tower:8081/v1/completions"
model = "qwen3.8-27b"
stop_tokens = ["\n\n@grass", "<|im_end|>"]
temperature = 0.7

[[processes]]
name = "lookup"
description = "Read files"
can_call = []
kind = "lookup"
"#;
        let cfg: Config = toml::from_str(raw).unwrap();
        assert_eq!(cfg.processes.len(), 2);
        assert_eq!(cfg.wires[0].trigger, "@coder");
    }
}
