//! First-run Todoist connection wizard.
use crate::auth;
use anyhow::{Context, Result};
use crossterm::{
    cursor::{Hide, MoveTo, Show},
    event::{
        self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyCode, KeyEventKind, KeyModifiers,
        KeyboardEnhancementFlags, PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
    },
    execute, queue,
    style::{Color, Print, ResetColor, SetForegroundColor},
    terminal::{self, disable_raw_mode, enable_raw_mode, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen},
};
use std::{
    io::{self, Stdout, Write},
    process::{Command, Stdio},
    time::Duration,
};

struct TerminalGuard {
    stdout: Stdout,
    keyboard_enhancement: bool,
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        if self.keyboard_enhancement {
            let _ = execute!(&mut self.stdout, PopKeyboardEnhancementFlags);
        }
        let _ = execute!(&mut self.stdout, DisableBracketedPaste, LeaveAlternateScreen, Show);
        let _ = disable_raw_mode();
    }
}

#[derive(Clone, Copy)]
enum Screen {
    Menu,
    Token,
}

/// Authentication returned by the setup wizard.
///
/// When `persist` is false, the caller must keep the credential in memory only
/// and drop the session backend when the application exits.
pub struct AuthSession {
    pub token: String,
    pub persist: bool,
}

#[derive(Clone, Copy)]
enum TokenAction {
    Save,
    Once,
}

fn token_action(key: crossterm::event::KeyEvent) -> Option<TokenAction> {
    if matches!(key.code, KeyCode::Char('l' | 'L')) {
        return Some(TokenAction::Once);
    }
    if key.code != KeyCode::Enter {
        return None;
    }

    Some(if key.modifiers.contains(KeyModifiers::SHIFT) {
        TokenAction::Once
    } else {
        TokenAction::Save
    })
}

pub async fn run() -> Result<Option<AuthSession>> {
    enable_raw_mode().context("Could not enter terminal input mode")?;
    let mut terminal = TerminalGuard {
        stdout: io::stdout(),
        keyboard_enhancement: false,
    };
    if let Err(error) = execute!(&mut terminal.stdout, EnterAlternateScreen, EnableBracketedPaste, Hide) {
        drop(terminal);
        return Err(error).context("Could not initialize the setup screen");
    }
    terminal.keyboard_enhancement = execute!(
        &mut terminal.stdout,
        PushKeyboardEnhancementFlags(KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES)
    )
    .is_ok();

    let mut screen = Screen::Menu;
    let mut token = String::new();
    let mut status = String::new();

    loop {
        draw(&mut terminal.stdout, &screen, &token, &status)?;
        if !event::poll(Duration::from_millis(250))? {
            continue;
        }

        match event::read()? {
            Event::Paste(pasted) if matches!(screen, Screen::Token) => {
                let pasted = pasted.trim();
                if token.len().saturating_add(pasted.len()) <= 4096 {
                    token.push_str(pasted);
                    status = "Token pasted. Enter verifies and saves; Shift+Enter uses it once.".into();
                } else {
                    status = "Token is too long; clear the field and paste again.".into();
                }
            }
            Event::Key(key) if key.kind == KeyEventKind::Press => match screen {
                Screen::Menu => match key.code {
                    KeyCode::Char('o' | 'O') => {
                        let opened = Command::new("xdg-open")
                            .arg(auth::TODOIST_DEVELOPER_URL)
                            .stdin(Stdio::null())
                            .stdout(Stdio::null())
                            .stderr(Stdio::null())
                            .spawn()
                            .is_ok();
                        status = if opened {
                            "Opened Todoist developer settings in your browser.".into()
                        } else {
                            format!(
                                "Could not launch xdg-open. Open this URL manually: {}",
                                auth::TODOIST_DEVELOPER_URL
                            )
                        };
                    }
                    KeyCode::Char('p' | 'P') | KeyCode::Enter => {
                        token.clear();
                        status = "Paste your token, then choose how to use it.".into();
                        screen = Screen::Token;
                    }
                    KeyCode::Char('q' | 'Q') | KeyCode::Esc => return Ok(None),
                    KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                        return Ok(None);
                    }
                    _ => {}
                },
                Screen::Token => {
                    if let Some(action) = token_action(key) {
                        let candidate = token.trim().to_owned();
                        if candidate.is_empty() {
                            status = "Paste a Todoist API token first.".into();
                            continue;
                        }

                        status = "Checking the token with Todoist…".into();
                        draw(&mut terminal.stdout, &screen, &token, &status)?;

                        match auth::validate_todoist_token(&candidate).await {
                            Ok(()) => {
                                let persist = matches!(action, TokenAction::Save);
                                if persist {
                                    if let Err(error) = auth::save_token(&candidate) {
                                        status = format!("Token is valid, but could not be saved: {error:#}");
                                        continue;
                                    }
                                }
                                return Ok(Some(AuthSession {
                                    token: candidate,
                                    persist,
                                }));
                            }
                            Err(error) => {
                                status = format!("{error:#}");
                            }
                        }
                    } else {
                        match key.code {
                            KeyCode::Esc => {
                                token.clear();
                                status.clear();
                                screen = Screen::Menu;
                            }
                            KeyCode::Backspace => {
                                token.pop();
                                status.clear();
                            }
                            KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                                token.clear();
                                status.clear();
                            }
                            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                                return Ok(None);
                            }
                            KeyCode::Char(character) if !character.is_control() => {
                                if token.len() < 4096 {
                                    token.push(character);
                                    status.clear();
                                } else {
                                    status = "Token is too long.".into();
                                }
                            }
                            _ => {}
                        }
                    }
                }
            },
            _ => {}
        }
    }
}

fn draw(stdout: &mut Stdout, screen: &Screen, token: &str, status: &str) -> Result<()> {
    let (width, height) = terminal::size().unwrap_or((80, 24));
    let width = usize::from(width);
    let mut lines = vec![
        String::new(),
        "  Minimalist".into(),
        "  Connect your Todoist account".into(),
        String::new(),
        "  Minimalist needs a Todoist API token to sync tasks.".into(),
        "  The token is verified with Todoist before it is used.".into(),
        "  Enter saves it; Shift+Enter keeps it only for this run.".into(),
        String::new(),
    ];

    match screen {
        Screen::Menu => {
            lines.extend([
                "  [O] Open Todoist developer settings".into(),
                "  [P] Paste an API token".into(),
                "  [Q] Quit".into(),
                String::new(),
                "  In Todoist, create or copy your API token from the Developer tab.".into(),
                "  Return here and choose Paste an API token.".into(),
            ]);
        }
        Screen::Token => {
            lines.extend([
                "  Paste or type your API token below.".into(),
                "  Token contents are hidden while you enter them.".into(),
                String::new(),
                format!(
                    "  Token: {}",
                    "•".repeat(token.chars().count().min(width.saturating_sub(12)))
                ),
                String::new(),
                "  [Enter] Verify and save".into(),
                "  [Shift+Enter or L] Verify and use once (forget on exit)".into(),
                "  [Ctrl+U] Clear    [Esc] Back".into(),
            ]);
        }
    }

    lines.push(String::new());
    if !status.is_empty() {
        lines.push(format!("  {status}"));
    }

    queue!(stdout, Clear(ClearType::All), MoveTo(0, 0))?;
    for (index, line) in lines.iter().enumerate() {
        if index == 1 {
            queue!(stdout, SetForegroundColor(Color::Cyan), Print(line), ResetColor)?;
        } else {
            queue!(stdout, Print(line))?;
        }
        queue!(stdout, Print("\r\n"))?;
    }
    queue!(
        stdout,
        MoveTo(0, height.saturating_sub(1)),
        SetForegroundColor(Color::DarkGrey),
        Print("  Minimalist · Todoist connection"),
        ResetColor
    )?;
    stdout.flush()?;

    if matches!(screen, Screen::Token) {
        let cursor_x = (8 + token.chars().count()).min(width.saturating_sub(2)) as u16;
        let cursor_y = 11u16.min(height.saturating_sub(2));
        execute!(stdout, MoveTo(cursor_x, cursor_y))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enter_saves_and_shift_enter_is_session_only() {
        let enter = crossterm::event::KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE);
        let shift_enter = crossterm::event::KeyEvent::new(KeyCode::Enter, KeyModifiers::SHIFT);
        let fallback = crossterm::event::KeyEvent::new(KeyCode::Char('L'), KeyModifiers::NONE);

        assert!(matches!(token_action(enter), Some(TokenAction::Save)));
        assert!(matches!(token_action(shift_enter), Some(TokenAction::Once)));
        assert!(matches!(token_action(fallback), Some(TokenAction::Once)));
    }
}
