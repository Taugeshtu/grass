use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::Duration;
use notify::{Event, RecursiveMode, Watcher};
use tokio::sync::mpsc;
use crate::core::CoreHandle;

pub struct FileSitter {
    _watcher: notify::RecommendedWatcher,
}

impl FileSitter {
    pub fn spawn(
        sheet_path: PathBuf,
        core: CoreHandle,
        debounce: Duration,
    ) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let (tx, mut rx) = mpsc::channel(32);
        let parent = sheet_path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf();

        let mut watcher = notify::recommended_watcher(move |res: Result<Event, notify::Error>| {
            if let Ok(event) = res {
                if event.kind.is_modify() || event.kind.is_create() {
                    let _ = tx.blocking_send(());
                }
            }
        })?;

        watcher.watch(&parent, RecursiveMode::NonRecursive)?;

        let target_path = sheet_path;
        tokio::spawn(async move {
            let mut last_seen_hash: u64 = 0;

            // Initial read on boot if file exists
            if target_path.exists() {
                if let Ok(content) = std::fs::read_to_string(&target_path) {
                    let mut hasher = DefaultHasher::new();
                    content.hash(&mut hasher);
                    last_seen_hash = hasher.finish();
                    let _ = core.sheet_changed(content).await;
                }
            }

            while let Some(()) = rx.recv().await {
                // Debounce rapid writes
                tokio::time::sleep(debounce).await;
                // Drain extra events that landed during debounce window
                while rx.try_recv().is_ok() {}

                if target_path.exists() {
                    if let Ok(content) = std::fs::read_to_string(&target_path) {
                        let mut hasher = DefaultHasher::new();
                        content.hash(&mut hasher);
                        let hash = hasher.finish();

                        // Suppress self-echo if hash unchanged
                        if hash != last_seen_hash {
                            last_seen_hash = hash;
                            let _ = core.sheet_changed(content).await;
                        }
                    }
                }
            }
        });

        Ok(Self { _watcher: watcher })
    }
}
