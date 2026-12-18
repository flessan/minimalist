//! Whole-app startup, driven through AppComponent's real action loop.

#[tokio::test]
async fn startup_loads_cached_data_when_the_backend_is_unavailable() {
    use minimalist::config::Config;
    use minimalist::entities::{backend, project};
    use minimalist::storage::LocalStorage;
    use minimalist::sync::SyncService;
    use minimalist::ui::app_component::AppComponent;
    use sea_orm::{EntityTrait, Set};
    use std::sync::Arc;
    use tokio::sync::Mutex;
    use uuid::Uuid;

    let db_path = std::env::temp_dir().join(format!("minimalist-offline-{}.db", Uuid::new_v4()));
    let storage = LocalStorage::new_at(db_path.clone()).await.unwrap();
    let backend_uuid = Uuid::new_v4();

    backend::Entity::insert(backend::ActiveModel {
        uuid: Set(backend_uuid),
        backend_type: Set("test".to_string()),
        name: Set("Unavailable backend".to_string()),
        credentials: Set("{}".to_string()),
    })
    .exec(&storage.conn)
    .await
    .unwrap();
    project::Entity::insert(project::ActiveModel {
        uuid: Set(Uuid::new_v4()),
        backend_uuid: Set(backend_uuid),
        remote_id: Set("cached-project".to_string()),
        name: Set("Cached project".to_string()),
        is_favorite: Set(false),
        is_inbox_project: Set(false),
        color: Set(None),
        order_index: Set(1),
        parent_uuid: Set(None),
    })
    .exec(&storage.conn)
    .await
    .unwrap();

    let storage = Arc::new(Mutex::new(storage));
    let sync_service = SyncService::new_for_test(storage.clone(), backend_uuid);
    let mut app = AppComponent::new(sync_service, Config::default(), Vec::new());
    app.trigger_initial_sync();

    let startup_result = tokio::time::timeout(std::time::Duration::from_secs(5), async {
        loop {
            let actions = app.process_background_actions();
            for action in actions {
                app.handle_app_action(action).await;
            }
            if app.total_projects() == 1 && app.has_toast() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    })
    .await;

    assert!(
        startup_result.is_ok(),
        "cached startup did not finish within five seconds"
    );
    assert_eq!(app.total_projects(), 1);
    assert_eq!(app.state.projects[0].name, "Cached project");
    assert!(
        app.has_toast(),
        "the failed sync should have left a notice in the corner"
    );

    drop(app); // TaskManager cancels its tasks on drop
    storage.lock().await.conn.clone().close().await.unwrap();
    let _ = std::fs::remove_file(db_path);
}

#[tokio::test]
async fn offline_app_routes_tab_to_the_visible_project_field() {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use minimalist::{
        backend_registry::BackendRegistry,
        config::Config,
        entities::project,
        storage::LocalStorage,
        sync::SyncService,
        ui::{
            app_component::AppComponent,
            core::{actions::Action, Component, EventType, LoadKind},
        },
    };
    use ratatui::{backend::TestBackend, Terminal};
    use std::sync::Arc;
    use uuid::Uuid;
    let path = std::env::temp_dir().join(format!("{}.db", Uuid::new_v4()));
    let db = Arc::new(tokio::sync::Mutex::new(
        LocalStorage::new_at(path.clone()).await.unwrap(),
    ));
    let service = SyncService::new(Arc::new(BackendRegistry::new(db.clone())), Uuid::nil(), true)
        .await
        .unwrap();
    assert!(service.force_sync().await.unwrap_err().to_string().contains("Offline"));
    let mut app = AppComponent::new(service, Config::default(), vec![]);
    let work = project::Model {
        uuid: Uuid::new_v4(),
        backend_uuid: Uuid::nil(),
        remote_id: "1".into(),
        name: "Design".into(),
        is_favorite: false,
        is_inbox_project: false,
        order_index: 0,
        parent_uuid: None,
        color: None,
    };
    app.handle_app_action(Action::DataLoaded {
        selection: minimalist::ui::core::SidebarSelection::Today,
        kind: LoadKind::User,
        projects: vec![work],
        labels: vec![],
        tasks: vec![],
        links: vec![],
        children: vec![],
        sections: vec![],
    })
    .await;
    for key in [KeyCode::Char('a'), KeyCode::Char('x'), KeyCode::Tab] {
        app.handle_event(EventType::Key(KeyEvent::new(key, KeyModifiers::NONE)))
            .await
            .unwrap();
    }
    let mut term = Terminal::new(TestBackend::new(80, 20)).unwrap();
    term.draw(|frame| app.render(frame, frame.area())).unwrap();
    let screen: String = term.backend().buffer().content().iter().map(|cell| cell.symbol()).collect();
    assert!(screen.contains("› Design"));
    drop(app);
    db.lock().await.conn.clone().close().await.unwrap();
    std::fs::remove_file(path).unwrap();
}

#[tokio::test]
async fn focus_changes_title_surface_and_geometry_at_terminal_breakpoints() {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use minimalist::{
        config::Config,
        storage::LocalStorage,
        sync::SyncService,
        ui::{
            app_component::AppComponent,
            core::{Component, EventType},
        },
    };
    use ratatui::{backend::TestBackend, Terminal};
    use std::sync::Arc;
    use uuid::Uuid;
    let path = std::env::temp_dir().join(format!("{}.db", Uuid::new_v4()));
    let db = Arc::new(tokio::sync::Mutex::new(
        LocalStorage::new_at(path.clone()).await.unwrap(),
    ));
    let service = SyncService::new_for_test(db.clone(), Uuid::nil());
    let mut config = Config::default();
    config.ui.layout = "auto".into();
    config.ui.sidebar_width = 25;
    let theme = config.theme.clone();
    let mut app = AppComponent::new(service, config, vec![]);
    let mut terminal = Terminal::new(TestBackend::new(132, 24)).unwrap();
    terminal.draw(|frame| app.render(frame, frame.area())).unwrap();
    let buffer = terminal.backend().buffer();
    assert_eq!(buffer[(26, 0)].bg, theme.accent);
    assert_ne!(buffer[(26, 0)].bg, buffer[(1, 0)].bg);
    assert_ne!(buffer[(28, 15)].bg, buffer[(2, 15)].bg);
    app.handle_event(EventType::Key(KeyEvent::new(KeyCode::Left, KeyModifiers::NONE)))
        .await
        .unwrap();
    terminal.draw(|frame| app.render(frame, frame.area())).unwrap();
    assert_eq!(terminal.backend().buffer()[(1, 0)].bg, theme.accent);
    for (width, tasks) in [(80, true), (42, false)] {
        let mut term = Terminal::new(TestBackend::new(width, 18)).unwrap();
        term.draw(|frame| app.render(frame, frame.area())).unwrap();
        let screen: String = term.backend().buffer().content().iter().map(|cell| cell.symbol()).collect();
        assert!(screen.contains("Minimalist"));
        assert_eq!(screen.contains("Tasks"), tasks);
        assert!(!screen.contains("Details"));
    }
    drop(app);
    db.lock().await.conn.clone().close().await.unwrap();
    std::fs::remove_file(path).unwrap();
}
