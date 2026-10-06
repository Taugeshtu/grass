use std::path::{Path, PathBuf};
use crate::io::find_project_root;

pub const HELP_TEXT: &str = "\
Grass - Cognition Engine & Immediate Working Memory TUI

USAGE:
    grass [TARGET] [OPTIONS]

ARGS:
    [TARGET]    Path to sheet file (.ass) or directory (defaults to current dir)

OPTIONS:
    -w, --workspace, -ws <PATH>    Explicit workspace root directory
    -r, --resource <PATH>          Additional resource root directory (repeatable)
    --install                      (Re)deploy default config and snippets to ~/.config/grass
    -h, --help                     Print this help information
";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliArgs {
    pub workspace_root: PathBuf,
    pub resource_roots: Vec<PathBuf>,
    pub sheet_path: PathBuf,
    pub install: bool,
}

pub fn parse_cli_args<I>(args: I) -> Result<Option<CliArgs>, String>
where
    I: IntoIterator<Item = String>,
{
    let mut iter = args.into_iter().skip(1); // skip binary name
    let mut target: Option<PathBuf> = None;
    let mut explicit_workspace: Option<PathBuf> = None;
    let mut extra_resources: Vec<PathBuf> = Vec::new();
    let mut install = false;

    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                return Ok(None);
            }
            "--install" => {
                install = true;
            }
            "-w" | "--workspace" | "-ws" => {
                let val = iter.next().ok_or_else(|| format!("Option '{}' requires a path argument", arg))?;
                explicit_workspace = Some(PathBuf::from(val));
            }
            "-r" | "--resource" => {
                let val = iter.next().ok_or_else(|| format!("Option '{}' requires a path argument", arg))?;
                extra_resources.push(PathBuf::from(val));
            }
            other => {
                if other.starts_with('-') {
                    return Err(format!("Unknown option: {}", other));
                }
                if target.is_none() {
                    target = Some(PathBuf::from(other));
                } else {
                    return Err(format!("Unexpected argument: {}", other));
                }
            }
        }
    }

    let (start_search_dir, explicit_sheet_path) = match target {
        Some(t) => {
            if t.is_dir() {
                (t, None)
            } else {
                let parent = t.parent().unwrap_or(Path::new(".")).to_path_buf();
                (parent, Some(t))
            }
        }
        None => {
            let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
            (cwd, None)
        }
    };

    let workspace_root = match explicit_workspace {
        Some(ws) => ws,
        None => find_project_root(&start_search_dir),
    };

    let sheet_path = match explicit_sheet_path {
        Some(path) => path,
        None => workspace_root.join("session.ass"),
    };

    let mut resource_roots = vec![workspace_root.clone()];
    resource_roots.extend(extra_resources);

    Ok(Some(CliArgs {
        workspace_root,
        resource_roots,
        sheet_path,
        install,
    }))
}
