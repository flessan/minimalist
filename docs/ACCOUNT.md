# Account, settings and integrations

Click the initials in the upper-right corner, or press `m`. The menu is fully keyboard navigable with Up/Down or `j/k`, Enter to open an item, and Esc to close. Existing preference files that still bind the menu to `,` remain supported. Menu entries and global commands use the same action dispatcher. Uppercase letters are intentional. Press one key at a time, not both together.

| Command | Default |
| --- | --- |
| Account menu | `m` |
| Profile and status | `O P` |
| Settings | `O S` |
| Workspaces / Add a team | `O W` |
| Integrations | `O I` |
| Reporting | `G A` |
| Logs | `G L` |
| Sync now | `O Y` |
| Print / Export | `Ctrl+P` |

A partial command shows possible continuations in the footer. Esc cancels. The timeout defaults to 1100 ms. Text fields own their input. Global sequences are inactive while a form or context menu is open.

## First-run connection and credentials

If neither `TODOIST_API_TOKEN` nor a saved token is available, launching `minimalist` opens the connection wizard. Press `O` to open [Todoist Developer Settings](https://app.todoist.com/app/settings/integrations/developer), copy the API token in Todoist, return to the terminal, press `P`, and paste it. Press **Enter** to verify and save, or **Shift+Enter** to verify and use the token only for this run. On terminals that do not report modified Enter keys, use **F2** for the same one-time action. Minimalist enables the Kitty keyboard protocol when the terminal supports it.

The saved token lives at `$XDG_CONFIG_HOME/minimalist/token` (normally `~/.config/minimalist/token`), with mode `0600`. The app config directory is restricted to `0700`. Token input is hidden, the token is not written to `config.toml`, `preferences.json`, logs or SQLite, and API errors never include the response body. Environment variable `TODOIST_API_TOKEN` overrides the saved token.

Run `minimalist --connect` to open the wizard again. **Session-only login** does not write the token to disk; Minimalist drops the in-memory backend when the process exits. The task cache and preferences remain. If a saved token already exists, Shift+Enter does not replace or remove it. If no saved token exists, the next launch opens the wizard again. This is not a full purge and does not revoke the token on Todoist.

Account menu → **Forget saved token** or Settings → Account → **Forget saved token** removes only the saved local token and disconnects this process; the local task cache remains. This does not revoke the token on Todoist. Revoke it separately in Todoist if it should no longer be accepted by the service.

Run `minimalist --purge` to remove all Minimalist-owned XDG config, data and cache directories. The command requires an explicit confirmation; `--purge --yes` skips the prompt. Pacman package removal intentionally preserves files in user home directories. This protects preferences and cached tasks during normal uninstall or upgrades.

## Settings

Use Up/Down to navigate. Tab switches between categories and controls. Left/Right or minus/plus adjust a value; Enter toggles or edits it. Click a category, then the control. Use Ctrl+U to clear a text field, Backspace to erase, Enter to apply, Esc to cancel. Enter hex colors as `#RRGGBB`. For a shortcut, enter the **notation** `O K` or `Ctrl+P`, not the chord itself. Application shortcuts support one to three strokes; existing workspace and task bindings remain printable single characters. Terminal-reserved chords and conflicting prefixes are rejected. Some terminal emulators do not distinguish every Ctrl combination.

Appearance → Theme preset switches between Graphite, ANSI and Custom. Graphite supplies the default palette. Custom retains explicit TOML colors. Changing an individual palette entry returns to Custom. Sidebar and inspector widths use terminal columns; percentages override fixed widths. Stack height is a percentage of available rows. Appearance → Reset all preferences requires confirmation; it includes custom links and shortcuts, not the saved token or task cache. Use Account → Forget saved token to remove the local credential.

### Storage

On startup Minimalist prefers `$XDG_CONFIG_HOME/minimalist/preferences.json` (normally `~/.config/minimalist/preferences.json`). With no JSON, the existing TOML loader imports `config.toml` and the workspace overlay in memory. The first successful settings change writes the imported configuration with that edit. Subsequent changes validate and replace the JSON through a temporary file in the same directory. On Unix new preferences are private (0600).

If `preferences.json` exists but cannot be read or validated, Minimalist uses legacy TOML settings (or built-in defaults when no TOML exists) for that launch and leaves the JSON file untouched. This warning is about local preferences, not Todoist login or token validation. On the next successful settings save, the unreadable file is copied to a `preferences-*.bak` backup before the new JSON is written. Nothing writes to the old TOML config during import. Move JSON aside while the application is closed to return to TOML. Appearance → Back up preferences writes a separate JSON snapshot before a reset.

`S` is the explicit workspace checkpoint. In legacy-only mode it still writes `workspace.toml`; once JSON is managed it saves preferences instead. Restore layout uses the last checkpoint or the layout loaded at startup. Ordinary settings edits save immediately. The cache, token file and preferences are independent. Do not put credentials in links, descriptions or other settings. Disconnect stops new Todoist calls for this session only. It does not revoke OAuth, erase files, cancel requests already sent, or sign out a browser. Restart with the usual credentials to reconnect.

## Account data and permissions

The account client uses Bearer auth on `https://api.todoist.com/api/v1`, with redirects disabled and a 12-second request timeout. It fetches only when an account surface needs data. Reads run independently of task sync, with a five-minute in-memory cache and explicit Retry. The last success and failure refer to task sync in this process. A dash means unavailable, never an inferred zero. Daily/weekly metrics match the local calendar date against Todoist's returned date buckets. Per-project counts come from the API, with local project names when available. There is no estimate from cached active tasks.

| Method and path | Use |
| --- | --- |
| GET `/user` | Name, email, avatar URL (no image download) |
| GET `/tasks/completed/stats` | Days, weeks, total, daily goal, trend, project counts |
| GET `/workspaces` | Team names, membership role when returned |
| POST `/workspaces` | Explicitly confirmed team name |
| POST `/workspaces/{id}/users/invite` | Explicitly confirmed `email_list`; checks `invited_emails` |

These are the dedicated routes in the [official SDK](https://github.com/Doist/todoist-api-typescript/tree/fd370b5/src). The [Sync resource list](https://github.com/Doist/todoist-api-typescript/blob/fd370b5/src/types/sync/resource-types.ts) and workspace commands offer alternatives but are not required here. The menu does not switch the active project filter to a team. Pin a team in the account menu for this session, or select a specific team's invitation entry to target it. Guest invitations are disabled. Todoist is authoritative for all other role, plan and domain limits; a 403 is not a successful invitation. Verify uncertain writes in Todoist before retrying.

## External tools

Use Integrations → Add browser link. Edit a link to enable, reorder, rename or remove it. Only HTTP(S) links without embedded credentials are accepted. The opener receives the URL as one argument (`xdg-open`, macOS `open` or Windows URL handler). About → Support URL enables the optional support entry.

**Ask ChatGPT** (Integrations or the task context menu) displays a task prompt first. Confirm copies the displayed prompt to the system clipboard and opens only `https://chatgpt.com/`. Nothing is submitted automatically. Paste manually if desired. Clipboard managers may retain copied data. Linux uses `wl-copy` on Wayland or `xclip` on X11; macOS uses `pbcopy` and Windows uses `clip.exe`. Clipboard failure stops the browser step.

The [official Todoist MCP server](https://github.com/Doist/todoist-ai) is `https://ai.todoist.net/mcp`. The helper copies only that endpoint. Configure a connector in a compatible client and complete its separate OAuth flow. Opening ChatGPT does not connect an account.

Export writes the current active view to a new `.txt` or `.md` file under Documents/Minimalist (home fallback). Printing uses `lp` via stdin after confirmation. No browser, clipboard or printer is required for ordinary task use.

## Manual release checks (not automated desktop results)

Use a disposable test account and isolated XDG directories on CachyOS under Hyprland. Repeat in Foot and Kitty separately, starting `minimalist` in the foreground. Do not put credentials on the command line.

- Check Tab, Shift+Tab, arrows, Esc and literal OSGA in a new task. Close without saving. Exercise each account shortcut, prefix cancellation and timeout.
- Click the profile, scroll menus, drag splits, resize the terminal and change theme and HEX colors. Check sidebar, preview, tasks and dialogs, then restart and verify settings.
- Check first launch with isolated XDG directories: open the developer link, paste a valid test token, verify it is hidden, then test Enter (saved login) and Shift+Enter/F2 (session-only login). Confirm session-only mode prompts again on next launch when no saved token exists. Test invalid tokens, network failures and cancel/quit behavior.
- Use Account → Forget saved token and confirm the next launch returns to onboarding while the task cache remains. Check `--connect`, environment-variable precedence, `--purge` cancellation and confirmed purge in disposable directories.
- Compare profile, totals and goal with Todoist. Check guest permissions, cancel invitations and creation, disconnect and restart. Confirm offline tasks and credentials survive.
- Test wl-copy with non-sensitive fixture text. Cancel ChatGPT first; confirm only the fixed home page opens after approval. Verify MCP clipboard and default browser, including missing helper errors.
- Compare text and Markdown exports. With a test printer check `lpstat -d`, cancel once, then approve a single job and verify the queue. Check error feedback without a configured destination.
- Quit and check cursor, echo, mouse selection and alternate screen restoration. Check compositor shortcuts separately; do not change Hyprland configuration automatically.
