pub mod args;
pub mod config;
pub mod core;
pub mod extractors;
pub mod io;
pub mod processes;
pub mod ui;

use std::path::PathBuf;
use std::time::Duration;
use crossterm::event::{Event, KeyCode, KeyModifiers};
use futures_util::StreamExt;

use crate::config::Config;
use crate::core::Core;
use crate::io::FileSitter;
use crate::ui::UiState;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 1. Resolve CLI args and config
    let raw_args: Vec<String> = std::env::args().collect();
    let cli_args = match args::parse_cli_args(raw_args) {
        Ok(Some(a)) => a,
        Ok(None) => {
            println!("{}", args::HELP_TEXT);
            return Ok(());
        }
        Err(err) => {
            eprintln!("Error: {}\n\n{}", err, args::HELP_TEXT);
            std::process::exit(1);
        }
    };

    let config_path = Config::default_config_path();
    let config = if config_path.exists() {
        Config::load_from_file(&config_path)?
    } else {
        // Fallback minimal config
        Config {
            snippets_dir: config_path.parent().map(|p| p.join("snippets")).unwrap_or_else(|| PathBuf::from(".config/grass/snippets")),
            extractors: vec![crate::config::ExtractorConfig {
                name: "coder_tags".to_string(),
                prefix: "@coder".to_string(),
                terminators: vec!["\n\n".to_string(), "\n#".to_string()],
            }],
            wires: vec![crate::config::WireConfig {
                trigger: "@coder".to_string(),
                shaper: "{snippet:coder}\n\nWorkspace: {workspace}\n\n{tools}\n\n{resources}\n\n{sheet}\n\nDirective:\n{directive}\n".to_string(),
                process: "coder".to_string(),
                autorun: true,
            }],
            processes: vec![crate::config::ProcessBlueprint {
                name: "coder".to_string(),
                description: "Coding agent".to_string(),
                parameters: serde_json::json!({}),
                example: None,
                can_call: vec!["lookup".to_string(), "patch".to_string()],
                kind: crate::config::ProcessKind::Llm {
                    endpoint: "http://tower:8081/v1/completions".to_string(),
                    model: "qwen3.8-27b".to_string(),
                    stop_tokens: vec!["\n\n@grass".to_string(), "<|im_end|>".to_string()],
                    temperature: 0.7,
                },
            },
            crate::config::ProcessBlueprint {
                name: "lookup".to_string(),
                description: "Read files, list directory contents, or grep for text inside files.".to_string(),
                parameters: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "target": { "type": "string", "description": "Relative path to file or directory" },
                        "query": { "type": "string", "description": "Optional text/regex pattern to grep" },
                        "radius": { "type": "integer", "description": "Optional context lines around match" }
                    },
                    "required": ["target"]
                }),
                example: Some("{\"tool\": \"lookup\", \"target\": \"src/main.rs\"}".to_string()),
                can_call: vec![],
                kind: crate::config::ProcessKind::Lookup,
            },
            crate::config::ProcessBlueprint {
                name: "patch".to_string(),
                description: "Atomic search-and-replace in an existing workspace file.".to_string(),
                parameters: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "target_file": { "type": "string", "description": "Relative path to file to edit" },
                        "target_content": { "type": "string", "description": "Exact unique substring block to replace" },
                        "replacement_content": { "type": "string", "description": "New replacement text" }
                    },
                    "required": ["target_file", "target_content", "replacement_content"]
                }),
                example: Some("{\"tool\": \"patch\", \"target_file\": \"src/main.rs\", \"target_content\": \"old()\", \"replacement_content\": \"new()\"}".to_string()),
                can_call: vec![],
                kind: crate::config::ProcessKind::Patch,
            }],
        }
    };

    // 2. Start Core Actor
    let (core, mut state_rx) = Core::spawn(
        config,
        cli_args.workspace_root.clone(),
        cli_args.resource_roots,
        cli_args.sheet_path.clone(),
    );

    // 3. Start FileSitter
    let _filesitter = FileSitter::spawn(cli_args.sheet_path, core.clone(), Duration::from_millis(50));

    // 4. Setup Terminal and Events
    let mut terminal = ratatui::init();
    let mut event_stream = crossterm::event::EventStream::new();
    let mut render_tick = tokio::time::interval(Duration::from_millis(33)); // 30 FPS cap
    let mut dirty = true;
    let mut ui_state = UiState::default();

    // 5. Conductor Event Loop
    loop {
        tokio::select! {
            // Keystrokes
            Some(Ok(event)) = event_stream.next() => {
                match event {
                    Event::Key(key) => match key.code {
                        KeyCode::Char('q') => break,
                        KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                            let _ = core.interrupt_active().await;
                        }
                        KeyCode::Enter => {
                            let snapshot = state_rx.borrow();
                            let mut active_invocations: Vec<_> = snapshot
                                .invocations
                                .values()
                                .filter(|inv| inv.status != crate::core::state::InvocationStatus::Settled)
                                .collect();
                            active_invocations.sort_by_key(|inv| inv.id);

                            if let Some(target) = active_invocations.get(ui_state.selected_invocation) {
                                let _ = core.approve_invocation(target.id).await;
                            }
                        }
                        KeyCode::Up => {
                            ui_state.scroll_up();
                        }
                        KeyCode::Down => {
                            let snapshot = state_rx.borrow();
                            let active_count = snapshot
                                .invocations
                                .values()
                                .filter(|inv| inv.status != crate::core::state::InvocationStatus::Settled)
                                .count();
                            ui_state.scroll_down(active_count);
                        }
                        KeyCode::PageUp => {
                            ui_state.page_up(10);
                        }
                        KeyCode::PageDown => {
                            ui_state.page_down(10);
                        }
                        KeyCode::End => {
                            ui_state.resume_auto_scroll();
                        }
                        _ => {}
                    },
                    Event::Resize(_, _) => {}
                    _ => {}
                }
                dirty = true;
            }

            // State Changed
            Ok(_) = state_rx.changed() => {
                dirty = true;
            }

            // 30 FPS Frame Render
            _ = render_tick.tick() => {
                if dirty {
                    let snapshot = state_rx.borrow();
                    terminal.draw(|f| ui::draw(f, &snapshot, &ui_state))?;
                    dirty = false;
                }
            }
        }
    }

    ratatui::restore();
    Ok(())
}
