//! Command with End or Home over a pane: the history goes to its newest line or to its oldest (`scrollToBottom` and `scrollToTop` of Cursor's terminal, and the keys of the Mac's own
//! terminal), the same two places that Shift with the same keys has always gone to. This holds only which press that is, so that it can be tried without a window; the view does the scroll.
use alacritty_terminal::grid::Scroll;
use alacritty_terminal::term::TermMode;
use gpui_kit::Keystroke;

/// The scroll that a press stands for: Command with End or Home and no other key held. A program that has its own screen has no history to go up into, and is told the keys as ever.
pub fn of(keystroke: &Keystroke, mode: TermMode) -> Option<Scroll> {
    let held = &keystroke.modifiers;
    if !held.platform || held.shift || held.control || held.alt || mode.contains(TermMode::ALT_SCREEN) {
        return None;
    }
    match keystroke.key.as_str() {
        "end" => Some(Scroll::Bottom),
        "home" => Some(Scroll::Top),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::Modifiers;

    fn press(key: &str, modifiers: Modifiers) -> Keystroke {
        Keystroke { modifiers, key: key.to_string(), key_char: None }
    }

    fn command() -> Modifiers {
        Modifiers { platform: true, ..Modifiers::none() }
    }

    /// Where a press goes, in a word (the library's `Scroll` is not comparable).
    fn goes_to(key: &str, modifiers: Modifiers, mode: TermMode) -> Option<&'static str> {
        of(&press(key, modifiers), mode).map(|scroll| match scroll {
            Scroll::Bottom => "newest",
            Scroll::Top => "oldest",
            _ => "somewhere else",
        })
    }

    #[test]
    fn command_with_end_goes_to_the_newest_line_and_with_home_to_the_oldest() {
        assert_eq!(goes_to("end", command(), TermMode::empty()), Some("newest"));
        assert_eq!(goes_to("home", command(), TermMode::empty()), Some("oldest"));
        // A program that asked for the keyboard protocol or for the cursor keys of its own is on the screen of the shell still: the history is there to go to.
        let asked = TermMode::APP_CURSOR | TermMode::DISAMBIGUATE_ESC_CODES;
        assert_eq!(goes_to("end", command(), asked), Some("newest"));
        assert_eq!(goes_to("home", command(), asked), Some("oldest"));
    }

    #[test]
    fn a_press_with_another_key_held_or_another_key_is_not_the_scroll() {
        for held in [
            Modifiers::none(),
            Modifiers { shift: true, ..Modifiers::none() },
            Modifiers { control: true, ..Modifiers::none() },
            Modifiers { alt: true, ..Modifiers::none() },
            Modifiers { platform: true, shift: true, ..Modifiers::none() },
            Modifiers { platform: true, alt: true, ..Modifiers::none() },
            Modifiers { platform: true, control: true, ..Modifiers::none() },
        ] {
            for key in ["end", "home"] {
                assert_eq!(goes_to(key, held, TermMode::empty()), None, "{key} with {held:?}");
            }
        }
        for key in ["pageup", "pagedown", "up", "down", "left", "right", "a", "escape"] {
            assert_eq!(goes_to(key, command(), TermMode::empty()), None, "{key}");
        }
    }

    #[test]
    fn a_program_that_has_its_own_screen_keeps_the_keys() {
        for key in ["end", "home"] {
            assert_eq!(goes_to(key, command(), TermMode::ALT_SCREEN), None, "{key}");
            assert_eq!(goes_to(key, command(), TermMode::ALT_SCREEN | TermMode::APP_CURSOR), None, "{key}");
        }
    }
}
