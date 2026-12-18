use crossterm::event::{poll, Event, KeyEvent, MouseEvent};
use tokio::time::Duration;

pub fn selector_key(key: KeyEvent) -> bool {
    use crossterm::event::{KeyCode, KeyModifiers};
    matches!(key.code, KeyCode::Tab | KeyCode::BackTab | KeyCode::Char('\t'))
        || (key.code == KeyCode::Char('i') && key.modifiers.contains(KeyModifiers::CONTROL))
}
/// Wait for the next terminal event, or return a `Tick` when the terminal is idle.
pub async fn next_event() -> anyhow::Result<EventType> {
    // Check for terminal events without blocking first
    if poll(Duration::from_millis(0))? {
        match crossterm::event::read()? {
            Event::Key(key) => {
                if selector_key(key) {
                    log::debug!(target:"minimalist::selector","input {:?} {:?} {:?}",key.code,key.kind,key.modifiers);
                }
                if key.kind == crossterm::event::KeyEventKind::Release {
                    return Ok(EventType::Other);
                }
                return Ok(EventType::Key(key));
            }
            Event::Mouse(mouse)
                if matches!(
                    mouse.kind,
                    crossterm::event::MouseEventKind::Down(_)
                        | crossterm::event::MouseEventKind::Drag(_)
                        | crossterm::event::MouseEventKind::Up(_)
                        | crossterm::event::MouseEventKind::ScrollUp
                        | crossterm::event::MouseEventKind::ScrollDown
                ) =>
            {
                return Ok(EventType::Mouse(mouse));
            }
            Event::Resize(w, h) => return Ok(EventType::Resize(w, h)),
            _ => return Ok(EventType::Other),
        }
    }

    // If no immediate event, wait a bit and return tick
    tokio::time::sleep(Duration::from_millis(100)).await;
    Ok(EventType::Tick)
}

#[derive(Debug, Clone)]
pub enum EventType {
    Key(KeyEvent),
    Mouse(MouseEvent),
    Resize(u16, u16),
    Tick,
    Other,
}
