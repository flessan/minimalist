use super::*;
use ratatui::{
    style::{Modifier, Style},
    widgets::{Block, BorderType, Clear, Paragraph, Wrap},
};
fn metric(n: Option<u64>) -> String {
    n.map_or_else(|| "—".into(), |n| n.to_string())
}
fn info(text: impl Into<String>) -> Row {
    Row::new(text, "")
}
fn action(name: &str) -> Row {
    Row::new(name, name)
}
impl AppComponent {
    fn identity(&self) -> String {
        let a = &self.center.account;
        let name = a.profile.as_ref().map_or("Account", |p| p.full_name.as_str());
        let initials = name
            .split_whitespace()
            .filter_map(|s| s.chars().next())
            .take(2)
            .collect::<String>()
            .to_uppercase();
        format!("[{initials}] {name}")
    }
    fn connection(&self) -> &'static str {
        if self.sync_service.is_debug_mode() {
            "Offline"
        } else if self.connection_failed {
            "Sync failed"
        } else if self.center.success.is_some() || self.center.account.profile.is_some() {
            "Connected"
        } else {
            "Unverified"
        }
    }
    pub(super) fn sync_label(&self) -> String {
        if self.is_syncing() {
            "Sync in progress…".into()
        } else {
            format!(
                "Last sync · {}",
                self.center.success.as_deref().unwrap_or("none this session")
            )
        }
    }
    fn progress(&self) -> String {
        let s = &self.center.account.stats;
        format!(
            "{}/{} tasks today",
            metric(s.today().map(|d| d.total_completed)),
            metric(s.goals.daily_goal)
        )
    }
    fn account_info(&self) -> Vec<Row> {
        let a = &self.center.account;
        let mut rows = vec![
            info(format!("{} · {}", self.identity(), self.connection())),
            info(self.progress()),
        ];
        if a.pending > 0 {
            rows.push(info("Loading account…"));
        }
        for e in &a.errors {
            rows.push(info(e));
        }
        rows
    }
    pub(super) fn profile_rows(&self) -> Vec<Row> {
        let a = &self.center.account;
        let mut rows = self.account_info();
        if let Some(user) = &a.profile {
            if let Some(email) = &user.email {
                rows.push(info(email));
            }
            if let Some(url) = &user.avatar_big {
                rows.push(info(format!("Avatar: {url}")));
            }
        } else {
            rows.push(info("Profile unavailable"));
        }
        for team in &a.teams {
            rows.push(info(format!(
                "{} · {}",
                team.name,
                team.role.as_deref().unwrap_or("Role unavailable")
            )));
        }
        rows.push(info(format!(
            "Week · {}    Total · {}",
            metric(a.stats.week()),
            metric(a.stats.completed_count)
        )));
        rows.extend([
            action("Workspaces"),
            action("Reporting"),
            action("Retry"),
            action("Disconnect"),
            action("Forget saved token"),
        ]);
        rows
    }
    pub(super) fn about_rows(&self) -> Vec<Row> {
        let mut rows = vec![
            info(format!("Minimalist {}", env!("CARGO_PKG_VERSION"))),
            action("Changelog"),
            action("Repository"),
            action("Documentation"),
            Row::new(
                format!("Support URL  {}", self.config.preferences.support),
                "/preferences/support",
            ),
        ];
        if !self.config.preferences.support.is_empty() {
            rows.push(action("Support"));
        }
        rows
    }
    fn menu_rows(&self) -> Vec<Row> {
        let mut rows = vec![];
        let a = &self.center.account;
        let team = a
            .teams
            .iter()
            .find(|t| a.pinned_team.as_deref() == Some(t.key().as_str()))
            .or_else(|| a.teams.first());
        let name = team.map_or("Workspace unavailable", |t| t.name.as_str());
        rows.push(Row::new(
            format!("{} · {}", self.identity(), self.connection()),
            "Profile",
        ));
        rows.push(Row::new(format!("{name} · {}", self.progress()), "Reporting"));
        for (group, entries) in [
            (
                "Application",
                &["Profile", "Settings", "Workspaces", "Integrations"][..],
            ),
            ("Productivity", &["Reporting", "Export", "Changelog"]),
            ("Account", &["Sync", "Disconnect", "Forget saved token"]),
        ] {
            rows.push(info(format!("── {group}")));
            for &id in entries {
                let label = match id {
                    "Workspaces" => "Workspaces / Add a team",
                    "Export" => "Print / Export",
                    "Changelog" => "What's new",
                    "Sync" => "Sync now",
                    "Disconnect" => "Disconnect Todoist",
                    "Forget saved token" => "Forget saved token",
                    _ => id,
                };
                let key = self.config.preferences.shortcuts.get(id).map_or("", String::as_str);
                rows.push(Row::new(format!("{label:<25}{key}"), id));
            }
        }
        rows.push(info(self.sync_label()));
        if let Some(e) = &self.center.failure {
            rows.push(info(format!("Last failure · {e}")));
        }
        rows.push(info(format!("── Minimalist {}", env!("CARGO_PKG_VERSION"))));
        rows.extend([action("Changelog"), action("Repository"), action("About")]);
        if !self.config.preferences.support.is_empty() {
            rows.push(action("Support"));
        }
        rows
    }
    fn report(&self) -> Vec<Row> {
        let s = &self.center.account.stats;
        let mut rows = self.account_info();
        rows.push(info(format!(
            "Week · {}    Total · {}",
            metric(s.week()),
            metric(s.completed_count)
        )));
        if let Some(trend) = &s.karma_trend {
            rows.push(info(format!("Karma trend · {trend}")));
        }
        if s.days_items.is_empty() {
            rows.push(info("Daily statistics unavailable"));
        }
        let max = s.days_items.iter().map(|d| d.total_completed).max().unwrap_or(1).max(1);
        for d in &s.days_items {
            rows.push(info(format!(
                "{}  {:>4}  {}",
                d.date,
                d.total_completed,
                "▰".repeat((d.total_completed.saturating_mul(20) / max) as usize)
            )));
        }
        if let Some(day) = s.today() {
            rows.push(info("── By project today"));
            for p in &day.items {
                let id = p.id.as_str().map_or_else(|| p.id.to_string(), str::to_owned);
                let name = self
                    .state
                    .projects
                    .iter()
                    .find(|v| v.remote_id == id)
                    .map_or(id.as_str(), |v| v.name.as_str());
                rows.push(info(format!("{name} · {}", p.completed)));
            }
        }
        rows.push(action("Retry"));
        rows
    }
    pub(super) fn center_rows(&self) -> Vec<Row> {
        let c = &self.center;
        match c.layer.page.as_str() {
            "Menu" => self.menu_rows(),
            "Settings" => self.settings_rows(),
            "About" => self.about_rows(),
            "Profile" => self.profile_rows(),
            "Reporting" => self.report(),
            "Workspaces" => {
                let mut rows = vec![action("Create team")];
                rows.extend(self.account_info());
                if c.account.teams.is_empty() {
                    rows.push(info("No teams returned"));
                }
                for t in &c.account.teams {
                    rows.push(Row::new(
                        format!(
                            "{} · {} · Pin in menu (session only)",
                            t.name,
                            t.role.as_deref().unwrap_or("Role unavailable")
                        ),
                        format!("Pin {}", t.key()),
                    ));
                    if t.role.as_deref() == Some("GUEST") {
                        rows.push(info("Guest · invitations unavailable"));
                    } else {
                        rows.push(Row::new(
                            format!("Invite by email · {}", t.name),
                            format!("Invite {}", t.key()),
                        ));
                    }
                }
                rows.push(action("Retry"));
                rows
            }
            "Export" => vec![
                action("Plain text"),
                action("Markdown"),
                action("Print"),
                info(format!(
                    "{} active tasks · Documents/Minimalist",
                    self.state.tasks.len()
                )),
                info("Printing requires the system lp command."),
            ],
            "Integrations" => self.link_rows(),
            "Link" => self.link_form(),
            "Changelog" => {
                let width = c.layer.width.max(1);
                let mut result = Vec::new();
                for line in CHANGELOG.lines() {
                    let mut part = String::new();
                    for (index, ch) in line.chars().enumerate() {
                        if index > 0 && index % width == 0 {
                            result.push(info(std::mem::take(&mut part)));
                        }
                        part.push(ch);
                    }
                    result.push(info(part));
                }
                result
            }
            _ => vec![],
        }
    }
    pub(in crate::ui::app_component) fn draw_center(&mut self, f: &mut Frame, area: Rect) {
        if area.is_empty() {
            return;
        }
        let theme = &self.config.theme;
        let style = Style::default().fg(theme.text).bg(theme.background);
        let selected = style.bg(theme.selection_bg).add_modifier(Modifier::BOLD);
        let header = format!(" [m] {} ▾ ", self.identity());
        let w = (header.chars().count() as u16).min(area.width / 2).min(30);
        let anchor = Rect::new(area.right() - w, area.y, w, 1);
        self.center.header = anchor;
        if !self.dialog.is_visible() && self.workspace.menu.is_none() {
            f.render_widget(Paragraph::new(header).style(theme.pane_title(false)), anchor);
        }
        if !self.center.prefix.is_empty() {
            let prefix = &self.center.prefix;
            let options = self
                .config
                .preferences
                .shortcuts
                .iter()
                .filter_map(|(name, s)| s.strip_prefix(&format!("{prefix} ")).map(|next| format!("{next} {name}")))
                .collect::<Vec<_>>()
                .join("   ");
            f.render_widget(Clear, Rect::new(area.x, area.bottom() - 1, area.width, 1));
            f.render_widget(
                Paragraph::new(format!(" {prefix} · {options}")).style(theme.pane_title(true)),
                Rect::new(area.x, area.bottom() - 1, area.width, 1),
            );
        }
        if self.center.layer.page.is_empty() {
            return;
        }
        self.center.layer.width = usize::from(area.width.saturating_sub(7));
        let rows = self.center_rows();
        let c = &mut self.center;
        let l = &mut c.layer;
        l.hits.clear();
        let overlay = l.confirm.is_some() || l.edit.is_some();
        let menu = l.page == "Menu" && !overlay;
        let body = if menu {
            let width = area.width.min(49);
            let y = if area.height > 5 { area.y + 1 } else { area.y };
            Rect::new(
                area.right() - width,
                y,
                width,
                (rows.len() as u16 + 3).min(area.bottom() - y),
            )
        } else {
            area
        };
        f.render_widget(Clear, body);
        f.render_widget(Block::default().style(style), body);
        let settings = l.page == "Settings" && !overlay;
        let nav_width = if settings && body.width >= 54 { 23 } else { 0 };
        let [nav, content] = Layout::horizontal([Constraint::Length(nav_width), Constraint::Min(0)]).areas(body);
        let panel = |title: String, active: bool| {
            Block::bordered()
                .title(title)
                .title_style(theme.pane_title(active))
                .border_type(if active && theme.thick_focus {
                    BorderType::Thick
                } else {
                    BorderType::Plain
                })
                .border_style(style.fg(if active { theme.accent } else { theme.border }))
                .style(style.bg(theme.pane_surface(active)))
        };
        let nav_only = settings && l.nav && nav_width == 0;
        if settings && (!nav.is_empty() || nav_only) {
            let nav = if nav_only { body } else { nav };
            let b = panel(" Settings ".into(), l.nav);
            let inside = b.inner(nav);
            f.render_widget(b, nav);
            let n = inside.height.saturating_sub(1) as usize;
            let start = (l.category + 1).saturating_sub(n);
            for (y, (i, name)) in CATEGORIES.iter().enumerate().skip(start).take(n).enumerate() {
                let r = Rect::new(inside.x, inside.y + y as u16, inside.width, 1);
                f.render_widget(
                    Paragraph::new(format!(" {name}")).style(if i == l.category { selected } else { style }),
                    r,
                );
                l.hits.push((r, format!("Category {i}")));
            }
        }
        if nav_only {
            let cross = Rect::new(body.right().saturating_sub(4), body.y, body.width.min(3), 1);
            f.render_widget(Paragraph::new(" × ").style(selected), cross);
            l.hits.push((cross, "Cancel".into()));
            return;
        }
        let title = if settings {
            format!(" Settings / {} ", CATEGORIES[l.category])
        } else if overlay {
            " Review ".into()
        } else {
            format!(" {} ", l.page)
        };
        let b = panel(title, !l.nav || overlay);
        let inner = b.inner(content);
        f.render_widget(b, content);
        if inner.is_empty() {
            return;
        }
        let close = Rect::new(
            content.right().saturating_sub(4).max(content.x),
            content.y,
            content.width.min(3),
            1,
        );
        f.render_widget(Paragraph::new(" × ").style(selected), close);
        l.hits.push((close, "Cancel".into()));
        let [main, foot] = Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(inner);
        let preview = settings && main.width >= 80 && matches!(l.category, 0..=5);
        let [main, sample] =
            Layout::horizontal([Constraint::Min(0), Constraint::Length(if preview { 32 } else { 0 })]).areas(main);
        if preview {
            let help = match l.category {
                0 => "Pick a preset or enter #RRGGBB. Choose custom to restore saved colors.",
                1 => {
                    "Widths use columns. A nonzero percentage overrides a fixed width. Stack height is a share of rows."
                }
                2 => "Details follows the selected task. Fields here change local display only.",
                3 => "Enter a startup view or project name. Space also completes the selected task.",
                4 => "Enter edits a shortcut. Try O K or Ctrl+P. Ctrl+U clears the field. Conflicts are rejected.",
                _ => "Intervals use minutes. Zero disables automatic sync. These options are local only.",
            };
            let b = panel(" Live preview ".into(), true);
            let sample_inner = b.inner(sample);
            f.render_widget(b, sample);
            let lines = vec![
                ratatui::text::Line::styled(" ▌  Selected task", selected),
                ratatui::text::Line::styled("    #Project   @label", style.fg(theme.info)),
                ratatui::text::Line::styled("    ✓ Saved", style.fg(theme.success)),
                ratatui::text::Line::raw(""),
                ratatui::text::Line::styled(help, style.fg(theme.text_muted)),
            ];
            f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), sample_inner);
        }

        if overlay {
            let (text, button) = if let Some(e) = &l.edit {
                let tail = e
                    .value
                    .chars()
                    .rev()
                    .take(main.width.saturating_sub(3) as usize)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect::<String>();
                (
                    format!(
                        "{}\n\n {tail}▏\n\nCtrl+U clear · Backspace erase\nColors: #RRGGBB · Sequences: O S or Ctrl+P",
                        e.field
                    ),
                    "Apply",
                )
            } else {
                let (title, job) = l.confirm.as_ref().unwrap();
                let details = match job {
                    Job::Chat(text) => text.as_str(),
                    Job::Mcp => external::MCP,
                    _ => "",
                };
                (format!("{title}\n\n{details}"), "Confirm")
            };
            let [text_area, buttons] = Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(main);
            let lines = text
                .lines()
                .map(|s| s.chars().count().max(1).div_ceil(main.width.max(1) as usize))
                .sum::<usize>();
            l.offset = l.offset.min(lines.saturating_sub(1));
            f.render_widget(
                Paragraph::new(text)
                    .wrap(Wrap { trim: false })
                    .scroll((l.offset as u16, 0))
                    .style(style),
                text_area,
            );
            let [yes, no] = Layout::horizontal([Constraint::Percentage(50); 2]).areas(buttons);
            for (r, id) in [(yes, button), (no, "Cancel")] {
                f.render_widget(Paragraph::new(id).centered().style(theme.pane_title(id != "Cancel")), r);
                l.hits.push((r, id.into()));
            }
        } else {
            l.index = l.index.min(rows.len().saturating_sub(1));
            let n = main.height as usize;
            let start = (l.index + 1).saturating_sub(n);
            for (y, (i, row)) in rows.iter().enumerate().skip(start).take(n).enumerate() {
                let r = Rect::new(main.x, main.y + y as u16, main.width, 1);
                let active = i == l.index && !l.nav;
                let marker = if row.id.starts_with('/') {
                    "− +"
                } else if active {
                    " ▸ "
                } else {
                    "   "
                };
                let mut line = if active {
                    selected
                } else if row.id.is_empty() {
                    style.fg(theme.text_muted)
                } else {
                    style
                };
                if row.id.starts_with("/theme/") && row.label.contains('#') {
                    line = line.add_modifier(Modifier::BOLD);
                }
                f.render_widget(Paragraph::new(format!("{marker} {}", row.label)).style(line), r);
                if row.id.starts_with("/theme/") && r.width > 28 {
                    if let Some(color) = row
                        .label
                        .split_whitespace()
                        .last()
                        .and_then(|s| s.parse::<ratatui::style::Color>().ok())
                    {
                        f.render_widget(
                            Paragraph::new("    ").style(Style::default().bg(color)),
                            Rect::new(r.right() - 5, r.y, 4, 1),
                        );
                    }
                }
                l.hits.push((r, format!("Row {i}")));
            }
        }
        let hint = if !c.note.is_empty() {
            c.note.as_str()
        } else if overlay {
            "Enter apply · Esc cancel"
        } else if settings {
            "Tab panels · ↑↓ choose · ←/→ adjust · Enter edit · Esc close"
        } else {
            "↑↓ choose · Enter open · Esc close"
        };
        f.render_widget(Paragraph::new(hint).style(style.fg(theme.info)), foot);
    }
}
