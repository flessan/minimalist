//! Task list component for displaying and managing tasks in the UI.
//!
//! This component provides the main interface for viewing and interacting with tasks.
//! It supports multiple view modes (Today, Tomorrow, Upcoming, Projects, Labels) and
//! handles task selection, keyboard navigation, and user interactions.

use crate::config::DisplayConfig;
use crate::constants::{HEADER_OVERDUE, HEADER_TODAY, HEADER_TOMORROW};
use crate::entities::{label, project, section, task};
use crate::theme::Theme;
use crate::ui::components::scrollbar_helper::ScrollbarHelper;
use crate::ui::components::task_list_item_component::{ListItem, TaskItem, TaskListItemType};
use crate::ui::core::SidebarSelection;
use crate::ui::core::{
    actions::{Action, DialogType},
    Component,
};
use crate::utils::datetime;
use chrono::{Duration, Local};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::{
    layout::Rect,
    style::{Modifier, Style},
    widgets::{Block, BorderType, Borders, List, ListItem as RatatuiListItem, ListState},
    Frame,
};
use uuid::Uuid;

/// Main task list component that displays tasks in various view modes.
///
/// This component handles:
/// - Task display with proper formatting and icons
/// - Keyboard navigation and selection
/// - Context-sensitive headers and grouping
/// - Integration with different view modes (Today, Projects, Labels, etc.)
/// - Task interaction events (complete, edit, delete)
///
/// The component automatically groups tasks based on the current view mode and
/// provides appropriate headers and visual indicators.
pub struct TaskListComponent {
    pub offline: bool,
    pub(crate) checkboxes: bool,
    pub(crate) confirm_delete: bool,
    pub(crate) spacious: bool,
    pub(crate) strong_selection: bool,
    pub(crate) pending: std::collections::HashMap<Uuid, bool>,
    pub keys: crate::config::Keybindings,
    children: std::collections::HashMap<Uuid, Vec<usize>>,
    selectable: Vec<usize>,
    pub items: Vec<TaskListItemType>,
    pub selected_index: usize,
    pub list_state: ListState,
    pub sidebar_selection: SidebarSelection,
    pub sections: Vec<section::Model>,
    pub projects: Vec<project::Model>,
    pub labels: Vec<label::Model>,
    pub badges: std::sync::Arc<std::collections::HashMap<Uuid, Vec<label::Model>>>,
    // Keep raw task data for building items
    pub tasks: Vec<task::Model>,
    pub display_config: DisplayConfig,
    scrollbar_helper: ScrollbarHelper,
    /// Number of selectable task rows visible in the last rendered viewport.
    visible_rows: usize,
    theme: Theme,
    pub focused: bool,
}

impl Default for TaskListComponent {
    fn default() -> Self {
        Self::new()
    }
}

impl TaskListComponent {
    pub fn new() -> Self {
        Self {
            offline: false,
            checkboxes: true,
            confirm_delete: true,
            spacious: false,
            strong_selection: true,
            pending: Default::default(),
            keys: Default::default(),
            children: Default::default(),
            selectable: Vec::new(),
            items: Vec::new(),
            tasks: Vec::new(),
            selected_index: 0,
            list_state: ListState::default(),
            sidebar_selection: SidebarSelection::Today,
            sections: Vec::new(),
            projects: Vec::new(),
            labels: Vec::new(),
            badges: Default::default(),
            display_config: DisplayConfig::default(),
            scrollbar_helper: ScrollbarHelper::new(),
            visible_rows: 10,
            theme: Theme::default(),
            focused: false,
        }
    }

    pub fn update_display_config(&mut self, display_config: DisplayConfig) {
        self.display_config = display_config;
    }

    pub fn update_theme(&mut self, theme: Theme) {
        self.theme = theme;
    }

    pub fn update_data(
        &mut self,
        tasks: Vec<task::Model>,
        sections: Vec<section::Model>,
        projects: Vec<project::Model>,
        labels: Vec<label::Model>,
        sidebar_selection: SidebarSelection,
    ) {
        // The repository has already restricted the view. Promote only missing parents,
        // or a child in a different date group. Never change the stored relationship.
        let mut tasks = tasks;
        let dates: std::collections::HashMap<_, _> = tasks.iter().map(|t| (t.uuid, t.due_date.clone())).collect();
        let calendar = matches!(
            sidebar_selection,
            SidebarSelection::Today | SidebarSelection::Upcoming | SidebarSelection::Tomorrow
        );
        for task in &mut tasks {
            if let Some(parent) = task.parent_uuid {
                if dates.get(&parent).is_none_or(|date| calendar && date != &task.due_date) {
                    task.parent_uuid = None;
                }
            }
        }
        self.children.clear();
        for (index, row) in tasks.iter().enumerate() {
            if let Some(id) = row.parent_uuid {
                self.children.entry(id).or_default().push(index);
            }
        }
        self.tasks = tasks;
        self.sections = sections;
        self.projects = projects;
        self.labels = labels;
        self.sidebar_selection = sidebar_selection;

        // Build the flat list of items from the hierarchical task data
        self.build_item_list();
        self.selectable = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(i, row)| row.is_selectable().then_some(i))
            .collect();
        self.update_list_state();
    }

    /// Build the flat list of items from task data
    fn build_item_list(&mut self) {
        self.items.clear();

        if self.tasks.is_empty() {
            return;
        }

        // Handle different sidebar selections with appropriate sectioning
        match &self.sidebar_selection {
            SidebarSelection::Today => self.build_today_items(),
            SidebarSelection::Tomorrow => self.build_tomorrow_items(),
            SidebarSelection::Upcoming => self.build_upcoming_items(),
            SidebarSelection::Project(uuid) => {
                let uuid = *uuid;
                self.build_project_items(&uuid);
            }
            SidebarSelection::Label(uuid) => {
                let uuid = *uuid;
                self.build_label_items(&uuid);
            }
        }
    }

    /// Build items for Today view (with Overdue and Today sections)
    fn build_today_items(&mut self) {
        use crate::ui::components::task_list_item_component::{HeaderItem, SeparatorItem};

        let now = chrono::Local::now().date_naive();
        let mut overdue_tasks = Vec::new();
        let mut today_tasks = Vec::new();

        // Separate tasks by date (only root tasks - subtasks will be added recursively)
        for task in self.tasks.iter().filter(|t| t.parent_uuid.is_none()) {
            if let Some(due_date_str) = &task.due_date {
                if let Ok(due_date) = datetime::parse_date(due_date_str) {
                    if due_date < now {
                        overdue_tasks.push(task.clone());
                    } else if due_date == now {
                        today_tasks.push(task.clone());
                    }
                }
            }
        }

        // Add overdue section if there are overdue tasks
        if !overdue_tasks.is_empty() {
            self.items
                .push(TaskListItemType::Header(HeaderItem::new(HEADER_OVERDUE.to_string(), 0)));

            for task in overdue_tasks {
                self.add_task_and_children_to_items(task, 0);
            }

            // Add separator between sections if we have both
            if !today_tasks.is_empty() {
                self.items.push(TaskListItemType::Separator(SeparatorItem::new(0)));
            }
        }

        // Add today section if there are today tasks
        if !today_tasks.is_empty() {
            self.items
                .push(TaskListItemType::Header(HeaderItem::new(HEADER_TODAY.to_string(), 0)));

            for task in today_tasks {
                self.add_task_and_children_to_items(task, 0);
            }
        }
    }

    /// Build items for Tomorrow view
    fn build_tomorrow_items(&mut self) {
        use crate::ui::components::task_list_item_component::HeaderItem;

        self.items.push(TaskListItemType::Header(HeaderItem::new(
            HEADER_TOMORROW.to_string(),
            0,
        )));

        // Calculate tomorrow's date
        let today = Local::now().date_naive();
        let tomorrow = today + Duration::days(1);

        // Filter for root tasks due tomorrow
        let tasks: Vec<task::Model> = self
            .tasks
            .iter()
            .filter(|t| t.parent_uuid.is_none())
            .filter(|t| {
                if let Some(due_date_str) = &t.due_date {
                    if let Ok(due_date) = datetime::parse_date(due_date_str) {
                        due_date == tomorrow
                    } else {
                        false
                    }
                } else {
                    false
                }
            })
            .cloned()
            .collect();

        // SQL already provides proper ordering (completion status -> priority -> order_index)

        for task in tasks {
            self.add_task_and_children_to_items(task, 0);
        }
    }

    /// Build items for Upcoming view (with date sections)
    fn build_upcoming_items(&mut self) {
        use crate::ui::components::task_list_item_component::{HeaderItem, SeparatorItem};
        use std::collections::BTreeMap;

        let today = chrono::Local::now().date_naive();
        let mut overdue_tasks = Vec::new();
        let mut future_tasks_by_date: BTreeMap<chrono::NaiveDate, Vec<task::Model>> = BTreeMap::new();

        // Group tasks by date (only root tasks - subtasks will be added recursively)
        for task in self.tasks.iter().filter(|t| t.parent_uuid.is_none()) {
            if let Some(due_date_str) = &task.due_date {
                if let Ok(due_date) = datetime::parse_date(due_date_str) {
                    if due_date < today {
                        overdue_tasks.push(task.clone());
                    } else {
                        future_tasks_by_date.entry(due_date).or_default().push(task.clone());
                    }
                }
            }
        }

        // Add overdue section first
        if !overdue_tasks.is_empty() {
            self.items
                .push(TaskListItemType::Header(HeaderItem::new(HEADER_OVERDUE.to_string(), 0)));

            for task in overdue_tasks {
                self.add_task_and_children_to_items(task, 0);
            }
        }

        // Add future date sections
        for (due_date, tasks) in future_tasks_by_date {
            // Add separator before each new section
            if !self.items.is_empty() {
                self.items.push(TaskListItemType::Separator(SeparatorItem::new(0)));
            }

            // Format the date header
            let date_header = if due_date == today {
                HEADER_TODAY.to_string()
            } else if due_date == today + chrono::Duration::days(1) {
                HEADER_TOMORROW.to_string()
            } else {
                let weekday = due_date.format("%A").to_string();
                let formatted_date = due_date.format(&self.display_config.date_format).to_string();
                format!("📊 {} - {}", weekday, formatted_date)
            };

            self.items.push(TaskListItemType::Header(HeaderItem::new(date_header, 0)));

            for task in tasks {
                self.add_task_and_children_to_items(task, 0);
            }
        }
    }

    /// Build items for Project view (with section headers)
    fn build_project_items(&mut self, project_id: &Uuid) {
        use crate::ui::components::task_list_item_component::{HeaderItem, SeparatorItem};
        use std::collections::{HashMap, HashSet};

        // Get sections for the current project
        let project_sections: Vec<_> = self
            .sections
            .iter()
            .filter(|section| &section.project_uuid == project_id)
            .cloned()
            .collect();
        let known_sections: HashSet<Uuid> = project_sections.iter().map(|section| section.uuid).collect();

        // Group tasks by section (only root tasks - subtasks will be added recursively).
        // A task pointing at a section we don't have (torn read across a sync, or a section
        // belonging to another project) falls back to the no-section bucket so it stays visible.
        let mut tasks_by_section: HashMap<Option<Uuid>, Vec<task::Model>> = HashMap::new();
        for task in self.tasks.iter().filter(|t| t.parent_uuid.is_none()) {
            if &task.project_uuid == project_id {
                let key = task.section_uuid.filter(|uuid| known_sections.contains(uuid));
                tasks_by_section.entry(key).or_default().push(task.clone());
            }
        }

        // Add tasks without a resolvable section first
        if let Some(tasks_without_section) = tasks_by_section.get(&None) {
            for task in tasks_without_section {
                self.add_task_and_children_to_items(task.clone(), 0);
            }
        }

        // Add sections with their tasks
        for section in project_sections {
            if let Some(section_tasks) = tasks_by_section.get(&Some(section.uuid)) {
                // Add separator before section
                if !self.items.is_empty() {
                    self.items.push(TaskListItemType::Separator(SeparatorItem::new(0)));
                }

                // Add section header
                self.items
                    .push(TaskListItemType::Header(HeaderItem::new(section.name.clone(), 0)));

                for task in section_tasks {
                    self.add_task_and_children_to_items(task.clone(), 0);
                }
            }
        }
    }

    /// Build items for Label view
    fn build_label_items(&mut self, _label_id: &Uuid) {
        // Filter tasks that have the specific label (only root tasks - subtasks will be added recursively)
        let filtered_tasks: Vec<task::Model> =
            self.tasks.iter().filter(|task| task.parent_uuid.is_none()).cloned().collect();

        for task in filtered_tasks {
            self.add_task_and_children_to_items(task, 0);
        }
    }

    /// Recursively add a task and its children to the items list
    fn add_task_and_children_to_items(&mut self, task: task::Model, depth: usize) {
        // Calculate child count
        let children = self.children.remove(&task.uuid).unwrap_or_default();
        let child_count = children.len();

        // Resolve the task's project name once, at build time
        let project_name = self
            .projects
            .iter()
            .find(|p| p.uuid == task.project_uuid)
            .map(|p| p.name.clone());

        // Create and add the task item
        let badges = self.badges.get(&task.uuid).cloned().unwrap_or_else(Vec::new);
        let task_item = TaskItem::new(task.clone(), depth, child_count, project_name, badges);
        if self.spacious && matches!(self.items.last(), Some(TaskListItemType::Task(_))) {
            self.items.push(TaskListItemType::Header(
                super::task_list_item_component::HeaderItem::new(String::new(), 0),
            ));
        }
        self.items.push(TaskListItemType::Task(Box::new(task_item)));

        for index in children {
            self.add_task_and_children_to_items(self.tasks[index].clone(), depth + 1);
        }
    }

    fn update_list_state(&mut self) {
        // Count only selectable items
        let selectable_count = self.selectable.len();

        if selectable_count == 0 {
            self.selected_index = 0;
            self.list_state.select(None);
        } else {
            if self.selected_index >= selectable_count {
                self.selected_index = selectable_count.saturating_sub(1);
            }

            // Map logical selection to physical list index
            let physical_index = self.logical_to_physical_index(self.selected_index);
            self.list_state.select(physical_index);
        }

        // Scrollbar state will be refreshed during render when the viewport is known.
    }

    fn logical_to_physical_index(&self, index: usize) -> Option<usize> {
        self.selectable.get(index).copied()
    }
    fn physical_to_logical_index(&self, index: usize) -> Option<usize> {
        self.selectable.binary_search(&index).ok()
    }

    /// Move the cursor onto `task_uuid` if the rebuilt list still holds it.
    ///
    /// The cursor is a position among selectable rows, so a reload that adds or removes a
    /// task above it silently slides it onto a different one.
    pub fn select_task(&mut self, task_uuid: Uuid) {
        let logical_index = self
            .items
            .iter()
            .filter(|item| item.is_selectable())
            .position(|item| matches!(item, TaskListItemType::Task(task_item) if task_item.task.uuid == task_uuid));

        if let Some(logical_index) = logical_index {
            self.selected_index = logical_index;
            self.update_list_state();
        }
    }

    pub fn get_selected_task(&self) -> Option<&task::Model> {
        // Find the currently selected task item
        if let Some(physical_index) = self.logical_to_physical_index(self.selected_index) {
            if let Some(TaskListItemType::Task(task_item)) = self.items.get(physical_index) {
                return Some(&task_item.task);
            }
        }
        None
    }

    pub(crate) fn task_at(&self, mouse: MouseEvent, area: Rect) -> Option<usize> {
        if mouse.column <= area.x
            || mouse.column >= area.right().saturating_sub(1)
            || mouse.row <= area.y
            || mouse.row >= area.bottom().saturating_sub(1)
        {
            return None;
        }
        self.physical_to_logical_index(self.list_state.offset() + (mouse.row - area.y - 1) as usize)
    }
    /// Handle mouse events
    pub fn handle_mouse(&mut self, mouse: MouseEvent, area: Rect) -> Action {
        // Check if mouse is within the task list area
        let is_in_area = mouse.column >= area.x
            && mouse.column < area.x + area.width
            && mouse.row >= area.y
            && mouse.row < area.y + area.height;

        if !is_in_area {
            return Action::None;
        }

        match mouse.kind {
            // Left click for task selection
            MouseEventKind::Down(MouseButton::Left) => {
                if let Some(index) = self.task_at(mouse, area) {
                    self.selected_index = index;
                    self.update_list_state();
                    if let TaskListItemType::Task(row) = &self.items[self.selectable[index]] {
                        let start = area.x + 2 + 2 * row.depth as u16;
                        let width = if self.display_config.plain_icons { 3 } else { 1 };
                        if self.checkboxes && (start..start + width).contains(&mouse.column) {
                            return Action::CompleteTask(row.task.uuid);
                        }
                    }
                }
                Action::None
            }
            // Mouse wheel for scrolling
            MouseEventKind::ScrollUp => {
                self.previous_task();
                Action::None
            }
            MouseEventKind::ScrollDown => {
                self.next_task();
                Action::None
            }
            _ => Action::None,
        }
    }

    // All task rows, headers and separators are one terminal line. Only allocate
    // spans for the viewport, keeping the physical offset for mouse hit testing.
    fn viewport(&mut self, height: usize) -> ListState {
        let height = height.max(1);
        self.visible_rows = height;
        let index = self.list_state.selected().unwrap_or(0);
        let offset = self
            .list_state
            .offset()
            .min(self.items.len().saturating_sub(height))
            .min(index)
            .max((index + 1).saturating_sub(height));
        *self.list_state.offset_mut() = offset;
        ListState::default().with_selected(self.list_state.selected().map(|i| i - offset))
    }

    /// Navigate to the next selectable item
    fn next_task(&mut self) {
        let selectable_count = self.selectable.len();
        if selectable_count > 0 {
            self.selected_index = (self.selected_index + 1) % selectable_count;
            self.update_list_state();
        }
    }

    /// Navigate to the previous selectable item
    fn previous_task(&mut self) {
        let selectable_count = self.selectable.len();
        if selectable_count > 0 {
            self.selected_index = if self.selected_index == 0 {
                selectable_count - 1
            } else {
                self.selected_index - 1
            };
            self.update_list_state();
        }
    }

    fn first_task(&mut self) {
        self.selected_index = 0;
        self.update_list_state();
    }

    fn last_task(&mut self) {
        self.selected_index = self.selectable.len().saturating_sub(1);
        self.update_list_state();
    }

    /// Move by a viewport-sized amount without wrapping at either end.
    fn page_tasks(&mut self, forward: bool, amount: usize) {
        let count = self.selectable.len();
        if count == 0 {
            return;
        }
        let step = amount.max(1);
        self.selected_index = if forward {
            self.selected_index.saturating_add(step).min(count - 1)
        } else {
            self.selected_index.saturating_sub(step)
        };
        self.update_list_state();
    }

    /// Current selectable task position and total for the status bar.
    pub fn selection_stats(&self) -> (Option<usize>, usize) {
        let count = self.selectable.len();
        let current = if count == 0 {
            None
        } else {
            Some(self.selected_index.min(count - 1) + 1)
        };
        (current, count)
    }
}

impl Component for TaskListComponent {
    fn handle_key_events(&mut self, key: KeyEvent) -> Action {
        match key.code {
            KeyCode::Home => {
                self.first_task();
                Action::None
            }
            KeyCode::End => {
                self.last_task();
                Action::None
            }
            KeyCode::PageUp => {
                self.page_tasks(false, self.visible_rows.saturating_sub(1).max(1));
                Action::None
            }
            KeyCode::PageDown => {
                self.page_tasks(true, self.visible_rows.saturating_sub(1).max(1));
                Action::None
            }
            KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.page_tasks(false, (self.visible_rows / 2).max(1));
                Action::None
            }
            KeyCode::Char('d') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.page_tasks(true, (self.visible_rows / 2).max(1));
                Action::None
            }
            KeyCode::Up | KeyCode::Char('k') => {
                self.previous_task();
                Action::None
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.next_task();
                Action::None
            }
            KeyCode::Char('c' | 'x' | ' ') => {
                if let Some(task) = self.get_selected_task() {
                    // Smart toggle: restore if deleted/completed, otherwise complete
                    if task.is_deleted || task.is_completed {
                        Action::RestoreTask(task.uuid)
                    } else {
                        Action::CompleteTask(task.uuid)
                    }
                } else {
                    Action::None
                }
            }
            KeyCode::Char('a' | 'n') => {
                // When viewing a specific project, preselect it as the default project
                let default_project_uuid = match self.sidebar_selection {
                    SidebarSelection::Project(uuid) => Some(uuid),
                    _ => None,
                };
                Action::ShowDialog(DialogType::TaskCreation { default_project_uuid })
            }
            KeyCode::Char('e') => {
                if let Some(task) = self.get_selected_task() {
                    Action::ShowDialog(DialogType::TaskEdit {
                        task_uuid: task.uuid,
                        content: task.content.clone(),
                        project_uuid: task.project_uuid,
                    })
                } else {
                    Action::None
                }
            }
            KeyCode::Delete | KeyCode::Char('d') => {
                if let Some(task) = self.get_selected_task() {
                    // If task is already deleted, restore it; otherwise show delete confirmation
                    if task.is_deleted {
                        Action::RestoreTask(task.uuid)
                    } else if !self.confirm_delete {
                        Action::DeleteTask(task.uuid)
                    } else {
                        Action::ShowDialog(DialogType::DeleteConfirmation {
                            item_type: "task".to_string(),
                            item_uuid: task.uuid,
                        })
                    }
                } else {
                    Action::None
                }
            }
            KeyCode::Char('p') => {
                if let Some(task) = self.get_selected_task() {
                    Action::CyclePriority(task.uuid)
                } else {
                    Action::None
                }
            }
            _ => Action::None,
        }
    }

    fn render(&mut self, f: &mut Frame, rect: Rect) {
        let total_items = self.items.len();

        // Calculate areas for list and scrollbar using helper
        let (list_area, scrollbar_area) = ScrollbarHelper::calculate_areas(rect, total_items);

        let height = list_area.height.saturating_sub(2) as usize;
        let mut viewport = self.viewport(height);
        let tasks_list = if self.items.is_empty() {
            // Show contextual empty state message
            let empty_message = if self.offline {
                "No cached tasks here. R reloads local data.".to_string()
            } else {
                let context = match self.sidebar_selection {
                    SidebarSelection::Today => "Nothing due today",
                    SidebarSelection::Tomorrow => "Nothing due tomorrow",
                    SidebarSelection::Upcoming => "Next 90 days clear",
                    SidebarSelection::Label(_) => "No tasks with this label",
                    SidebarSelection::Project(_) => "Empty project",
                };
                format!("{context} · {} Add · {} Sync", self.keys.key('a'), self.keys.key('r'))
            };
            List::new(vec![RatatuiListItem::new(empty_message)])
        } else {
            {
                let offset = self.list_state.offset();
                let selected = self.list_state.selected();
                List::new(
                    self.items.iter().enumerate().skip(offset).take(height).map(|(index, item)| {
                        let is_selected = selected == Some(index);
                        if let TaskListItemType::Task(row) = item {
                            if self.pending.get(&row.task.uuid) == Some(&true) {
                                let mut checked = row.clone();
                                checked.task.is_completed = true;
                                return TaskListItemType::Task(checked).render(
                                    is_selected,
                                    &self.display_config,
                                    &self.theme,
                                );
                            }
                        }
                        item.render(is_selected, &self.display_config, &self.theme)
                    }),
                )
            }
            .highlight_symbol(if self.display_config.plain_icons { ">" } else { "▌" })
            .highlight_spacing(ratatui::widgets::HighlightSpacing::Always)
            .highlight_style(
                Style::default()
                    .fg(self.theme.text)
                    .bg(if self.focused && self.strong_selection {
                        self.theme.selection_bg
                    } else {
                        self.theme.border_dim
                    })
                    .add_modifier(Modifier::BOLD),
            )
        }
        .block(
            Block::default()
                .borders(Borders::ALL)
                .style(Style::default().bg(self.theme.pane_surface(self.focused)))
                .border_type(if self.focused && self.theme.thick_focus {
                    BorderType::Thick
                } else {
                    BorderType::Plain
                })
                .title(if self.offline {
                    "Tasks · Offline · R reload"
                } else {
                    "Tasks"
                })
                .title_style(self.theme.pane_title(self.focused))
                .border_style(Style::default().fg(if self.focused {
                    self.theme.accent
                } else {
                    self.theme.border
                })),
        );

        // Update scrollbar state with current position and viewport info
        let available_height = rect.height.saturating_sub(2) as usize;
        let current_position = self.list_state.selected().unwrap_or(0);
        self.scrollbar_helper
            .update_state(total_items, current_position, Some(available_height));

        f.render_stateful_widget(tasks_list, list_area, &mut viewport);

        // Render scrollbar using helper
        self.scrollbar_helper.render(f, scrollbar_area, self.theme.text_muted);
    }
}
