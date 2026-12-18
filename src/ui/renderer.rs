use crate::config::Config;
use crate::sync::SyncService;
use crate::theme::ThemeWarning;
use crate::ui::app_component::AppComponent;
use crate::ui::core::event_handler::next_event;
use crate::ui::core::{Component, EventType};
use crossterm::{
    event::{DisableMouseCapture, EnableMouseCapture},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::{Backend, CrosstermBackend},
    Terminal,
};
use std::io;

// Drop runs on partial setup failures, event-loop errors and panic unwinding.
struct TerminalGuard<W: io::Write> {
    mouse: bool,
    output: W,
}
impl<W: io::Write> Drop for TerminalGuard<W> {
    fn drop(&mut self) {
        let out = &mut self.output;
        if self.mouse {
            let _ = execute!(out, DisableMouseCapture);
        }
        let _ = execute!(out, LeaveAlternateScreen);
        let _ = execute!(out, crossterm::cursor::Show);
        let _ = disable_raw_mode();
    }
}
/// Enhanced async event loop with proper background task support
pub async fn run_app(
    sync_service: SyncService,
    config: Config,
    theme_warnings: Vec<ThemeWarning>,
) -> anyhow::Result<()> {
    // Setup terminal
    enable_raw_mode()?;
    let _guard = TerminalGuard {
        mouse: true,
        output: io::stdout(),
    };
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;

    // Enable mouse capture only if configured
    if config.ui.mouse_enabled {
        execute!(stdout, EnableMouseCapture)?;
    }

    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    // Enable cursor for dialog input fields
    terminal.show_cursor()?;

    // Initialize application components
    let mut app = AppComponent::new(sync_service, config.clone(), theme_warnings);

    // Start initial sync automatically
    app.trigger_initial_sync();

    run_app_loop(&mut terminal, &mut app).await
}

async fn run_app_loop<B: Backend>(terminal: &mut Terminal<B>, app: &mut AppComponent) -> anyhow::Result<()>
where
    B::Error: std::error::Error + Send + Sync + 'static,
{
    let mut mouse = app.mouse_enabled();
    let mut needs_render = true;

    loop {
        if app.mouse_enabled() != mouse {
            mouse = app.mouse_enabled();
            if mouse {
                execute!(io::stdout(), EnableMouseCapture)?;
            } else {
                execute!(io::stdout(), DisableMouseCapture)?;
            }
        }
        // Render when needed
        if needs_render {
            terminal.draw(|f| app.render(f, f.area()))?;
            needs_render = false;
        }

        // Simplified event loop to avoid deadlocks
        let event_result = next_event().await?;

        match event_result {
            EventType::Key(_) | EventType::Mouse(_) | EventType::Resize(_, _) => {
                app.handle_event(event_result).await?;
                needs_render = true;
            }
            EventType::Tick | EventType::Other => {}
        }
        {
            // Drain even during bursts of input; remote completion must not wait for idle.
            let background_actions = app.process_background_actions();

            for action in background_actions {
                // Process action through component hierarchy first
                let processed_action = app.update(action);

                // Then handle app-level actions with async support
                match app.handle_app_action(processed_action).await {
                    crate::ui::core::actions::Action::Quit => {
                        return Ok(());
                    }
                    _ => {
                        needs_render = true;
                    }
                }
            }
            // Otherwise don't render on every tick, only to sweep away a stale toast.
            if app.sweep_toast() {
                needs_render = true;
            }
        }

        // Check if app wants to quit
        if app.should_quit() {
            break;
        }
    }

    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    #[test]
    fn unwind_sends_all_restoration_commands() {
        let mut output = Vec::new();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = TerminalGuard {
                mouse: true,
                output: &mut output,
            };
            panic!("simulated draw failure");
        }));
        assert!(result.is_err());
        let commands = String::from_utf8(output).unwrap();
        for sequence in ["\x1b[?1000l", "\x1b[?1049l", "\x1b[?25h"] {
            assert!(commands.contains(sequence));
        }
    }
}
