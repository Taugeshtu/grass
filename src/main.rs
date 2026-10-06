use std::time::Duration;
use crossterm::event::{Event, KeyCode, KeyModifiers};
use futures_util::StreamExt;

use grass::args;
use grass::config::Config;
use grass::core::{self, Core};
use grass::io::FileSitter;
use grass::ui::{self, UiState};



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

    if cli_args.install {
        let path = Config::install_defaults(true)?;
        println!("Installed default config and snippets to {}", path.parent().unwrap_or(&path).display());
        return Ok(());
    }

    let config_path = Config::default_config_path();
    if !config_path.exists() {
        Config::install_defaults(false)?;
    }
    let config = Config::load_from_file(&config_path)?;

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
                                .filter(|inv| inv.status != core::state::InvocationStatus::Settled)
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
                                .filter(|inv| inv.status != core::state::InvocationStatus::Settled)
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
