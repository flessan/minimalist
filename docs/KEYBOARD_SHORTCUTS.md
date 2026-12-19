# Keyboard Shortcuts

This document lists all available keyboard shortcuts and TUI controls.

## Navigation

- **Tab / Shift+Tab** or **Left / Right** Cycle visible panels outside dialogs
- **Alt+H/J/K/L** or **Alt+Arrow keys** Move focus directionally between tiled panels; in narrow layouts this cycles the visible panels
- **v** Toggle full details; Esc returns to the list
- **m** or **right click** Open the contextual action menu. Choose with arrows and Enter or click a row.
- **Click** a footer action to invoke it; click a search result to reveal its project and task.

- **`j/k`** or **`↓/↑`** Move in focused panel or scroll details
- **Home / End** Jump to the first or last entry in the focused sidebar or task list
- **PageUp / PageDown** Move one viewport page in the focused sidebar or task list; scroll the details panel by a page
- **Home / End** Jump to the first or last task in the focused task list
- **PageUp / PageDown** Move by one task-list page, or scroll the details panel by a page
- **`J/K`** Navigate between sidebar entries (down/up)
- **Mouse click on `Tab panels`** Cycle panel focus just like pressing Tab
- **`H`** Collapse the folder under the sidebar cursor
- **`L`** Expand the folder under the sidebar cursor
- **Mouse** Click on sidebar items or tasks to select them, scroll wheel to scroll

## Task Management

- **Space**, **x** or a checkbox click: complete the selected task. **u** reopens the last task completed in this session.
- **Enter** expands or closes task details. When navigation has focus it returns to the list.
- **z** cycles layouts, **i** toggles the inspector. **+**/**-** adjust the focused split. **0** resets layout and **S** saves it separately from config.toml.
- **[** / **]** cycle focus. Alt+H/J/K/L or Alt+Arrow moves focus toward the adjacent pane; in narrow layouts it cycles visible panes.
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
- **`,`** Account menu. See [application shortcuts](ACCOUNT.md) for settings, reports and integrations.
- **`?`** or **`h`** Toggle help panel
- **`q`** Quit the application
- **`Esc`** Close the dialog on screen. With no dialog open, quit the application.
- **`Ctrl+C`** Quit application
- **`R`** Reload from the local cache. Available with `--debug` only.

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
