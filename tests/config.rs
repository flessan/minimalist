use minimalist::config::Config;
use minimalist::utils::datetime;

#[test]
fn test_default_config() {
    let config = Config::default();
    assert_eq!(config.ui.default_project, "today");
    assert_eq!(config.sync.auto_sync_interval_minutes, 5);
    assert!(config.display.show_descriptions);
    assert!(!config.display.show_project_colors);
    assert!(!config.logging.enabled);
}

#[test]
fn test_config_validation() {
    let mut config = Config::default();

    // Valid config should pass
    assert!(config.validate().is_ok());

    // Invalid sidebar width should fail
    config.ui.sidebar_width = 10;
    assert!(config.validate().is_err());

    // Reset and test invalid sync interval
    config.ui.sidebar_width = 35;
    config.sync.auto_sync_interval_minutes = 2000;
    assert!(config.validate().is_err());
}

#[test]
fn test_config_serialization() {
    let config = Config::default();
    let toml_str = toml::to_string_pretty(&config).unwrap();
    assert!(toml_str.contains("default_project = \"today\""));
    assert!(toml_str.contains("auto_sync_interval_minutes = 5"));
}

#[test]
fn test_partial_config_deserialization() {
    // Test that partial TOML configs merge with defaults
    let partial_toml = r#"
[ui]
sidebar_width = 35

[logging]
enabled = true
"#;

    let config: Config = toml::from_str(partial_toml).unwrap();

    // Check that specified values are used
    assert_eq!(config.ui.sidebar_width, 35);
    assert!(config.logging.enabled);

    // Check that unspecified values use defaults
    assert_eq!(config.ui.default_project, "today"); // default value
    assert!(config.ui.mouse_enabled); // default value
    assert_eq!(config.sync.auto_sync_interval_minutes, 5); // default value
    assert_eq!(config.display.date_format, datetime::TODOIST_DATE_FORMAT); // default value
    assert!(config.display.show_descriptions); // default value
    assert!(!config.display.show_project_colors); // default value
}

#[test]
fn test_empty_config_deserialization() {
    // Test that empty TOML uses all defaults
    let empty_toml = "";
    let config: Config = toml::from_str(empty_toml).unwrap();
    let default_config = Config::default();

    assert_eq!(config.ui.default_project, default_config.ui.default_project);
    assert_eq!(
        config.sync.auto_sync_interval_minutes,
        default_config.sync.auto_sync_interval_minutes
    );
    assert_eq!(config.logging.enabled, default_config.logging.enabled);
    assert_eq!(config.display.date_format, default_config.display.date_format);
}

#[test]
fn test_generate_config_creates_directory() {
    use std::fs;

    // Create a temporary path that doesn't exist
    let temp_dir = std::env::temp_dir().join("minimalist_test_config");
    let config_path = temp_dir.join("nested").join("config.toml");

    // Ensure the directory doesn't exist initially
    if temp_dir.exists() {
        let _ = fs::remove_dir_all(&temp_dir);
    }
    assert!(!temp_dir.exists());

    // Generate config should create the directory structure
    let result = Config::generate_default_config(&config_path);
    assert!(result.is_ok());

    // Verify the directory was created
    assert!(temp_dir.exists());
    assert!(config_path.parent().unwrap().exists());
    assert!(config_path.exists());

    // Verify the file contains expected content
    let content = fs::read_to_string(&config_path).unwrap();
    assert!(content.contains("# Minimalist Configuration File"));
    assert!(content.contains("default_project = \"today\""));

    // Clean up
    let _ = fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_load_from_file_with_missing_theme_section_uses_defaults() {
    use minimalist::theme::Theme;
    use std::fs;

    let path = std::env::temp_dir().join("minimalist_test_no_theme.toml");
    fs::write(&path, "[ui]\nsidebar_width = 35\n").unwrap();

    let (config, warnings) = Config::load_from_file(&path).unwrap();

    assert_eq!(config.ui.sidebar_width, 35);
    assert_eq!(config.theme, Theme::default());
    assert!(warnings.is_empty());

    let _ = fs::remove_file(&path);
}

#[test]
fn test_load_from_file_with_malformed_color_falls_back_and_warns() {
    use minimalist::theme::Theme;
    use std::fs;

    let path = std::env::temp_dir().join("minimalist_test_bad_theme.toml");
    fs::write(
        &path,
        "[theme]\naccent = \"Magenta\"\ndanger = \"notacolor\"\nborder = 5\n",
    )
    .unwrap();

    let (config, warnings) = Config::load_from_file(&path).unwrap();

    // Valid override applied, invalid ones fell back to defaults instead of crashing.
    assert_eq!(config.theme.accent, ratatui::style::Color::Magenta);
    assert_eq!(config.theme.danger, Theme::default().danger);
    assert_eq!(config.theme.border, Theme::default().border);

    // Other sections were unaffected.
    assert_eq!(config.ui.sidebar_width, minimalist::constants::SIDEBAR_DEFAULT_WIDTH);

    assert_eq!(warnings.len(), 2);
    assert!(warnings.iter().any(|w| w.field == "danger" && w.line == 3));
    assert!(warnings.iter().any(|w| w.field == "border" && w.line == 4));

    let _ = fs::remove_file(&path);
}

#[test]
fn test_load_from_file_with_malformed_ui_section_still_fails() {
    use std::fs;

    // Unrelated (non-theme) sections must keep their existing strict behavior.
    let path = std::env::temp_dir().join("minimalist_test_bad_ui.toml");
    fs::write(&path, "[ui]\nsidebar_width = \"not a number\"\n").unwrap();

    let result = Config::load_from_file(&path);
    assert!(result.is_err());

    let _ = fs::remove_file(&path);
}

#[test]
fn test_generate_default_config_includes_theme_section() {
    let config = Config::default();
    let toml_str = toml::to_string_pretty(&config).unwrap();

    assert!(toml_str.contains("[theme]"));
    assert!(toml_str.to_ascii_lowercase().contains("accent = \"#79bfff\""));
    assert!(toml_str.to_ascii_lowercase().contains("danger = \"#ef858b\""));
}

#[test]
fn custom_date_and_time_layouts_are_used() {
    let mut config = Config::default();
    config.display.date_format = "%d/%m/%Y".into();
    config.display.time_format = "%I:%M %p".into();
    config.validate().unwrap();
    assert_eq!(
        datetime::format_datetime("2026-10-23T14:05:00", Some(&config.display)),
        "23/10/2026 at 02:05 PM"
    );
    config.display.time_format = "%Q".into();
    assert!(config.validate().is_err());
}

#[test]
fn shortcuts_and_panels_load_independently() {
    let path = std::env::temp_dir().join(format!("{}.toml", uuid::Uuid::new_v4()));
    std::fs::write(
        &path,
        "[ui]\nlayout='split'\npreview_width=27\nshow_footer=false\n[keybindings]\ncreate_task='n'\nquit=7\nmenu='j'\n",
    )
    .unwrap();
    let (cfg, _) = Config::load_from_file(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    assert_eq!(cfg.keybindings.resolve('n'), Some('a'));
    assert_eq!(cfg.keybindings.resolve('a'), None);
    assert_eq!(cfg.keybindings.resolve('q'), Some('q'));
    assert_eq!(cfg.shortcut_warnings.len(), 2);
    assert_eq!(cfg.ui.preview_width, 27);
    assert!(!cfg.ui.show_footer);
}

#[test]
fn switching_presets_leaves_explicit_legacy_colors_intact() {
    use ratatui::style::Color;
    let path = std::env::temp_dir().join(format!("{}.toml", uuid::Uuid::new_v4()));
    for (preset, accent) in [
        ("graphite", Color::Rgb(121, 191, 255)),
        ("ansi", Color::Yellow),
        ("custom", Color::Magenta),
    ] {
        let content = format!("[ui]\ntheme_preset='{preset}'\n[theme]\naccent='Magenta'\nbackground='Reset'\n");
        std::fs::write(&path, &content).unwrap();
        let (cfg, warnings) = Config::load_from_file(&path).unwrap();
        assert!(warnings.is_empty());
        assert_eq!(cfg.theme.accent, accent);
        assert!(Config::generate_default_config(&path).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), content);
    }
    std::fs::remove_file(path).unwrap();
}
