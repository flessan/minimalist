use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use minimalist::entities::{project, section, task};
use minimalist::ui::components::task_list_item_component::TaskListItemType;
use minimalist::ui::components::TaskListComponent;
use minimalist::ui::core::{
    actions::{Action, DialogType},
    Component, SidebarSelection,
};
use uuid::Uuid;

#[test]
fn test_task_list_component_creation() {
    // Test that TaskListComponent can be created without panicking
    let _task_list = TaskListComponent::new();
}

fn project_model(uuid: Uuid) -> project::Model {
    project::Model {
        uuid,
        backend_uuid: Uuid::nil(),
        remote_id: "p1".to_string(),
        name: "Project".to_string(),
        is_favorite: false,
        is_inbox_project: false,
        color: None,
        order_index: 0,
        parent_uuid: None,
    }
}

fn section_model(uuid: Uuid, project_uuid: Uuid) -> section::Model {
    section::Model {
        uuid,
        backend_uuid: Uuid::nil(),
        remote_id: "s1".to_string(),
        name: "Section".to_string(),
        project_uuid,
        order_index: 0,
    }
}

fn task_model(project_uuid: Uuid, section_uuid: Option<Uuid>, content: &str) -> task::Model {
    task::Model {
        uuid: Uuid::new_v4(),
        backend_uuid: Uuid::nil(),
        remote_id: content.to_string(),
        content: content.to_string(),
        description: None,
        project_uuid,
        section_uuid,
        parent_uuid: None,
        priority: 1,
        order_index: 0,
        due_date: None,
        due_datetime: None,
        is_recurring: false,
        deadline: None,
        duration: None,
        is_completed: false,
        is_deleted: false,
    }
}

fn task_list_with_tasks(count: usize) -> TaskListComponent {
    let project_uuid = Uuid::new_v4();
    let tasks = (0..count)
        .map(|index| task_model(project_uuid, None, &format!("task-{index:02}")))
        .collect();
    let mut component = TaskListComponent::new();
    component.update_data(
        tasks,
        Vec::new(),
        vec![project_model(project_uuid)],
        Vec::new(),
        SidebarSelection::Project(project_uuid),
    );
    component
}

#[test]
fn keyboard_navigation_supports_home_end_and_page_movement() {
    let mut component = task_list_with_tasks(24);

    component.handle_key_events(KeyEvent::new(KeyCode::End, KeyModifiers::NONE));
    assert_eq!(component.get_selected_task().unwrap().content, "task-23");

    component.handle_key_events(KeyEvent::new(KeyCode::Home, KeyModifiers::NONE));
    assert_eq!(component.get_selected_task().unwrap().content, "task-00");

    component.handle_key_events(KeyEvent::new(KeyCode::PageDown, KeyModifiers::NONE));
    assert_eq!(component.get_selected_task().unwrap().content, "task-09");

    component.handle_key_events(KeyEvent::new(KeyCode::PageUp, KeyModifiers::NONE));
    assert_eq!(component.get_selected_task().unwrap().content, "task-00");

    component.handle_key_events(KeyEvent::new(KeyCode::Char('d'), KeyModifiers::CONTROL));
    assert_eq!(component.get_selected_task().unwrap().content, "task-05");

    component.handle_key_events(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL));
    assert_eq!(component.get_selected_task().unwrap().content, "task-00");
}

#[test]
fn task_actions_have_fast_keyboard_aliases() {
    let mut component = task_list_with_tasks(1);
    let task_uuid = component.get_selected_task().unwrap().uuid;

    assert!(matches!(
        component.handle_key_events(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::NONE)),
        Action::CompleteTask(id) if id == task_uuid
    ));
    assert!(matches!(
        component.handle_key_events(KeyEvent::new(KeyCode::Char(' '), KeyModifiers::NONE)),
        Action::CompleteTask(id) if id == task_uuid
    ));
    assert!(matches!(
        component.handle_key_events(KeyEvent::new(KeyCode::Char('n'), KeyModifiers::NONE)),
        Action::ShowDialog(DialogType::TaskCreation { .. })
    ));
}

#[test]
fn selected_task_content_uses_the_focus_accent() {
    use minimalist::theme::Theme;
    use ratatui::{backend::TestBackend, Terminal};

    let mut component = task_list_with_tasks(1);
    component.focused = true;
    let theme = Theme::default();
    component.update_theme(theme.clone());

    let mut terminal = Terminal::new(TestBackend::new(80, 10)).unwrap();
    terminal.draw(|frame| component.render(frame, frame.area())).unwrap();

    let selected_character = terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .find(|cell| cell.symbol() == "t" && cell.fg == theme.accent)
        .expect("selected task title should use the focus accent");
    assert!(selected_character.modifier.contains(ratatui::style::Modifier::BOLD));
}

fn rendered_task_contents(component: &TaskListComponent) -> Vec<String> {
    component
        .items
        .iter()
        .filter_map(|item| match item {
            TaskListItemType::Task(task_item) => Some(task_item.task.content.clone()),
            _ => None,
        })
        .collect()
}

/// A task pointing at a section we don't have loaded must still be rendered, not swallowed.
/// Happens on a torn read between the sections query and the tasks query across a sync commit,
/// or when a task's section belongs to another project.
#[test]
fn test_tasks_with_unknown_section_are_still_rendered() {
    let project_uuid = Uuid::new_v4();
    let known_section = Uuid::new_v4();
    let other_project_section = Uuid::new_v4();

    let mut component = TaskListComponent::new();
    component.update_data(
        vec![
            task_model(project_uuid, None, "loose"),
            task_model(project_uuid, Some(known_section), "in known section"),
            task_model(project_uuid, Some(Uuid::new_v4()), "section not loaded"),
            task_model(project_uuid, Some(other_project_section), "section of another project"),
        ],
        vec![
            section_model(known_section, project_uuid),
            section_model(other_project_section, Uuid::new_v4()),
        ],
        vec![project_model(project_uuid)],
        Vec::new(),
        SidebarSelection::Project(project_uuid),
    );

    let mut rendered = rendered_task_contents(&component);
    rendered.sort();
    assert_eq!(
        rendered,
        vec!["in known section", "loose", "section not loaded", "section of another project",]
    );
}

/// A background sync landing mid-navigation rebuilds the list. The cursor is a row number,
/// so a task arriving above it silently slides it onto a different task.
#[test]
fn test_select_task_re_anchors_the_cursor_after_a_reload() {
    let project_uuid = Uuid::new_v4();
    let first = task_model(project_uuid, None, "first");
    let second = task_model(project_uuid, None, "second");
    let second_uuid = second.uuid;
    let projects = vec![project_model(project_uuid)];

    let mut component = TaskListComponent::new();
    component.update_data(
        vec![first.clone(), second.clone()],
        Vec::new(),
        projects.clone(),
        Vec::new(),
        SidebarSelection::Project(project_uuid),
    );
    component.selected_index = 1;
    assert_eq!(component.get_selected_task().map(|task| task.uuid), Some(second_uuid));

    component.update_data(
        vec![task_model(project_uuid, None, "arrived"), first, second],
        Vec::new(),
        projects,
        Vec::new(),
        SidebarSelection::Project(project_uuid),
    );
    assert_eq!(
        component.get_selected_task().map(|task| task.content.as_str()),
        Some("first"),
        "the rebuild alone leaves the cursor on a row number"
    );

    component.select_task(second_uuid);
    assert_eq!(component.get_selected_task().map(|task| task.uuid), Some(second_uuid));
}

#[test]
fn filtered_subtrees_keep_visible_descendants_once() {
    let p = Uuid::new_v4();
    for (view, offset) in [
        (SidebarSelection::Today, 0),
        (SidebarSelection::Tomorrow, 1),
        (SidebarSelection::Upcoming, 4),
        (SidebarSelection::Label(Uuid::new_v4()), 0),
    ] {
        let mut child = task_model(p, None, "child");
        child.parent_uuid = Some(Uuid::new_v4());
        child.due_date = Some(minimalist::utils::datetime::format_date_with_offset(offset));
        let mut nested = task_model(p, None, "nested");
        nested.parent_uuid = Some(child.uuid);
        nested.due_date = child.due_date.clone();
        let mut list = TaskListComponent::new();
        list.update_data(vec![nested, child], vec![], vec![], vec![], view);
        assert_eq!(rendered_task_contents(&list), ["child", "nested"]);
        assert!(list.items.iter().any(|i| matches!(i,TaskListItemType::Task(t) if t.depth==1)));
    }
}

#[test]
fn upcoming_promotes_child_to_its_own_date() {
    let p = Uuid::new_v4();
    let mut parent = task_model(p, None, "later");
    parent.due_date = Some(minimalist::utils::datetime::format_date_with_offset(3));
    let mut child = task_model(p, None, "earlier");
    child.parent_uuid = Some(parent.uuid);
    child.due_date = Some(minimalist::utils::datetime::format_today());
    let mut list = TaskListComponent::new();
    list.update_data(vec![parent, child], vec![], vec![], vec![], SidebarSelection::Upcoming);
    assert_eq!(rendered_task_contents(&list), ["earlier", "later"]);
}

#[test]
fn label_badge_obeys_display_switch() {
    use minimalist::ui::core::Component;
    use ratatui::{backend::TestBackend, Terminal};
    let task = task_model(Uuid::new_v4(), None, "Research");
    let label = minimalist::entities::label::Model {
        uuid: Uuid::new_v4(),
        backend_uuid: Uuid::nil(),
        name: "urgent".into(),
        remote_id: "1".into(),
        is_favorite: false,
        order_index: 1,
    };
    let mut list = TaskListComponent::new();
    list.badges = std::sync::Arc::new([(task.uuid, vec![label.clone()])].into());
    list.update_data(
        vec![task],
        vec![],
        vec![],
        vec![label.clone()],
        SidebarSelection::Label(label.uuid),
    );
    let mut term = Terminal::new(TestBackend::new(90, 10)).unwrap();
    for enabled in [true, false] {
        list.display_config.show_labels = enabled;
        term.draw(|f| list.render(f, f.area())).unwrap();
        let screen: String = term.backend().buffer().content().iter().map(|c| c.symbol()).collect();
        assert_eq!(screen.contains("@urgent"), enabled);
    }
}
