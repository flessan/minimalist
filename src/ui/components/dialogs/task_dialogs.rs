//! Shared form geometry. Hit targets are produced by the same layout as the widgets.
use super::common;
use crate::ui::{
    components::DialogComponent,
    core::{actions::DialogType, SidebarSelection},
    layout::LayoutManager,
};
use ratatui::{
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    widgets::{Clear, Paragraph},
    Frame,
};

#[derive(Default, Clone, Copy)]
pub(crate) struct Hits {
    pub input: Rect,
    pub selector: Rect,
    pub earlier: Rect,
    pub later: Rect,
    pub save: Rect,
    pub cancel: Rect,
    pub results: Rect,
}
pub fn buttons(f: &mut Frame, row: Rect, text: &str, theme: &crate::theme::Theme) -> (Rect, Rect) {
    let [save, cancel] = Layout::horizontal([Constraint::Percentage(50); 2]).areas(row);
    for (area, label, color) in [(save, text, theme.success), (cancel, "Esc · Cancel", theme.text_muted)] {
        f.render_widget(
            Paragraph::new(label)
                .centered()
                .style(Style::default().fg(color).add_modifier(Modifier::BOLD)),
            area,
        );
    }
    (save, cancel)
}

pub fn render_form(d: &mut DialogComponent, f: &mut Frame, area: Rect) {
    let (title, field, selector) = match d.dialog_type {
        Some(DialogType::TaskCreation { .. }) => ("New Task", "Task", true),
        Some(DialogType::TaskEdit { .. }) => ("Edit Task", "Task", true),
        Some(DialogType::ProjectCreation) => ("New Project", "Project name", true),
        Some(DialogType::ProjectEdit { .. }) => ("Edit Project", "Project name", false),
        Some(DialogType::LabelCreation) => ("New Label", "Label name", false),
        _ => ("Edit Label", "Label name", false),
    };
    let creating = matches!(d.dialog_type, Some(DialogType::TaskCreation { .. }));
    let theme = &d.theme;
    let height = if creating {
        14
    } else if selector {
        12
    } else {
        8
    };
    let popup = LayoutManager::centered_rect_lines(if area.width < 90 { 96 } else { 65 }, height, area);
    f.render_widget(Clear, popup);
    let block = common::create_dialog_block(title, theme.info);
    let [input, project, date, extra, _, buttons_row] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Length(if selector { 3 } else { 0 }),
        Constraint::Length(u16::from(creating)),
        Constraint::Length(u16::from(creating)),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .margin(u16::from(popup.height >= height))
    .areas(block.inner(popup));
    f.render_widget(block, popup);
    d.hits.input = input;
    let paragraph = common::create_input_paragraph(&d.input_buffer, d.cursor_position, field, theme);
    common::draw_input(f, input, paragraph, &d.input_buffer, d.cursor_position);
    if selector {
        d.hits.selector = project;
        let parent = matches!(d.dialog_type, Some(DialogType::ProjectCreation));
        let (value, available) = if parent {
            let roots = d.get_root_projects();
            (
                d.selected_parent_project_index
                    .and_then(|i| roots.get(i))
                    .map_or("No parent", |p| p.name.as_str()),
                !roots.is_empty(),
            )
        } else {
            (
                d.projects
                    .iter()
                    .find(|p| Some(p.uuid) == d.selected_task_project_uuid && !p.is_inbox_project)
                    .map_or("Inbox", |p| p.name.as_str()),
                d.projects.iter().any(|p| !p.is_inbox_project),
            )
        };
        log::debug!(target:"minimalist::selector","render selector: available={available} active={} width={} height={}", d.selector_active,project.width,project.height);
        let field = if parent { "Parent" } else { "Project" };
        let hint = if d.selector_active {
            "[active] ←/→ · ↑ text"
        } else {
            "Tab / Shift+Tab · ↓ focus"
        };
        let display = if available {
            format!("{value}   ‹  ›")
        } else {
            format!("{value} only · no other projects")
        };
        f.render_widget(
            common::create_selection_paragraph(display, &format!("{field} · {hint}"), theme),
            project,
        );
    }
    if creating {
        let [earlier, later] = Layout::horizontal([Constraint::Percentage(50); 2]).areas(date);
        d.hits.earlier = earlier;
        d.hits.later = later;
        let due = d.date_offset.map_or_else(
            || "No date".into(),
            |days| {
                (chrono::Local::now().date_naive() + chrono::Duration::days(days))
                    .format(&d.display_config.date_format)
                    .to_string()
            },
        );
        f.render_widget(
            Paragraph::new(format!(" ‹ PgUp  {due}")).style(Style::default().fg(theme.due_date)),
            earlier,
        );
        f.render_widget(
            Paragraph::new("PgDn › ").right_aligned().style(Style::default().fg(theme.info)),
            later,
        );
        let note = match d.origin {
            SidebarSelection::Label(id) => d
                .labels
                .iter()
                .find(|l| l.uuid == id)
                .map(|l| format!(" @{}", l.name))
                .unwrap_or_default(),
            SidebarSelection::Upcoming => " Upcoming · choose due day".into(),
            _ => " Change date with PgUp / PgDn".into(),
        };
        f.render_widget(Paragraph::new(note).style(Style::default().fg(theme.text_muted)), extra);
    }
    (d.hits.save, d.hits.cancel) = buttons(f, buttons_row, "Enter · Save", theme);
}
