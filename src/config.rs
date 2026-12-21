//! Configuration management for Minimalist
//!
//! This module handles loading, parsing, and validation of configuration files.

use crate::constants::{CONFIG_GENERATED, SIDEBAR_DEFAULT_WIDTH, SIDEBAR_MAX_WIDTH, SIDEBAR_MIN_WIDTH};
use crate::theme::{RawTheme, Theme, ThemeWarning};
use crate::utils::datetime;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Main configuration structure
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Config {
    pub preferences: crate::preferences::Preferences,
    pub ui: UiConfig,
    pub sync: SyncConfig,
    pub display: DisplayConfig,
    pub logging: LoggingConfig,
    pub theme: Theme,
    pub keybindings: Keybindings,
    #[serde(skip)]
    pub shortcut_warnings: Vec<String>,
}

/// Mirrors [`Config`], but with `theme` left unvalidated so a malformed color value
/// doesn't fail the whole config load. Used only by [`Config::load_from_file`].
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
struct RawConfig {
    ui: UiConfig,
    sync: SyncConfig,
    display: DisplayConfig,
    logging: LoggingConfig,
    theme: RawTheme,
    keybindings: std::collections::BTreeMap<String, toml::Value>,
}

/// UI configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct UiConfig {
    /// Default project to open on startup
    /// Options: "inbox", "today", "tomorrow", "upcoming", or a project name
    pub default_project: String,
    /// Enable mouse support
    pub mouse_enabled: bool,
    /// Sidebar width in columns
    pub sidebar_width: u16,
    /// Show sidebar on startup
    #[serde(alias = "show_sidebar")]
    pub sidebar_visible: bool,
    pub theme_preset: String,
    pub stack_percent: u16,
    pub sidebar_percent: u16,
    pub inspector_percent: u16,
    pub layout: String,
    pub preview_width: u16,
    pub show_preview: bool,
    pub show_tasks: bool,
    pub show_status_bar: bool,
    pub show_footer: bool,
    pub icon_mode: String,
    pub preview_description: bool,
    pub preview_labels: bool,
    pub preview_subtasks: bool,
}

/// Sync configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SyncConfig {
    /// Auto-sync interval in minutes (0 = disabled, manual sync only)
    pub auto_sync_interval_minutes: u64,
}

/// Display configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct DisplayConfig {
    /// Date format for task due dates
    pub date_format: String,
    /// Time format for datetime fields
    pub time_format: String,
    /// Show task descriptions in list view
    pub show_descriptions: bool,
    /// Show task durations
    pub show_durations: bool,
    /// Show task labels
    pub show_labels: bool,
    #[serde(skip)]
    pub plain_icons: bool,
    pub show_project_colors: bool,
}

/// Logging configuration
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct LoggingConfig {
    /// Enable logging
    pub enabled: bool,
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            default_project: "today".to_string(),
            mouse_enabled: true,
            sidebar_width: SIDEBAR_DEFAULT_WIDTH,
            sidebar_visible: true,
            theme_preset: "custom".into(),
            stack_percent: 37,
            sidebar_percent: 0,
            inspector_percent: 0,
            layout: "master-stack".into(),
            preview_width: 38,
            show_preview: true,
            show_tasks: true,
            show_status_bar: true,
            show_footer: true,
            icon_mode: "unicode".into(),
            preview_description: true,
            preview_labels: true,
            preview_subtasks: true,
        }
    }
}

impl Default for SyncConfig {
    fn default() -> Self {
        Self {
            auto_sync_interval_minutes: 5,
        }
    }
}

impl Default for DisplayConfig {
    fn default() -> Self {
        Self {
            date_format: datetime::TODOIST_DATE_FORMAT.to_string(),
            time_format: "%H:%M".to_string(),
            show_descriptions: true,
            show_durations: true,
            show_labels: true,
            plain_icons: false,
            show_project_colors: false,
        }
    }
}

impl Config {
    /// Load configuration from file or return defaults.
    ///
    /// Returns any [`ThemeWarning`]s produced by falling back to default colors for
    /// individual `[theme]` values that were missing, malformed, or the wrong type.
    pub fn load() -> Result<(Self, Vec<ThemeWarning>)> {
        let path = Self::get_xdg_config_dir()?.join("preferences.json");
        let corrupt = path.try_exists()?;
        if corrupt {
            if let Ok(cfg) = Self::read_preferences(&path) {
                return Ok((cfg, vec![]));
            }
        }
        let config_path = Self::find_config_file()?;

        let (mut config, warnings) = if let Some(path) = config_path {
            Self::load_from_file(path)?
        } else {
            (Self::default(), Vec::new())
        };
        if let Ok(dir) = Self::get_xdg_config_dir() {
            let path = dir.join("workspace.toml");
            if path.exists() {
                let mut candidate = config.clone();
                let loaded = std::fs::read_to_string(path)
                    .ok()
                    .and_then(|s| toml::from_str::<WorkspaceSettings>(&s).ok());
                if let Some(settings) = loaded {
                    settings.apply(&mut candidate.ui);
                    if candidate.validate().is_ok() {
                        config = candidate;
                    } else {
                        config.shortcut_warnings.push("Ignoring invalid workspace dimensions".into());
                    }
                } else {
                    config.shortcut_warnings.push("Ignoring unreadable workspace.toml".into());
                }
            }
        }
        if corrupt {
            config.shortcut_warnings.push(
                "preferences.json could not be read. Using legacy TOML settings (or built-in defaults) for this launch; the file is kept and backed up on your next settings save."
                    .into(),
            );
        }
        Ok((config, warnings))
    }

    /// Load configuration from a specific file.
    ///
    /// The `[ui]`, `[sync]`, `[display]`, and `[logging]` sections are parsed strictly, same
    /// as before — a malformed value there still fails the whole load. The `[theme]` section
    /// is parsed leniently: any color that's missing, malformed, or the wrong type falls
    /// back to its built-in default rather than failing the load, and is reported as a
    /// [`ThemeWarning`] instead.
    pub fn load_from_file<P: AsRef<Path>>(path: P) -> Result<(Self, Vec<ThemeWarning>)> {
        let content = std::fs::read_to_string(&path)
            .with_context(|| format!("Failed to read config file: {}", path.as_ref().display()))?;

        let raw: RawConfig = toml::from_str(&content)
            .with_context(|| format!("Failed to parse config file: {}", path.as_ref().display()))?;

        let (mut theme, warnings) = Theme::from_raw(raw.theme, &content);
        let custom = theme.clone();
        match raw.ui.theme_preset.as_str() {
            "graphite" => theme = Theme::default(),
            "ansi" => theme = Theme::ansi(),
            "custom" => {}
            _ => anyhow::bail!("ui.theme_preset: use custom, graphite or ansi"),
        }

        let (keybindings, shortcut_warnings) = Keybindings::load(raw.keybindings);
        let config = Config {
            preferences: crate::preferences::Preferences {
                custom: Some(custom),
                ..Default::default()
            },
            keybindings,
            shortcut_warnings,
            ui: raw.ui,
            sync: raw.sync,
            display: raw.display,
            logging: raw.logging,
            theme,
        };

        config.validate()?;
        Ok((config, warnings))
    }

    /// Find configuration file in order of precedence
    fn find_config_file() -> Result<Option<PathBuf>> {
        // 1. Check current directory
        let current_dir_config = PathBuf::from("minimalist.toml");
        if current_dir_config.exists() {
            return Ok(Some(current_dir_config));
        }

        // 2. Check XDG config directory
        if let Some(config_dir) = dirs::config_dir() {
            let xdg_config = config_dir.join("minimalist").join("config.toml");
            if xdg_config.exists() {
                return Ok(Some(xdg_config));
            }
        }

        Ok(None)
    }

    /// Validate configuration values
    pub fn validate(&self) -> Result<()> {
        anyhow::ensure!(
            matches!(self.ui.icon_mode.as_str(), "unicode" | "plain"),
            "ui.icon_mode must be unicode or plain"
        );
        anyhow::ensure!(
            matches!(
                self.ui.layout.as_str(),
                "auto" | "split" | "columns" | "master-stack" | "single"
            ),
            "ui.layout must be auto, columns, master-stack, single or split"
        );
        anyhow::ensure!(
            (20..=100).contains(&self.ui.preview_width),
            "ui.preview_width must be 20–100 columns"
        );
        anyhow::ensure!(
            self.ui.show_tasks || self.ui.show_preview,
            "Enable at least one of ui.show_tasks or ui.show_preview"
        );
        anyhow::ensure!(
            self.ui.sidebar_percent <= 45
                && self.ui.inspector_percent <= 50
                && (20..=70).contains(&self.ui.stack_percent),
            "Invalid pane percentages (sidebar 0–45, inspector 0–50, stack 20–70)"
        );
        // Validate UI settings
        if self.ui.sidebar_width < SIDEBAR_MIN_WIDTH || self.ui.sidebar_width > SIDEBAR_MAX_WIDTH {
            anyhow::bail!(
                "sidebar_width must be between {} and {} columns, got {}",
                SIDEBAR_MIN_WIDTH,
                SIDEBAR_MAX_WIDTH,
                self.ui.sidebar_width
            );
        }

        // Validate default project
        let valid_projects = ["inbox", "today", "tomorrow", "upcoming"];
        if !valid_projects.contains(&self.ui.default_project.as_str()) {
            // If it's not a predefined value, assume it's a project ID
            // We could add more validation here if needed
        }

        // Validate sync interval
        if self.sync.auto_sync_interval_minutes > 1440 {
            anyhow::bail!("auto_sync_interval_minutes cannot exceed 1440 (24 hours)");
        }

        // Exercise the actual formatter: parsing a fixed ISO sample rejects valid custom layouts.
        use std::fmt::Write;
        let now = chrono::Local::now().naive_local();
        for (name, sample) in [
            ("date_format", now.date().format(&self.display.date_format)),
            ("time_format", now.time().format(&self.display.time_format)),
        ] {
            let mut output = String::new();
            anyhow::ensure!(
                write!(output, "{sample}").is_ok() && !output.trim().is_empty(),
                "Invalid {name}"
            );
        }
        Ok(())
    }

    /// Generate default configuration file
    pub fn generate_default_config<P: AsRef<Path>>(path: P) -> Result<()> {
        let config = Self::default();
        let toml_content = toml::to_string_pretty(&config).context("Failed to serialize default config")?;

        // Add header comment
        let header = format!(
            "# Minimalist Configuration File\n# Generated on {}\n\n",
            chrono::Local::now().format(datetime::TODOIST_DATE_FORMAT)
        );

        let full_content = header + &toml_content;

        // Ensure the parent directory exists
        if let Some(parent) = path.as_ref().parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("Failed to create config directory: {}", parent.display()))?;
        }

        use std::io::Write as _;
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?
            .write_all(full_content.as_bytes())
            .with_context(|| format!("Failed to write config file: {}", path.as_ref().display()))?;

        println!("{}: {}", CONFIG_GENERATED, path.as_ref().display());
        Ok(())
    }

    /// Get the XDG config directory path
    pub fn get_xdg_config_dir() -> Result<PathBuf> {
        dirs::config_dir()
            .ok_or_else(|| anyhow::anyhow!("Could not determine config directory"))
            .map(|dir| dir.join("minimalist"))
    }

    /// Get the default config file path
    pub fn get_default_config_path() -> Result<PathBuf> {
        Ok(Self::get_xdg_config_dir()?.join("config.toml"))
    }
}

const BINDINGS: &[(&str, char)] = &[
    ("toggle_done", 'x'),
    ("undo", 'u'),
    ("focus_next", ']'),
    ("focus_previous", '['),
    ("layout_next", 'z'),
    ("reset_layout", '0'),
    ("grow", '+'),
    ("shrink", '-'),
    ("toggle_inspector", 'i'),
    ("save_layout", 'S'),
    ("quit", 'q'),
    ("search", '/'),
    ("create_task", 'a'),
    ("edit_task", 'e'),
    ("delete_task", 'd'),
    ("refresh", 'r'),
    ("toggle_sidebar", 'b'),
    ("preview", 'v'),
    ("menu", 'M'),
    ("create_project", 'A'),
    ("edit_entry", 'E'),
    ("delete_entry", 'D'),
];
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Keybindings(std::collections::BTreeMap<String, char>);
impl Default for Keybindings {
    fn default() -> Self {
        Self(BINDINGS.iter().map(|&(name, c)| (name.into(), c)).collect())
    }
}
impl Keybindings {
    fn load(raw: std::collections::BTreeMap<String, toml::Value>) -> (Self, Vec<String>) {
        let mut result = Self::default();
        let mut warnings = Vec::new();
        for (name, value) in raw {
            let Some(&old) = result.0.get(&name) else {
                warnings.push(format!("Unknown shortcut: {name}"));
                continue;
            };
            let key = value.as_str().and_then(|s| s.parse::<char>().ok());
            match key {
                Some(c) if c == old => {}
                Some(c)
                    if c.is_ascii_graphic()
                        && !"mjkKJHL?hpGtTwWR".contains(c)
                        && !BINDINGS.iter().any(|&(_, k)| k == c)
                        && !result.0.values().any(|&k| k == c) =>
                {
                    result.0.insert(name, c);
                }
                _ => warnings.push(format!("Invalid or reserved keybindings.{name}; using {old}")),
            }
        }
        (result, warnings)
    }
    pub(crate) fn assigned(&self, c: char) -> bool {
        self.0.values().any(|k| *k == c)
    }
    pub(crate) fn check(&self) -> Result<()> {
        let (keys, warnings) = Self::load(
            self.0
                .iter()
                .map(|(k, v)| (k.clone(), toml::Value::String(v.to_string())))
                .collect(),
        );
        anyhow::ensure!(warnings.is_empty() && self.0 == keys.0, "Conflicting or reserved key");
        Ok(())
    }
    pub fn key(&self, canonical: char) -> char {
        BINDINGS
            .iter()
            .find(|&&(_, k)| k == canonical)
            .and_then(|(name, _)| self.0.get(*name))
            .copied()
            .unwrap_or(canonical)
    }
    pub fn resolve(&self, input: char) -> Option<char> {
        if let Some(&(_, canonical)) = BINDINGS.iter().find(|&&(_, k)| self.key(k) == input) {
            return Some(canonical);
        }
        (!BINDINGS.iter().any(|&(_, c)| c == input)).then_some(input)
    }
}

/// Only these settings may be saved interactively. Never serialize over config.toml.
#[derive(Serialize, Deserialize)]
struct WorkspaceSettings {
    layout: String,
    sidebar_visible: bool,
    show_preview: bool,
    sidebar_width: u16,
    preview_width: u16,
    sidebar_percent: u16,
    inspector_percent: u16,
    stack_percent: u16,
}
impl WorkspaceSettings {
    fn apply(self, ui: &mut UiConfig) {
        ui.layout = self.layout;
        ui.sidebar_visible = self.sidebar_visible;
        ui.show_preview = self.show_preview;
        ui.sidebar_width = self.sidebar_width;
        ui.preview_width = self.preview_width;
        ui.sidebar_percent = self.sidebar_percent;
        ui.inspector_percent = self.inspector_percent;
        ui.stack_percent = self.stack_percent;
    }
}
impl UiConfig {
    pub(crate) fn save_workspace(&self) -> Result<()> {
        let settings = WorkspaceSettings {
            layout: self.layout.clone(),
            sidebar_visible: self.sidebar_visible,
            show_preview: self.show_preview,
            sidebar_width: self.sidebar_width,
            preview_width: self.preview_width,
            sidebar_percent: self.sidebar_percent,
            inspector_percent: self.inspector_percent,
            stack_percent: self.stack_percent,
        };
        let dir = Config::get_xdg_config_dir()?;
        std::fs::create_dir_all(&dir)?;
        let temp = dir.join(format!("workspace-{}.tmp", uuid::Uuid::new_v4()));
        std::fs::write(&temp, toml::to_string(&settings)?)?;
        std::fs::rename(temp, dir.join("workspace.toml"))?;
        Ok(())
    }
}
impl UiConfig {
    pub(crate) fn copy_layout(&mut self, other: &Self) {
        self.sidebar_width = other.sidebar_width;
        self.preview_width = other.preview_width;
        self.layout.clone_from(&other.layout);
        self.sidebar_visible = other.sidebar_visible;
        self.show_preview = other.show_preview;
        self.show_tasks = other.show_tasks;
        self.stack_percent = other.stack_percent;
        self.sidebar_percent = other.sidebar_percent;
        self.inspector_percent = other.inspector_percent;
        self.show_footer = other.show_footer;
        self.show_status_bar = other.show_status_bar;
    }
}
