use crate::config::app::KeyBindings;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// What a key press asks the menu to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    Up,
    Down,
    /// Open the selected submenu or run the selected action.
    Open,
    /// Go up one level. Does nothing at the root.
    Back,
    /// Go up one level, or leave the TUI at the root.
    BackOrQuit,
    /// Leave the TUI from anywhere.
    Quit,
}

/// Maps a key press to a menu action, honoring the configured bindings.
///
/// `Esc` only ever goes back and never quits. `q` (the configured quit keys)
/// goes back in a submenu and quits at the root, and `Ctrl+C` always quits,
/// since raw mode delivers it as a plain key.
pub fn map_key(key: &KeyEvent, bindings: &KeyBindings) -> Option<MenuAction> {
    if key.modifiers.contains(KeyModifiers::CONTROL) {
        return match key.code {
            KeyCode::Char('c') => Some(MenuAction::Quit),
            _ => None,
        };
    }

    match key.code {
        KeyCode::Down => Some(MenuAction::Down),
        KeyCode::Up => Some(MenuAction::Up),
        KeyCode::Enter | KeyCode::Right => Some(MenuAction::Open),
        KeyCode::Left | KeyCode::Esc => Some(MenuAction::Back),
        KeyCode::Char(c) if bindings.quit.contains(&c) => Some(MenuAction::BackOrQuit),
        KeyCode::Char(c) if bindings.down.contains(&c) => Some(MenuAction::Down),
        KeyCode::Char(c) if bindings.up.contains(&c) => Some(MenuAction::Up),
        KeyCode::Char(c) if bindings.right.contains(&c) => Some(MenuAction::Open),
        KeyCode::Char(c) if bindings.left.contains(&c) => Some(MenuAction::Back),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    #[test]
    fn arrows_and_configured_letters_navigate() {
        let bindings = KeyBindings::default();

        assert_eq!(
            map_key(&key(KeyCode::Down), &bindings),
            Some(MenuAction::Down)
        );
        assert_eq!(
            map_key(&key(KeyCode::Char('j')), &bindings),
            Some(MenuAction::Down)
        );
        assert_eq!(
            map_key(&key(KeyCode::Char('k')), &bindings),
            Some(MenuAction::Up)
        );
        assert_eq!(
            map_key(&key(KeyCode::Char('l')), &bindings),
            Some(MenuAction::Open)
        );
        assert_eq!(
            map_key(&key(KeyCode::Enter), &bindings),
            Some(MenuAction::Open)
        );
        assert_eq!(
            map_key(&key(KeyCode::Char('h')), &bindings),
            Some(MenuAction::Back)
        );
    }

    #[test]
    fn left_key_follows_the_configuration() {
        let bindings = KeyBindings {
            left: vec!['a'],
            ..KeyBindings::default()
        };

        assert_eq!(
            map_key(&key(KeyCode::Char('a')), &bindings),
            Some(MenuAction::Back)
        );
        assert_eq!(map_key(&key(KeyCode::Char('h')), &bindings), None);
    }

    #[test]
    fn escape_goes_back_and_never_quits() {
        let action = map_key(&key(KeyCode::Esc), &KeyBindings::default());

        assert_eq!(action, Some(MenuAction::Back));
    }

    #[test]
    fn q_backs_out_or_quits_and_ctrl_c_always_quits() {
        let bindings = KeyBindings::default();
        let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);

        assert_eq!(
            map_key(&key(KeyCode::Char('q')), &bindings),
            Some(MenuAction::BackOrQuit)
        );
        assert_eq!(map_key(&ctrl_c, &bindings), Some(MenuAction::Quit));
    }

    #[test]
    fn other_control_chords_are_ignored() {
        let ctrl_j = KeyEvent::new(KeyCode::Char('j'), KeyModifiers::CONTROL);

        assert_eq!(map_key(&ctrl_j, &KeyBindings::default()), None);
    }
}
