use crate::entities::task;
use crate::repositories::{ProjectRepository, SectionRepository, TaskRepository};
use crate::sync::SyncService;
use crate::utils::datetime;
use anyhow::{Context, Result};
use sea_orm::{ActiveValue, EntityTrait, IntoActiveModel, TransactionTrait};
use uuid::Uuid;

impl SyncService {
    pub(crate) async fn child_names(&self) -> Result<Vec<(Uuid, String)>> {
        use sea_orm::{ColumnTrait, QueryFilter, QueryOrder, QuerySelect};
        let storage = self.storage.lock().await;
        Ok(task::Entity::active()
            .filter(task::Column::BackendUuid.eq(self.backend_uuid))
            .select_only()
            .column(task::Column::ParentUuid)
            .column(task::Column::Content)
            .filter(task::Column::ParentUuid.is_not_null())
            .order_by_asc(task::Column::OrderIndex)
            .into_tuple::<(Uuid, String)>()
            .all(&storage.conn)
            .await?)
    }
    pub(crate) async fn task_links(&self) -> Result<Vec<crate::entities::task_label::Model>> {
        let storage = self.storage.lock().await;
        Ok(crate::entities::task_label::Entity::find().all(&storage.conn).await?)
    }

    /// Retrieves all tasks for a specific project from local storage.
    ///
    /// # Arguments
    /// * `project_id` - The unique identifier of the project
    ///
    /// # Returns
    /// A vector of `task::Model` objects for the specified project
    ///
    /// # Errors
    /// Returns an error if local storage access fails
    pub async fn get_tasks_for_project(&self, project_id: &Uuid) -> Result<Vec<task::Model>> {
        let storage = self.storage.lock().await;
        TaskRepository::get_for_project(&storage.conn, project_id).await
    }

    /// Searches for tasks by content using database-level filtering.
    ///
    /// This method performs fast text search across task content using SQL LIKE queries.
    /// The search is case-insensitive and matches partial content.
    ///
    /// # Arguments
    /// * `query` - The search term to look for in task content
    ///
    /// # Returns
    /// A vector of `task::Model` objects matching the search criteria
    ///
    /// # Errors
    /// Returns an error if local storage access fails
    pub async fn search_tasks(&self, query: &str) -> Result<Vec<task::Model>> {
        let storage = self.storage.lock().await;
        TaskRepository::search(&storage.conn, query).await
    }

    /// Get tasks with a specific label from local storage (fast)
    pub async fn get_tasks_with_label(&self, label_id: Uuid) -> Result<Vec<task::Model>> {
        let storage = self.storage.lock().await;
        TaskRepository::get_with_label(&storage.conn, label_id).await
    }

    /// Retrieves tasks for the "Today" view with business logic.
    ///
    /// This method implements the UI business logic for the Today view by combining
    /// overdue tasks with tasks due today. Overdue tasks are shown first, followed
    /// by today's tasks.
    ///
    /// # Returns
    /// A vector of `task::Model` objects for the Today view, with overdue tasks first
    ///
    /// # Errors
    /// Returns an error if local storage access fails
    pub async fn get_tasks_for_today(&self) -> Result<Vec<task::Model>> {
        let storage = self.storage.lock().await;
        let today = datetime::format_today();
        TaskRepository::get_for_today(&storage.conn, &today).await
    }

    /// Retrieves tasks scheduled for tomorrow.
    ///
    /// This method returns only tasks that are specifically due tomorrow,
    /// without any additional business logic.
    ///
    /// # Returns
    /// A vector of `task::Model` objects due tomorrow
    ///
    /// # Errors
    /// Returns an error if local storage access fails
    pub async fn get_tasks_for_tomorrow(&self) -> Result<Vec<task::Model>> {
        let storage = self.storage.lock().await;
        let tomorrow = datetime::format_date_with_offset(1);
        TaskRepository::get_for_tomorrow(&storage.conn, &tomorrow).await
    }

    /// Retrieves tasks for the "Upcoming" view with business logic.
    ///
    /// This method implements the UI business logic for the Upcoming view by combining
    /// overdue tasks, today's tasks, and tasks due within the next 3 months.
    /// Tasks are ordered as: overdue → today → future (next 3 months).
    ///
    /// # Returns
    /// A vector of `task::Model` objects for the Upcoming view, properly ordered
    ///
    /// # Errors
    /// Returns an error if local storage access fails
    pub async fn get_tasks_for_upcoming(&self) -> Result<Vec<task::Model>> {
        let storage = self.storage.lock().await;
        let today = datetime::format_today();
        let three_months_later = datetime::format_date_with_offset(90);
        TaskRepository::get_for_upcoming(&storage.conn, &today, &three_months_later).await
    }

    /// Get a single task by ID from local storage (fast)
    pub async fn get_task_by_id(&self, task_id: &Uuid) -> Result<Option<task::Model>> {
        let storage = self.storage.lock().await;
        TaskRepository::get_by_id(&storage.conn, task_id).await
    }

    /// Creates a new task via the remote backend and stores it locally.
    ///
    /// This method creates a task remotely and immediately stores it in local storage
    /// for instant UI updates. The task will be available in the UI without requiring
    /// a full sync operation.
    ///
    /// # Arguments
    /// * `content` - The content/description of the new task
    /// * `project_uuid` - Optional local project UUID to assign the task to a specific project
    ///
    /// # Errors
    /// Returns an error if the backend call fails or local storage update fails
    pub async fn create_task(&self, content: &str, project_uuid: Option<Uuid>) -> Result<()> {
        self.create_scheduled(content, project_uuid, None, Vec::new()).await.map(|_| ())
    }
    pub async fn create_scheduled(
        &self,
        content: &str,
        project_uuid: Option<Uuid>,
        due_date: Option<String>,
        labels: Vec<String>,
    ) -> Result<task::Model> {
        let _snapshot = self.snapshot_guard.lock().await;
        // Look up remote_id for project if provided
        let remote_project_id = {
            let storage = self.storage.lock().await;
            if let Some(uuid) = project_uuid {
                Some(ProjectRepository::get_remote_id(&storage.conn, &uuid).await?)
            } else {
                None
            }
            // Lock is automatically dropped here when storage goes out of scope
        };

        // Create task via backend using backend CreateTaskArgs (lock is not held)
        let task_args = crate::backend::CreateTaskArgs {
            content: content.to_string(),
            description: None,
            project_remote_id: remote_project_id.unwrap_or_default(),
            section_remote_id: None,
            parent_remote_id: None,
            priority: None,
            due_date,
            due_datetime: None,
            duration: None,
            labels,
        };
        let created = self.get_backend().await?.create_task(task_args).await?;
        let _cache = self.cache_guard.lock().await;
        // Use the same transactional upsert and junction-table logic as full sync.
        let cached = async {
            let storage = self.storage.lock().await;
            let txn = storage.conn.begin().await?;
            self.store_tasks_batch(&txn, std::slice::from_ref(&created)).await?;
            let row = TaskRepository::get_by_remote_id(&txn, &self.backend_uuid, &created.remote_id)
                .await?
                .ok_or_else(|| anyhow::anyhow!("Destination project missing from cache"))?;
            txn.commit().await?;
            Ok::<_, anyhow::Error>(row)
        }
        .await;
        cached.map_err(|e| anyhow::anyhow!("Created on Todoist, but local save failed: {e:#}. Sync before retrying."))
    }

    /// Update task content
    pub async fn update_task_content(&self, task_uuid: &Uuid, content: &str) -> Result<()> {
        let _guard = self.snapshot_guard.lock().await;
        // Look up the task's remote_id for backend call
        let task = self.get_task_by_id(task_uuid).await?.context("Task missing")?;
        anyhow::ensure!(!task.is_completed && !task.is_deleted, "Task no longer active");
        let remote_id = task.remote_id.clone();

        // Update task via backend using the UpdateTaskArgs structure
        let task_args = crate::backend::UpdateTaskArgs {
            content: Some(content.to_string()),
            description: None,
            priority: None,
            due_date: None,
            due_datetime: None,
            duration: None,
            labels: None,
        };
        let _task = self.get_backend().await?.update_task(&remote_id, task_args).await?;

        let mut active_model = task.into_active_model();
        active_model.content = ActiveValue::Set(content.to_string());
        self.commit_task(active_model).await
    }

    /// Move a task to another project. The section is cleared: a section belongs
    /// to one project, so it cannot survive the move.
    pub async fn move_task(&self, task_uuid: &Uuid, project_uuid: &Uuid) -> Result<()> {
        let _guard = self.snapshot_guard.lock().await;
        let task = self.get_task_by_id(task_uuid).await?.context("Task missing")?;
        anyhow::ensure!(!task.is_completed && !task.is_deleted, "Task no longer active");
        let remote_id = task.remote_id.clone();
        let remote_project_id = self.get_project_remote_id(project_uuid).await?;

        self.get_backend().await?.move_task(&remote_id, &remote_project_id).await?;

        let mut active_model = task.into_active_model();
        active_model.project_uuid = ActiveValue::Set(*project_uuid);
        active_model.section_uuid = ActiveValue::Set(None);
        self.commit_task(active_model).await
    }

    /// Update task due date
    pub async fn update_task_due_date(&self, task_uuid: &Uuid, due_date: Option<&str>) -> Result<()> {
        let _guard = self.snapshot_guard.lock().await;
        // Look up the task's remote_id for backend call
        let task = self.get_task_by_id(task_uuid).await?.context("Task missing")?;
        anyhow::ensure!(!task.is_completed && !task.is_deleted, "Task no longer active");
        let remote_id = task.remote_id.clone();

        // Update task via backend using the UpdateTaskArgs structure
        let task_args = crate::backend::UpdateTaskArgs {
            content: None,
            description: None,
            priority: None,
            due_date: due_date.map(std::string::ToString::to_string),
            due_datetime: None,
            duration: None,
            labels: None,
        };
        let updated = self.get_backend().await?.update_task(&remote_id, task_args).await?;

        let mut active_model = task.into_active_model();
        // The backend can normalize the date: Todoist drops the time from a date-only
        // update. Caching its answer keeps the list from rendering a time that is gone.
        active_model.due_date = ActiveValue::Set(updated.due_date);
        active_model.due_datetime = ActiveValue::Set(updated.due_datetime);
        self.commit_task(active_model).await
    }

    /// Update task priority
    pub async fn update_task_priority(&self, task_uuid: &Uuid, priority: i32) -> Result<()> {
        let _guard = self.snapshot_guard.lock().await;
        // Look up the task's remote_id for backend call
        let task = self.get_task_by_id(task_uuid).await?.context("Task missing")?;
        anyhow::ensure!(!task.is_completed && !task.is_deleted, "Task no longer active");
        let remote_id = task.remote_id.clone();

        // Update task via backend using the UpdateTaskArgs structure
        let task_args = crate::backend::UpdateTaskArgs {
            content: None,
            description: None,
            priority: Some(priority),
            due_date: None,
            due_datetime: None,
            duration: None,
            labels: None,
        };
        let _task = self.get_backend().await?.update_task(&remote_id, task_args).await?;

        let mut active_model = task.into_active_model();
        active_model.priority = ActiveValue::Set(priority);
        self.commit_task(active_model).await
    }

    pub async fn complete_task(&self, id: &Uuid) -> Result<()> {
        self.hide_task(id, false).await
    }
    pub async fn delete_task(&self, id: &Uuid) -> Result<()> {
        self.hide_task(id, true).await
    }

    async fn hide_task(&self, id: &Uuid, delete: bool) -> Result<()> {
        let _guard = self.snapshot_guard.lock().await;
        let row = self.get_task_by_id(id).await?.context("Task missing")?;
        anyhow::ensure!(!row.is_deleted && !row.is_completed, "Task no longer active");
        let backend = self.get_backend().await?;
        if delete {
            backend.delete_task(&row.remote_id).await?;
        } else {
            backend.complete_task(&row.remote_id).await?;
        }
        let mut model = row.into_active_model();
        if delete {
            model.is_deleted = ActiveValue::Set(true);
        } else {
            model.is_completed = ActiveValue::Set(true);
        }
        self.commit_task(model).await
    }
    async fn commit_task(&self, model: task::ActiveModel) -> Result<()> {
        let _cache = self.cache_guard.lock().await;
        async {
            let storage = self.storage.lock().await;
            let txn = storage.conn.begin().await?;
            TaskRepository::update(&txn, model).await?;
            txn.commit().await?;
            Ok::<(), anyhow::Error>(())
        }
        .await
        .context("Saved in Todoist, but local cache update failed. Sync to recover")
    }

    /// Restore a soft-deleted or completed task via the remote backend and locally
    /// For completed tasks, reopens them. For deleted tasks, recreates them via backend.
    pub async fn restore_task(&self, task_id: &Uuid) -> Result<()> {
        let _guard = self.snapshot_guard.lock().await;
        // First, get the task from local storage to check its state
        let storage = self.storage.lock().await;
        let task = TaskRepository::get_by_id(&storage.conn, task_id)
            .await?
            .ok_or_else(|| anyhow::anyhow!("Task not found in local storage: {}", task_id))?;

        if task.is_deleted {
            // For deleted tasks, we need to recreate them via backend
            // Look up remote IDs before dropping storage lock
            let remote_project_id = ProjectRepository::get_remote_id(&storage.conn, &task.project_uuid).await?;
            let remote_section_id = if let Some(section_uuid) = &task.section_uuid {
                SectionRepository::get_remote_id(&storage.conn, section_uuid).await?
            } else {
                None
            };
            let remote_parent_id = if let Some(parent_uuid) = &task.parent_uuid {
                Some(TaskRepository::get_remote_id(&storage.conn, parent_uuid).await?)
            } else {
                None
            };

            use crate::entities::{label, task_label};
            use sea_orm::{ColumnTrait, QueryFilter, QuerySelect, QueryTrait};
            let restore_labels = label::Entity::find()
                .filter(
                    label::Column::Uuid.in_subquery(
                        task_label::Entity::find()
                            .select_only()
                            .column(task_label::Column::LabelUuid)
                            .filter(task_label::Column::TaskUuid.eq(*task_id))
                            .into_query(),
                    ),
                )
                .all(&storage.conn)
                .await?
                .into_iter()
                .map(|l| l.name)
                .collect();
            drop(storage);

            // Create the task again via backend
            let task_args = crate::backend::CreateTaskArgs {
                content: task.content.clone(),
                description: task.description.clone().filter(|d| !d.is_empty()),
                project_remote_id: remote_project_id,
                section_remote_id: remote_section_id,
                parent_remote_id: remote_parent_id,
                priority: Some(task.priority),
                due_date: task.due_date.clone(),
                due_datetime: task.due_datetime.clone(),
                duration: task.duration.clone(),
                labels: restore_labels,
            };

            let new_task = self.get_backend().await?.create_task(task_args).await?;

            let mut model = task.into_active_model();
            model.remote_id = ActiveValue::Set(new_task.remote_id);
            model.is_deleted = ActiveValue::Set(false);
            self.commit_task(model).await
        } else {
            anyhow::ensure!(task.is_completed, "Task already active");
            drop(storage);
            self.get_backend().await?.reopen_task(&task.remote_id).await?;
            let mut model = task.into_active_model();
            model.is_completed = ActiveValue::Set(false);
            self.commit_task(model).await
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::backend::{
        Backend, BackendError, BackendLabel, BackendProject, BackendSection, BackendTask, CreateLabelArgs,
        CreateProjectArgs, CreateTaskArgs, UpdateLabelArgs, UpdateProjectArgs, UpdateTaskArgs,
    };
    use crate::entities::{backend, project};
    use crate::storage::LocalStorage;
    use sea_orm::EntityTrait;
    use std::path::PathBuf;
    use std::sync::Arc;
    use tokio::sync::Mutex;

    /// A backend that reports a canned task back from `update_task` and simulates a section outage during sync.
    struct FakeBackend {
        remote: Arc<Mutex<String>>,
        reported: BackendTask,
    }

    #[async_trait::async_trait]
    impl Backend for FakeBackend {
        async fn account(
            &self,
            request: crate::backend::account::Request,
        ) -> Result<crate::backend::account::Response, String> {
            use crate::backend::account::*;
            Ok(match request {
                Request::Profile => Response::Profile(Profile {
                    full_name: "Ada Example".into(),
                    email: Some("ada@example.org".into()),
                    avatar_big: None,
                }),
                Request::Stats => return Err("Statistics unavailable".into()),
                Request::Teams => Response::Teams(vec![Team {
                    id: serde_json::json!("42"),
                    name: "Demo team".into(),
                    role: Some("MEMBER".into()),
                }]),
                Request::Invite(_, _) => return Err("403 Forbidden".into()),
                Request::Create(_) => Response::Notice("Team created".into()),
            })
        }

        async fn update_task(&self, _remote_id: &str, _args: UpdateTaskArgs) -> Result<BackendTask, BackendError> {
            Ok(self.reported.clone())
        }

        async fn fetch_projects(&self) -> Result<Vec<BackendProject>, BackendError> {
            Ok(vec![BackendProject {
                remote_id: "p1".into(),
                name: "Project".into(),
                is_inbox: false,
                is_favorite: false,
                order_index: 0,
                color: None,
                parent_remote_id: None,
            }])
        }

        async fn fetch_tasks(&self) -> Result<Vec<BackendTask>, BackendError> {
            Ok(if *self.remote.lock().await == "active" {
                vec![self.reported.clone()]
            } else {
                vec![]
            })
        }

        async fn fetch_labels(&self) -> Result<Vec<BackendLabel>, BackendError> {
            Ok(Vec::new())
        }

        async fn fetch_sections(&self) -> Result<Vec<BackendSection>, BackendError> {
            if self.remote.lock().await.is_empty() {
                Err(BackendError::Network("section outage".into()))
            } else {
                Ok(vec![])
            }
        }

        async fn create_project(&self, _args: CreateProjectArgs) -> Result<BackendProject, BackendError> {
            unimplemented!()
        }

        async fn update_project(
            &self,
            _remote_id: &str,
            _args: UpdateProjectArgs,
        ) -> Result<BackendProject, BackendError> {
            unimplemented!()
        }

        async fn delete_project(&self, _remote_id: &str) -> Result<(), BackendError> {
            unimplemented!()
        }

        async fn create_task(&self, args: CreateTaskArgs) -> Result<BackendTask, BackendError> {
            *self.remote.lock().await = "active".into();
            let mut task = self.reported.clone();
            task.remote_id = Uuid::new_v4().to_string();
            task.project_remote_id = if args.project_remote_id.is_empty() {
                "inbox".into()
            } else {
                args.project_remote_id
            };
            task.content = args.content;
            task.due_date = args.due_date;
            task.labels = args.labels;
            Ok(task)
        }

        async fn move_task(&self, _remote_id: &str, _project_remote_id: &str) -> Result<(), BackendError> {
            unimplemented!()
        }

        async fn delete_task(&self, _remote_id: &str) -> Result<(), BackendError> {
            let mut remote = self.remote.lock().await;
            if *remote == "fail" {
                return Err(BackendError::Network("offline".into()));
            }
            *remote = "deleted".into();
            Ok(())
        }

        async fn complete_task(&self, _remote_id: &str) -> Result<(), BackendError> {
            let mut remote = self.remote.lock().await;
            if *remote == "fail" {
                return Err(BackendError::Network("offline".into()));
            }
            *remote = "completed".into();
            Ok(())
        }

        async fn reopen_task(&self, _remote_id: &str) -> Result<(), BackendError> {
            let mut remote = self.remote.lock().await;
            if *remote == "fail" {
                return Err(BackendError::Network("offline".into()));
            }
            *remote = "active".into();
            Ok(())
        }

        async fn create_label(&self, _args: CreateLabelArgs) -> Result<BackendLabel, BackendError> {
            unimplemented!()
        }

        async fn update_label(&self, _remote_id: &str, _args: UpdateLabelArgs) -> Result<BackendLabel, BackendError> {
            unimplemented!()
        }

        async fn delete_label(&self, _remote_id: &str) -> Result<(), BackendError> {
            unimplemented!()
        }
    }

    fn reported_task(due_date: Option<&str>, due_datetime: Option<&str>) -> BackendTask {
        BackendTask {
            remote_id: "t1".to_string(),
            content: "Task".to_string(),
            description: None,
            project_remote_id: "p1".to_string(),
            section_remote_id: None,
            parent_remote_id: None,
            priority: 1,
            order_index: 0,
            due_date: due_date.map(str::to_string),
            due_datetime: due_datetime.map(str::to_string),
            is_recurring: false,
            deadline: None,
            duration: None,
            is_completed: false,
            labels: Vec::new(),
        }
    }

    /// A cached timed task plus a service whose backend answers `update_task` with `reported`.
    async fn test_service(
        label: &str,
        due_date: Option<&str>,
        due_datetime: Option<&str>,
        reported: BackendTask,
    ) -> (PathBuf, Arc<Mutex<LocalStorage>>, SyncService, Uuid) {
        let db_path = std::env::temp_dir().join(format!("minimalist-{label}-{}.db", Uuid::new_v4()));
        let storage = LocalStorage::new_at(db_path.clone()).await.unwrap();

        let backend_uuid = Uuid::new_v4();
        let project_uuid = Uuid::new_v4();
        let task_uuid = Uuid::new_v4();

        backend::Entity::insert(backend::ActiveModel {
            uuid: ActiveValue::Set(backend_uuid),
            backend_type: ActiveValue::Set("test".to_string()),
            name: ActiveValue::Set("Test".to_string()),
            credentials: ActiveValue::Set("{}".to_string()),
        })
        .exec(&storage.conn)
        .await
        .unwrap();

        project::Entity::insert(project::ActiveModel {
            uuid: ActiveValue::Set(project_uuid),
            backend_uuid: ActiveValue::Set(backend_uuid),
            remote_id: ActiveValue::Set("p1".to_string()),
            name: ActiveValue::Set("Project".to_string()),
            is_favorite: ActiveValue::Set(false),
            is_inbox_project: ActiveValue::Set(false),
            color: ActiveValue::Set(None),
            order_index: ActiveValue::Set(0),
            parent_uuid: ActiveValue::Set(None),
        })
        .exec(&storage.conn)
        .await
        .unwrap();

        task::Entity::insert(task::ActiveModel {
            uuid: ActiveValue::Set(task_uuid),
            backend_uuid: ActiveValue::Set(backend_uuid),
            remote_id: ActiveValue::Set("t1".to_string()),
            content: ActiveValue::Set("Task".to_string()),
            description: ActiveValue::Set(None),
            project_uuid: ActiveValue::Set(project_uuid),
            section_uuid: ActiveValue::Set(None),
            parent_uuid: ActiveValue::Set(None),
            priority: ActiveValue::Set(1),
            order_index: ActiveValue::Set(0),
            due_date: ActiveValue::Set(due_date.map(str::to_string)),
            due_datetime: ActiveValue::Set(due_datetime.map(str::to_string)),
            is_recurring: ActiveValue::Set(false),
            deadline: ActiveValue::Set(None),
            duration: ActiveValue::Set(None),
            is_completed: ActiveValue::Set(false),
            is_deleted: ActiveValue::Set(false),
        })
        .exec(&storage.conn)
        .await
        .unwrap();

        let storage = Arc::new(Mutex::new(storage));
        let service = SyncService::new_for_test_with_backend(
            storage.clone(),
            backend_uuid,
            Box::new(FakeBackend {
                reported,
                remote: Default::default(),
            }),
        )
        .await;

        (db_path, storage, service, task_uuid)
    }

    pub(crate) async fn populated_service() -> (PathBuf, Arc<Mutex<LocalStorage>>, SyncService) {
        let (path, db, service, _) =
            test_service("ui", Some(&datetime::format_today()), None, reported_task(None, None)).await;
        {
            let guard = db.lock().await;
            service
                .store_projects_batch(
                    &guard.conn,
                    &[BackendProject {
                        remote_id: "inbox".into(),
                        name: "Inbox".into(),
                        is_inbox: true,
                        is_favorite: false,
                        order_index: 1,
                        color: None,
                        parent_remote_id: None,
                    }],
                )
                .await
                .unwrap();
            service
                .store_labels_batch(
                    &guard.conn,
                    &[BackendLabel {
                        remote_id: "one".into(),
                        name: "urgent".into(),
                        order_index: 1,
                        is_favorite: false,
                    }],
                )
                .await
                .unwrap();
        }
        (path, db, service)
    }

    // This test binary, not the distributed application, is the online PTY fixture.
    #[cfg(target_os = "linux")]
    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "driven by tests/interaction.py on a Linux pseudo-terminal"]
    async fn interactive_fixture() {
        let (path, db, service) = populated_service().await;
        let (config, warnings) = crate::config::Config::load().unwrap();
        crate::ui::run_app(service, config, warnings).await.unwrap();
        teardown(path, db).await;
    }

    #[tokio::test]
    async fn creation_through_app_selects_the_persisted_task_in_each_view() {
        use crate::ui::{
            app_component::AppComponent,
            core::{actions::Action, Component, EventType, SidebarSelection as View},
        };
        use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        async fn drain(app: &mut AppComponent, expected: &str) {
            tokio::time::timeout(std::time::Duration::from_secs(5), async {
                loop {
                    for action in app.process_background_actions() {
                        let action = app.update(action);
                        app.handle_app_action(action).await;
                    }
                    if !app.state.loading
                        && (expected.is_empty()
                            || app
                                .state
                                .tasks
                                .iter()
                                .any(|t| t.content == expected && Some(t.uuid) == app.selected_task_id()))
                    {
                        break;
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
                }
            })
            .await
            .unwrap();
        }
        let (path, db, service) = populated_service().await;
        let projects = service.get_projects().await.unwrap();
        let inbox = projects.iter().find(|p| p.is_inbox_project).unwrap().uuid;
        let project = projects.iter().find(|p| !p.is_inbox_project).unwrap().uuid;
        let label = service.get_labels().await.unwrap()[0].uuid;
        let mut app = AppComponent::new(service.clone(), Default::default(), vec![]);
        for (view, name, date, destination) in [
            (View::Today, 'u', Some(0), inbox),
            (View::Tomorrow, 'b', Some(1), inbox),
            (View::Project(project), 'c', None, project),
            (View::Label(label), 'd', None, inbox),
            (View::Upcoming, 'e', Some(2), inbox),
        ] {
            app.handle_app_action(Action::NavigateToSidebar(view)).await;
            drain(&mut app, "").await;
            let mut keys = vec![KeyCode::Char('a'), KeyCode::Char(name)];
            if view == View::Upcoming {
                keys.push(KeyCode::PageDown);
            }
            keys.push(KeyCode::Enter);
            for code in keys {
                app.handle_event(EventType::Key(KeyEvent::new(code, KeyModifiers::NONE)))
                    .await
                    .unwrap();
            }
            drain(&mut app, &name.to_string()).await;
            assert_eq!(app.state.sidebar_selection, view);
            let row = service.get_task_by_id(&app.selected_task_id().unwrap()).await.unwrap().unwrap();
            assert_eq!(row.due_date, date.map(datetime::format_date_with_offset));
            assert_eq!(row.project_uuid, destination);
            if view == View::Label(label) {
                assert_eq!(service.get_tasks_with_label(label).await.unwrap()[0].uuid, row.uuid);
            }
        }
        drop(app);
        teardown(path, db).await;
    }

    #[tokio::test]
    async fn remote_and_cache_visibility_follow_confirmed_mutations() {
        use sea_orm::ConnectionTrait;
        let today = datetime::format_today();
        let (path, db, original, id) = test_service("status", Some(&today), None, reported_task(None, None)).await;
        let remote = Arc::new(Mutex::new(String::from("fail")));
        let service = SyncService::new_for_test_with_backend(
            db.clone(),
            original.backend_uuid,
            Box::new(FakeBackend {
                reported: reported_task(Some(&today), None),
                remote: remote.clone(),
            }),
        )
        .await;
        let project = service.get_task_by_id(&id).await.unwrap().unwrap().project_uuid;
        assert!(service.complete_task(&id).await.is_err());
        assert_eq!(service.get_tasks_for_today().await.unwrap().len(), 1);
        *remote.lock().await = "active".into();
        for deleted in [false, true] {
            if deleted {
                service.delete_task(&id).await.unwrap();
            } else {
                service.complete_task(&id).await.unwrap();
            }
            assert_eq!(*remote.lock().await, if deleted { "deleted" } else { "completed" });
            let row = service.get_task_by_id(&id).await.unwrap().unwrap();
            assert_eq!((row.is_completed, row.is_deleted), (!deleted, deleted));
            assert!(service.get_tasks_for_today().await.unwrap().is_empty());
            assert!(service.get_tasks_for_upcoming().await.unwrap().is_empty());
            assert!(service.get_tasks_for_project(&project).await.unwrap().is_empty());
            assert!(service.search_tasks("Task").await.unwrap().is_empty());
            assert!(matches!(
                service.sync().await.unwrap(),
                crate::sync::SyncStatus::Success
            ));
            assert!(service.get_tasks_for_today().await.unwrap().is_empty());
            service.restore_task(&id).await.unwrap();
            assert_eq!(*remote.lock().await, "active");
            assert_eq!(service.get_tasks_for_today().await.unwrap()[0].uuid, id);
        }
        let table = <task::Entity as sea_orm::EntityName>::table_name(&task::Entity);
        db.lock()
            .await
            .conn
            .execute_unprepared(&format!(
                "CREATE TRIGGER block_write BEFORE UPDATE ON {table} BEGIN SELECT RAISE(ABORT,'full'); END"
            ))
            .await
            .unwrap();
        assert!(service
            .complete_task(&id)
            .await
            .unwrap_err()
            .to_string()
            .contains("Saved in Todoist"));
        assert_eq!(*remote.lock().await, "completed");
        assert_eq!(service.get_tasks_for_today().await.unwrap().len(), 1);
        teardown(path, db).await;
    }

    #[tokio::test]
    async fn status_changes_cross_the_event_loop_and_a_real_render() {
        use crate::ui::{
            app_component::AppComponent,
            core::{actions::Action, Component, EventType, SidebarSelection},
        };
        use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        use ratatui::{backend::TestBackend, Terminal};
        async fn render_after_load(app: &mut AppComponent) -> String {
            tokio::time::timeout(std::time::Duration::from_secs(5), async {
                loop {
                    for action in app.process_background_actions() {
                        let loaded = matches!(action, Action::DataLoaded { .. });
                        let processed = app.update(action);
                        app.handle_app_action(processed).await;
                        if loaded {
                            let mut term = Terminal::new(TestBackend::new(132, 28)).unwrap();
                            term.draw(|f| app.render(f, f.area())).unwrap();
                            return term.backend().buffer().content().iter().map(|cell| cell.symbol()).collect();
                        }
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
                }
            })
            .await
            .unwrap()
        }
        let today = datetime::format_today();
        let (path, db, original, id) =
            test_service("render-status", Some(&today), None, reported_task(None, None)).await;
        let remote = Arc::new(Mutex::new(String::from("active")));
        let mut reported = reported_task(Some(&today), None);
        reported.content = "UniqueRemoteRow".into();
        let service = SyncService::new_for_test_with_backend(
            db.clone(),
            original.backend_uuid,
            Box::new(FakeBackend {
                reported,
                remote: remote.clone(),
            }),
        )
        .await;
        let mut app = AppComponent::new(service.clone(), Default::default(), vec![]);
        assert!(matches!(
            service.sync().await.unwrap(),
            crate::sync::SyncStatus::Success
        ));
        app.handle_app_action(Action::NavigateToSidebar(SidebarSelection::Today)).await;
        assert!(render_after_load(&mut app).await.contains("UniqueRemoteRow"));
        for (key, state) in [(' ', "completed"), ('u', "active"), ('x', "completed")] {
            app.handle_event(EventType::Key(KeyEvent::new(KeyCode::Char(key), KeyModifiers::NONE)))
                .await
                .unwrap();
            let screen = render_after_load(&mut app).await;
            assert_eq!(screen.contains("UniqueRemoteRow"), state == "active");
            assert_eq!(*remote.lock().await, state);
            assert_eq!(
                service.get_task_by_id(&id).await.unwrap().unwrap().is_completed,
                state == "completed"
            );
        }
        *remote.lock().await = "active".into();
        app.handle_app_action(Action::SyncCompleted(service.sync().await.unwrap()))
            .await;
        assert!(render_after_load(&mut app).await.contains("UniqueRemoteRow"));
        app.handle_app_action(Action::DeleteTask(id)).await;
        assert!(!render_after_load(&mut app).await.contains("UniqueRemoteRow"));
        assert_eq!(*remote.lock().await, "deleted");
        assert!(service.get_task_by_id(&id).await.unwrap().unwrap().is_deleted);
        drop(app);
        teardown(path, db).await;
    }

    pub(crate) async fn teardown(db_path: PathBuf, storage: Arc<Mutex<LocalStorage>>) {
        storage.lock().await.conn.clone().close().await.unwrap();
        let _ = std::fs::remove_file(db_path);
    }

    /// Pressing `t` on a timed task moves it to today and Todoist drops the time. The cached
    /// row must drop it too, or the list keeps rendering the old timestamp.
    #[tokio::test]
    async fn changing_the_due_day_clears_the_cached_time() {
        let (db_path, storage, service, task_uuid) = test_service(
            "due-date-clears-time",
            Some("2026-11-20"),
            Some("2026-11-20T13:00:00"),
            reported_task(Some("2026-11-21"), None),
        )
        .await;

        service.update_task_due_date(&task_uuid, Some("2026-11-21")).await.unwrap();

        let stored = TaskRepository::get_by_id(&storage.lock().await.conn, &task_uuid)
            .await
            .unwrap()
            .expect("task is still cached");
        teardown(db_path, storage).await;

        assert_eq!(stored.due_date.as_deref(), Some("2026-11-21"));
        assert_eq!(
            stored.due_datetime, None,
            "a time the backend dropped must not survive in the cache"
        );
    }

    /// Whatever the backend reports after the update is what the cache must hold, time included.
    #[tokio::test]
    async fn cached_due_fields_come_from_the_backend_response() {
        let (db_path, storage, service, task_uuid) = test_service(
            "due-date-from-response",
            Some("2026-11-20"),
            Some("2026-11-20T13:00:00"),
            reported_task(Some("2026-11-21"), Some("2026-11-21T09:30:00")),
        )
        .await;

        service.update_task_due_date(&task_uuid, Some("2026-11-21")).await.unwrap();

        let stored = TaskRepository::get_by_id(&storage.lock().await.conn, &task_uuid)
            .await
            .unwrap()
            .expect("task is still cached");
        teardown(db_path, storage).await;

        assert_eq!(stored.due_date.as_deref(), Some("2026-11-21"));
        assert_eq!(stored.due_datetime.as_deref(), Some("2026-11-21T09:30:00"));
    }

    #[tokio::test]
    async fn failed_section_fetch_does_not_apply_partial_snapshot() {
        let (path, storage, service, id) = test_service("section-error", None, None, reported_task(None, None)).await;
        assert!(
            matches!(service.force_sync().await.unwrap(),crate::sync::SyncStatus::Error{message} if message.contains("section outage"))
        );
        assert!(service.get_task_by_id(&id).await.unwrap().is_some());
        teardown(path, storage).await;
    }
}
