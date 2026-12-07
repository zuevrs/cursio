//! Three keys worth knowing, at the end of the first card (b5212): a quiet lead and the keys, each beside the command it runs, taken from the keymap the person has now (`welcome::finish_keys`). They are on
//! the card that the person is on, under the choice and above the line about what macOS may ask for, so there is no second step; nothing here is a button, and a key is not pressed from the card.
//!
//! The line is for a card that serves an agent and has nothing gone wrong on it: no failure, no list of keys that came from another terminal (that list is about keys too, and one list is enough), and a list of
//! agents short enough to leave the room (`LONG_LIST`). It is also for a window that has the room for it (`FROM`): the first window of the app is 760 high, and a window lower than that keeps the body as it was.

use super::*;
use crate::welcome::finish_keys::{self, Key};

/// The least height of a window that has the line: the body of the card of the first window (760 high, the card 684) holds the line without a fade, and the card of a lower window is drawn to the point for
/// what it holds (`PERMISSIONS_FROM`, `LOW_CARD`).
pub(super) const FROM: f32 = 740.0;

/// What the line is called. It is the English key of its text, which the card asks for where it draws it.
pub(crate) const LEAD: &str = tr_const!("Keys worth knowing");

impl WelcomeView {
    /// The keys that the card would name now: each command's title in the palette's words and its keys as the menus show them, so that a person who moved or took away a key sees what is theirs.
    pub(super) fn finish_keys_now() -> Vec<Key> {
        finish_keys::worth_knowing(|id| {
            let row = crate::keymap::table::row_of(id)?;
            let keys = crate::keymap::live::hint(id)?;
            Some((row.title().to_string(), keys.to_string()))
        })
    }

    /// The line, or nothing: `room` says that the card serves an agent and has no failure, list of keys or long list of agents on it, and the window must be high enough. What it names is remembered for `describe`.
    pub(super) fn finish_keys_block(&mut self, room: bool, window: &Window) -> Option<AnyElement> {
        let high_enough = f32::from(crate::scale::viewport(window).height) >= FROM;
        self.finish_keys_said = if room && high_enough { Self::finish_keys_now() } else { Vec::new() };
        if self.finish_keys_said.is_empty() {
            return None;
        }
        let theme = self.theme;
        let mut pairs = div().flex().flex_wrap().items_center().gap_x(px(16.0)).gap_y(px(6.0));
        for (ix, key) in self.finish_keys_said.iter().enumerate() {
            pairs = pairs.child(named(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(6.0))
                    .child(controls::keys(&key.keys, &theme))
                    .child(div().text_size(px(12.5)).text_color(theme.text_dim).child(SharedString::from(key.what.clone()))),
                move || format!("welcome-finish-key-{ix}"),
            ));
        }
        let lead = div().text_size(px(12.5)).font_weight(gpui_kit::FontWeight::MEDIUM).text_color(theme.text_dim).child(tr!(LEAD));
        let block = div().flex_none().w_full().pt(px(self.gap(8.0, 14.0))).flex().flex_col().gap(px(6.0)).child(lead).child(pairs);
        Some(named(block, || "welcome-finish-keys".to_string()).into_any_element())
    }

    /// What the line says, for tests and scripts: the commands and their keys in the order they are drawn; nothing when the card has no line.
    pub(super) fn describe_finish_keys(&self) -> String {
        if self.finish_keys_said.is_empty() {
            return String::new();
        }
        let said: Vec<String> = self.finish_keys_said.iter().map(|key| format!("{} {}", key.what, key.keys)).collect();
        format!("  worth knowing: {}\n", said.join("; "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keymap::table::row_of;

    #[test]
    fn every_command_the_card_may_name_is_a_row_of_the_key_table_and_has_a_key_of_its_own_to_start_with() {
        for id in finish_keys::OFFERED {
            let row = row_of(id).unwrap_or_else(|| panic!("{id} is no row of the key table"));
            assert!(!row.title().is_empty(), "{id} has no title");
            assert!(row.contexts().next().is_some(), "{id} has no key in the table, so a person who never touched the keymap would not see it");
        }
        assert!(finish_keys::OFFERED.len() >= finish_keys::MOST);
    }

    #[test]
    fn the_keys_a_person_has_by_default_are_enough_for_the_whole_line() {
        let named = WelcomeView::finish_keys_now();
        assert_eq!(named.len(), finish_keys::MOST, "{named:?}");
        assert!(named.iter().all(|key| !key.keys.is_empty() && !key.what.is_empty()), "{named:?}");
    }
}
