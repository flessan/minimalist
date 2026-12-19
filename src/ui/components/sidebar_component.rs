//! Sidebar navigation component for the Minimalist application.
//!
//! This component provides the main navigation interface, allowing users to switch
//! between different views (Today, Tomorrow, Upcoming) and browse projects and labels.
//! It handles keyboard and mouse navigation with proper visual feedback.

use crate::entities::{label, project};
use crate::theme::Theme;
use crate::ui::components::scrollbar_helper::ScrollbarHelper;
use crate::ui::components::sidebar_item_component::{SidebarItem, SidebarItemType};
use crate::ui::core::SidebarSelection;
use crate::ui::core::{actions::Action, Component};
use crossterm::event::{KeyCode, KeyEvent, MouseButton, MouseEvent, MouseEventKind};
use ratatui::{
    layout::Rect,
    style::Style,
    widgets::{Block, BorderType, Borders, List, ListItem, ListState},
    Frame,
};
use std::collections::HashMap;

/// Navigation sidebar component for switching between views, projects, and labels.
///
/// The sidebar provides a hierarchical navigation structure:
/// - Special views (Today, Tomorrow, Upcoming)
/// - Projects (user-created project list)
/// - Labels (for filtering tasks by label)
///
/// Features:
/// - Keyboard navigation (Up/Down arrows, Enter to select)
/// - Mouse support (click to select)
/// - Visual indicators for the current selection
/// - Dynamic updates when projects/labels change
/// - Icon support for better visual organization
pub struct SidebarComponent {
    pub selection: SidebarSelection,
    pub projects: Vec<project::Model>,
    pub labels: Vec<label::Model>,
    items: Vec<SidebarItemType>,
    folder_states: HashMap<String, bool>,
    list_state: ListState,
    scroll_position: usize, // Virtual scroll position for view
    viewport_rows: usize,
    scrollbar_helper: ScrollbarHelper,
    theme: Theme,
    pub focused: bool,
    pub plain_icons: bool,
    pub show_project_colors: bool,
}

impl Default for SidebarComponent {
    fn default() -> Self {
        Self::new()
    }
}

impl SidebarComponent {
    pub fn new() -> Self {
        let mut list_state = ListState::default();
        list_state.select(Some(0)); // Start with Today selected
        Self {
            selection: SidebarSelection::Today,
            projects: Vec::new(),
            labels: Vec::new(),
            items: Vec::new(),
            folder_states: HashMap::new(),
            list_state,
            scroll_position: 0,
            viewport_rows: 8,
            scrollbar_helper: ScrollbarHelper::new(),
            theme: Theme::default(),
            focused: false,
            plain_icons: false,
            show_project_colors: false,
        }
    }

    pub fn update_theme(&mut self, theme: Theme) {
        self.theme = theme;
    }

    pub fn update_data(&mut self, projects: Vec<project::Model>, labels: Vec<label::Model>) {
        self.projects = projects;
        self.labels = labels;
        // Rebuild items list when data changes
        self.build_item_list();
        // Reset scroll when data changes
        self.scroll_position = 0;
        self.update_list_state();
    }

    /// Build the flattened list of sidebar items, respecting folder expanded/collapsed states
    fn build_item_list(&mut self) {
        self.items.clear();

        // Add special views (always visible)
        self.items.push(SidebarItemType::SpecialView {
            name: "Today".to_string(),
            selection: SidebarSelection::Today,
        });
        self.items.push(SidebarItemType::SpecialView {
            name: "Tomorrow".to_string(),
            selection: SidebarSelection::Tomorrow,
        });
        self.items.push(SidebarItemType::SpecialView {
            name: "Upcoming".to_string(),
            selection: SidebarSelection::Upcoming,
        });

        // Walk the actual tree, not just one parent level. Orphans remain accessible.
        let ids: std::collections::HashSet<_> = self.projects.iter().map(|p| p.uuid).collect();
        let mut children = HashMap::<_, Vec<&project::Model>>::new();
        for project in &self.projects {
            let parent = project.parent_uuid.filter(|id| ids.contains(id));
            children.entry(parent).or_default().push(project);
        }
        for siblings in children.values_mut() {
            siblings.sort_by_key(|p| (!p.is_inbox_project, !p.is_favorite, &p.name));
        }
        let mut stack = Vec::new();
        if let Some(roots) = children.get(&None) {
            for (i, &root) in roots.iter().enumerate().rev() {
                stack.push((root, 0usize, i + 1 == roots.len()));
            }
        }
        while let Some((project, depth, is_last_sibling)) = stack.pop() {
            let expanded = self.folder_states.get(&project.uuid.to_string()).copied().unwrap_or(true);
            let descendants = children.get(&Some(project.uuid));
            self.items.push(SidebarItemType::Project {
                project: project.clone(),
                depth,
                is_last_sibling,
                has_children: descendants.is_some(),
                is_expanded: expanded,
            });
            if let Some(nodes) = descendants.filter(|_| expanded) {
                for (i, &child) in nodes.iter().enumerate().rev() {
                    stack.push((child, depth + 1, i + 1 == nodes.len()));
                }
            }
        }
        for label in &self.labels {
            self.items.push(SidebarItemType::Label { label: label.clone() });
        }
    }

    /// Check if the current position is on a foldable item and return its key
    fn get_folder_at_position(&self, index: usize) -> Option<String> {
        if let Some(item) = self.items.get(index) {
            if item.is_foldable() {
                if let SidebarItemType::Project {
                    project, has_children, ..
                } = item
                {
                    if *has_children {
                        return Some(project.uuid.to_string());
                    }
                }
            }
        }
        None
    }

    /// Get total number of items in the sidebar
    fn total_items(&self) -> usize {
        self.items.len()
    }

    /// Scroll the viewport up (showing earlier items)
    fn scroll_up(&mut self) {
        if self.scroll_position > 0 {
            self.scroll_position -= 1;
            self.update_scroll_state();
        }
    }

    /// Scroll the viewport down (showing later items)
    fn scroll_down(&mut self) {
        let total_items = self.total_items();
        if self.scroll_position + 1 < total_items {
            self.scroll_position += 1;
            self.update_scroll_state();
        }
    }

    /// Update list state and scrollbar for scrolling (different from selection)
    fn update_scroll_state(&mut self) {
        // Set list state to show the scroll position, which causes ratatui to scroll
        self.list_state.select(Some(self.scroll_position));

        // Update scrollbar based on scroll position
        let total_items = self.total_items();
        self.scrollbar_helper.update_state(total_items, self.scroll_position, None);
    }

    /// Update list state to reflect current selection (not scroll position)
    fn update_list_state(&mut self) {
        // Find the index of the current selection
        let selection_index = self.selection_to_index(&self.selection);
        self.list_state.select(Some(selection_index));

        // Update scrollbar state for selection-based positioning
        let total_items = self.total_items();
        self.scrollbar_helper.update_state(total_items, selection_index, None);
    }

    /// Convert list index to SidebarSelection
    fn index_to_selection(&self, index: usize) -> SidebarSelection {
        if let Some(item) = self.items.get(index) {
            // Try to get selection from the item
            if let Some(selection) = item.get_selection() {
                return selection;
            }
        }
        // Default to Today if index is out of bounds or item is not selectable
        SidebarSelection::Today
    }

    /// Convert SidebarSelection to list index
    fn selection_to_index(&self, selection: &SidebarSelection) -> usize {
        for (index, item) in self.items.iter().enumerate() {
            if let Some(item_selection) = item.get_selection() {
                if &item_selection == selection {
                    return index;
                }
            }
        }
        // If not found, default to 0 (Today)
        0
    }

    fn navigate_to_index(&mut self, index: usize, forward: bool) -> Action {
        if self.items.is_empty() {
            return Action::None;
        }
        let index = index.min(self.items.len().saturating_sub(1));
        let selectable = |position: usize| {
            self.items.get(position).is_some_and(SidebarItemType::is_selectable)
        };
        let target = if selectable(index) {
            Some(index)
        } else if forward {
            (index..self.items.len())
                .find(|&position| selectable(position))
                .or_else(|| (0..index).rev().find(|&position| selectable(position)))
        } else {
            (0..=index)
                .rev()
                .find(|&position| selectable(position))
                .or_else(|| (index + 1..self.items.len()).find(|&position| selectable(position)))
        };
        let Some(target) = target else {
            return Action::None;
        };
        let Some(selection) = self.items.get(target).and_then(|item| item.get_selection()) else {
            return Action::None;
        };
        self.list_state.select(Some(target));
        Action::NavigateToSidebar(selection)
    }

    fn page_selection(&mut self, forward: bool) -> Action {
        if self.items.is_empty() {
            return Action::None;
        }
        let current = self.list_state.selected().unwrap_or(0);
        let page = self.viewport_rows.saturating_sub(1).max(1);
        let target = if forward {
            current.saturating_add(page).min(self.items.len().saturating_sub(1))
        } else {
            current.saturating_sub(page)
        };
        self.navigate_to_index(target, forward)
    }

    /// Handle mouse events
    pub fn handle_mouse(&mut self, mouse: MouseEvent, area: Rect) -> Action {
        // Check if mouse is within the sidebar area
        let is_in_area = mouse.column >= area.x
            && mouse.column < area.x + area.width
            && mouse.row >= area.y
            && mouse.row < area.y + area.height;

        if !is_in_area {
            return Action::None;
        }

        match mouse.kind {
            // Left click for selection
            MouseEventKind::Down(MouseButton::Left) => {
                if mouse.row > area.y && mouse.row < area.y + area.height - 1 {
                    let local_index = (mouse.row - area.y - 1) as usize;
                    let clicked_index = self.list_state.offset() + local_index;

                    // Guard against clicks beyond the available data
                    if clicked_index >= self.total_items() {
                        return Action::None;
                    }

                    let selection = self.index_to_selection(clicked_index);
                    self.list_state.select(Some(clicked_index));
                    Action::NavigateToSidebar(selection)
                } else {
                    Action::None
                }
            }
            // Mouse wheel for navigation (move selection like task list)
            MouseEventKind::ScrollUp => {
                let current_index = self.list_state.selected().unwrap_or(0);
                // Find previous selectable item
                for offset in 1..=self.items.len() {
                    let prev_index = if current_index >= offset {
                        current_index - offset
                    } else {
                        self.items.len() + current_index - offset
                    };
                    if let Some(item) = self.items.get(prev_index) {
                        if item.is_selectable() {
                            if let Some(selection) = item.get_selection() {
                                self.list_state.select(Some(prev_index));
                                return Action::NavigateToSidebar(selection);
                            }
                        }
                    }
                }
                Action::None
            }
            MouseEventKind::ScrollDown => {
                let current_index = self.list_state.selected().unwrap_or(0);
                // Find next selectable item
                for offset in 1..=self.items.len() {
                    let next_index = (current_index + offset) % self.items.len();
                    if let Some(item) = self.items.get(next_index) {
                        if item.is_selectable() {
                            if let Some(selection) = item.get_selection() {
                                self.list_state.select(Some(next_index));
                                return Action::NavigateToSidebar(selection);
                            }
                        }
                    }
                }
                Action::None
            }
            _ => Action::None,
        }
    }
}

impl Component for SidebarComponent {
    fn handle_key_events(&mut self, key: KeyEvent) -> Action {
        use crossterm::event::KeyModifiers;

        match key.code {
            KeyCode::Home => self.navigate_to_index(0, true),
            KeyCode::End => self.navigate_to_index(self.items.len().saturating_sub(1), false),
            KeyCode::PageUp => self.page_selection(false),
            KeyCode::PageDown => self.page_selection(true),
            KeyCode::Char('H') => {
                // H key: collapse/fold folder if cursor is on a folder
                if let Some(current_index) = self.list_state.selected() {
                    if let Some(account_id) = self.get_folder_at_position(current_index) {
                        // Set folder to collapsed
                        self.folder_states.insert(account_id, false);
                        self.build_item_list();
                    }
                }
                Action::None
            }
            KeyCode::Char('L') => {
                // L key: expand/unfold folder if cursor is on a folder
                if let Some(current_index) = self.list_state.selected() {
                    if let Some(account_id) = self.get_folder_at_position(current_index) {
                        // Set folder to expanded
                        self.folder_states.insert(account_id, true);
                        self.build_item_list();
                    }
                }
                Action::None
            }
            KeyCode::Char('J') | KeyCode::Down
                if key.code == KeyCode::Char('J') || key.modifiers.contains(KeyModifiers::SHIFT) =>
            {
                // Move to next selectable item, skipping non-selectable items (folders)
                let current_index = self.list_state.selected().unwrap_or(0);

                // Search forward for next selectable item
                for offset in 1..=self.items.len() {
                    let next_index = (current_index + offset) % self.items.len();
                    if let Some(item) = self.items.get(next_index) {
                        if item.is_selectable() {
                            if let Some(selection) = item.get_selection() {
                                self.list_state.select(Some(next_index));
                                return Action::NavigateToSidebar(selection);
                            }
                        }
                    }
                }
                Action::None
            }
            KeyCode::Char('K') | KeyCode::Up
                if key.code == KeyCode::Char('K') || key.modifiers.contains(KeyModifiers::SHIFT) =>
            {
                // Move to previous selectable item, skipping non-selectable items (folders)
                let current_index = self.list_state.selected().unwrap_or(0);

                // Search backward for previous selectable item
                for offset in 1..=self.items.len() {
                    let prev_index = if current_index >= offset {
                        current_index - offset
                    } else {
                        self.items.len() + current_index - offset
                    };
                    if let Some(item) = self.items.get(prev_index) {
                        if item.is_selectable() {
                            if let Some(selection) = item.get_selection() {
                                self.list_state.select(Some(prev_index));
                                return Action::NavigateToSidebar(selection);
                            }
                        }
                    }
                }
                Action::None
            }
            KeyCode::Up if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.scroll_up();
                Action::None
            }
            KeyCode::Down if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.scroll_down();
                Action::None
            }
            _ => Action::None,
        }
    }

    fn update(&mut self, action: Action) -> Action {
        match action {
            Action::NavigateToSidebar(selection) => {
                self.selection = selection;
                self.update_list_state();
                // Pass the action through to AppComponent for further processing
                Action::NavigateToSidebar(selection)
            }
            _ => action,
        }
    }

    fn render(&mut self, f: &mut Frame, rect: Rect) {
        // Ensure list state is synced with current selection (do this before borrowing items)
        self.update_list_state();

        // Render all items using their render() method
        let all_items: Vec<ListItem> = self
            .items
            .iter()
            .map(|item| item.render(&self.selection, self.show_project_colors, self.plain_icons, &self.theme))
            .collect();

        // Calculate areas for list and scrollbar using helper
        let total_items = all_items.len();
        let (list_area, scrollbar_area) = ScrollbarHelper::calculate_areas(rect, total_items);

        // Update scrollbar state with current position and viewport info
        let available_height = rect.height.saturating_sub(2) as usize;
        self.viewport_rows = available_height.max(1);
        let current_position = self.list_state.selected().unwrap_or(0);
        self.scrollbar_helper
            .update_state(total_items, current_position, Some(available_height));

        let list = List::new(all_items)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .style(Style::default().bg(self.theme.pane_surface(self.focused)))
                    .border_type(if self.focused && self.theme.thick_focus {
                        BorderType::Thick
                    } else {
                        BorderType::Plain
                    })
                    .title("Minimalist")
                    .title_style(self.theme.pane_title(self.focused))
                    .border_style(Style::default().fg(if self.focused {
                        self.theme.accent
                    } else {
                        self.theme.border
                    })),
            )
            .highlight_style(Style::default().bg(if self.focused {
                self.theme.selection_bg
            } else {
                self.theme.border_dim
            }))
            .style(Style::default().fg(self.theme.text));

        f.render_stateful_widget(list, list_area, &mut self.list_state);

        // Render scrollbar using helper
        self.scrollbar_helper.render(f, scrollbar_area, self.theme.text_muted);
    }
}
