# Keyboard Shortcuts

This document lists all available keyboard shortcuts and TUI controls.

## Navigation

- **Tab / Shift+Tab** or **Left / Right** Cycle visible panels outside dialogs
- **Alt+H/J/K/L** or **Alt+Arrow keys** Move focus to the adjacent tiled pane; a direction without a neighbor does nothing
- **Enter** Open the contextual Actions menu for the focused pane (keyboard right-click). Inside the menu, Enter selects the highlighted action and Esc closes it.
- **Esc** Toggle details for the selected task when the main workspace is active (keyboard primary-click equivalent). In menus and dialogs, Esc keeps its normal back/cancel behavior.
- **M**, **Shift+F10** or **right click** Open the contextual action menu for the focused pane (tasks or sidebar). Choose with arrows and Enter, or click a row.
- **v** Toggle full details directly.
- **Click** a footer action to invoke it; click `Tab panels` to cycle pane focus; click a search result to reveal its project and task.

- **`j/k`** or **`↓/↑`** Move in focused panel or scroll details
- **Home / End** Jump to the first / last entry in the focused sidebar or task list
- **PageUp / PageDown** Move by one visible page in the focused sidebar or task list; scroll the details panel by a page
- **Ctrl+U / Ctrl+D** Move half a page up / down in the task list
- **`J/K`** Navigate between sidebar entries (down/up)
- **`H`** Collapse the folder under the sidebar cursor
- **`L`** Expand the folder under the sidebar cursor
- **Mouse** Click on sidebar items or tasks to select them, scroll wheel to scroll

## Task Management

- **Space**, **x** or **c**: complete the selected task; **u** reopens the last task completed in this session.
- **`a`** or **`n`**: create a task in the current context.
- **Enter** opens the contextual Actions menu on the main workspace. **Esc** toggles selected-task details; **v** remains the direct details toggle.
- **z** cycles layouts, **i** toggles the inspector. **+**/**-** adjust the focused split. **0** resets layout and **S** saves it separately from config.toml.
- **[** / **]** cycle focus. Use Alt+H/J/K/L or Alt+Arrow to move focus between adjacent panes.
- **`a`** Create new task
- **`e`** Edit selected task
- **`d`** or **`Delete`** Delete selected task (with confirmation).
- **`p`** Cycle task priority
- **`t`** Set task due date to today
- **`T`** Set task due date to tomorrow
- **`w`** Set task due date to next week (Monday)
- **`W`** Set task due date to next week end (Saturday)

## Project and Label Management

- **`A`** Create new project
- **`E`** Edit the selected project or label
- **`D`** Delete the selected project or label (with confirmation)

## System

- **`b`** Toggle sidebar visibility
- **`/`** Open task search dialog (search across all tasks)
- **`r`** Force sync with Todoist (online only)
- **`G L`** Open the log dialog
- **`m`** Open the Account / application menu. Navigate with `j/k` or arrows, activate with Enter, and close with Esc. Existing preference files using `,` remain supported. See [application shortcuts](ACCOUNT.md).
- **`?`** or **`h`** Toggle help panel
- **`q`** Quit the application
- **`Esc`** Cancel or go back in menus and dialogs. On the main workspace it toggles task details; use **`q`** or **`Ctrl+C`** to quit.
- **`Ctrl+C`** Quit application
- **`R`** Reload from the local cache. Available with `--debug` only.

## Authentication wizard

- **Enter** Verify and save the Todoist token.
- **Shift+Enter** or **F2** Verify and use the token for this run only; it is not stored.

## Dialogs

- **`Enter`** Confirm. Search: choose a result with Up/Down, then Enter to reveal it. Enter without a selection closes the dialog.
- **`Esc`** Cancel and close
- **`Tab`** or **`Shift+Tab`** Cycle forward or backward through the project of a task in the task create and edit dialogs, or the parent project in the project creation dialog
- **Type** In the search dialog, filter all tasks by content as you type
- **`Left/Right`** Move the cursor in text, or cycle projects when the selector is active. Down focuses the selector, Up returns to text.
- **PgUp/PgDn** Change the due date when creating a task.
- **Ctrl+I** Alternative to Tab in the selector.
- **`Backspace/Delete`** Edit the input field

## Help Panel Scrolling

- **`↑/↓`** Scroll help content up/down
- **`Home/End`** Jump to top/bottom of help

## Interface Layout

### Layout Structure
- **Main Area**: Sidebar (views, projects, labels) | Tasks list | Details (when space permits)

### Components
- **Sidebar (Left)**: Today, Tomorrow and Upcoming views, then a hierarchical display of all Todoist projects and labels
  - Configurable width via `sidebar_width` in config
  - Hidden and shown with `b`, and `sidebar_visible` sets the state at startup
  - Parent-child relationships clearly shown
- **Tasks List (Right)**: Shows tasks for the currently selected sidebar entry
  - Takes remaining width after the sidebar
  - Displays task content, priority, labels, and status
- **Help Panel**: Modal overlay accessible with `?` or `h`
- **Sync Toast**: Sync progress is shown in the status row, it does not block the interface

### Task Display Features
Tasks are displayed with:
- **Status Icons**: ○ (active), ✓ (saving completion)
- **Priority Flags**: a coloured flag before the content - ⚑ red (P1, urgent), ⚑ orange (P2, high), ⚑ blue (P3, medium), ⚐ white (P4, normal).
- **Label Badges**: Colored badges showing task labels
- **Task Content**: Truncated to fit the display width
- **Completion Visual**: Completed tasks appear dimmed
- **Interactive**: Click the checkbox to complete, or the title to select
