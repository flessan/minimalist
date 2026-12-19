use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use minimalist::entities::project;
use minimalist::ui::components::SidebarComponent;
use minimalist::ui::core::{actions::Action, Component, SidebarSelection};
use uuid::Uuid;

fn project_model(name: &str) -> project::Model {
    project::Model {
        uuid: Uuid::new_v4(),
        backend_uuid: Uuid::nil(),
        remote_id: name.to_string(),
        name: name.to_string(),
        is_favorite: false,
        is_inbox_project: false,
        color: None,
        order_index: 0,
        parent_uuid: None,
    }
}

/// The sidebar re-derives its highlighted row from the selection on every reload. A sync
/// returning the projects in another order used to slide the highlight onto a neighbour.
#[test]
fn selection_follows_its_project_across_a_reorder() {
    let alpha = project_model("Alpha");
    let beta = project_model("Beta");

    let mut sidebar = SidebarComponent::new();
    sidebar.update_data(vec![alpha.clone(), beta.clone()], Vec::new());
    sidebar.selection = SidebarSelection::Project(beta.uuid);

    // A sync hands back the same projects in a different order.
    sidebar.update_data(vec![beta.clone(), alpha.clone()], Vec::new());

    // Sorted display order is Today, Tomorrow, Upcoming, Alpha, Beta, so the item before the
    // cursor is Alpha only if the cursor is still on Beta.
    let previous = sidebar.handle_key_events(KeyEvent::new(KeyCode::Char('K'), KeyModifiers::SHIFT));
    assert!(
        matches!(previous, Action::NavigateToSidebar(SidebarSelection::Project(uuid)) if uuid == alpha.uuid),
        "expected the cursor to still be on Beta, got {previous:?}"
    );
}

#[test]
fn project_color_is_opt_in() {
    use ratatui::{backend::TestBackend, style::Color, Terminal};
    let mut project = project_model("Design");
    project.color = Some("berry_red".into());
    let mut sidebar = SidebarComponent::new();
    sidebar.update_data(vec![project], vec![]);
    let mut term = Terminal::new(TestBackend::new(32, 10)).unwrap();
    for enabled in [false, true] {
        sidebar.show_project_colors = enabled;
        term.draw(|f| sidebar.render(f, f.area())).unwrap();
        assert_eq!(
            term.backend()
                .buffer()
                .content()
                .iter()
                .any(|c| c.fg == Color::Rgb(184, 37, 95)),
            enabled
        );
    }
}


#[test]
fn sidebar_supports_home_end_and_page_navigation() {
    use ratatui::{backend::TestBackend, Terminal};

    let projects: Vec<_> = (0..25)
        .map(|index| project_model(&format!("Project {index:02}")))
        .collect();
    let project_ids: Vec<_> = projects.iter().map(|project| project.uuid).collect();
    let last = project_ids[24];
    let mut sidebar = SidebarComponent::new();
    sidebar.update_data(projects, Vec::new());

    let mut terminal = Terminal::new(TestBackend::new(40, 12)).unwrap();
    terminal.draw(|frame| sidebar.render(frame, frame.area())).unwrap();

    let press = |code| KeyEvent::new(code, KeyModifiers::NONE);

    assert!(matches!(
        sidebar.handle_key_events(press(KeyCode::Home)),
        Action::NavigateToSidebar(SidebarSelection::Today)
    ));

    let page = sidebar.handle_key_events(press(KeyCode::PageDown));
    assert!(matches!(
        page,
        Action::NavigateToSidebar(SidebarSelection::Project(uuid)) if uuid == project_ids[6]
    ));

    assert!(matches!(
        sidebar.handle_key_events(press(KeyCode::End)),
        Action::NavigateToSidebar(SidebarSelection::Project(uuid)) if uuid == last
    ));

    assert!(matches!(
        sidebar.handle_key_events(press(KeyCode::PageUp)),
        Action::NavigateToSidebar(SidebarSelection::Project(uuid)) if uuid == project_ids[15]
    ));

}
