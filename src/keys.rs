use ratatui::crossterm::event::{Event, KeyCode, KeyEventKind, KeyModifiers};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Quit,
    /// Esc: closes the update prompt when it's up, quits otherwise.
    Back,
    /// Enter: accepts the update prompt.
    Confirm,
    TogglePause,
    Next,
    Prev,
    ToggleHint,
}

/// Press and Repeat count. Release does not, or a key fires twice under the kitty protocol.
/// Shift+letter may arrive as the uppercase character with Shift cleared, or as the lowercase
/// character with Shift set. Both map to the same action.
#[must_use]
pub fn on_event(event: Event) -> Option<Action> {
    let Event::Key(key) = event else {
        return None;
    };
    if key.kind == KeyEventKind::Release {
        return None;
    }
    if key.modifiers.contains(KeyModifiers::CONTROL) {
        return match key.code {
            KeyCode::Char('c' | 'C') => Some(Action::Quit),
            _ => None,
        };
    }
    let action = match key.code {
        KeyCode::Esc => Some(Action::Back),
        KeyCode::Enter => Some(Action::Confirm),
        KeyCode::Left => Some(Action::Prev),
        KeyCode::Right => Some(Action::Next),
        KeyCode::BackTab => Some(Action::Prev),
        KeyCode::Tab => Some(Action::Next),
        KeyCode::Char(ch) => char_action(ch, key.modifiers),
        _ => None,
    }?;
    if action == Action::TogglePause && key.kind == KeyEventKind::Repeat {
        return None;
    }
    Some(action)
}

fn char_action(ch: char, modifiers: KeyModifiers) -> Option<Action> {
    let ch = if modifiers.contains(KeyModifiers::SHIFT) {
        ch.to_ascii_uppercase()
    } else {
        ch
    };
    match ch {
        'q' | 'Q' => Some(Action::Quit),
        'h' | 'H' => Some(Action::Prev),
        'l' | 'L' => Some(Action::Next),
        ' ' => Some(Action::TogglePause),
        '?' => Some(Action::ToggleHint),
        '/' if modifiers.contains(KeyModifiers::SHIFT) => Some(Action::ToggleHint),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::crossterm::event::KeyEvent;

    fn key(code: KeyCode, modifiers: KeyModifiers, kind: KeyEventKind) -> Event {
        Event::Key(KeyEvent::new_with_kind(code, modifiers, kind))
    }

    fn press(code: KeyCode) -> Event {
        key(code, KeyModifiers::NONE, KeyEventKind::Press)
    }

    #[test]
    fn keys_map_once_and_shift_agrees_across_terminals() {
        let cases = [
            (press(KeyCode::Char('q')), Some(Action::Quit)),
            (press(KeyCode::Char('Q')), Some(Action::Quit)),
            (press(KeyCode::Esc), Some(Action::Back)),
            (press(KeyCode::Enter), Some(Action::Confirm)),
            (
                key(
                    KeyCode::Char('c'),
                    KeyModifiers::CONTROL,
                    KeyEventKind::Press,
                ),
                Some(Action::Quit),
            ),
            (
                key(
                    KeyCode::Char('q'),
                    KeyModifiers::NONE,
                    KeyEventKind::Release,
                ),
                None,
            ),
            (
                key(KeyCode::Char('q'), KeyModifiers::NONE, KeyEventKind::Repeat),
                Some(Action::Quit),
            ),
            (press(KeyCode::Char(' ')), Some(Action::TogglePause)),
            (
                key(KeyCode::Char(' '), KeyModifiers::NONE, KeyEventKind::Repeat),
                None,
            ),
            (press(KeyCode::Left), Some(Action::Prev)),
            (press(KeyCode::Right), Some(Action::Next)),
            (press(KeyCode::Char('h')), Some(Action::Prev)),
            (press(KeyCode::Char('l')), Some(Action::Next)),
            (press(KeyCode::Char('H')), Some(Action::Prev)),
            (
                key(KeyCode::Char('h'), KeyModifiers::SHIFT, KeyEventKind::Press),
                Some(Action::Prev),
            ),
            (press(KeyCode::Tab), Some(Action::Next)),
            (press(KeyCode::BackTab), Some(Action::Prev)),
            (press(KeyCode::Char('?')), Some(Action::ToggleHint)),
            (
                key(KeyCode::Char('/'), KeyModifiers::SHIFT, KeyEventKind::Press),
                Some(Action::ToggleHint),
            ),
            (
                key(
                    KeyCode::Char('h'),
                    KeyModifiers::CONTROL,
                    KeyEventKind::Press,
                ),
                None,
            ),
        ];
        for (event, expected) in cases {
            assert_eq!(on_event(event.clone()), expected, "{event:?}");
        }
    }
}
