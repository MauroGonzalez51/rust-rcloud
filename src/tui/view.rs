use crate::tui::{commands::RootMenu, widgets::tree_menu::TreeMenu};
use ratatui::{
    Frame,
    layout::{Constraint, Layout},
    style::{Modifier, Style},
    widgets::{Paragraph, StatefulWidget, Wrap},
};

/// Smallest terminal the menu is laid out for. Below it a message is shown
/// instead of a broken frame.
pub const MIN_WIDTH: u16 = 30;
pub const MIN_HEIGHT: u16 = 8;

/// Hints for the keys that matter right now: `Esc` only exists below the root,
/// where `q` quits, and the movement hint is the first to go on narrow widths.
fn footer_text(width: u16, at_root: bool) -> &'static str {
    match (width >= 50, at_root) {
        (true, true) => "up/down move ⋅ enter open ⋅ q quit",
        (true, false) => "up/down move ⋅ enter open ⋅ esc back",
        (false, true) => "enter open ⋅ q quit",
        (false, false) => "enter open ⋅ esc back",
    }
}

/// Draws the whole screen: the menu and a one-line footer, or the too-small
/// message.
pub fn draw(frame: &mut Frame, menu: &TreeMenu<RootMenu>, state: &mut RootMenu) {
    let area = frame.area();

    if area.width < MIN_WIDTH || area.height < MIN_HEIGHT {
        frame.render_widget(
            Paragraph::new(format!(
                "terminal too small\nneed {}x{} (now {}x{})\nq quits",
                MIN_WIDTH, MIN_HEIGHT, area.width, area.height
            ))
            .wrap(Wrap { trim: true }),
            area,
        );
        return;
    }

    let [body, footer] = Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(area);
    let at_root = matches!(state, RootMenu::Root(_));

    menu.clone().render(body, frame.buffer_mut(), state);

    frame.render_widget(
        Paragraph::new(footer_text(area.width, at_root))
            .style(Style::default().add_modifier(Modifier::DIM)),
        footer,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::{
        commands::RootMenuVariant,
        utils::prelude::{TreeNodeGetBy, TreeNodeOperations, TreeNodeRef},
    };
    use ratatui::{Terminal, backend::TestBackend};

    fn render(width: u16, height: u16, open_sync: bool) -> String {
        let tree: TreeNodeRef<RootMenu> = RootMenu::Root(RootMenuVariant::Placeholder).into();
        let mut state = tree.borrow().value.clone();
        let mut menu = TreeMenu::new(tree.clone());

        if open_sync {
            let mut current = tree.get(TreeNodeGetBy::Value(state.clone())).unwrap();
            menu.navigate_right(&mut current, &mut state);
        }

        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal
            .draw(|frame| draw(frame, &menu, &mut state))
            .unwrap();

        let buffer = terminal.backend().buffer().clone();

        (0..height)
            .map(|y| {
                (0..width)
                    .map(|x| buffer[(x, y)].symbol().to_string())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn root_lists_groups_with_sync_first_and_no_exit_entry() {
        let screen = render(80, 24, false);

        let sync = screen.find("Sync").expect("Sync is listed");
        let path = screen.find("Path").expect("Path is listed");
        let registry = screen.find("Registry").expect("Registry is listed");

        assert!(sync < path && path < registry);
        assert!(!screen.contains("Exit"));
        assert!(screen.contains("q quit"));
    }

    #[test]
    fn submenu_shows_two_panes_when_wide() {
        let screen = render(80, 24, true);

        assert!(screen.contains("One path"), "children are listed");
        assert!(screen.contains("Registry"), "the level above stays visible");
        assert!(screen.contains("esc back"));
    }

    #[test]
    fn submenu_collapses_to_one_pane_at_60_columns() {
        let screen = render(60, 24, true);

        assert!(
            screen.contains("Main > Sync"),
            "title carries the breadcrumb"
        );
        assert!(screen.contains("One path"));
        assert!(!screen.contains("Registry"), "the level above is dropped");
    }

    #[test]
    fn too_small_terminal_names_the_needed_size() {
        let screen = render(20, 5, false);

        assert!(screen.contains("terminal too small"));
        assert!(screen.contains("need 30x8 (now 20x5)"));
    }

    #[test]
    fn minimum_size_still_renders_the_menu() {
        let screen = render(MIN_WIDTH, MIN_HEIGHT, true);

        assert!(screen.contains("One path"));
        assert!(!screen.contains("too small"));
    }

    #[test]
    fn labels_are_unique_within_each_menu_level() {
        let tree: TreeNodeRef<RootMenu> = RootMenu::Root(RootMenuVariant::Placeholder).into();

        for group in tree.borrow().children() {
            let labels: Vec<String> = group
                .borrow()
                .children()
                .iter()
                .map(|c| c.borrow().value.to_string())
                .collect();
            let mut unique = labels.clone();
            unique.sort();
            unique.dedup();

            assert_eq!(labels.len(), unique.len(), "duplicate labels: {labels:?}");
        }
    }
}
