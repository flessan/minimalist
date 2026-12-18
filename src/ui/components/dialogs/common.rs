use crate::theme::Theme;
use ratatui::{
    style::{Color, Modifier, Style},
    text::Line,
    widgets::{Block, BorderType, Borders, Paragraph},
};

/// Creates a styled main dialog block
pub fn create_dialog_block<'a>(title: &'a str, theme_color: Color) -> Block<'a> {
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Thick)
        .title_style(Style::default().bg(theme_color).fg(Color::Black).add_modifier(Modifier::BOLD))
        .title(title)
        .style(Style::default().fg(theme_color))
}

/// Creates an input field block with a visual cursor
pub fn create_input_paragraph<'a>(
    input_buffer: &'a str,
    _cursor_position: usize,
    field_title: &str,
    theme: &Theme,
) -> Paragraph<'a> {
    let input_block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .title(format!(" {} ", field_title))
        .title_style(Style::default().fg(theme.text))
        .style(Style::default().fg(theme.border_dim));

    Paragraph::new(input_buffer)
        .block(input_block)
        .style(Style::default().fg(theme.text))
}

/// Creates a selection field block (read-only display with title)
pub fn create_selection_paragraph(value: String, field_title: &str, theme: &Theme) -> Paragraph<'static> {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .title(format!(" {} ", field_title))
        .title_style(Style::default().fg(theme.text))
        .style(Style::default().fg(theme.border_dim));

    let active = field_title.contains("[active]");
    Paragraph::new(format!("› {value}")).block(block).style(if active {
        theme.pane_title(true)
    } else {
        Style::default().fg(theme.info).add_modifier(Modifier::BOLD)
    })
}

/// Keep the caret inside the input, including when typing double-width characters.
pub fn draw_input(
    frame: &mut ratatui::Frame,
    area: ratatui::layout::Rect,
    paragraph: Paragraph<'_>,
    text: &str,
    cursor: usize,
) {
    if area.width < 3 || area.height < 3 {
        return;
    }
    let prefix: String = text.chars().take(cursor).collect();
    let cells = u16::try_from(Line::from(prefix).width()).unwrap_or(u16::MAX);
    let scroll = cells.saturating_sub(area.width - 3);
    frame.render_widget(paragraph.scroll((0, scroll)), area);
    frame.set_cursor_position((area.x + 1 + (cells - scroll), area.y + 1));
}
