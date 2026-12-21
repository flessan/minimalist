//! First-run Todoist connection wizard.
use crate::auth;
use anyhow::{bail, Context, Result};
use crossterm::{
    cursor::{Hide, MoveTo, Show},
    event::{
        self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyCode, KeyEventKind, KeyModifiers,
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
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = execute!(
            &mut self.stdout,
            DisableBracketedPaste,
            LeaveAlternateScreen,
            Show
        );
        let _ = disable_raw_mode();
    }
}

#[derive(Clone, Copy)]
enum Screen {
    Menu,
    Token,
}

pub async fn run() -> Result<Option<String>> {
    enable_raw_mode().context("Could not enter terminal input mode")?;
    let mut stdout = io::stdout();
    if let Err(error) = execute!(
        &mut stdout,
        EnterAlternateScreen,
        EnableBracketedPaste,
        Hide
    ) {
        let _ = disable_raw_mode();
        return Err(error).context("Could not initialize the setup screen");
    }
    let mut terminal = TerminalGuard { stdout };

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
                    status = "Token pasted. Press Enter to verify and save.".into();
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
                        status = "Paste your token, then press Enter to verify it.".into();
                        screen = Screen::Token;
                    }
                    KeyCode::Char('q' | 'Q') | KeyCode::Esc => return Ok(None),
                    KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                        return Ok(None);
                    }
                    _ => {}
                },
                Screen::Token => match key.code {
                    KeyCode::Esc => {
                        token.clear();
                        status.clear();
                        screen = Screen::Menu;
                    }
                    KeyCode::Enter => {
                        let candidate = token.trim().to_owned();
                        if candidate.is_empty() {
                            status = "Paste a Todoist API token first.".into();
                            continue;
                        }

                        status = "Checking the token with Todoist…".into();
                        draw(&mut terminal.stdout, &screen, &token, &status)?;

                        match auth::validate_todoist_token(&candidate).await {
                            Ok(()) => {
                                if let Err(error) = auth::save_token(&candidate) {
                                    status = format!("Token is valid, but could not be saved: {error:#}");
                                    continue;
                                }
                                return Ok(Some(candidate));
                            }
                            Err(error) => {
                                status = format!("{error:#}");
                            }
                        }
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
                },
            },
            _ => {}
        }
    }
}

fn draw(stdout: &mut Stdout, screen: &Screen, token: &str, status: &str) -> Result<()> {
    let (width, height) = terminal::size().unwrap_or((80, 24));
    let width = usize::from(width.max(40));
    let mut lines = vec![
        String::new(),
        "  Minimalist".into(),
        "  Connect your Todoist account".into(),
        String::new(),
        "  Minimalist needs a Todoist API token to sync tasks.".into(),
        "  The token is verified with Todoist and saved locally with private permissions.".into(),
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
                format!("  Token: {}", "•".repeat(token.chars().count().min(width.saturating_sub(12)))),
                String::new(),
                "  [Enter] Verify and save    [Ctrl+U] Clear    [Esc] Back".into(),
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
        let cursor_y = 10u16.min(height.saturating_sub(2));
        execute!(stdout, MoveTo(cursor_x, cursor_y))?;
    }
    Ok(())
}
