//! Account popover, command routing and settings. Account I/O is independent of task sync.
use super::*;
use crate::auth;
use crate::backend::account::{valid_email, Profile, Request, Response, Stats, Team};
use crate::preferences::Link;
use crossterm::event::{KeyCode as K, KeyModifiers as Mods, MouseButton, MouseEvent, MouseEventKind as M};
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};
mod external;
mod settings;
mod view;

const CATEGORIES: [&str; 9] = [
    "Appearance",
    "Workspace",
    "Panels",
    "Task behavior",
    "Keyboard & Mouse",
    "Synchronization",
    "Integrations",
    "Account",
    "About",
];
const REPO: &str = "https://github.com/flessan/minimalist";
const DOCS: &str = "https://github.com/flessan/minimalist/tree/arena/e188e2f6-minimalist/docs";
const CHANGELOG: &str = include_str!("../../../../CHANGELOG.md");
const TTL: Duration = Duration::from_secs(300);
#[derive(Default)]
struct Account {
    profile: Option<Profile>,
    teams: Vec<Team>,
    pinned_team: Option<String>,
    stats: Stats,
    fetched: Option<Instant>,
    pending: usize,
    writing: bool,
    errors: Vec<String>,
}
enum Event {
    Account(bool, Result<Response, String>),
    Message(String),
}
enum Job {
    Remote(Request),
    Chat(String),
    Mcp,
    Print(String),
    Disconnect,
    ForgetToken,
    Reset,
    Remove(usize),
}
struct Editor {
    field: String,
    value: String,
}
struct Row {
    label: String,
    id: String,
}
impl Row {
    fn new(label: impl Into<String>, id: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            id: id.into(),
        }
    }
}
#[derive(Default)]
struct Layer {
    page: String,
    width: usize,
    index: usize,
    category: usize,
    nav: bool,
    edit: Option<Editor>,
    confirm: Option<(String, Job)>,
    offset: usize,
    link: Option<(usize, Link)>,
    hits: Vec<(Rect, String)>,
}
pub(super) struct Center {
    layer: Layer,
    account: Account,
    header: Rect,
    prefix: String,
    started: Option<Instant>,
    note: String,
    tx: UnboundedSender<Event>,
    rx: UnboundedReceiver<Event>,
    pub(super) success: Option<String>,
    pub(super) failure: Option<String>,
    pub(super) saved: crate::config::UiConfig,
}
impl Center {
    pub(super) fn new(config: &Config) -> Self {
        let (tx, rx) = unbounded_channel();
        Self {
            layer: Layer::default(),
            account: Account::default(),
            header: Rect::default(),
            prefix: String::new(),
            started: None,
            note: String::new(),
            tx,
            rx,
            success: None,
            failure: None,
            saved: config.ui.clone(),
        }
    }
    fn show(&mut self, page: &str) {
        self.layer = Layer {
            page: page.into(),
            nav: page == "Settings",
            ..Default::default()
        };
        self.note.clear();
        self.clear_prefix();
    }
    fn clear_prefix(&mut self) {
        self.prefix.clear();
        self.started = None;
    }
    fn confirm(&mut self, title: &str, job: Job) {
        self.layer.edit = None;
        self.layer.offset = 0;
        self.layer.confirm = Some((title.into(), job));
    }
    fn edit(&mut self, field: &str, value: String) {
        self.layer.edit = Some(Editor {
            field: field.into(),
            value,
        });
        self.note.clear();
    }
    fn issue(&mut self, sync: SyncService, request: Request) {
        let write = matches!(request, Request::Create(_) | Request::Invite(..));
        if write && self.account.writing {
            self.note = "A team request is pending".into();
            return;
        }
        if write {
            self.account.writing = true;
            self.note = "Sending request…".into();
        } else {
            self.account.pending += 1;
        }
        let tx = self.tx.clone();
        tokio::spawn(async move {
            let _ = tx.send(Event::Account(write, sync.account(request).await));
        });
    }
    fn refresh(&mut self, sync: &SyncService) {
        if sync.is_debug_mode() || self.account.pending > 0 || self.account.fetched.is_some_and(|at| at.elapsed() < TTL)
        {
            return;
        }
        self.account.errors.clear();
        self.account.profile = None;
        self.account.teams.clear();
        self.account.stats = Stats::default();
        self.account.fetched = Some(Instant::now());
        for r in [Request::Profile, Request::Stats, Request::Teams] {
            self.issue(sync.clone(), r);
        }
    }
    fn expire(&mut self, ms: u64) -> bool {
        if self.started.is_some_and(|t| t.elapsed() >= Duration::from_millis(ms)) {
            self.clear_prefix();
            true
        } else {
            false
        }
    }
    fn sequence(&mut self, key: KeyEvent, cfg: &Config) -> Option<String> {
        let K::Char(c) = key.code else {
            self.clear_prefix();
            return None;
        };
        let token = if key.modifiers.contains(Mods::CONTROL) {
            format!("Ctrl+{}", c.to_ascii_uppercase())
        } else {
            c.to_string()
        };
        let candidate = if self.prefix.is_empty() {
            token
        } else {
            format!("{} {token}", self.prefix)
        };
        let map = &cfg.preferences.shortcuts;
        if let Some((command, _)) = map.iter().find(|(_, v)| **v == candidate) {
            self.clear_prefix();
            return Some(command.clone());
        }
        if map.values().any(|s| s.starts_with(&format!("{candidate} "))) {
            self.prefix = candidate;
            self.started = Some(Instant::now());
            return Some(String::new());
        }
        let active = !self.prefix.is_empty();
        self.clear_prefix();
        active.then(String::new)
    }
}
impl AppComponent {
    pub(super) fn poll_center(&mut self) -> bool {
        let mut dirty = self.center.expire(self.config.preferences.timeout_ms);
        while let Ok(event) = self.center.rx.try_recv() {
            dirty = true;
            let c = &mut self.center;
            match event {
                Event::Message(msg) => c.note = msg,
                Event::Account(_, _) if self.sync_service.is_debug_mode() => continue,
                Event::Account(write, result) => {
                    if write {
                        c.account.writing = false;
                    } else {
                        c.account.pending = c.account.pending.saturating_sub(1);
                    }
                    match result {
                        Ok(Response::Profile(p)) => c.account.profile = Some(p),
                        Ok(Response::Teams(t)) => c.account.teams = t,
                        Ok(Response::Stats(s)) => c.account.stats = s,
                        Ok(Response::Notice(msg)) => {
                            c.note = msg;
                            c.account.fetched = None;
                            c.refresh(&self.sync_service);
                        }
                        Err(msg) if write => c.note = msg,
                        Err(msg) => {
                            if !c.account.errors.contains(&msg) {
                                c.account.errors.push(msg);
                            }
                        }
                    }
                }
            }
            if c.layer.page.is_empty() && !c.note.is_empty() {
                self.toast = Some(Toast::success(&c.note, &self.config.theme));
                c.note.clear();
            }
        }
        dirty
    }
    fn run_confirmation(&mut self) -> Action {
        let Some((_, job)) = self.center.layer.confirm.take() else {
            return Action::None;
        };
        self.center.layer.offset = 0;
        match job {
            Job::Remote(req) => self.center.issue(self.sync_service.clone(), req),
            Job::Disconnect
                if self.active_sync_task.is_some()
                    || self.task_manager.is_writing()
                    || self.center.account.writing
                    || self.center.account.pending > 0 =>
            {
                self.center.note = "Wait for the active sync or write to finish".into()
            }
            Job::Disconnect => {
                self.sync_service.disconnect();
                self.center.account = Account::default();
                self.center.show("");
                self.sync_component_data();
                self.toast = Some(Toast::success(
                    "Disconnected for this session · token retained",
                    &self.config.theme,
                ));
            }
            Job::ForgetToken
                if self.active_sync_task.is_some()
                    || self.task_manager.is_writing()
                    || self.center.account.writing
                    || self.center.account.pending > 0 =>
            {
                self.center.note = "Wait for the active sync or write to finish".into();
            }
            Job::ForgetToken => match auth::remove_saved_token() {
                Err(error) => self.center.note = format!("Could not remove saved token: {error:#}"),
                Ok(removed) => {
                    self.sync_service.forget_backend();
                    self.center.account = Account::default();
                    self.center.show("");
                    self.sync_component_data();
                    let message = if std::env::var("TODOIST_API_TOKEN").is_ok_and(|value| !value.trim().is_empty()) {
                        "Saved token removed · TODOIST_API_TOKEN still overrides it"
                    } else if removed {
                        "Saved token removed · restart Minimalist to connect again"
                    } else {
                        "Disconnected · no saved token file"
                    };
                    self.toast = Some(Toast::success(message, &self.config.theme));
                }
            },
            Job::Reset => self.apply_settings(Config::default()),
            Job::Remove(i) => {
                let mut cfg = self.config.clone();
                cfg.preferences.links.remove(i);
                self.center.show("Integrations");
                self.apply_settings(cfg);
            }
            other => self.center.run_job(other),
        }
        Action::None
    }
    fn dispatch(&mut self, id: &str, delta: i32) -> Action {
        let c = &mut self.center;
        match id {
            "" => {}
            "Menu" | "Settings" | "Profile" | "Workspaces" | "Integrations" | "Reporting" | "Export" | "Changelog"
            | "About" => {
                c.show(id);
                if matches!(id, "Menu" | "Profile" | "Workspaces" | "Reporting" | "Settings") {
                    c.refresh(&self.sync_service);
                }
            }
            "Sync" => {
                c.show("");
                return Action::StartSync;
            }
            "Logs" => {
                c.show("");
                return self.handle_global_key(KeyEvent::new(K::Char('G'), Mods::NONE));
            }
            "Disconnect"
                if self.active_sync_task.is_some()
                    || self.task_manager.is_writing()
                    || c.account.writing
                    || c.account.pending > 0 =>
            {
                c.note = "Wait for the active sync or write to finish".into()
            }
            "Disconnect" => c.confirm(
                "Disconnect this session? The saved token and cache are retained.",
                Job::Disconnect,
            ),
            "Forget saved token"
                if self.active_sync_task.is_some()
                    || self.task_manager.is_writing()
                    || c.account.writing
                    || c.account.pending > 0 =>
            {
                c.note = "Wait for the active sync or write to finish".into()
            }
            "Forget saved token" => c.confirm(
                "Remove the saved token and disconnect? Your local task cache will be kept. This does not revoke the token at Todoist.",
                Job::ForgetToken,
            ),
            "Create team" if self.sync_service.is_debug_mode() => {
                c.note = "Offline: restart with Todoist connected".into()
            }
            "Create team" => c.edit("Team name", String::new()),
            "Retry" if self.sync_service.is_debug_mode() => c.note = "Offline: restart with Todoist connected".into(),
            "Retry" => {
                c.account.fetched = None;
                c.refresh(&self.sync_service);
            }
            "Backup" => {
                c.note = match self.config.backup_preferences() {
                    Ok(path) => format!("Backup: {}", path.display()),
                    Err(e) => e.to_string(),
                };
            }
            "Repository" => c.open(REPO.into()),
            "Documentation" => c.open(DOCS.into()),
            "Support" => c.open(self.config.preferences.support.clone()),
            "Ask" => self.ask(),
            "MCP" => c.confirm(
                "Copy endpoint? Configure your AI client's connector separately using OAuth.",
                Job::Mcp,
            ),
            "Plain text" | "Markdown" | "Print" => self.export_view(id),
            "Confirm" => return self.run_confirmation(),
            "Cancel" => self.center_back(),
            "Apply" => self.commit_editor(),
            "New link" => {
                let next = self.config.preferences.links.len();
                c.show("Link");
                c.layer.link = Some((next, Link::new("", "https://")));
            }
            _ if id.starts_with("Pin ") => {
                c.account.pinned_team = Some(id[4..].into());
                c.note = "Pinned in account menu for this session · task filters unchanged".into();
            }
            _ if id.starts_with("Invite ") => c.edit(id, String::new()),
            _ if id.starts_with("Category ") => {
                c.layer.category = id[9..].parse().unwrap_or(0);
                c.layer.index = 0;
                c.layer.nav = false;
            }
            _ => self.control(id, delta),
        }
        Action::None
    }
    fn center_back(&mut self) {
        let c = &mut self.center;
        c.note.clear();
        if c.layer.edit.take().is_some() || c.layer.confirm.take().is_some() {
            c.layer.offset = 0;
            return;
        }
        if c.layer.page == "Link" {
            c.show("Integrations");
        } else {
            c.show("");
        }
    }
    pub(super) fn center_key(&mut self, key: KeyEvent) -> Option<Action> {
        if self.dialog.is_visible() || self.workspace.menu.is_some() {
            return None;
        }
        let c = &mut self.center;
        c.expire(self.config.preferences.timeout_ms);
        if c.layer.page.is_empty() {
            if key.code == K::Esc && !c.prefix.is_empty() {
                c.clear_prefix();
                return Some(Action::None);
            }
            // Keep m as a stable, discoverable entry point even for users whose
            // preferences.json still stores the legacy comma binding.
            if c.prefix.is_empty() && key.code == K::Char('m') && key.modifiers == Mods::NONE {
                return Some(self.dispatch("Menu", 1));
            }
            let Some(cmd) = c.sequence(key, &self.config) else {
                if key.modifiers.contains(Mods::CONTROL) && matches!(key.code,K::Char(ch) if ch!='c') {
                    return Some(Action::None);
                }
                return None;
            };
            return Some(self.dispatch(&cmd, 1));
        }
        if key.code == K::Esc {
            self.center_back();
            return Some(Action::None);
        }
        if let Some(edit) = &mut c.layer.edit {
            match key.code {
                K::Enter => self.commit_editor(),
                K::Backspace => {
                    edit.value.pop();
                }
                K::Char('u') if key.modifiers.contains(Mods::CONTROL) => edit.value.clear(),
                K::Char(ch) if !ch.is_control() => edit.value.push(ch),
                _ => {}
            }
            return Some(Action::None);
        }
        if c.layer.confirm.is_some() {
            match key.code {
                K::Enter if key.kind == crossterm::event::KeyEventKind::Press => return Some(self.run_confirmation()),
                K::Down | K::Char('j') => c.layer.offset += 1,
                K::Up | K::Char('k') => c.layer.offset = c.layer.offset.saturating_sub(1),
                _ => {}
            }
            return Some(Action::None);
        }
        c.note.clear();
        let layer = &mut c.layer;
        let settings = layer.page == "Settings";
        if settings && matches!(key.code, K::Tab | K::BackTab) {
            layer.nav = !layer.nav;
            return Some(Action::None);
        }
        if settings && layer.nav {
            match key.code {
                K::Enter | K::Right => layer.nav = false,
                K::Up | K::Char('k') => layer.category = (layer.category + 8) % 9,
                K::Down | K::Char('j') => layer.category = (layer.category + 1) % 9,
                _ => {}
            }
            layer.index = 0;
            return Some(Action::None);
        }
        let rows = self.center_rows();
        let n = rows.len().max(1);
        let l = &mut self.center.layer;
        l.index = l.index.min(n - 1);
        match key.code {
            K::Up | K::Char('k') | K::Down | K::Char('j') => {
                let step = if matches!(key.code, K::Up | K::Char('k')) {
                    n - 1
                } else {
                    1
                };
                for _ in 0..n {
                    l.index = (l.index + step) % n;
                    if l.page != "Menu" || !rows[l.index].id.is_empty() {
                        break;
                    }
                }
            }
            K::PageDown => l.index = (l.index + 10).min(n - 1),
            K::PageUp => l.index = l.index.saturating_sub(10),
            K::Home => l.index = 0,
            K::End => l.index = n - 1,
            K::Enter | K::Left | K::Right | K::Char(' ' | '-' | '+') => {
                if let Some(row) = rows.get(l.index) {
                    if !row.id.starts_with('/') && !matches!(key.code, K::Enter | K::Char(' ')) {
                        return Some(Action::None);
                    }
                    return Some(self.dispatch(
                        &row.id,
                        if matches!(key.code, K::Left | K::Char('-')) {
                            -1
                        } else {
                            1
                        },
                    ));
                }
            }
            _ => {}
        }
        Some(Action::None)
    }
    pub(super) fn center_mouse(&mut self, m: MouseEvent) -> Option<Action> {
        let c = &mut self.center;
        c.clear_prefix();
        let point = (m.column, m.row).into();
        let click = m.kind == M::Down(MouseButton::Left);
        if c.layer.page.is_empty() {
            if click && c.header.contains(point) && !self.dialog.is_visible() && self.workspace.menu.is_none() {
                return Some(self.dispatch("Menu", 1));
            }
            return None;
        }
        if matches!(m.kind, M::ScrollUp | M::ScrollDown) {
            if c.layer.page == "Settings" {
                c.layer.nav = c
                    .layer
                    .hits
                    .iter()
                    .any(|(r, id)| id.starts_with("Category ") && r.contains(point));
            }
            return self.center_key(KeyEvent::new(
                if m.kind == M::ScrollUp { K::Up } else { K::Down },
                Mods::NONE,
            ));
        }
        if click {
            if let Some((r, id)) = c.layer.hits.iter().find(|(r, _)| r.contains(point)).cloned() {
                if let Some(i) = id.strip_prefix("Row ") {
                    let i = i.parse::<usize>().ok()?;
                    c.layer.index = i;
                    c.layer.nav = false;
                    c.note.clear();
                    let rows = self.center_rows();
                    if let Some(row) = rows.get(i) {
                        return Some(self.dispatch(&row.id, if m.column < r.x + 2 { -1 } else { 1 }));
                    }
                } else {
                    return Some(self.dispatch(&id, 1));
                }
            } else if c.layer.page == "Menu" && c.layer.confirm.is_none() {
                self.center_back();
            }
        }
        Some(Action::None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sync::tasks::tests::{populated_service, teardown};
    #[tokio::test]
    async fn scheduling_and_disconnect_guards() {
        let (path, db, service) = populated_service().await;
        let mut app = AppComponent::new(service.clone(), Config::default(), vec![]);
        app.last_sync_attempt = Some(Instant::now() - Duration::from_secs(90));
        app.config.preferences.automatic = true;
        app.config.sync.auto_sync_interval_minutes = 2;
        assert!(!app.auto_sync_due());
        app.config.sync.auto_sync_interval_minutes = 1;
        assert!(app.auto_sync_due());
        app.active_sync_task = Some(1);
        app.dispatch("Disconnect", 1);
        assert!(app.center.layer.confirm.is_none());
        assert!(!app.auto_sync_due());
        app.active_sync_task = None;
        app.center.account.writing = true;
        app.dispatch("Disconnect", 1);
        assert!(app.center.layer.confirm.is_none());
        app.center.account.writing = false;
        app.dispatch("Disconnect", 1);
        assert!(app.center.layer.confirm.is_some());
        app.active_sync_task = Some(2);
        app.run_confirmation();
        assert!(!service.is_debug_mode());
        app.active_sync_task = None;
        app.dispatch("Disconnect", 1);
        app.run_confirmation();
        assert!(service.is_debug_mode());
        assert!(!app.auto_sync_due());
        assert!(service.account(Request::Profile).await.is_err());
        assert!(service.account(Request::Create("Blocked".into())).await.is_err());
        assert!(!service.get_projects().await.unwrap().is_empty());
        drop(app);
        teardown(path, db).await;
    }
}
