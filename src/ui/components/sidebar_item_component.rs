//! Sidebar item abstraction for hierarchical navigation.
//!
//! This module provides a trait-based abstraction for sidebar items,
//! enabling foldable account folders and hierarchical display of projects and labels.

use crate::entities::{label, project};
use crate::icons::{LABEL, PROJECT_FAVORITE, PROJECT_REGULAR, TODAY, TOMORROW, UPCOMING};
use crate::theme::Theme;
use crate::ui::core::SidebarSelection;
use ratatui::{
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::ListItem,
};

/// Types of items that can appear in the sidebar
#[derive(Clone, Debug)]
pub enum SidebarItemType {
    /// Special views (Today, Tomorrow, Upcoming)
    SpecialView { name: String, selection: SidebarSelection },
    /// Project item
    Project {
        project: project::Model,
        depth: usize,
        is_last_sibling: bool,
        has_children: bool,
        is_expanded: bool,
    },
    /// Label item
    Label { label: label::Model },
}

/// Trait for sidebar items that can be rendered and navigated
pub trait SidebarItem {
    /// Render the item as a ListItem with appropriate styling
    fn render<'a>(
        &'a self,
        current_selection: &'a SidebarSelection,
        is_selected: bool,
        plain: bool,
        theme: &'a Theme,
    ) -> ListItem<'a>;

    /// Whether this item can be selected (navigated to)
    fn is_selectable(&self) -> bool;

    /// Whether this item can be folded/unfolded
    fn is_foldable(&self) -> bool;

    /// Get the selection for this item (if selectable)
    fn get_selection(&self) -> Option<SidebarSelection>;
}

impl SidebarItem for SidebarItemType {
    fn render<'a>(
        &'a self,
        current_selection: &'a SidebarSelection,
        show_colors: bool,
        plain: bool,
        theme: &'a Theme,
    ) -> ListItem<'a> {
        match self {
            SidebarItemType::SpecialView { name, selection } => {
                let is_selected = current_selection == selection;
                let style = if is_selected {
                    Style::default().fg(theme.accent).add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(theme.text)
                };

                let icon = match selection {
                    SidebarSelection::Today => TODAY,
                    SidebarSelection::Tomorrow => TOMORROW,
                    SidebarSelection::Upcoming => UPCOMING,
                    _ => "",
                };

                ListItem::new(Line::from(vec![
                    Span::styled(if plain { String::new() } else { format!("{icon} ") }, style),
                    Span::styled(name.clone(), style),
                ]))
            }

            SidebarItemType::Project {
                project,
                depth,
                is_last_sibling,
                has_children,
                is_expanded,
                ..
            } => {
                let is_selected = matches!(current_selection, SidebarSelection::Project(uuid) if *uuid == project.uuid);
                let style = if is_selected {
                    Style::default().fg(theme.accent).add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(theme.text)
                };

                let tree_prefix = if *depth > 0 {
                    if *is_last_sibling {
                        "└─"
                    } else {
                        "├─"
                    }
                } else {
                    ""
                };

                let icon = if project.is_favorite && !plain {
                    PROJECT_FAVORITE
                } else {
                    PROJECT_REGULAR
                };

                let mut spans = vec![Span::raw("  ".repeat(depth.saturating_sub(1)))];

                // Add fold arrow if project has children
                if *has_children {
                    let arrow = match (plain, *is_expanded) {
                        (true, true) => "- ",
                        (true, false) => "+ ",
                        (false, true) => "▼ ",
                        (false, false) => "▶ ",
                    };
                    spans.push(Span::styled(arrow, style));
                }

                if !tree_prefix.is_empty() {
                    spans.push(Span::styled(
                        if plain { "+-" } else { tree_prefix },
                        Style::default().fg(theme.text_muted),
                    ));
                }
                let icon_style = if show_colors {
                    project
                        .color
                        .as_deref()
                        .and_then(project_color)
                        .map_or(style, |color| style.fg(color))
                } else {
                    style
                };
                spans.push(Span::styled(icon.to_string(), icon_style));
                spans.push(Span::styled(project.name.clone(), style));

                ListItem::new(Line::from(spans))
            }

            SidebarItemType::Label { label, .. } => {
                let is_selected = matches!(
                    current_selection,
                    SidebarSelection::Label(uuid) if *uuid == label.uuid
                );
                let style = if is_selected {
                    Style::default().fg(theme.accent).add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(theme.text)
                };

                ListItem::new(Line::from(vec![
                    Span::styled(if plain { "@" } else { LABEL }, style),
                    Span::styled(label.name.clone(), style),
                ]))
            }
        }
    }

    fn is_selectable(&self) -> bool {
        true
    }

    fn is_foldable(&self) -> bool {
        matches!(self, SidebarItemType::Project { has_children, .. } if *has_children)
    }

    fn get_selection(&self) -> Option<SidebarSelection> {
        match self {
            SidebarItemType::SpecialView { selection, .. } => Some(*selection),
            SidebarItemType::Project { project, .. } => Some(SidebarSelection::Project(project.uuid)),
            SidebarItemType::Label { label, .. } => Some(SidebarSelection::Label(label.uuid)),
        }
    }
}

fn project_color(name: &str) -> Option<ratatui::style::Color> {
    use ratatui::style::Color::Rgb;
    Some(match name {
        "berry_red" => Rgb(184, 37, 95),
        "red" => Rgb(219, 64, 53),
        "orange" => Rgb(255, 153, 51),
        "yellow" => Rgb(250, 208, 0),
        "olive_green" => Rgb(175, 184, 59),
        "lime_green" => Rgb(126, 204, 73),
        "green" => Rgb(41, 148, 56),
        "mint_green" => Rgb(106, 204, 188),
        "teal" => Rgb(21, 143, 173),
        "sky_blue" => Rgb(20, 170, 245),
        "light_blue" => Rgb(150, 195, 235),
        "blue" => Rgb(64, 115, 255),
        "grape" => Rgb(136, 77, 255),
        "violet" => Rgb(175, 56, 235),
        "lavender" => Rgb(235, 150, 235),
        "magenta" => Rgb(224, 81, 148),
        "salmon" => Rgb(255, 141, 133),
        "charcoal" => Rgb(128, 128, 128),
        "grey" => Rgb(184, 184, 184),
        "taupe" => Rgb(204, 172, 147),
        _ => return None,
    })
}
