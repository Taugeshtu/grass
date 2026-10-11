use std::path::Path;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PatchArgs {
    pub target_file: String,
    pub target_content: String,
    pub replacement_content: String,
}

pub async fn run_patch(args: PatchArgs, base_dir: &Path) -> Result<String, String> {
    let bondage_args = bondage::tools::tool_write::WriteArgs {
        path: args.target_file,
        new_content: args.replacement_content,
        old_content: Some(args.target_content),
    };

    bondage::tools::tool_write::execute(bondage_args, base_dir)
        .await
        .map_err(|e| e.to_string())
}
