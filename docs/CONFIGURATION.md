# Configuration Guide

This document explains how to configure Minimalist.

## Configuration Files

**Start here:** use `O S` for [live settings](ACCOUNT.md). Managed JSON preferences take precedence over both legacy files. The TOML examples below apply before migration.

Minimalist supports configuration via TOML files. Configuration files are loaded in the following order of precedence:
1. `./minimalist.toml` (project-specific config)
2. `~/.config/minimalist/config.toml` (user config)
3. Built-in defaults

## Generate Default Configuration

```bash
minimalist --generate-config
```

This creates a config file at `~/.config/minimalist/config.toml` with all available options.

## Configuration Options

### Example Configuration

```toml
[ui]
default_project = "today"         # Options: "inbox", "today", "tomorrow", "upcoming", or a project name
mouse_enabled = true              # Enable mouse support
sidebar_width = 30                # Sidebar width in columns (15-50)
sidebar_visible = true            # Show the sidebar on startup

[sync]
auto_sync_interval_minutes = 5    # Auto-sync interval in minutes (0 = disabled, 1440 max)

[display]
date_format = "%Y-%m-%d"          # Date format for task due dates
time_format = "%H:%M"             # Time format for datetime fields
show_descriptions = true          # Show task descriptions in list view
show_durations = true             # Show task durations
show_labels = true                # Show task labels
show_project_colors = false       # Tint project icons using Todoist colors

[logging]
enabled = false                   # Enable logging to file

[theme]
accent = "#79BFFF"                 # Selection highlight color for the sidebar's currently-selected entry
success = "#83C9A4"                 # Completed-task checkmark icon, save/create dialog actions
danger = "#EF858B"                    # Deleted-task icon/text, delete/cancel shortcuts, error/delete-confirmation dialogs
warning = "#E8BD78"                # Sync/loading banner, "Edit Project" dialog accent
info = "#80C9C5"                     # Section/account headers, task & label dialog accent, Tab-select hint
info_dialog = "#79BFFF"              # Border/title accent of the "Info" dialog
project_accent = "#80C9C5"        # Border/title accent of the "New Project" dialog
project_tag = "#79BFFF"              # Color of the "#project" tag shown next to a task
due_date = "#E8BD78"              # Color of a task's due-date text
label = "#83C9A4"                   # Color of "@label" badges
text = "#E7EDF5"                    # Default text color for unselected items and dialog content
text_muted = "#A5B1C0"           # Descriptions, tree connectors, separators, completed-task text, list scrollbars
border = "#60768D"               # Color of the sidebar and task-list borders
border_dim = "#526479"               # Dialog chrome borders/scrollbars, child-count badge, instruction separators
selection_bg = "#305070"         # Background color of the currently-highlighted row in the task list
background = "#101720"              # Background painted behind the whole UI ("Reset" keeps the terminal's own)
```

Note: priority-flag colors (P1-P4) are not configurable. They're a fixed part of Minimalist's
visual language, so they're always red/orange/blue/white regardless of your `[theme]` settings.

### UI Configuration

- **default_project**: Set the initial view when starting the app
  - Options: `"inbox"`, `"today"`, `"tomorrow"`, `"upcoming"`, or a project name
  - A name that matches no project falls back to `"today"`
- **mouse_enabled**: Enable or disable mouse support
- **sidebar_width**: Width of the sidebar in columns (must be between 15-50)
- **sidebar_visible**: Whether the sidebar is shown at startup. `b` toggles it at any time.

### Sync Configuration

- **auto_sync_interval_minutes**: How often to automatically sync with Todoist
  - Set to `0` to disable automatic syncing (manual sync only with `r` key)
  - The maximum is `1440` (24 hours). A larger value stops the application at startup.

### Display Configuration

- **date_format**: Format for displaying dates (uses [chrono format strings](https://docs.rs/chrono/latest/chrono/format/strftime/index.html))
- **time_format**: Format for displaying times
- **show_descriptions**: Whether to show task descriptions in the list view
- **show_durations**: Whether to show task duration information
- **show_labels**: Whether to show task labels as colored badges

### Logging Configuration

- **enabled**: Enable debug logging to file for troubleshooting

### Theme Configuration

Each field accepts either a named color (`"Black"`, `"Red"`, `"Green"`, `"Yellow"`, `"Blue"`, `"Magenta"`,
`"Cyan"`, `"Gray"`, `"DarkGray"`, `"LightRed"`, `"LightGreen"`, `"LightYellow"`, `"LightBlue"`,
`"LightMagenta"`, `"LightCyan"`, `"White"`, `"Reset"`) or a hex color (`"#RRGGBB"`). `"Reset"` means "use
the terminal's own default foreground/background" rather than a fixed color.

Colors are semantic — each field is reused everywhere that meaning applies, so changing one field
recolors every matching UI element at once:

- **accent**: Selection highlight color for the sidebar's currently-selected entry
- **success**: Completed-task checkmark icon, and the accent color for save/create actions in dialogs
- **danger**: Deleted-task icon/text, delete/cancel shortcuts, and the error/delete-confirmation dialogs
- **warning**: Sync/loading banner, and the "Edit Project" dialog accent
- **info**: Section/account headers, task & label dialog accent, and the Tab-select hint
- **info_dialog**: Border/title accent of the "Info" dialog
- **project_accent**: Border/title accent of the "New Project" dialog
- **project_tag**: Color of the `#project` tag shown next to a task
- **due_date**: Color of a task's due-date text
- **label**: Color of `@label` badges
- **text**: Default text color for unselected items and dialog content
- **text_muted**: Descriptions, tree connectors, separators, completed-task text, list scrollbars
- **border**: Color of the sidebar and task-list borders
- **border_dim**: Dialog chrome borders/scrollbars, child-count badge, instruction separators
- **selection_bg**: Background color of the currently-highlighted row in the task list
- **background**: Background color painted behind the whole UI. `"Reset"` keeps the
  terminal's own background. Set it to override the terminal theme.

Priority-flag colors (P1-P4) are intentionally not part of `[theme]` — they're a fixed visual
language, so they stay hardcoded regardless of your configuration.

Any field omitted from `[theme]` falls back to its built-in default, so you only need to set the
colors you want to change.

#### Invalid colors

A `[theme]` value that isn't a recognized color (a typo like `"Rde"`, or the wrong type entirely,
like a number) never crashes the app or fails the rest of your config. Only that one field falls
back to its default; everything else in `[theme]` (and the rest of the config file) loads
normally. On startup, Minimalist shows a dialog listing exactly which field(s) fell back and the
line number in your config file where the problem is, for example:

```
⚠ 1 theme color in your config could not be applied and fell back to defaults:

• theme.danger (line 12): 'notacolor' is not a valid color, using default

Fix these in your config file, then restart Minimalist.
```

## Panels, selector and keybindings

Merge these entries into the existing sections (do not repeat `[ui]`). `minimalist --generate-config` emits the defaults into a new file. Old configurations need no changes.

```toml
[ui]
layout = "master-stack"
theme_preset = "custom"
sidebar_percent = 0
inspector_percent = 0
stack_percent = 37
sidebar_visible = true
sidebar_width = 30
show_tasks = true
show_preview = true
preview_width = 38
preview_description = true
preview_labels = true
preview_subtasks = true
show_status_bar = true
show_footer = true
mouse_enabled = true
icon_mode = "unicode"

[keybindings]
toggle_done = "x"
undo = "u"
focus_next = "]"
focus_previous = "["
layout_next = "z"
reset_layout = "0"
grow = "+"
shrink = "-"
toggle_inspector = "i"
save_layout = "S"
quit = "q"
search = "/"
create_task = "a"
edit_task = "e"
delete_task = "d"
refresh = "r"
toggle_sidebar = "b"
preview = "v"
menu = "m"
create_project = "A"
edit_entry = "E"
delete_entry = "D"
```

- `master-stack` puts Details under the list when the body has at least 14 rows. `stack_percent` is the preferred inspector height (20–70). `columns` (legacy alias `split`) places Details to the right when 30 task columns and 20 inspector columns fit. `auto` reserves 46 task columns instead. `single` shows the focused pane only; all modes switch to this below 60 columns.
- Widths are in columns. Nonzero `sidebar_percent` (1–45) and `inspector_percent` (1–50) override widths, subject to minimum and maximum sizes. Try 22 and 26 to leave about 52% for tasks in `columns`. The right edge of navigation and the left/top edge of Details are draggable. `+` and `-` resize the current split. In legacy mode `S` explicitly saves geometry and panel visibility in the XDG config directory as `workspace.toml`, overriding those fields on launch. Move that file aside to use config.toml again. `0` resets geometry for the session; press `S` to persist the reset.
- `theme_preset = "custom"` respects every explicit `[theme]` color with graphite defaults for missing values. To try the new colors even with a generated legacy theme, change only `theme_preset` to `"graphite"`. `"ansi"` uses named terminal colors for the palette. Neither replaces your saved custom colors.
- `toggle_done`, `preview`, `focus_next` and `focus_previous` bind printable alternatives to Space, Enter, Tab and Shift+Tab. These terminal keys themselves remain available. Shortcuts apply outside inputs.
- `show_status_bar = false` hides idle status; transient notices still appear. Footer and status disappear on very short terminals. `theme.accent` highlights focused borders, `selection_bg` marks selected rows, `info` is used for shortcut hints and the selector. Configure `[display]` independently of the preview.
- `plain` replaces decorative task status, priority and sidebar glyphs with text. Both modes still use UTF-8 for borders and text. Neither needs Nerd Fonts.
- Each shortcut accepts one printable non-space ASCII character, case sensitive. Choose a free key such as `n` for `create_task`. Default keys assigned to other actions and fixed navigation keys are reserved. Invalid, duplicate or unknown shortcuts are reported at startup; other bindings remain active. Dialog input takes priority over global bindings. The help panel and footer use the effective bindings.
- Debug mode logs selector events and project counts to `G L`; `[logging].enabled` additionally writes the application log to disk. Input diagnostics do not record arbitrary typed characters. Logs can still contain task metadata.
