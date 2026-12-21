//! Panel focus, hit testing and transient menus. Rectangles always come from the last draw.
use super::*;
use crossterm::event::{KeyCode as Key, KeyModifiers, MouseButton, MouseEvent, MouseEventKind as Mouse};
use ratatui::{
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Clear, Paragraph, Wrap},
};

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Pane {
    Sidebar,
    #[default]
    Tasks,
    Preview,
}
pub(super) fn percent(size: u16, ratio: u16) -> u16 {
    (u32::from(size) * u32::from(ratio) / 100) as u16
}
#[derive(Default)]
pub(super) struct Workspace {
    body: Rect,
    single: bool,
    available: [bool; 3],
    drag: Option<Pane>,
    menu_at: Option<(u16, u16)>,
    focus: Pane,
    sidebar: Rect,
    tasks: Rect,
    preview: Rect,
    footer: Vec<(Rect, char)>,
    pub(super) menu: Option<usize>,
    menu_rows: Vec<Rect>,
    pub(super) detail: bool,
    offset: u16,
    selected: Option<Uuid>,
}
impl Workspace {
    fn cycle(&mut self, back: bool) {
        for _ in 0..3 {
            self.focus = match (self.focus, back) {
                (Pane::Sidebar, false) | (Pane::Preview, true) => Pane::Tasks,
                (Pane::Tasks, false) | (Pane::Sidebar, true) => Pane::Preview,
                _ => Pane::Sidebar,
            };
            let area = match self.focus {
                Pane::Sidebar => self.sidebar,
                Pane::Tasks => self.tasks,
                Pane::Preview => self.preview,
            };
            let visible = if self.single {
                self.available[self.focus as usize]
            } else {
                !area.is_empty()
            };
            if visible {
                break;
            }
        }
    }
    fn scroll(&mut self, up: bool) {
        self.offset = if up {
            self.offset.saturating_sub(1)
        } else {
            self.offset.saturating_add(1)
        };
    }
    fn scroll_page(&mut self, up: bool) {
        let page = self.preview.height.saturating_sub(3).max(1);
        self.offset = if up {
            self.offset.saturating_sub(page)
        } else {
            self.offset.saturating_add(page)
        };
    }
    fn choices(&self) -> &'static [(char, &'static str)] {
        if self.focus == Pane::Sidebar {
            &[('a', "New task"), ('A', "New project"), ('E', "Rename"), ('D', "Delete")]
        } else {
            &[
                ('v', "Details"),
                ('e', "Edit"),
                ('x', "Complete"),
                ('p', "Priority"),
                ('d', "Delete"),
                ('?', "Ask ChatGPT"),
            ]
        }
    }
}
impl AppComponent {
    pub fn selected_task_id(&self) -> Option<Uuid> {
        self.task_list.get_selected_task().map(|t| t.uuid)
    }
    fn resize(&mut self, pane: Pane, delta: i16) {
        let ws = &self.workspace;
        let ui = &mut self.config.ui;
        if pane == Pane::Sidebar {
            ui.sidebar_percent = 0;
            ui.sidebar_width = ws.sidebar.width.saturating_add_signed(delta).clamp(15, 50);
        } else if ui.layout == "master-stack" {
            let height = ws.preview.height.saturating_add_signed(delta);
            ui.stack_percent =
                ((u32::from(height) * 100).div_ceil(u32::from(ws.body.height.max(1))) as u16).clamp(20, 70);
        } else {
            ui.inspector_percent = 0;
            ui.preview_width = ws.preview.width.saturating_add_signed(delta).clamp(20, 100);
        }
    }
    /// Move focus to the geometrically adjacent pane, like a tiling window manager.
    /// Tab / Shift+Tab remain the predictable way to cycle through every visible pane.
    fn focus_direction(&mut self, direction: Key) {
        let backwards = matches!(direction, Key::Left | Key::Up | Key::Char('h' | 'k' | 'H' | 'K'));
        if self.workspace.single {
            self.workspace.cycle(backwards);
            return;
        }

        let stacked = self.config.ui.layout == "master-stack";
        let current = self.workspace.focus;
        let target = match (current, direction) {
            (Pane::Sidebar, Key::Right | Key::Char('l' | 'L')) => Some(Pane::Tasks),
            (Pane::Tasks, Key::Left | Key::Char('h' | 'H')) => Some(Pane::Sidebar),
            (Pane::Tasks, Key::Right | Key::Char('l' | 'L')) if !stacked => Some(Pane::Preview),
            (Pane::Preview, Key::Left | Key::Char('h' | 'H')) if !stacked => Some(Pane::Tasks),
            (Pane::Tasks, Key::Down | Key::Char('j' | 'J')) if stacked => Some(Pane::Preview),
            (Pane::Preview, Key::Up | Key::Char('k' | 'K')) if stacked => Some(Pane::Tasks),
            (Pane::Preview, Key::Left | Key::Char('h' | 'H')) if stacked => Some(Pane::Sidebar),
            _ => None,
        };

        let Some(target) = target else {
            return;
        };
        let visible = match target {
            Pane::Sidebar => !self.workspace.sidebar.is_empty(),
            Pane::Tasks => !self.workspace.tasks.is_empty(),
            Pane::Preview => !self.workspace.preview.is_empty(),
        };
        if visible {
            self.workspace.focus = target;
        }
    }
    fn command(&mut self, code: Key) -> Action {
        match code {
            Key::Char(']' | '[') => {
                self.workspace.cycle(code == Key::Char('['));
                Action::None
            }
            Key::Char('+' | '-') => {
                let delta = if code == Key::Char('+') { 2 } else { -2 };
                let pane = self.workspace.focus;
                self.resize(pane, if pane == Pane::Tasks { -delta } else { delta });
                Action::None
            }
            Key::Char('i') => {
                if self.config.ui.show_tasks {
                    self.config.ui.show_preview = !self.config.ui.show_preview;
                    self.workspace.detail = false;
                }
                Action::None
            }
            Key::Char('z') => {
                self.workspace.detail = false;
                self.config.ui.layout = match self.config.ui.layout.as_str() {
                    "auto" => "columns",
                    "columns" => "master-stack",
                    "master-stack" => "single",
                    _ => "auto",
                }
                .into();
                self.toast = Some(Toast::success(&self.config.ui.layout, &self.config.theme));
                Action::None
            }
            Key::Char('0') => {
                let ui = &mut self.config.ui;
                ui.sidebar_percent = 0;
                ui.inspector_percent = 0;
                ui.stack_percent = 37;
                ui.sidebar_width = 30;
                ui.preview_width = 38;
                ui.layout = "master-stack".into();
                ui.show_preview = true;
                self.sidebar_visible = true;
                self.workspace = Workspace::default();
                Action::None
            }
            Key::Char('S') => {
                self.config.ui.sidebar_visible = self.sidebar_visible;
                let managed = Config::get_xdg_config_dir().is_ok_and(|dir| dir.join("preferences.json").exists());
                let save = if managed {
                    self.config.persist()
                } else {
                    self.config.ui.save_workspace()
                };
                if save.is_ok() {
                    self.center.saved = self.config.ui.clone();
                }
                self.toast = Some(match save {
                    Ok(()) => Toast::success(
                        if managed {
                            "Saved preferences.json"
                        } else {
                            "Saved workspace.toml"
                        },
                        &self.config.theme,
                    ),
                    Err(e) => Toast::error(&e.to_string(), &self.config.theme),
                });
                Action::None
            }
            Key::Char('\t') => {
                self.workspace.cycle(false);
                Action::None
            }
            Key::Char('M') => {
                self.workspace.menu_at = None;
                self.workspace.menu = Some(0);
                Action::None
            }
            Key::Char('u') => self.undo.map_or(Action::None, Action::RestoreTask),
            Key::Char('v') => {
                self.workspace.detail = !self.workspace.detail;
                self.workspace.focus = if self.workspace.detail {
                    Pane::Preview
                } else {
                    Pane::Tasks
                };
                Action::None
            }
            Key::Char('a') => Action::ShowDialog(DialogType::TaskCreation {
                default_project_uuid: match self.state.sidebar_selection {
                    SidebarSelection::Project(id) if self.config.preferences.contextual_project => Some(id),
                    _ => None,
                },
            }),
            _ => {
                let key = KeyEvent::new(code, KeyModifiers::NONE);
                let action = self.task_list.handle_key_events(key);
                if matches!(action, Action::None) {
                    self.handle_global_key(key)
                } else {
                    action
                }
            }
        }
    }
    fn choose(&mut self, index: usize) -> Action {
        let Some(&(code, _)) = self.workspace.choices().get(index) else {
            self.workspace.menu = None;
            return Action::None;
        };
        self.workspace.menu = None;
        if code == '?' {
            self.ask();
            return Action::None;
        }
        self.command(Key::Char(code))
    }
    pub(super) fn key(&mut self, mut key: KeyEvent) -> Action {
        if key.kind == crossterm::event::KeyEventKind::Release {
            return Action::None;
        }
        if let Some(action) = self.center_key(key) {
            return action;
        }
        if self.dialog.is_visible() {
            let trace = self.sync_service.is_debug_mode() && crate::ui::core::event_handler::selector_key(key);
            let result = self.dialog.handle_key_events(key);
            if trace {
                info!(
                    "selector: projects={} selected={:?} parent_index={:?}",
                    self.dialog.projects.len(),
                    self.dialog.selected_task_project_uuid,
                    self.dialog.selected_parent_project_index
                );
            }
            return result;
        }
        if key.kind == crossterm::event::KeyEventKind::Repeat
            && matches!(key.code,Key::Char(c) if c==' '||c==self.config.keybindings.key('x'))
        {
            return Action::None;
        }
        if let Some(i) = self.workspace.menu {
            let n = self.workspace.choices().len();
            match key.code {
                Key::Esc => self.workspace.menu = None,
                Key::Enter => return self.choose(i),
                Key::Down | Key::Char('j') => self.workspace.menu = Some((i + 1) % n),
                Key::Up | Key::Char('k') => self.workspace.menu = Some((i + n - 1) % n),
                Key::Char(c) => {
                    if let Some(index) = self
                        .workspace
                        .choices()
                        .iter()
                        .position(|(k, _)| self.config.keybindings.key(*k) == c)
                    {
                        return self.choose(index);
                    }
                }
                _ => {}
            }
            return Action::None;
        }
        // On the main workspace Enter is the keyboard right-click and
        // opens the focused pane's Actions menu. Esc is the primary-click
        // equivalent: show or hide details for the selected task.
        if key.code == Key::Enter {
            return self.command(Key::Char('M'));
        }
        if key.code == Key::Esc {
            return self.command(Key::Char('v'));
        }
        // Keep the standard desktop context-menu chord as an alternative.
        if key.code == Key::F(10) && key.modifiers.contains(KeyModifiers::SHIFT) {
            return self.command(Key::Char('M'));
        }
        if key.modifiers.contains(KeyModifiers::ALT) {
            let direction = match key.code {
                Key::Left | Key::Char('h' | 'H') => Some(Key::Left),
                Key::Right | Key::Char('l' | 'L') => Some(Key::Right),
                Key::Up | Key::Char('k' | 'K') => Some(Key::Up),
                Key::Down | Key::Char('j' | 'J') => Some(Key::Down),
                _ => None,
            };
            if let Some(direction) = direction {
                self.focus_direction(direction);
                return Action::None;
            }
        }
        if matches!(key.code, Key::Tab | Key::BackTab | Key::Left | Key::Right) {
            self.workspace
                .cycle(matches!(key.code, Key::BackTab | Key::Left) || key.modifiers.contains(KeyModifiers::SHIFT));
            return Action::None;
        }
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == Key::Char('c') {
            return Action::Quit;
        }
        // These are task-list navigation chords, not configurable single-key actions.
        // Dispatch before canonical key remapping so Ctrl+U/Ctrl+D retain their modifiers.
        if self.workspace.focus == Pane::Tasks
            && key.modifiers.contains(KeyModifiers::CONTROL)
            && matches!(key.code, Key::Char('u' | 'd'))
        {
            return self.task_list.handle_key_events(key);
        }
        if !key.modifiers.contains(KeyModifiers::CONTROL) && !key.modifiers.contains(KeyModifiers::ALT) {
            if let Key::Char(c) = key.code {
                let Some(mapped) = self.config.keybindings.resolve(c) else {
                    return Action::None;
                };
                key.code = Key::Char(mapped);
            }
        }
        let direction = match key.code {
            Key::Down | Key::Char('j') => Some(false),
            Key::Up | Key::Char('k') => Some(true),
            _ => None,
        };
        if let Some(up) = direction {
            if self.workspace.focus == Pane::Preview && !key.modifiers.contains(KeyModifiers::SHIFT) {
                self.workspace.scroll(up);
                return Action::None;
            }
            if self.workspace.focus == Pane::Sidebar {
                key.code = Key::Char(if up { 'K' } else { 'J' });
            }
        }
        if self.workspace.focus == Pane::Preview && matches!(key.code, Key::PageUp | Key::PageDown) {
            self.workspace.scroll_page(key.code == Key::PageUp);
            return Action::None;
        }
        if self.workspace.focus == Pane::Sidebar && key.code == Key::Enter {
            self.workspace.focus = Pane::Tasks;
            return Action::None;
        }
        if self.workspace.focus == Pane::Sidebar {
            let action = self.sidebar.handle_key_events(key);
            if !matches!(action, Action::None) {
                return action;
            }
        }
        self.command(key.code)
    }
    pub(super) fn mouse(&mut self, mut mouse: MouseEvent) -> Action {
        if !self.config.ui.mouse_enabled {
            return Action::None;
        }
        if self.config.preferences.reverse_scroll {
            mouse.kind = match mouse.kind {
                Mouse::ScrollDown => Mouse::ScrollUp,
                Mouse::ScrollUp => Mouse::ScrollDown,
                other => other,
            };
        }
        if let Some(action) = self.center_mouse(mouse) {
            return action;
        }
        if !self.config.preferences.right_click && mouse.kind == Mouse::Down(MouseButton::Right) {
            return Action::None;
        }
        if self.dialog.is_visible() {
            return self.dialog.handle_mouse(mouse);
        }
        let point = (mouse.column, mouse.row).into();
        let ws = &mut self.workspace;
        match mouse.kind {
            Mouse::Up(_) => {
                ws.drag = None;
                return Action::None;
            }
            Mouse::Drag(MouseButton::Left) => {
                if let Some(pane) = ws.drag {
                    let delta = if pane == Pane::Sidebar {
                        i32::from(mouse.column) + 1 - i32::from(ws.sidebar.right())
                    } else if self.config.ui.layout == "master-stack" {
                        i32::from(ws.preview.y) - i32::from(mouse.row)
                    } else {
                        i32::from(ws.preview.x) - i32::from(mouse.column)
                    };
                    self.resize(pane, delta.clamp(-100, 100) as i16);
                }
                return Action::None;
            }
            Mouse::Down(MouseButton::Left) if ws.menu.is_none() && !ws.single && ws.body.contains(point) => {
                ws.drag = if !ws.sidebar.is_empty() && mouse.column + 1 == ws.sidebar.right() {
                    Some(Pane::Sidebar)
                } else if !ws.preview.is_empty()
                    && !ws.tasks.is_empty()
                    && ws.preview.contains(point)
                    && if self.config.ui.layout == "master-stack" {
                        mouse.row == ws.preview.y
                    } else {
                        mouse.column == ws.preview.x
                    }
                {
                    Some(Pane::Preview)
                } else {
                    None
                };
            }
            _ => {}
        }

        let right = mouse.kind == Mouse::Down(MouseButton::Right);
        let click = right || mouse.kind == Mouse::Down(MouseButton::Left);
        if self.workspace.menu.is_some() {
            if click {
                if let Some(i) = self.workspace.menu_rows.iter().position(|r| r.contains(point)) {
                    return self.choose(i);
                }
                self.workspace.menu = None;
            } else if matches!(mouse.kind, Mouse::ScrollDown | Mouse::ScrollUp) {
                return self.key(KeyEvent::new(
                    if mouse.kind == Mouse::ScrollUp {
                        Key::Up
                    } else {
                        Key::Down
                    },
                    KeyModifiers::NONE,
                ));
            }
            return Action::None;
        }
        if click {
            if let Some(&(_, c)) = self.workspace.footer.iter().find(|(r, _)| r.contains(point)) {
                if c == '\t' {
                    return self.key(KeyEvent::new(Key::Tab, KeyModifiers::NONE));
                }
                return self.key(KeyEvent::new(
                    Key::Char(self.config.keybindings.key(c)),
                    KeyModifiers::NONE,
                ));
            }
        }
        if right {
            mouse.kind = Mouse::Down(MouseButton::Left);
        }
        let ws = &mut self.workspace;
        if let Some(pane) = ws.drag.filter(|_| click && !right) {
            ws.focus = pane;
            return Action::None;
        }
        let action = if ws.sidebar.contains(point) {
            if click {
                ws.focus = Pane::Sidebar;
            }
            if click && mouse.column + 1 == ws.sidebar.right() {
                return Action::None;
            }
            let action = self.sidebar.handle_mouse(mouse, ws.sidebar);
            if right && matches!(action, Action::None) {
                return Action::None;
            }
            action
        } else if ws.tasks.contains(point) {
            if click {
                ws.focus = Pane::Tasks;
            }
            if right && self.task_list.task_at(mouse, ws.tasks).is_none() {
                return Action::None;
            }
            let selected = self.task_list.handle_mouse(mouse, ws.tasks);
            if right {
                Action::None
            } else {
                selected
            }
        } else if ws.preview.contains(point) {
            if click {
                ws.focus = Pane::Preview;
            } else {
                ws.scroll(mouse.kind == Mouse::ScrollUp);
            }
            Action::None
        } else {
            return Action::None;
        };
        if right {
            ws.menu_at = Some((mouse.column, mouse.row));
            ws.menu = Some(0);
        }
        action
    }
    fn view_name(&self) -> String {
        match self.state.sidebar_selection {
            SidebarSelection::Today => "Today".into(),
            SidebarSelection::Tomorrow => "Tomorrow".into(),
            SidebarSelection::Upcoming => "Upcoming".into(),
            SidebarSelection::Project(id) => self
                .state
                .projects
                .iter()
                .find(|p| p.uuid == id)
                .map(|p| format!("#{}", p.name))
                .unwrap_or_default(),
            SidebarSelection::Label(id) => self
                .state
                .labels
                .iter()
                .find(|l| l.uuid == id)
                .map(|l| format!("@{}", l.name))
                .unwrap_or_default(),
        }
    }
    fn preview_body(&self) -> String {
        let Some(task) = self.task_list.get_selected_task() else {
            return "Select a task to inspect its details".into();
        };
        let cfg = &self.config;
        let date = task
            .due_datetime
            .as_deref()
            .map(|s| crate::utils::datetime::format_datetime(s, Some(&cfg.display)))
            .or_else(|| {
                task.due_date
                    .as_deref()
                    .and_then(|s| crate::utils::datetime::parse_date(s).ok())
                    .map(|d| d.format(&cfg.display.date_format).to_string())
            })
            .unwrap_or_else(|| "No date".into());
        let project = self
            .state
            .projects
            .iter()
            .find(|p| p.uuid == task.project_uuid)
            .map_or("Inbox", |p| p.name.as_str());
        let mut lines = vec![
            task.content.clone(),
            format!("\n#{project}"),
            format!("P{} · {date}", 5 - task.priority),
        ];
        if cfg.ui.preview_labels {
            if let Some(labels) = self.task_list.badges.get(&task.uuid) {
                lines.push(labels.iter().map(|l| format!("@{}", l.name)).collect::<Vec<_>>().join(" "));
            }
        }
        if cfg.ui.preview_description {
            if let Some(desc) = task.description.as_ref().filter(|s| !s.is_empty()) {
                lines.push(format!("\n{desc}"));
            }
        }
        if cfg.ui.preview_subtasks {
            if let Some(children) = self.state.children.get(&task.uuid) {
                lines.push(format!("\nSubtasks ({})", children.len()));
                for name in children {
                    lines.push(format!("  - {name}"));
                }
            }
        }
        lines.join("\n")
    }
    pub(super) fn draw_panels(&mut self, f: &mut Frame, rect: Rect) {
        let ui = &self.config.ui;
        let theme = &self.config.theme;
        let status = rect.height >= 6
            && (!self.task_list.pending.is_empty()
                || ui.show_status_bar
                || self.toast.is_some()
                || self.state.loading
                || self.is_syncing());
        let [body, bar, foot] = Layout::vertical([
            Constraint::Min(1),
            Constraint::Length(status.into()),
            Constraint::Length((ui.show_footer && rect.height >= 8).into()),
        ])
        .areas(rect);
        let body = if self.config.preferences.panel_gaps && body.width >= 64 && body.height >= 14 {
            body.inner(ratatui::layout::Margin {
                vertical: 1,
                horizontal: 1,
            })
        } else {
            body
        };
        let single = body.width < 60 || ui.layout == "single";
        self.workspace.body = body;
        self.workspace.single = single;
        self.workspace.available = [self.sidebar_visible, ui.show_tasks, ui.show_preview];
        if single && !self.workspace.detail && !self.workspace.available[self.workspace.focus as usize] {
            self.workspace.cycle(false);
        }
        let (side, tasks, preview) = if self.workspace.detail {
            (Rect::default(), Rect::default(), body)
        } else if single {
            let mut panes = [Rect::default(); 3];
            panes[self.workspace.focus as usize] = body;
            (panes[0], panes[1], panes[2])
        } else {
            let width = if self.sidebar_visible {
                self.calculate_sidebar_width(body.width)
            } else {
                0
            };
            let [side, main] = Layout::horizontal([Constraint::Length(width), Constraint::Min(0)]).areas(body);
            let stack = ui.layout == "master-stack";

            let size = if stack { main.height } else { main.width };
            let inspector = if !ui.show_tasks {
                size
            } else if !ui.show_preview {
                0
            } else if stack {
                if size >= 14 {
                    percent(size, ui.stack_percent).clamp(6, size - 7)
                } else {
                    0
                }
            } else {
                let requested = if ui.inspector_percent == 0 {
                    ui.preview_width
                } else {
                    percent(body.width, ui.inspector_percent).clamp(20, 100)
                };
                let min = if ui.layout == "auto" { 46 } else { 30 };
                if size >= min + 20 {
                    requested.min(size - min)
                } else {
                    0
                }
            };
            let constraints = [Constraint::Min(0), Constraint::Length(inspector)];
            let [tasks, preview] = if stack {
                Layout::vertical(constraints)
            } else {
                Layout::horizontal(constraints)
            }
            .areas(main);
            (side, tasks, preview)
        };
        self.workspace.sidebar = side;
        self.workspace.tasks = tasks;
        self.workspace.preview = preview;
        if (side.is_empty() && self.workspace.focus == Pane::Sidebar)
            || (preview.is_empty() && self.workspace.focus == Pane::Preview)
        {
            self.workspace.focus = Pane::Tasks;
        }
        if tasks.is_empty() && self.workspace.focus == Pane::Tasks {
            self.workspace.focus = Pane::Preview;
        }
        self.sidebar.focused = self.workspace.focus == Pane::Sidebar;
        self.task_list.focused = self.workspace.focus == Pane::Tasks;
        if !side.is_empty() {
            self.sidebar.render(f, side);
        }
        if !tasks.is_empty() {
            self.task_list.render(f, tasks);
        }
        if !preview.is_empty() {
            let mut text = self.preview_body();
            if self.selected_task_id().is_some() {
                let keys = &self.config.keybindings;
                text.push_str(&format!(
                    "\n\n{} Done · {} Edit · {} Menu",
                    keys.key('x'),
                    keys.key('e'),
                    keys.key('m')
                ));
            }

            let id = self.selected_task_id();
            if self.workspace.selected != id {
                self.workspace.selected = id;
                self.workspace.offset = 0;
            }
            let color = if self.workspace.focus == Pane::Preview {
                theme.accent
            } else {
                theme.border
            };
            let height: usize = text
                .lines()
                .map(|line| {
                    ratatui::text::Line::from(line)
                        .width()
                        .max(1)
                        .div_ceil(preview.width.saturating_sub(2).max(1) as usize)
                })
                .sum();
            let p = Paragraph::new(text)
                .wrap(Wrap { trim: false })
                .block(
                    Block::bordered()
                        .border_type(if self.workspace.focus == Pane::Preview && theme.thick_focus {
                            ratatui::widgets::BorderType::Thick
                        } else {
                            ratatui::widgets::BorderType::Plain
                        })
                        .title("Details")
                        .title_style(theme.pane_title(self.workspace.focus == Pane::Preview))
                        .style(Style::default().bg(theme.pane_surface(self.workspace.focus == Pane::Preview)))
                        .border_style(Style::default().fg(color)),
                )
                .style(Style::default().fg(theme.text));
            let limit = height.saturating_sub(preview.height.saturating_sub(2) as usize);
            self.workspace.offset = self.workspace.offset.min(limit as u16);
            f.render_widget(p.scroll((self.workspace.offset, 0)), preview);
        }
        if status {
            let (label, color) = if !self.task_list.pending.is_empty() {
                ("Saving…", theme.info)
            } else if self.is_syncing() {
                ("Syncing", theme.warning)
            } else if self.state.loading {
                ("Loading", theme.warning)
            } else if let Some(notice) = &self.toast {
                (notice.text.as_str(), notice.color)
            } else if self.sync_service.is_debug_mode() {
                ("Offline · R reload", theme.warning)
            } else if self.connection_failed {
                ("Sync failed · cache", theme.danger)
            } else {
                ("Todoist", theme.info)
            };
            f.render_widget(
                {
                    let (position, total) = self.task_list.selection_stats();
                    let progress =
                        position.map_or_else(|| format!("{total} tasks"), |current| format!("{current}/{total}"));
                    Paragraph::new(format!(" {label}  |  {}  ·  {progress}", self.view_name()))
                }
                .style(Style::default().fg(color).bg(theme.selection_bg)),
                bar,
            );
        }
        self.draw_footer(f, foot);
        let theme = &self.config.theme;
        if let Some(index) = self.workspace.menu {
            let choices = self.workspace.choices();
            let mut popup = crate::ui::layout::LayoutManager::centered_rect_lines(50, choices.len() as u16 + 2, body);
            if let Some((x, y)) = self.workspace.menu_at {
                popup.width = body.width.min(30);
                popup.x = x.min(body.right().saturating_sub(popup.width));
                popup.y = y.min(body.bottom().saturating_sub(popup.height));
            }
            let block = Block::bordered().title("Actions").style(Style::default().fg(theme.info));
            let inner = block.inner(popup);
            f.render_widget(Clear, popup);
            f.render_widget(block, popup);
            self.workspace.menu_rows.clear();
            for (i, &(key, name)) in choices.iter().take(inner.height as usize).enumerate() {
                let row = Rect::new(inner.x, inner.y + i as u16, inner.width, 1);
                self.workspace.menu_rows.push(row);
                let style = if i == index {
                    Style::default().bg(theme.selection_bg).fg(theme.accent)
                } else {
                    Style::default().fg(theme.text)
                };
                f.render_widget(
                    Paragraph::new(format!(" {}  {name}", self.config.keybindings.key(key))).style(style),
                    row,
                );
            }
        }
    }
    fn draw_footer(&mut self, f: &mut Frame, row: Rect) {
        self.workspace.footer.clear();
        if row.is_empty() {
            return;
        }

        let hint = match &self.dialog.dialog_type {
            Some(DialogType::TaskCreation { .. }) => "Tab project   PgUp/PgDn date   Enter save   Esc cancel",
            Some(DialogType::TaskEdit { .. } | DialogType::ProjectCreation) => "Tab selector   Enter save   Esc cancel",
            Some(DialogType::TaskSearch) => "Type to search   ↑↓ Enter or click result   Esc close",
            Some(DialogType::Help | DialogType::Info(_) | DialogType::Logs | DialogType::Error(_)) => {
                "j/k scroll   Esc close"
            }
            Some(_) => "Enter confirm   Esc cancel",
            None if self.workspace.menu.is_some() => "j/k choose   Enter apply   Esc back",
            None => "",
        };
        if !hint.is_empty() {
            f.render_widget(
                Paragraph::new(hint).style(Style::default().fg(self.config.theme.text_muted)),
                row,
            );
            return;
        }

        let has_task = self.task_list.get_selected_task().is_some();
        let entries: Vec<(char, &str)> = match self.workspace.focus {
            Pane::Sidebar => vec![
                ('J', "Next"),
                ('K', "Previous"),
                ('a', "Add task"),
                ('A', "Project"),
                ('E', "Rename"),
                ('D', "Delete"),
                ('M', "Actions"),
                ('b', "Hide"),
                ('/', "Find"),
                ('?', "Help"),
            ],
            Pane::Tasks => {
                let mut actions = vec![('a', "New")];
                if has_task {
                    actions.extend([
                        ('x', "Done"),
                        ('e', "Edit"),
                        ('d', "Delete"),
                        ('p', "Priority"),
                        ('M', "Actions"),
                    ]);
                }
                if self.undo.is_some() {
                    actions.push(('u', "Undo"));
                }
                actions.extend([('/', "Find"), ('?', "Help"), ('q', "Quit")]);
                actions
            }
            Pane::Preview => {
                let mut actions = Vec::new();
                if has_task {
                    actions.extend([('x', "Done"), ('e', "Edit"), ('d', "Delete"), ('p', "Priority")]);
                }
                actions.extend([('v', "List"), ('m', "Actions"), ('/', "Find"), ('?', "Help"), ('q', "Quit")]);
                actions
            }
        };

        let theme = &self.config.theme;
        let mut x = row.x;
        let tab_width = 10u16;
        for (key, name) in entries {
            let shortcut = self.config.keybindings.key(key).to_string();
            let key_width = shortcut.chars().count() as u16 + 2;
            let label_width = name.chars().count() as u16 + 3;
            let width = key_width + label_width;
            if x.saturating_add(width) > row.right().saturating_sub(tab_width) {
                break;
            }
            let hit = Rect::new(x, row.y, width, 1);
            self.workspace.footer.push((hit, key));
            f.render_widget(
                Paragraph::new(Line::from(vec![
                    Span::styled(
                        format!(" {shortcut} "),
                        Style::default().fg(theme.text).bg(theme.accent).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(format!(" {name}  "), Style::default().fg(theme.text_muted)),
                ])),
                hit,
            );
            x += width;
        }

        if x.saturating_add(tab_width) <= row.right() {
            let target = Rect::new(x, row.y, tab_width, 1);
            self.workspace.footer.push((target, '\t'));
            f.render_widget(
                Paragraph::new("Tab panels").style(Style::default().fg(theme.accent)),
                target,
            );
            x += tab_width;
        }

        let navigation = "j/k move · Enter actions · Esc details · Home/End jump";
        let navigation_width = navigation.chars().count() as u16;
        if x.saturating_add(navigation_width) <= row.right() {
            let target = Rect::new(x, row.y, navigation_width, 1);
            f.render_widget(
                Paragraph::new(navigation).style(Style::default().fg(theme.text_muted)),
                target,
            );
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::sync::tasks::tests::{populated_service, teardown};
    use crossterm::event::KeyEvent;

    #[tokio::test]
    async fn enter_opens_actions_and_escape_toggles_task_details() {
        let (path, db, service) = populated_service().await;
        let mut app = AppComponent::new(service, crate::config::Config::default(), vec![]);

        assert_eq!(
            app.key(KeyEvent::new(Key::Enter, KeyModifiers::NONE)),
            Action::None
        );
        assert_eq!(app.workspace.menu, Some(0));

        app.key(KeyEvent::new(Key::Esc, KeyModifiers::NONE));
        assert_eq!(app.workspace.menu, None);
        assert!(!app.workspace.detail);

        app.key(KeyEvent::new(Key::Esc, KeyModifiers::NONE));
        assert!(app.workspace.detail);

        app.key(KeyEvent::new(Key::Esc, KeyModifiers::NONE));
        assert!(!app.workspace.detail);

        drop(app);
        teardown(path, db).await;
    }
}
