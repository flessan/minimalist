//! Application-owned preferences. No backend credentials, task data or profile fields.
use crate::{config::Config, theme::Theme};
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, io::Write, path::Path};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Link {
    pub name: String,
    pub url: String,
    pub description: String,
    pub icon: String,
    pub enabled: bool,
}
impl Link {
    pub fn new(name: &str, url: &str) -> Self {
        Self {
            name: name.into(),
            url: url.into(),
            description: String::new(),
            icon: String::new(),
            enabled: true,
        }
    }
}
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Preferences {
    pub custom: Option<Theme>,
    pub links: Vec<Link>,
    pub shortcuts: BTreeMap<String, String>,
    pub timeout_ms: u64,
    pub confirm_delete: bool,
    pub checkboxes: bool,
    pub right_click: bool,
    pub reverse_scroll: bool,
    pub startup_sync: bool,
    pub automatic: bool,
    pub contextual_project: bool,
    pub spacious_rows: bool,
    pub panel_gaps: bool,
    pub strong_selection: bool,
    pub title_search: bool,
    pub support: String,
}
pub const COMMANDS: [(&str, &str); 9] = [
    ("Menu", ","),
    ("Profile", "O P"),
    ("Settings", "O S"),
    ("Workspaces", "O W"),
    ("Integrations", "O I"),
    ("Reporting", "G A"),
    ("Export", "Ctrl+P"),
    ("Sync", "O Y"),
    ("Logs", "G L"),
];
impl Default for Preferences {
    fn default() -> Self {
        Self {
            custom: None,
            links: vec![
                Link::new("ChatGPT", "https://chatgpt.com/"),
                Link::new("Todoist Web", "https://app.todoist.com/"),
            ],
            shortcuts: COMMANDS.into_iter().map(|(k, v)| (k.into(), v.into())).collect(),
            timeout_ms: 1100,
            confirm_delete: true,
            checkboxes: true,
            right_click: true,
            reverse_scroll: false,
            startup_sync: true,
            automatic: true,
            contextual_project: true,
            spacious_rows: false,
            panel_gaps: false,
            strong_selection: true,
            title_search: false,
            support: String::new(),
        }
    }
}
pub fn web_url(raw: &str) -> Result<reqwest::Url> {
    ensure!(
        raw.starts_with("https://") || raw.starts_with("http://"),
        "Only http:// and https:// URLs are allowed"
    );
    ensure!(
        !raw.chars().any(|c| c.is_control() || c.is_whitespace() || c == '\\'),
        "Invalid URL"
    );
    let url = reqwest::Url::parse(raw)?;
    ensure!(
        url.has_host() && url.username().is_empty() && url.password().is_none(),
        "Invalid host or embedded credentials"
    );
    Ok(url)
}
impl Config {
    pub(crate) fn check_preferences(&self) -> Result<()> {
        self.validate()?;
        let p = &self.preferences;
        ensure!((250..=5000).contains(&p.timeout_ms), "Timeout must be 250–5000 ms");
        ensure!(
            matches!(self.ui.theme_preset.as_str(), "custom" | "ansi" | "graphite"),
            "Invalid preset"
        );
        for l in &p.links {
            ensure!(!l.name.trim().is_empty(), "Link needs a name");
            web_url(&l.url)?;
        }
        if !p.support.is_empty() {
            web_url(&p.support)?;
        }
        let mut used: Vec<&str> = Vec::new();
        for (name, _) in COMMANDS {
            let seq = p.shortcuts.get(name).ok_or_else(|| anyhow::anyhow!("Missing {name}"))?;
            let parts = seq.split(' ').collect::<Vec<_>>();
            ensure!((1..=3).contains(&parts.len()), "Use one to three keys");
            for part in &parts {
                let c = part.strip_prefix("Ctrl+").unwrap_or(part);
                ensure!(c.len() == 1 && c.as_bytes()[0].is_ascii_graphic(), "Use O S or Ctrl+P");
                if c != *part {
                    ensure!(
                        c.as_bytes()[0].is_ascii_uppercase() && !"CHIJMZ".contains(c),
                        "Unsupported or reserved chord"
                    );
                }
            }
            let first = parts[0];
            if first.len() == 1 {
                let c = first.as_bytes()[0] as char;
                ensure!(
                    !(self.keybindings.assigned(c) || "jkKJHL?hpTtWwR".contains(c) || c == 'G' && parts.len() == 1),
                    "Conflict with workspace shortcut {c}"
                );
            }
            for other in &used {
                ensure!(
                    !prefix(seq, other) && !prefix(other, seq),
                    "Conflicting shortcut: {seq}"
                );
            }
            used.push(seq.as_str());
        }
        self.keybindings.check()?;
        Ok(())
    }
    pub(crate) fn backup_preferences(&self) -> Result<std::path::PathBuf> {
        let path = Self::get_xdg_config_dir()?.join(format!("preferences-{}.json", uuid::Uuid::new_v4()));
        self.store(&path)?;
        Ok(path)
    }
    pub(crate) fn persist(&self) -> Result<()> {
        self.store(&Self::get_xdg_config_dir()?.join("preferences.json"))
    }
    fn store(&self, path: &Path) -> Result<()> {
        self.check_preferences()?;
        let dir = path.parent().unwrap();
        fs::create_dir_all(dir)?;
        if path.try_exists()? && Self::read_preferences(path).is_err() {
            let backup = dir.join(format!("preferences-{}.bak", uuid::Uuid::new_v4()));
            fs::copy(path, backup)?;
        }
        let tmp = dir.join(format!(".prefs-{}.tmp", uuid::Uuid::new_v4()));
        let mut options = fs::OpenOptions::new();
        options.create_new(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let result = (|| -> Result<()> {
            let mut file = options.open(&tmp)?;
            file.write_all(&serde_json::to_vec_pretty(self)?)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&tmp, path)?;
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result
    }
    pub(crate) fn read_preferences(path: &Path) -> Result<Self> {
        let raw = fs::read(path)?;
        let value: serde_json::Value = serde_json::from_slice(&raw)?;
        ensure!(value.get("preferences").is_some(), "Not Minimalist preferences");
        let cfg: Self = serde_json::from_value(value)?;
        cfg.check_preferences()?;
        Ok(cfg)
    }
}
fn prefix(a: &str, b: &str) -> bool {
    a == b || b.strip_prefix(a).is_some_and(|s| s.starts_with(' '))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn isolated_atomic_preferences() {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let path = root.join("preferences.json");
        let mut cfg = Config::default();
        cfg.store(&path).unwrap();
        assert_eq!(Config::read_preferences(&path).unwrap().theme, cfg.theme);
        cfg.ui.sidebar_width = 34;
        cfg.store(&path).unwrap();
        assert_eq!(Config::read_preferences(&path).unwrap().ui.sidebar_width, 34);
        cfg.preferences.shortcuts.insert("Menu".into(), "O".into());
        assert!(cfg.store(&path).is_err());
        fs::write(&path, "invalid").unwrap();
        assert!(Config::read_preferences(&path).is_err());
        Config::default().store(&path).unwrap();
        assert_eq!(fs::read_dir(&root).unwrap().count(), 2);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn safe_links() {
        for invalid in [
            "javascript:alert(1)",
            "file:///etc/passwd",
            "https://a:b@site.org/",
            "https://a\ncmd",
        ] {
            assert!(web_url(invalid).is_err());
        }
        assert!(web_url("https://example.org/?q=x&y=2").is_ok());
    }
}
