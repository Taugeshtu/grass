use std::time::Duration;
use crossterm::event::{Event, KeyCode, KeyModifiers};

// Grass Main Entrypoint & Event Loop Wireframe
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 1. Bootstrap: CLI args, config, workspace
    // let args = parse_args();
    // let config = Config::load("config.toml")?;
    // let workspace = args.workspace.unwrap_or_else(|| std::env::current_dir().unwrap());

    // 2. Start Core Actor (owns State, publishes snapshots over watch channel)
    // let (core, mut state_rx) = Core::spawn(config, workspace.clone());

    // 3. Start FileSitter (watches session.ass, calls core.sheet_changed on save)
    // let _filesitter = FileSitter::spawn(workspace.join("session.ass"), core.clone());

    // 4. Setup Terminal & Event Stream
    // let mut terminal = ratatui::init();
    let mut event_stream = crossterm::event::EventStream::new();
    let mut render_tick = tokio::time::interval(Duration::from_millis(33)); // 30 FPS ceiling (SSH friendly)
    let mut dirty = true;
    // let mut ui_state = UiState::default();

    // 5. Conductor Event Loop
    loop {
        tokio::select! {
            // User input: navigate UI cursor or poke Core
            Some(Ok(event)) = event_stream.next() => {
                match event {
                    Event::Key(key) => match key.code {
                        KeyCode::Char('q') => break, // quit
                        KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                            // core.interrupt_active().await; // emergency brake
                        }
                        KeyCode::Enter => {
                            // core.approve_invocation(ui_state.selected_invocation()).await;
                        }
                        _ => {}
                    },
                    Event::Resize(_, _) => {}
                }
                dirty = true;
            }

            // State Changed: LLM streaming token, tool yielded, sheet settled
            Ok(_) = state_rx.changed() => {
                dirty = true; // Core can tick 500x/sec; only sets flag, zero SSH pipe flood
            }

            // 30 FPS Frame Gate: Draw only if dirty
            _ = render_tick.tick() => {
                if dirty {
                    // let snapshot = state_rx.borrow();
                    // terminal.draw(|f| ui::draw(f, &snapshot, &ui_state))?;
                    dirty = false;
                }
            }
        }
    }

    // ratatui::restore();
    Ok(())
}
