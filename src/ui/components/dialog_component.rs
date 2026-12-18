//! Modal dialog component for various user interactions.
//!
//! This component provides a flexible modal dialog system that handles different
//! types of user interactions including task creation/editing, project management,
//! label management, and system functions like search and debugging.

use crate::config::DisplayConfig;
use crate::entities::{label, project, task};
use crate::sync::SyncService;
use crate::theme::Theme;
use crate::ui::components::task_list_item_component::{ListItem as TaskListItem, TaskItem};
use crate::ui::core::SidebarSelection;
use crate::ui::core::{
    actions::{Action, DialogType},
    Component,
};
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::{layout::Rect, widgets::ScrollbarState, Frame};
use uuid::Uuid;

use crate::ui::components::dialogs::{scroll_behavior, system_dialogs, task_dialogs};

/// Modal dialog component that handles various user interactions.
///
/// This component serves as a container for different types of dialogs:
///
/// # Dialog Types
/// - **Task dialogs** - Create, edit, and manage tasks
/// - **Project dialogs** - Create and manage projects
/// - **Label dialogs** - Create and manage labels
/// - **System dialogs** - Search, logs, help, and confirmation dialogs
///
/// # Features
/// - Input handling with cursor management
/// - Scrolling support for long content
/// - Project/label selection interfaces
/// - Search functionality with live results
/// - Integration with sync service for immediate updates
/// - Configurable display options
///
/// The component delegates specific dialog rendering and logic to specialized
/// dialog modules while providing common infrastructure like input handling
/// and state management.
pub struct DialogComponent {
    pub(crate) hits: task_dialogs::Hits,
    pub context: SidebarSelection,
    pub origin: SidebarSelection,
    pub date_offset: Option<i64>,
    pub selector_active: bool,
    pub dialog_type: Option<DialogType>,
    pub input_buffer: String,
    pub cursor_position: usize,
    pub projects: Vec<project::Model>,
    pub labels: Vec<label::Model>,
    pub badges: std::sync::Arc<std::collections::HashMap<Uuid, Vec<label::Model>>>,
    pub tasks: Vec<task::Model>,
    pub selected_project_index: usize,
    pub selected_parent_project_index: Option<usize>, // For project creation parent selection
    pub selected_task_project_uuid: Option<Uuid>,     // Selected project in the task dialog (None = Inbox)
    pub task_project_explicitly_selected: bool,       // Track if user explicitly selected a project via Tab
    // Scrolling support for long content dialogs
    pub scroll_offset: usize,
    pub scrollbar_state: ScrollbarState,
    // Task search state
    pub search_results: Vec<task::Model>,
    search_index: Option<usize>,
    pub sync_service: Option<SyncService>,
    pub display_config: DisplayConfig,
    pub theme: Theme,
    pub keys: crate::config::Keybindings,
}

impl Default for DialogComponent {
    fn default() -> Self {
        Self::new()
    }
}

impl DialogComponent {
    pub fn new() -> Self {
        Self {
            hits: Default::default(),
            context: SidebarSelection::Today,
            origin: SidebarSelection::Today,
            date_offset: None,
            selector_active: false,
            dialog_type: None,
            input_buffer: String::new(),
            cursor_position: 0,
            projects: Vec::new(),
            labels: Vec::new(),
            badges: Default::default(),
            tasks: Vec::new(),
            selected_project_index: 0,
            selected_parent_project_index: None,
            selected_task_project_uuid: None, // No project selected initially (Inbox)
            task_project_explicitly_selected: false, // User hasn't used Tab yet
            scroll_offset: 0,
            scrollbar_state: ScrollbarState::new(0),
            search_results: Vec::new(),
            search_index: None,
            sync_service: None,
            display_config: DisplayConfig::default(),
            theme: Theme::default(),
            keys: Default::default(),
        }
    }

    pub fn update_display_config(&mut self, display_config: DisplayConfig) {
        self.display_config = display_config;
    }

    pub fn update_theme(&mut self, theme: Theme) {
        self.theme = theme;
    }

    pub fn update_data_with_tasks(
        &mut self,
        projects: Vec<project::Model>,
        labels: Vec<label::Model>,
        tasks: Vec<task::Model>,
    ) {
        self.projects = projects;
        self.labels = labels;
        self.tasks = tasks;
    }

    pub fn set_sync_service(&mut self, sync_service: SyncService) {
        self.sync_service = Some(sync_service);
    }

    /// Get root projects (projects without a parent) for parent selection
    pub fn get_root_projects(&self) -> Vec<&project::Model> {
        self.projects
            .iter()
            .filter(|project| project.parent_uuid.is_none() && !project.is_inbox_project)
            .collect()
    }

    /// Get all non-inbox projects for task creation (excludes inbox project)
    pub fn get_task_projects(&self) -> Vec<&project::Model> {
        self.projects.iter().filter(|project| !project.is_inbox_project).collect()
    }

    /// Trigger a database search based on current input
    fn trigger_search(&mut self) -> Action {
        // Trigger background database search
        self.search_index = None;
        self.search_results.clear();
        self.scroll_offset = 0;
        Action::SearchTasks(self.input_buffer.clone())
    }

    /// Update search results from database query results
    pub fn update_search_results(&mut self, query: &str, results: Vec<task::Model>) {
        // Only update if this is for the current query (avoid race conditions)
        if query == self.input_buffer {
            self.scroll_offset = 0;
            self.search_index = None;
            self.search_results = results;
        }
    }

    pub fn is_visible(&self) -> bool {
        self.dialog_type.is_some()
    }

    fn handle_submit(&mut self) -> Action {
        match &self.dialog_type {
            Some(DialogType::TaskCreation { default_project_uuid }) => {
                if !self.input_buffer.trim().is_empty() {
                    // Determine the project UUID based on whether user explicitly selected via Tab
                    let project_uuid = if self.task_project_explicitly_selected {
                        // User pressed Tab - use their selection (could be None for Inbox or Some(uuid) for a project)
                        self.selected_task_project_uuid
                    } else {
                        // User didn't press Tab - use default project
                        *default_project_uuid
                    };

                    // Debug logging
                    if let Some(ref pid) = project_uuid {
                        let proj_name = self
                            .projects
                            .iter()
                            .find(|p| &p.uuid == pid)
                            .map(|p| p.name.as_str())
                            .unwrap_or("unknown");
                        log::info!("Creating task in project: {} ({})", proj_name, pid);
                    } else {
                        log::info!("Creating task in inbox (no project)");
                    }

                    let action = Action::CreateTask {
                        origin: self.origin,
                        due: self.date_offset.map(crate::utils::datetime::format_date_with_offset),
                        content: self.input_buffer.clone(),
                        project_uuid,
                    };
                    self.clear_dialog();
                    action
                } else {
                    Action::None
                }
            }
            Some(DialogType::TaskEdit {
                task_uuid,
                project_uuid,
                ..
            }) => {
                if !self.input_buffer.trim().is_empty() {
                    // Only move when Tab landed on a project other than the task's own
                    let move_to_project = self.selected_task_project_uuid.filter(|uuid| uuid != project_uuid);
                    let action = Action::EditTask {
                        task_uuid: *task_uuid,
                        content: self.input_buffer.clone(),
                        move_to_project,
                    };
                    self.clear_dialog();
                    action
                } else {
                    Action::None
                }
            }
            Some(DialogType::ProjectCreation) => {
                if !self.input_buffer.trim().is_empty() {
                    let parent_uuid = if let Some(parent_index) = self.selected_parent_project_index {
                        let root_projects = self.get_root_projects();
                        if parent_index < root_projects.len() {
                            Some(root_projects[parent_index].uuid)
                        } else {
                            None
                        }
                    } else {
                        None
                    };

                    let action = Action::CreateProject {
                        name: self.input_buffer.clone(),
                        parent_uuid,
                    };
                    self.clear_dialog();
                    action
                } else {
                    Action::None
                }
            }
            Some(DialogType::ProjectEdit { project_uuid, .. }) => {
                if !self.input_buffer.trim().is_empty() {
                    let action = Action::EditProject {
                        project_uuid: *project_uuid,
                        name: self.input_buffer.clone(),
                    };
                    self.clear_dialog();
                    action
                } else {
                    Action::None
                }
            }
            Some(DialogType::LabelCreation) => {
                if !self.input_buffer.trim().is_empty() {
                    let action = Action::CreateLabel {
                        name: self.input_buffer.clone(),
                    };
                    self.clear_dialog();
                    action
                } else {
                    Action::None
                }
            }
            Some(DialogType::LabelEdit { label_uuid, .. }) => {
                if !self.input_buffer.trim().is_empty() {
                    let action = Action::EditLabel {
                        label_uuid: *label_uuid,
                        name: self.input_buffer.clone(),
                    };
                    self.clear_dialog();
                    action
                } else {
                    Action::None
                }
            }
            Some(DialogType::DeleteConfirmation { item_type, item_uuid }) => match item_type.as_str() {
                "task" => {
                    let action = Action::DeleteTask(*item_uuid);
                    self.clear_dialog();
                    action
                }
                "project" => {
                    let action = Action::DeleteProject(*item_uuid);
                    self.clear_dialog();
                    action
                }
                "label" => {
                    let action = Action::DeleteLabel(*item_uuid);
                    self.clear_dialog();
                    action
                }
                _ => Action::None,
            },
            _ => Action::None,
        }
    }

    fn clear_dialog(&mut self) {
        self.dialog_type = None;
        self.input_buffer.clear();
        self.cursor_position = 0;
        self.selected_project_index = 0;
        self.selected_parent_project_index = None;
        self.selected_task_project_uuid = None; // Reset to Inbox for task creation
        self.task_project_explicitly_selected = false; // Reset selection flag
        self.scroll_offset = 0;
        self.scrollbar_state = ScrollbarState::new(0);
        self.search_results.clear();
        self.search_index = None;
    }

    fn scroll_up(&mut self) {
        scroll_behavior::scroll_up(&mut self.scroll_offset, &mut self.scrollbar_state);
    }

    fn scroll_down(&mut self) {
        scroll_behavior::scroll_down(&mut self.scroll_offset, &mut self.scrollbar_state);
    }

    fn page_up(&mut self) {
        scroll_behavior::page_up(&mut self.scroll_offset, &mut self.scrollbar_state);
    }

    fn page_down(&mut self) {
        scroll_behavior::page_down(&mut self.scroll_offset, &mut self.scrollbar_state);
    }

    fn scroll_to_top(&mut self) {
        scroll_behavior::scroll_to_top(&mut self.scroll_offset, &mut self.scrollbar_state);
    }

    fn scroll_to_bottom(&mut self) {
        scroll_behavior::scroll_to_bottom(&mut self.scroll_offset, &mut self.scrollbar_state);
    }

    fn render_info_dialog(&mut self, f: &mut Frame, area: Rect, message: &str) {
        system_dialogs::render_info_dialog(
            f,
            area,
            message,
            self.scroll_offset,
            &mut self.scrollbar_state,
            &self.theme,
        );
    }

    fn render_error_dialog(&mut self, f: &mut Frame, area: Rect, message: &str) {
        system_dialogs::render_error_dialog(
            f,
            area,
            message,
            self.scroll_offset,
            &mut self.scrollbar_state,
            &self.theme,
        );
    }

    fn render_help_dialog(&mut self, f: &mut Frame, area: Rect) {
        system_dialogs::render_help_dialog(
            f,
            area,
            self.scroll_offset,
            &mut self.scrollbar_state,
            &self.theme,
            &self.keys,
        );
    }

    fn render_task_search_dialog(&mut self, f: &mut Frame, area: Rect) {
        use ratatui::{
            layout::{Constraint, Layout, Margin},
            style::Style,
            widgets::{Block, Borders, Clear, List, ListItem, Paragraph},
        };

        // Create a centered popup area
        let popup_area = {
            let popup_layout =
                Layout::vertical([Constraint::Percentage(10), Constraint::Min(20), Constraint::Percentage(10)])
                    .split(area);

            Layout::horizontal([Constraint::Percentage(10), Constraint::Min(60), Constraint::Percentage(10)])
                .split(popup_layout[1])[1]
        };

        // Clear the area
        f.render_widget(Clear, popup_area);

        // Split into input area and results area
        let content_area = popup_area.inner(Margin {
            horizontal: 1,
            vertical: 1,
        });

        let layout = Layout::vertical([
            Constraint::Length(3), // Input area
            Constraint::Min(0),    // Results area
        ])
        .split(content_area);

        self.hits.input = layout[0];
        self.hits.results = layout[1].inner(Margin {
            horizontal: 1,
            vertical: 1,
        });
        self.hits.cancel = Rect::new(popup_area.right().saturating_sub(5), popup_area.y, 4, 1);
        // Render the main block
        let main_block = Block::default()
            .title(" Search Tasks ")
            .borders(Borders::ALL)
            .style(Style::default().fg(self.theme.border_dim));
        f.render_widget(main_block, popup_area);
        f.render_widget(Paragraph::new("[x]"), self.hits.cancel);

        // Render input field
        let input_paragraph = Paragraph::new(self.input_buffer.as_str()).block(
            Block::default()
                .borders(Borders::ALL)
                .title("Query")
                .style(Style::default().fg(self.theme.border_dim)),
        );
        crate::ui::components::dialogs::common::draw_input(
            f,
            layout[0],
            input_paragraph,
            &self.input_buffer,
            self.cursor_position,
        );
        // Render search results
        let results_text = if self.search_results.is_empty() {
            if self.input_buffer.is_empty() {
                "Start typing to search tasks…".to_string()
            } else {
                "No tasks found.".to_string()
            }
        } else {
            format!(
                "{} task{} found",
                self.search_results.len(),
                if self.search_results.len() == 1 { "" } else { "s" }
            )
        };

        let results_list: Vec<ListItem> = self
            .search_results
            .iter()
            .skip(self.scroll_offset)
            .take(self.hits.results.height as usize)
            .enumerate()
            .map(|(index, task)| {
                // Resolve the task's project name once, at build time
                let project_name = self
                    .projects
                    .iter()
                    .find(|p| p.uuid == task.project_uuid)
                    .map(|p| p.name.clone());

                // Create TaskItem with the same formatting as main task list
                let badges = self.badges.get(&task.uuid).cloned().unwrap_or_else(Vec::new);
                let task_item = TaskItem::new(
                    task.clone(),
                    0, // depth: 0 for search results (no indentation)
                    0, // child_count: 0 for search results
                    project_name,
                    badges,
                );

                // Use the same render method as main task list
                let selected = self.search_index == Some(index + self.scroll_offset);
                let row = TaskListItem::render(&task_item, selected, &self.display_config, &self.theme);
                if selected {
                    row.style(Style::default().bg(self.theme.selection_bg))
                } else {
                    row
                }
            })
            .collect();

        let results_block = Block::default()
            .borders(Borders::ALL)
            .title(results_text)
            .style(Style::default().fg(self.theme.border_dim));

        let results_list_widget = List::new(results_list).block(results_block);
        f.render_widget(results_list_widget, layout[1]);
    }

    fn render_logs_dialog(&mut self, f: &mut Frame, area: Rect) {
        system_dialogs::render_logs_dialog(f, area, self.scroll_offset, &mut self.scrollbar_state, &self.theme);
    }
}

/// Advance a cursor over `len` items, through a virtual "none" slot after the last one.
fn cycle(current: Option<usize>, len: usize, reverse: bool) -> Option<usize> {
    if reverse {
        return current.unwrap_or(len).checked_sub(1);
    }
    let next = current.map_or(0, |index| (index + 1) % (len + 1));
    (next < len).then_some(next)
}

impl DialogComponent {
    /// Byte offset of the cursor, which counts characters, in `input_buffer`.
    fn cursor_byte_pos(&self) -> usize {
        self.input_buffer.chars().take(self.cursor_position).map(char::len_utf8).sum()
    }

    /// The scroll keys shared by the info, error, help and logs dialogs. Returns whether the
    /// key was one of them.
    fn handle_scroll_key(&mut self, key: KeyCode) -> bool {
        match key {
            KeyCode::Up | KeyCode::Char('k') => self.scroll_up(),
            KeyCode::Down | KeyCode::Char('j') => self.scroll_down(),
            KeyCode::PageUp => self.page_up(),
            KeyCode::PageDown => self.page_down(),
            KeyCode::Home => self.scroll_to_top(),
            KeyCode::End => self.scroll_to_bottom(),
            _ => return false,
        }
        true
    }

    /// The text-editing keys shared by every input dialog. Returns whether the text changed,
    /// which is what tells the search dialog to run a new query.
    fn handle_input_key(&mut self, key: KeyCode) -> bool {
        match key {
            KeyCode::Char(c) => {
                let at = self.cursor_byte_pos();
                self.input_buffer.insert(at, c);
                self.cursor_position += 1;
                return true;
            }
            KeyCode::Backspace if self.cursor_position > 0 => {
                let at = self.cursor_byte_pos();
                let previous = self
                    .input_buffer
                    .chars()
                    .nth(self.cursor_position - 1)
                    .map_or(1, char::len_utf8);
                self.input_buffer.remove(at - previous);
                self.cursor_position -= 1;
                return true;
            }
            KeyCode::Delete if self.cursor_position < self.input_buffer.chars().count() => {
                let at = self.cursor_byte_pos();
                self.input_buffer.remove(at);
                return true;
            }
            KeyCode::Home => self.cursor_position = 0,
            KeyCode::End => self.cursor_position = self.input_buffer.chars().count(),
            KeyCode::Left if self.cursor_position > 0 => self.cursor_position -= 1,
            KeyCode::Right if self.cursor_position < self.input_buffer.chars().count() => self.cursor_position += 1,
            _ => {}
        }
        false
    }

    /// `Tab` cycles the project selector of whichever dialog is open.
    fn cycle_project_selection(&mut self, reverse: bool) {
        match self.dialog_type {
            // Editing: every project is a valid destination, inbox included, and the task
            // always sits in one of them.
            Some(DialogType::TaskEdit { .. }) if !self.projects.is_empty() => {
                let current = self
                    .selected_task_project_uuid
                    .and_then(|uuid| self.projects.iter().position(|project| project.uuid == uuid));
                let len = self.projects.len();
                let next = if reverse {
                    (current.unwrap_or(0) + len - 1) % len
                } else {
                    current.map_or(0, |index| (index + 1) % len)
                };
                self.selected_task_project_uuid = Some(self.projects[next].uuid);
            }
            // Creating: the inbox is the "none" slot at the end of the cycle.
            Some(DialogType::TaskCreation { .. }) => {
                let uuids: Vec<Uuid> = self.get_task_projects().iter().map(|project| project.uuid).collect();
                self.task_project_explicitly_selected = true;
                let current = self
                    .selected_task_project_uuid
                    .and_then(|uuid| uuids.iter().position(|candidate| *candidate == uuid));
                self.selected_task_project_uuid = cycle(current, uuids.len(), reverse).map(|next| uuids[next]);
            }
            Some(DialogType::ProjectCreation) => {
                self.selected_parent_project_index = cycle(
                    self.selected_parent_project_index,
                    self.get_root_projects().len(),
                    reverse,
                );
            }
            _ => {}
        }
    }
}

impl Component for DialogComponent {
    fn handle_key_events(&mut self, key: KeyEvent) -> Action {
        use crossterm::event::{KeyEventKind, KeyModifiers};
        if key.kind == KeyEventKind::Release {
            return Action::None;
        }
        if crate::ui::core::event_handler::selector_key(key) {
            self.selector_active = self.has_selector();
            self.cycle_project_selection(key.code == KeyCode::BackTab || key.modifiers.contains(KeyModifiers::SHIFT));
            return Action::None;
        }

        if self.has_selector() {
            match key.code {
                KeyCode::Down => {
                    self.selector_active = true;
                    return Action::None;
                }
                KeyCode::Up => {
                    self.selector_active = false;
                    return Action::None;
                }
                KeyCode::Left | KeyCode::Right if self.selector_active => {
                    self.cycle_project_selection(key.code == KeyCode::Left);
                    return Action::None;
                }
                KeyCode::PageUp | KeyCode::PageDown
                    if matches!(self.dialog_type, Some(DialogType::TaskCreation { .. })) =>
                {
                    self.shift_date(key.code == KeyCode::PageUp);
                    return Action::None;
                }
                KeyCode::Char(_) | KeyCode::Backspace | KeyCode::Delete => self.selector_active = false,
                _ => {}
            }
        }
        match &self.dialog_type {
            None => Action::None,
            // Scrollable dialogs. Any key that does not scroll dismisses the info and error
            // ones; help and logs keep their own dismiss keys and ignore the rest.
            Some(DialogType::Info(_) | DialogType::Error(_)) => {
                if self.handle_scroll_key(key.code) {
                    Action::None
                } else {
                    Action::HideDialog
                }
            }
            Some(DialogType::Help) => match key.code {
                KeyCode::Esc | KeyCode::Char('?') | KeyCode::Char('h') => Action::HideDialog,
                code => {
                    self.handle_scroll_key(code);
                    Action::None
                }
            },
            Some(DialogType::Logs) => match key.code {
                KeyCode::Esc | KeyCode::Char('G') | KeyCode::Char('q') => Action::HideDialog,
                code => {
                    self.handle_scroll_key(code);
                    Action::None
                }
            },
            Some(DialogType::DeleteConfirmation { .. }) => match key.code {
                KeyCode::Esc => Action::HideDialog,
                KeyCode::Enter => self.handle_submit(),
                _ => Action::None,
            },
            // The search dialog edits text like the input dialogs, but every change runs a
            // new query instead of waiting for Enter.
            Some(DialogType::TaskSearch) => match key.code {
                KeyCode::Up | KeyCode::Down if !self.search_results.is_empty() => {
                    let length = self.search_results.len();
                    let index = if key.code == KeyCode::Down {
                        self.search_index.map_or(0, |i| (i + 1) % length)
                    } else {
                        (self.search_index.unwrap_or(0) + length - 1) % length
                    };
                    self.search_index = Some(index);
                    self.scroll_offset = self
                        .scroll_offset
                        .min(index)
                        .max((index + 1).saturating_sub(self.hits.results.height.max(1) as usize));
                    Action::None
                }
                KeyCode::Enter => {
                    if let Some(row) = self.search_index.and_then(|i| self.search_results.get(i)) {
                        let action = Action::Reveal(row.uuid, row.project_uuid);
                        self.clear_dialog();
                        action
                    } else {
                        Action::HideDialog
                    }
                }
                KeyCode::Esc => Action::HideDialog,
                code if self.handle_input_key(code) => self.trigger_search(),
                _ => Action::None,
            },
            // Input dialogs: task, project and label creation and editing.
            _ => match key.code {
                KeyCode::Esc => Action::HideDialog,
                KeyCode::Enter => self.handle_submit(),
                code => {
                    self.handle_input_key(code);
                    Action::None
                }
            },
        }
    }

    fn update(&mut self, action: Action) -> Action {
        match action {
            Action::ShowDialog(dialog_type) => {
                self.clear_dialog();
                self.selector_active = false;
                self.origin = self.context;
                self.date_offset = match self.origin {
                    SidebarSelection::Today => Some(0),
                    SidebarSelection::Tomorrow | SidebarSelection::Upcoming => Some(1),
                    _ => None,
                };
                // Check if this is a task creation dialog before moving the value
                let is_task_creation = matches!(dialog_type, DialogType::TaskCreation { .. });

                // Pre-populate input for edit dialogs
                match &dialog_type {
                    DialogType::TaskEdit {
                        content, project_uuid, ..
                    } => {
                        self.input_buffer = content.clone();
                        self.cursor_position = content.chars().count();
                        self.selected_task_project_uuid = Some(*project_uuid);
                    }
                    DialogType::ProjectEdit { name, .. } => {
                        self.input_buffer = name.clone();
                        self.cursor_position = name.chars().count();
                    }
                    DialogType::LabelEdit { name, .. } => {
                        self.input_buffer = name.clone();
                        self.cursor_position = name.chars().count();
                    }
                    DialogType::TaskCreation { default_project_uuid } => {
                        self.input_buffer.clear();
                        self.cursor_position = 0;
                        // Preselect the default project when one is provided
                        if let Some(project_uuid) = default_project_uuid {
                            let task_projects = self.get_task_projects();
                            if task_projects.iter().any(|p| &p.uuid == project_uuid) {
                                self.selected_task_project_uuid = Some(*project_uuid);
                                let proj_name = self
                                    .projects
                                    .iter()
                                    .find(|p| &p.uuid == project_uuid)
                                    .map(|p| p.name.as_str())
                                    .unwrap_or("unknown");
                                log::info!("Dialog opened with default project: {} ({})", proj_name, project_uuid);
                            }
                        } else {
                            log::info!("Dialog opened with no default project (inbox)");
                        }
                    }
                    DialogType::TaskSearch => {
                        self.input_buffer.clear();
                        self.cursor_position = 0;
                        self.search_results.clear();
                        self.search_index = None;
                    }
                    _ => {
                        self.input_buffer.clear();
                        self.cursor_position = 0;
                    }
                }
                self.dialog_type = Some(dialog_type.clone());
                // Only reset project index for non-task-creation dialogs
                if !is_task_creation {
                    self.selected_project_index = 0;
                }

                // Trigger initial search for TaskSearch dialog
                if matches!(dialog_type, DialogType::TaskSearch) {
                    return self.trigger_search();
                }

                Action::None
            }
            Action::HideDialog => {
                self.clear_dialog();
                Action::None
            }
            _ => action,
        }
    }

    fn render(&mut self, f: &mut Frame, rect: Rect) {
        self.hits = Default::default();
        if let Some(dialog_type) = self.dialog_type.clone() {
            match dialog_type {
                DialogType::TaskCreation { .. }
                | DialogType::TaskEdit { .. }
                | DialogType::ProjectCreation
                | DialogType::ProjectEdit { .. }
                | DialogType::LabelCreation
                | DialogType::LabelEdit { .. } => task_dialogs::render_form(self, f, rect),
                DialogType::DeleteConfirmation { item_type, .. } => {
                    (self.hits.save, self.hits.cancel) =
                        system_dialogs::render_delete_confirmation_dialog(f, rect, &item_type, &self.theme);
                }
                DialogType::Info(message) => {
                    self.render_info_dialog(f, rect, &message);
                }
                DialogType::Error(message) => {
                    self.render_error_dialog(f, rect, &message);
                }
                DialogType::Help => {
                    self.render_help_dialog(f, rect);
                }
                DialogType::Logs => {
                    self.render_logs_dialog(f, rect);
                }
                DialogType::TaskSearch => {
                    self.render_task_search_dialog(f, rect);
                }
            }
        }
    }
}

impl DialogComponent {
    fn has_selector(&self) -> bool {
        matches!(
            self.dialog_type,
            Some(DialogType::ProjectCreation | DialogType::TaskCreation { .. } | DialogType::TaskEdit { .. })
        )
    }
    fn shift_date(&mut self, earlier: bool) {
        let min = if matches!(self.origin, SidebarSelection::Project(_) | SidebarSelection::Label(_)) {
            -1
        } else {
            0
        };
        let next = (self.date_offset.unwrap_or(-1) + if earlier { -1 } else { 1 }).clamp(min, 89);
        self.date_offset = (next >= 0).then_some(next);
    }
    pub fn handle_mouse(&mut self, event: crossterm::event::MouseEvent) -> Action {
        use crossterm::event::{MouseButton, MouseEventKind as Mouse};
        let hit = |r: Rect| r.contains((event.column, event.row).into());
        let up = event.kind == Mouse::ScrollUp;
        let wheel = up || event.kind == Mouse::ScrollDown;
        if !wheel && event.kind != Mouse::Down(MouseButton::Left) {
            return Action::None;
        }
        if hit(self.hits.selector) {
            self.selector_active = true;
            self.cycle_project_selection(up);
        } else if hit(self.hits.earlier) || hit(self.hits.later) {
            self.shift_date(if wheel { up } else { hit(self.hits.earlier) });
        } else if wheel {
            if up {
                self.scroll_up();
            } else if matches!(self.dialog_type, Some(DialogType::TaskSearch)) {
                self.scroll_offset = (self.scroll_offset + 1)
                    .min(self.search_results.len().saturating_sub(self.hits.results.height as usize));
            } else {
                self.scroll_down();
            }
        } else if hit(self.hits.cancel) {
            return Action::HideDialog;
        } else if hit(self.hits.save) {
            return self.handle_submit();
        } else if hit(self.hits.input) {
            self.selector_active = false;
            let cells =
                |n: usize| ratatui::text::Line::from(self.input_buffer.chars().take(n).collect::<String>()).width();
            let offset = cells(self.cursor_position).saturating_sub(self.hits.input.width.saturating_sub(3) as usize);
            let target = offset + event.column.saturating_sub(self.hits.input.x + 1) as usize;
            self.cursor_position = (0..=self.input_buffer.chars().count())
                .find(|&n| cells(n) >= target)
                .unwrap_or_else(|| self.input_buffer.chars().count());
        } else if hit(self.hits.results) {
            if let Some(task) = self
                .search_results
                .get(self.scroll_offset + (event.row - self.hits.results.y) as usize)
            {
                let action = Action::Reveal(task.uuid, task.project_uuid);
                self.clear_dialog();
                return action;
            }
        } else if matches!(
            self.dialog_type,
            Some(DialogType::Help | DialogType::Logs | DialogType::Info(_) | DialogType::Error(_))
        ) {
            return Action::HideDialog;
        }
        Action::None
    }
}
