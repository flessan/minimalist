<div align="center">

<img style="width: 324px" src="https://raw.githubusercontent.com/flessan/minimalist/refs/heads/main/docs/images/logo.svg">

</div>

> [!NOTE]
> **Minimalist** is a terminal-based Todoist client for Linux. It is built using **Rust**, **Ratatui**, **Crossterm**, **Tokio**, and **SQLite**. The interface loads from a local cache and is subsequently updated from Todoist. Modifying tasks requires an active connection, there is no offline edit queue. Based on [Terminalist](https://github.com/romaintb/terminalist) by [Romain Bertrand](https://github.com/romaintb/terminalist) 

<img width="1918" height="1198" alt="image" src="https://github.com/user-attachments/assets/c114cde0-bbdf-471e-a70c-3c34c10cf765" />

---

## 📑 Table of Contents

- [🇮🇩 Indonesia README-id.md](./README-id.md)
- [Installation on Arch Linux and its derivatives](#-installation-on-arch-linux-and-its-derivatives)
- [Authentication](#-authentication)
- [Settings and data](#%EF%B8%8F-settings-and-data)
- [Usage](#usage)
- [Autostart in Hyprland (optional)](#hyprland-autostart-optional)
- [Troubleshooting](#-troubleshooting)
- [Links](#-links)

---

## 📦 Installation on Arch Linux and its derivatives

### Recommended: Official binary repository

Minimalist provides a signed `pacman` repository. GitHub Actions builds the packages on an Arch Linux runner and publishes them via GitHub Pages. Once the repository has been added, you can install and update the application just like any other package:

```sh
yay -Syyu minimalist
```

> [!TIP]
> Refer to the [distribution guide](docs/DISTRIBUTION.md) for details on importing keys, configuring `/etc/pacman.conf`, setting up GitHub Pages, and the release process. You do not need to install Rust/Cargo or run `makepkg` on your laptop for this method.

### Alternative: AUR binary

The release workflow also publishes an AUR recipe called `minimalist-bin`. This package fetches the same binary from GitHub Releases, verifies its SHA-256 hash, and does **not** compile Rust on the user's device:

```sh
yay -S minimalist-bin
```

> [!NOTE]
> The AUR uses the `-bin` suffix for prebuilt deliverables when the source code is also available. The AUR stores *recipes*, not binary packages.

### Development: local compilation

To work with the source code, use the following:

```sh
sudo pacman -Syu --needed base-devel git rust
git clone https://github.com/flessan/minimalist.git
cd minimalist
(cd packaging/arch && makepkg -Csi)
minimalist --version
```

> [!CAUTION]
> Run `makepkg` as a regular user, **not** with `sudo`. A local build is not required for users of the binary repository.

<details>
<summary>🧰 <strong>Comparison of the three installation methods</strong></summary>

| Method | Compilation? | Best for |
|:---|:---:|:---|
| Official binary repository | ❌ | General users who want automatic updates |
| AUR `minimalist-bin` | ❌ | Users already utilizing the AUR who prefer prebuilt packages |
| Local build via `makepkg` | ✅ | Contributors / source code developers |

</details>

---

## 🔐 Authentication

Upon its first launch, Minimalist will automatically open the Todoist connection screen.

1. Press `O` to open your [Todoist Developer Settings](https://app.todoist.com/app/settings/integrations/developer).
2. In Todoist, copy your account's API token.
3. Return to your terminal, press `P`, and then paste the token. 4. Press **Enter** to verify and save the token, or **Shift+Enter** to verify and use it only for the current session. If your terminal does not distinguish **Shift+Enter**, use **F2**.

> [!WARNING]
> The token is **not displayed** while being typed or pasted.

The **Enter** mode saves the token to `$XDG_CONFIG_HOME/minimalist/token` (default: `~/.config/minimalist/token`) with `0600` permissions, the application directory uses `0700`. The active token is loaded only into memory and is not stored in SQLite or `preferences.json`.

The **Shift+Enter** mode is a **session-only login**:

- The token is verified and used only while Minimalist is running.
- The backend is discarded when the application exits.
- The token is **not** written to a file or SQLite.
- Task caches and preferences are preserved.
- Any existing saved token remains unchanged.
- This is **not** a `--purge` operation and does not revoke the token from Todoist.

Subsequent launches will automatically use the saved token. To change or reconnect your account, run:

```sh
minimalist --connect
```

In the **Account** menu or under **Settings → Account**, select **Forget saved token** to delete the local token file and terminate the session connection. Task caches will remain. This action does not revoke the token from the Todoist server, if you wish to disable the token there as well, please revoke it via your Todoist account settings.

> [!IMPORTANT]
> The `TODOIST_API_TOKEN` environment variable is still supported and takes **precedence over the token file**. To ensure the saved token is used, remove the override from your shell session by running `unset TODOIST_API_TOKEN`.

To explicitly remove all Minimalist configuration, preferences, tokens, caches, and local data, run:

```sh
minimalist --purge
```

The command will prompt for confirmation. Use `minimalist --purge --yes` only when you truly wish to bypass the prompt.

> [!NOTE]
> Removing a package via Pacman does **not** automatically delete data in the home directory, user data is intentionally preserved so that uninstallation or upgrades do not result in the loss of task caches and preferences without explicit consent.

<details>
<summary>🔑 <strong>Summary of token storage behavior</strong></summary>

| Mode | Written to disk? | Persists after exit? | Location |
|:---|:---:|:---:|:---|
| Enter | ✅ | ✅ | `~/.config/minimalist/token` (0600) |
| Shift+Enter / F2 | ❌ | ❌ | Memory only |
| `TODOIST_API_TOKEN` env | ❌ | - | Highest priority |

</details>

---

## ⚙️ Settings and data

`minimalist --generate-config` creates an initial configuration without overwriting existing files. Priority:

1. `./minimalist.toml`
2. `$XDG_CONFIG_HOME/minimalist/config.toml` (defaults to `~/.config/minimalist/config.toml`)
3. Built-in defaults

Partial example:

```toml
[ui]
default_project = "today" # inbox, tomorrow, upcoming, or a project name
sidebar_width = 26
mouse_enabled = true
layout = "auto"
show_preview = true
preview_width = 36
show_status_bar = true
show_footer = true
icon_mode = "unicode"

[sync]
auto_sync_interval_minutes = 5 # 0 disables the timer, but not the initial sync

[display]
date_format = "%d/%m/%Y"
time_format = "%H:%M"
show_labels = true
show_project_colors = true
```

> [!TIP]
> The format follows Chrono, for example, `%I:%M %p` for a 12-hour clock format. The project color is applied to the sidebar icon, rather than the entire row. See the [configuration reference](docs/CONFIGURATION.md).

The cache is located at `${XDG_DATA_HOME:-~/.local/share}/minimalist/minimalist.db` (with `0600` permissions on Unix).

**Migrating from `terminalist`:** If the destination does not yet exist, `terminalist/config.toml` from the XDG configuration root is copied, and `terminalist/terminalist.db` from the XDG data root is copied using an SQLite snapshot.

> [!WARNING]
> Close the old application before migrating. The original files will remain and may contain tokens. Verify the migration results before securely archiving the old files. A local `./terminalist.toml` file can be manually copied to `./minimalist.toml`.

---

## Usage

### Account Menu

Click the initials in the top-right corner or press `,`. Press `O` followed by `S` to access Settings. Use the **Tab** key to navigate from categories to controls. Settings are saved directly to `preferences.json` without affecting the TOML file or tokens.

| Shortcut | Action |
|:---|:---|
| `O I` | Open integrations |
| `O W` | Open teams |
| `G A` | Open reports |
| `Ctrl+P` | Open export |

[Guide on accounts, storage, and privacy](docs/ACCOUNT.md).

### Creating Tasks

Press `a` to open a form based on the current view:

| View | Behavior |
|:---|:---|
| **Today** | Sets the date to today |
| **Tomorrow** | Sets the date to tomorrow |
| Today & Tomorrow | Both default to the **Inbox** |
| **Upcoming** | Provides date options starting from tomorrow |
| **Project** | Sets the active project |
| **Label** | Automatically adds the currently open label | | **Project & Label** | Initially undated |

Form navigation:

- Use `PgUp` / `PgDn` or click the date row to change the day (from today up to 89 days ahead).
- Press **Tab** to switch projects, use `↓` to activate the selector, `←/→` to change the selection, and `↑` to return to the text field.
- Click the selector to advance, or use your mouse wheel.
- Press **Enter** or click **Save** to save.
- If no other projects exist, the selector will indicate that only the Inbox is available.

> [!NOTE]
> Once saved, a confirmation will appear, showing the destination and the newly created task. If you change the date or project such that the task no longer falls within the current filter, the view will shift to the new destination—*unless* you have already navigated to a different view while the request was being processed.

> [!CAUTION]
> Do not resubmit if you receive a message stating that the task was saved to the server but the cache failed to update, perform a **sync** first.

### Workspace

The `master-stack` layout places navigation on the left, with the task list positioned above the task details. Press `z` to cycle through the following modes:

```text
master-stack → single → auto → columns → (back to master-stack)
```

- Use `Tab` / `Shift+Tab` or `←` / `→` to shift focus.
- Use `Alt+H/J/K/L` or `Alt+Arrow` keys to move focus between panels, similar to a *tiling window manager*.
- When the width is less than **60 columns**, only the active panel remains visible.
- Drag the divider with your mouse, or use `+` / `-` to adjust the size.
- Press `S` to save the layout to `preferences.json` (or to `workspace.toml` if currently in TOML mode).

> [!NOTE]
> No automatic changes are made to your Hyprland configuration.

### Legacy Theme

If you previously used `--generate-config`:

- Add `theme_preset = "graphite"` within the existing `[ui]` section. - There is no need to delete `[theme]`.
- Change it to `"custom"` if you wish to use your own custom colors.
- Change it to `"ansi"` if you are using a restricted terminal.
- Use `icon_mode = "plain"` if the symbols are not legible.

### Active list

> [!IMPORTANT]
> Checking off an item while saving **does not** necessarily mean that Todoist has already received the change.

- Once successful, the task will disappear from the active list, and you can use `u` to restore the most recently completed item.
- **Delete** requires confirmation and **cannot be undone**.
- If a message appears indicating that the action was successful in Todoist but the cache failed to update, synchronize using `r` before trying again.
- Recurring tasks will follow their Todoist schedule upon the next synchronization.

### Keyboard shortcuts

| Key | Function |
|:---|:---|
| `j/k`, ↓/↑ | Navigate tasks/sidebar, or scroll through details |
| `Home`, `End` | Jump to the first/last item in the sidebar or task list |
| `PageUp`, `PageDown` | Move one page up/down in the sidebar, task list, or details view |
| `Alt+H/J/K/L`, `Alt+Arrow` | Shift focus between panels based on direction |
| `Ctrl+U`, `Ctrl+D` | Navigate tasks half a page up/down |
| `m`, `M`, `v` | `m`: Open Account/application menu, `M`: Open Actions menu, `v`: Open/close details |
| `J/K`, Shift+↓/↑ | Select a view, label, or project |
| `H/L`, `b` | Collapse/expand project branches, hide/show sidebar |
| `a` / `n` | Create a task in the current context |
| `e`, `d` | Edit / delete a task (deletion requires confirmation) |
| `Space` / `x` / `c` / click checkbox | Complete a task. `u` undoes the most recent completion within the current session. |
| `Enter` | Open the Actions menu for the active panel (keyboard equivalent of a right-click). In menus/dialogs, select or confirm an option. |
| `Esc` | Open/close details for the selected task (equivalent to a primary click). In menus/dialogs, go back or cancel. |
| `Shift+F10` | Open the Actions menu (alternative: `Enter` or `M`). |
| `z`, `i`, `b` | Change layout, show/hide inspector or sidebar |
| `+`, `-`, `0`, `S` | Resize splits, reset, or save workspace |
| `p`, `t`, `T`, `w`, `W` | Change priority, set due date to today, tomorrow, Monday, or Saturday |
| `A`, `E`, `D` | Create a project, edit/delete the selected project or label |
| `Tab` / `Shift+Tab` | Switch panels, in dialogs, select the next/previous project or the parent project |
| `Enter` / `Esc` (in dialogs) | Save/confirm or close |
| `/`, `r`, `G L` | Search cache, synchronize, or view logs |
| `?` / `h`, `q`, `Ctrl+C` | Help, exit |

> [!TIP]
> Click to select a row, use the mouse wheel to change the selection in the panel under the pointer. Project selection wraps around to the beginning.

**Additional notes:**

- When creating a task, use **Inbox** if it does not belong to a specific project.
- A new parent project can be selected from any root project (excluding the Inbox).
- Tasks with their own labels remain discoverable even if their parent project is unlabeled.
- Subtasks appear under their respective parent, or as a standalone row if the parent is outside the current view or in a different date group.

### Offline/No-token mode

`minimalist --debug` opens only the local cache.

- `R` reloads the cache.
- Synchronization and remote changes are **disabled**.
- If no sync has ever occurred, the cache may be empty.
- This mode still allows for the creation or migration of a local database.

---

## Hyprland Autostart (optional)

Copy **one** of the following examples into your active configuration. The installer does not modify your Hyprland configuration. Replace `3` with your desired workspace, remove `silent` if you wish to switch to that workspace upon launch. Examples are also available in `packaging/` and `/usr/share/doc/minimalist/`.

**Traditional Hyprlang** (`hyprland.conf`):

```ini
exec-once = [workspace 3 silent] minimalist-launch
```

**Lua** (`hyprland.lua` for versions using the `hl` API):

```lua
hl.on("hyprland.start", function()
hl.exec_cmd("minimalist-launch", { workspace = "3 silent" })
```

The launcher checks `MINIMALIST_TERMINAL`, then `TERMINAL`, and subsequently searches for **Foot**, **Alacritty**, **WezTerm**, **Kitty**, **Ghostty**, or **xterm**.

> [!WARNING]
> Use **only the executable name**, without any flags. For example, replace `minimalist-launch` in your command line with `env MINIMALIST_TERMINAL=wezterm minimalist-launch`.

Other emulators may require the `-e minimalist` argument, if the syntax differs, please use a custom wrapper. Note that workspace assignment rules may not apply if a terminal emulator reuses an existing process, ensure that a new terminal process is spawned, or configure window rules specific to that emulator.

> [!NOTE]
> The launcher utilizes `flock` and a marker file within `$XDG_RUNTIME_DIR` for each Hyprland instance, ensuring that multiple launcher invocations do not result in multiple windows. Avoid running the command directly or via other autostart mechanisms simultaneously.

To launch it manually, run `minimalist` from a terminal. To disable autostart, remove the `exec-once` line or the `hl.on` block mentioned above.

> [!IMPORTANT]
> Please log out and log back in to test a new session, simply *reloading* your configuration does **not** constitute a fresh startup. ---

## 🩺 Troubleshooting

<details>
<summary>🔍 <strong>Autostart not visible</strong></summary>

1. Test `minimalist` in the terminal.
2. Check `command -v minimalist minimalist-launch`.
3. Verify the session environment and the target workspace.
4. Try running `MINIMALIST_TERMINAL=foot minimalist-launch` once in a new Hyprland session.

</details>

<details>
<summary>🔑 <strong>Token rejected</strong></summary>

- Check the XDG location and run `chmod 600 ~/.config/minimalist/token` (for the default path).
- Environment variables, if outdated, take precedence over the file.

</details>

<details>
<summary>🔄 <strong>Sync failed</strong></summary>

- The last cached state is preserved if a fetch fails (including section fetches).
- Check your connection, run `G L`, and then `r`.

> [!CAUTION]
> Do not share old logs, as they may contain personal data.

</details>

<details>
<summary>⌨️ <strong>Tab key not working</strong></summary>

1. Ensure you have at least one project that is not the "Inbox."
2. Run `minimalist --debug`.
3. Open `a`, press Tab, Shift+Tab, and then Esc.
4. Run `G L`.
5. Look for `input` and `render selector:`.

If `input` is missing, check your compositor, terminal, or multiplexer key bindings. **Ctrl+I** often sends the same byte sequence as **Tab**, try using `↓` followed by `→` as an alternative. Use `b` to create more space for tasks if your terminal window is narrow.

</details>

<details>
<summary>💥 <strong>Terminal left in a messy state after a forced exit</strong></summary>

Run `reset`. Standard cleanup procedures and panic unwinding cannot handle a `SIGKILL`.

</details> </details>

---

## ✅ Quick Checklist

- [x] Official binary repository added (optional)
- [x] Todoist token stored with `0600` permissions
- [x] Initial configuration created via `minimalist --generate-config`
- [ ] Hyprland autostart tested in a new session
- [ ] Workspace layout saved using `S`
- [ ] Cache verified via `G L` if sync issues occur

---

## 🔗 Links

- [Full list of shortcuts](docs/KEYBOARD_SHORTCUTS.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Development](docs/DEVELOPMENT.md)
- [MIT License](LICENSE)

---

> [!TIP]
> **Contributions & issues:** Please open an issue or PR in the [GitHub repository](https://github.com/flessan/minimalist), including the version (`minimalist --version`) and steps to reproduce.

[^note1]: All XDG paths follow the [XDG Base Directory Specification](https://specifications.freedesktop.org/basedir-spec/basedir-spec-latest.html).
[^note2]: `flock` and `$XDG_RUNTIME_DIR` ensure that only one instance of the launcher is active per Hyprland session. <sub>This document uses [GitHub Alerts](https://docs.github.com/en/get-started/writing-on-github/getting-started-with-writing-and-formatting-on-github/basic-writing-and-formatting-syntax#alerts), [task lists](https://docs.github.com/en/get-started/writing-on-github/getting-started-with-writing-and-formatting-on-github/basic-writing-and-formatting-syntax#task-lists), and [collapsible sections](https://docs.github.com/en/get-started/writing-on-github/working-with-advanced-formatting/organizing-information-with-collapsed-sections) for easy scanning.</sub>
