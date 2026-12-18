use super::*;
use crate::preferences::COMMANDS;
use serde_json::{json, Value};
const APPEARANCE: &[&str] = &[
    "/ui/theme_preset",
    "/ui/icon_mode",
    "/preferences/strong_selection",
    "/theme/thick_focus",
    "/theme/filled_titles",
    "/theme/accent",
    "/theme/success",
    "/theme/danger",
    "/theme/warning",
    "/theme/info",
    "/theme/text",
    "/theme/text_muted",
    "/theme/border",
    "/theme/border_dim",
    "/theme/selection_bg",
    "/theme/active_surface",
    "/theme/background",
];
const WORKSPACE: &[&str] = &[
    "/ui/layout",
    "/ui/sidebar_visible",
    "/ui/show_tasks",
    "/ui/show_preview",
    "/ui/sidebar_width",
    "/ui/preview_width",
    "/ui/stack_percent",
    "/ui/sidebar_percent",
    "/ui/inspector_percent",
    "/ui/show_status_bar",
    "/ui/show_footer",
    "/preferences/panel_gaps",
];
const PANELS: &[&str] = &[
    "/ui/preview_description",
    "/ui/preview_labels",
    "/ui/preview_subtasks",
    "/display/show_project_colors",
    "/display/show_descriptions",
    "/display/show_labels",
    "/display/show_durations",
];
const BEHAVIOR: &[&str] = &[
    "/keybindings/toggle_done",
    "/preferences/confirm_delete",
    "/ui/default_project",
    "/preferences/contextual_project",
    "/preferences/checkboxes",
    "/preferences/title_search",
    "/preferences/spacious_rows",
];
const INPUT: &[&str] = &[
    "/ui/mouse_enabled",
    "/preferences/right_click",
    "/preferences/reverse_scroll",
    "/preferences/timeout_ms",
];
const SYNC: &[&str] = &[
    "/preferences/automatic",
    "/sync/auto_sync_interval_minutes",
    "/preferences/startup_sync",
];
fn setting(path: &str, raw: &Value) -> Row {
    let name = path.rsplit('/').next().unwrap_or_default();
    let v = raw.pointer(path).unwrap_or(&Value::Null);
    let value = match v {
        Value::Bool(b) => if *b { "On" } else { "Off" }.into(),
        Value::String(s) => s.clone(),
        _ => v.to_string(),
    };
    let unit = if name.ends_with("width") {
        " columns"
    } else if name.ends_with("percent") {
        "%"
    } else if name.ends_with("minutes") {
        " min"
    } else if name.ends_with("_ms") {
        " ms"
    } else {
        ""
    };
    let label = match name {
        "default_project" => "Startup view / project",
        "contextual_project" => "New tasks use current project",
        "spacious_rows" => "Extra row between tasks",
        "panel_gaps" => "Outer panel gaps",
        "strong_selection" => "High contrast selection",
        "title_search" => "Search titles only",
        "automatic" => "Automatic sync",
        "thick_focus" => "Thick focused borders",
        "filled_titles" => "Filled panel titles",
        "active_surface" => "Active background",
        "background" => "Inactive background",
        "checkboxes" => "Click checkbox to complete",
        "support" => "Support URL",
        other => other,
    };
    Row::new(format!("{}   {value}{unit}", label.replace('_', " ")), path)
}
fn cycle(options: &[&str], old: &Value, delta: i32) -> Value {
    let pos = options.iter().position(|s| old == *s).unwrap_or(0) as i32;
    json!(options[(pos + delta).rem_euclid(options.len() as i32) as usize])
}
impl AppComponent {
    pub(super) fn settings_rows(&self) -> Vec<Row> {
        let raw = serde_json::to_value(&self.config).expect("serializable preferences");
        let ci = self.center.layer.category;
        let fields = match ci {
            0 => APPEARANCE,
            1 => WORKSPACE,
            2 => PANELS,
            3 => BEHAVIOR,
            4 => INPUT,
            5 => SYNC,
            6 => return self.link_rows(),
            7 => return self.profile_rows(),
            _ => return self.about_rows(),
        };
        let mut rows: Vec<_> = fields.iter().map(|p| setting(p, &raw)).collect();
        match ci {
            0 => {
                rows.push(Row::new("Back up preferences", "Backup"));
                rows.push(Row::new("Reset all preferences…", "Reset"));
            }
            1 => {
                rows.push(Row::new("Reset layout", "Reset layout"));
                rows.push(Row::new("Restore last saved layout", "Restore layout"));
            }
            4 => {
                for (name, _) in COMMANDS {
                    rows.push(setting(&format!("/preferences/shortcuts/{name}"), &raw));
                }
                if let Some(keys) = raw["keybindings"].as_object() {
                    for k in keys.keys() {
                        rows.push(setting(&format!("/keybindings/{k}"), &raw));
                    }
                }
            }
            5 => {
                rows.push(Row::new(self.sync_label(), ""));
                rows.push(Row::new("Sync now", "Sync"));
            }
            _ => {}
        }
        rows
    }
    pub(super) fn link_rows(&self) -> Vec<Row> {
        let mut rows = vec![
            Row::new("Ask ChatGPT about selected task", "Ask"),
            Row::new("Todoist MCP · setup and copy endpoint", "MCP"),
            Row::new("+ Add browser link", "New link"),
        ];
        for (i, l) in self.config.preferences.links.iter().enumerate() {
            if l.enabled {
                rows.push(Row::new(
                    format!("{} {}   {}", l.icon, l.name, l.description),
                    format!("Open:{i}"),
                ));
            }
            rows.push(Row::new(
                format!("Edit {}{}", l.name, if l.enabled { "" } else { " · disabled" }),
                format!("Edit:{i}"),
            ));
        }
        rows
    }
    pub(super) fn link_form(&self) -> Vec<Row> {
        let Some((i, l)) = &self.center.layer.link else {
            return vec![];
        };
        let mut rows = vec![
            Row::new(format!("Name  {}", l.name), "Name"),
            Row::new(format!("URL  {}", l.url), "URL"),
            Row::new(format!("Description  {}", l.description), "Description"),
            Row::new(format!("Icon  {}", l.icon), "Icon"),
            Row::new(format!("Enabled  {}", l.enabled), "Enabled"),
            Row::new("Save link", "Save link"),
        ];
        if *i < self.config.preferences.links.len() {
            for action in ["Move up", "Move down", "Remove link"] {
                rows.push(Row::new(action, action));
            }
        }
        rows
    }
    pub(super) fn apply_settings(&mut self, cfg: Config) {
        if let Err(e) = cfg.persist() {
            self.center.note = e.to_string();
            return;
        }
        self.config = cfg;
        self.workspace.detail = false;
        self.sidebar_visible = self.config.ui.sidebar_visible;
        self.dialog.keys = self.config.keybindings.clone();
        self.sync_component_data();
        self.center.layer.edit = None;
        self.center.note = "Saved · preferences.json".into();
        if self.last_sync_attempt.is_none() {
            self.last_sync_attempt = Some(Instant::now());
        }
    }
    fn set_value(&mut self, path: &str, value: Value) {
        let mut raw = serde_json::to_value(&self.config).unwrap();
        let Some(slot) = raw.pointer_mut(path) else {
            return;
        };
        *slot = value;
        let Ok(mut cfg) = serde_json::from_value::<Config>(raw) else {
            self.center.note = "Invalid value · use a single printable key or #RRGGBB".into();
            return;
        };
        if path == "/ui/theme_preset" {
            if self.config.ui.theme_preset == "custom" {
                cfg.preferences.custom = Some(self.config.theme.clone());
            }
            cfg.theme = match cfg.ui.theme_preset.as_str() {
                "graphite" => theme::Theme::default(),
                "ansi" => theme::Theme::ansi(),
                _ => cfg.preferences.custom.clone().unwrap_or_default(),
            };
        }
        if path.starts_with("/theme/") {
            if self.config.ui.theme_preset != "custom" {
                let mut custom = serde_json::to_value(cfg.preferences.custom.clone().unwrap_or_default()).unwrap();
                let key = path.trim_start_matches("/theme/");
                custom[key] = serde_json::to_value(&cfg.theme).unwrap()[key].clone();
                cfg.theme = serde_json::from_value(custom).unwrap();
            }
            cfg.ui.theme_preset = "custom".into();
            cfg.preferences.custom = Some(cfg.theme.clone());
        }
        if path == "/ui/sidebar_width" {
            cfg.ui.sidebar_percent = 0;
        }
        if path == "/ui/preview_width" {
            cfg.ui.inspector_percent = 0;
        }
        if path == "/preferences/automatic" && cfg.preferences.automatic && cfg.sync.auto_sync_interval_minutes == 0 {
            cfg.sync.auto_sync_interval_minutes = 5;
        }
        if path == "/sync/auto_sync_interval_minutes" {
            cfg.preferences.automatic = cfg.sync.auto_sync_interval_minutes != 0;
        }
        self.apply_settings(cfg);
    }
    pub(super) fn control(&mut self, id: &str, delta: i32) {
        let mut cfg = self.config.clone();
        if id.starts_with('/') {
            let raw = serde_json::to_value(&cfg).unwrap();
            let Some(v) = raw.pointer(id) else {
                return;
            };
            let value = match id {
                "/ui/layout" => cycle(&["auto", "columns", "master-stack", "single"], v, delta),
                "/ui/theme_preset" => cycle(&["custom", "graphite", "ansi"], v, delta),
                "/ui/icon_mode" => cycle(&["unicode", "plain"], v, delta),
                _ if v.is_boolean() => json!(!v.as_bool().unwrap()),
                _ if v.is_number() => {
                    json!(v.as_i64().unwrap() + i64::from(delta) * if id.ends_with("_ms") { 100 } else { 1 })
                }
                _ => {
                    self.center.edit(id, v.as_str().unwrap_or_default().into());
                    return;
                }
            };
            self.set_value(id, value);
            return;
        }
        let c = &mut self.center;
        if let Some(i) = id.strip_prefix("Open:").and_then(|s| s.parse::<usize>().ok()) {
            if let Some(l) = cfg.preferences.links.get(i).filter(|l| l.enabled) {
                c.open(l.url.clone());
            }
            return;
        }
        if let Some(i) = id.strip_prefix("Edit:").and_then(|s| s.parse::<usize>().ok()) {
            if let Some(l) = cfg.preferences.links.get(i) {
                c.show("Link");
                c.layer.link = Some((i, l.clone()));
            }
            return;
        }
        match id {
            "Reset" => c.confirm(
                "Reset all local preferences, including links and shortcuts?",
                Job::Reset,
            ),
            "Restore layout" | "Reset layout" => {
                let layout = if id == "Restore layout" {
                    c.saved.clone()
                } else {
                    Default::default()
                };
                cfg.ui.copy_layout(&layout);
                self.apply_settings(cfg);
            }
            _ => {
                let Some((i, l)) = c.layer.link.clone() else {
                    return;
                };
                match id {
                    "Name" => c.edit(id, l.name),
                    "URL" => c.edit(id, l.url),
                    "Description" => c.edit(id, l.description),
                    "Icon" => c.edit(id, l.icon),
                    "Enabled" => {
                        if let Some((_, link)) = &mut c.layer.link {
                            link.enabled = !link.enabled;
                        }
                    }
                    "Remove link" => c.confirm("Remove this link?", Job::Remove(i)),
                    "Move up" | "Move down" | "Save link" => {
                        let links = &mut cfg.preferences.links;
                        if i == links.len() {
                            links.push(l);
                        } else {
                            links[i] = l;
                        }
                        if id == "Move up" && i > 0 {
                            links.swap(i, i - 1);
                        }
                        if id == "Move down" && i + 1 < links.len() {
                            links.swap(i, i + 1);
                        }
                        if let Err(e) = cfg.check_preferences() {
                            c.note = e.to_string();
                            return;
                        }
                        c.show("Integrations");
                        self.apply_settings(cfg);
                    }
                    _ => {}
                }
            }
        }
    }
    pub(super) fn commit_editor(&mut self) {
        let c = &mut self.center;
        let Some(edit) = &c.layer.edit else {
            return;
        };
        let field = edit.field.clone();
        let text = edit.value.trim().to_owned();
        if field.starts_with("/theme/")
            && !(text.starts_with('#') && text.len() == 7 && text[1..].bytes().all(|b| b.is_ascii_hexdigit()))
        {
            c.note = "Expected #RRGGBB".into();
            return;
        }
        if field.starts_with('/') {
            self.set_value(&field, json!(text));
            return;
        }
        if field == "Team name" {
            if text.is_empty() {
                c.note = "Enter a team name".into();
                return;
            }
            c.confirm(
                &format!("Create team {text} on Todoist?"),
                Job::Remote(Request::Create(text)),
            );
            return;
        }
        if let Some(id) = field.strip_prefix("Invite ") {
            if !valid_email(&text) {
                c.note = "Invalid email address".into();
                return;
            }
            let Some(team) = c.account.teams.iter().find(|t| t.key() == id) else {
                c.note = "Team unavailable".into();
                return;
            };
            c.confirm(
                &format!("Invite {text} to {}?", team.name),
                Job::Remote(Request::Invite(id.into(), text)),
            );
            return;
        }
        if let Some((_, l)) = &mut c.layer.link {
            match field.as_str() {
                "Name" => l.name = text,
                "URL" => l.url = text,
                "Icon" => l.icon = text,
                "Description" => l.description = text,
                _ => {}
            }
        }
        c.layer.edit = None;
    }
}
