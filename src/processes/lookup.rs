use std::path::Path;
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct LookupArgs {
    pub target: String,
    pub query: Option<String>,
    pub radius: Option<usize>,
}

pub async fn run_lookup(args: LookupArgs, base_dir: &Path) -> Result<String, String> {
    let bondage_args = bondage::tools::tool_lookup::LookupArgs {
        target: args.target,
        query: args.query,
        radius: args.radius,
    };

    bondage::tools::tool_lookup::execute(bondage_args, base_dir)
        .await
        .map_err(|e| e.to_string())
}
