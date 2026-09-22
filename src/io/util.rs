use std::path::{Path, PathBuf};

pub fn find_project_root(start_dir: &Path) -> PathBuf {
    let mut current = if let Ok(canonical) = start_dir.canonicalize() {
        canonical
    } else {
        start_dir.to_path_buf()
    };

    loop {
        // 1. Explicit marker takes highest priority
        if current.join(".project-root").exists() {
            return current;
        }

        // 2. Real git directory (is_dir ignores submodule gitdir pointer files)
        if current.join(".git").is_dir() {
            return current;
        }

        match current.parent() {
            Some(parent) => current = parent.to_path_buf(),
            None => break,
        }
    }

    start_dir.to_path_buf()
}
