use std::path::Path;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PatchArgs {
    pub target_file: String,
    pub target_content: String,
    pub replacement_content: String,
}

pub async fn run_patch(args: PatchArgs, base_dir: &Path) -> Result<String, String> {
    let old_content = if args.target_content.is_empty() {
        None
    } else {
        Some(args.target_content)
    };

    let bondage_args = bondage::tools::tool_write::WriteArgs {
        path: args.target_file,
        new_content: args.replacement_content,
        old_content,
    };

    let res = bondage::tools::tool_write::execute(bondage_args, base_dir)
        .await
        .map_err(|e| e.to_string())?;

    if res.contains("status=\"error\"") {
        if let Some(r_start) = res.find("reason=\"") {
            let after = &res[r_start + 8..];
            if let Some(r_end) = after.find('"') {
                return Err(after[..r_end].to_string());
            }
        }
        return Err(res);
    }

    Ok(res)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_create_new_file_empty_target_content() {
        let unique = format!("grass_test_new_file_{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
        let temp_dir = std::env::temp_dir().join(unique);
        std::fs::create_dir_all(&temp_dir).unwrap();

        let args = PatchArgs {
            target_file: "nested/dir/new.rs".to_string(),
            target_content: "".to_string(),
            replacement_content: "fn new_file() {}".to_string(),
        };

        let res = run_patch(args, &temp_dir).await;
        assert!(res.is_ok());

        let written = std::fs::read_to_string(temp_dir.join("nested/dir/new.rs")).unwrap();
        assert_eq!(written, "fn new_file() {}");

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[tokio::test]
    async fn test_patch_error_reported_as_err() {
        let unique = format!("grass_test_err_{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
        let temp_dir = std::env::temp_dir().join(unique);
        std::fs::create_dir_all(&temp_dir).unwrap();

        let file_path = temp_dir.join("test.rs");
        std::fs::write(&file_path, "hello world").unwrap();

        let args = PatchArgs {
            target_file: "test.rs".to_string(),
            target_content: "nonexistent".to_string(),
            replacement_content: "replaced".to_string(),
        };

        let res = run_patch(args, &temp_dir).await;
        assert!(res.is_err());
        assert_eq!(res.unwrap_err(), "old_content not found in the file");

        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
