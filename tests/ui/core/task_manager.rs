use minimalist::ui::core::task_manager::TaskManager;

#[test]
fn test_task_manager_creation() {
    // Test that TaskManager can be created without panicking
    let _task_manager = TaskManager::new();
}

/// is_syncing used to ask whether a task's description contained "sync", so anything the
/// user could name tripped it: a label called "sync", a search for "sync". Only a real
/// sync counts now, and these operations must not be mistaken for one.
#[tokio::test]
async fn operations_are_never_mistaken_for_a_sync() {
    let (mut manager, _actions) = TaskManager::new();
    assert!(!manager.is_syncing(), "a fresh manager is not syncing");

    for label in ["sync", "resync my notes", "Background sync"] {
        manager.spawn_task_operation(move || async move { Ok(format!("Create label: {label}")) }, None);
    }

    assert!(
        !manager.is_syncing(),
        "operations named after syncing are still not a sync"
    );
}

#[tokio::test]
async fn query_failure_is_not_a_successful_empty_load() {
    use minimalist::{
        storage::LocalStorage,
        sync::SyncService,
        ui::core::{actions::Action, LoadKind, SidebarSelection},
    };
    use sea_orm::ConnectionTrait;
    use std::sync::Arc;
    use uuid::Uuid;
    let path = std::env::temp_dir().join(format!("{}.db", Uuid::new_v4()));
    let db = LocalStorage::new_at(path.clone()).await.unwrap();
    db.conn.execute_unprepared("DROP TABLE task_labels").await.unwrap();
    let storage = Arc::new(tokio::sync::Mutex::new(db));
    let service = SyncService::new_for_test(storage.clone(), Uuid::nil());
    let (mut manager, mut rx) = TaskManager::new();
    manager.spawn_data_load(service, SidebarSelection::Label(Uuid::new_v4()), LoadKind::User);
    assert!(matches!(rx.recv().await,Some(Action::LoadFailed(message)) if message.contains("task_labels")));
    storage.lock().await.conn.clone().close().await.unwrap();
    std::fs::remove_file(path).unwrap();
}
