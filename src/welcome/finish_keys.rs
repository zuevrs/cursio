//! The keys that the end of the first card names (b5212): three that get a new person furthest in Cursio, as the keymap the person has NOW writes them, so that a key the person moved is named as it is
//! theirs and a key they took away is passed over for the next one on the list (the card never names a key that does nothing). Rex Beta ends its first run on a few keys; here they stand quietly under
//! the choice, on the same card, and the card has no second step for them.
//!
//! Nothing here knows of a window or of the keymap itself: what a command is called and which keys it has are asked of a function that the card gives (`welcome_ui::finish_keys`), so that one test says
//! each case of what a person's keymap may hold.

/// The commands the card may name, in the order they are offered: the palette that finds the rest, the way to begin a Thread, the one search that goes to any tab, and then the two that stand in
/// for one of these when the person has taken its keys away. They are ids of the key table (`keymap::table`).
pub const OFFERED: [&str; 5] = ["command-palette", "new-thread", "go-to-tab", "show-all-tabs", "open-settings"];

/// How many keys the card names.
pub const MOST: usize = 3;

/// One key of the card: the command (its id, and its title in the palette's words) and the keys as the person's keymap shows them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
    pub id: &'static str,
    pub what: String,
    pub keys: String,
}

/// The keys to name: of `OFFERED`, in that order, the first `MOST` for which `ask` gives a title and keys that are not empty. `ask` is given the id of a command and says its title and its keys, or
/// none for a command that has no key now.
pub fn worth_knowing(ask: impl Fn(&str) -> Option<(String, String)>) -> Vec<Key> {
    OFFERED
        .iter()
        .copied()
        .filter_map(|id| {
            let (what, keys) = ask(id)?;
            let (what, keys) = (what.trim().to_string(), keys.trim().to_string());
            (!what.is_empty() && !keys.is_empty()).then_some(Key { id, what, keys })
        })
        .take(MOST)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn keymap(rows: &[(&str, &str, &str)]) -> impl Fn(&str) -> Option<(String, String)> {
        let table: BTreeMap<String, (String, String)> = rows.iter().map(|(id, what, keys)| (id.to_string(), (what.to_string(), keys.to_string()))).collect();
        move |id| table.get(id).cloned()
    }

    const ALL: [(&str, &str, &str); 5] = [
        ("command-palette", "Command palette", "\u{21e7}\u{2318}P"),
        ("new-thread", "New Thread", "\u{2318}N"),
        ("go-to-tab", "Go to a tab", "\u{21e7}\u{2318}O"),
        ("show-all-tabs", "Show the board", "\u{2318}\\"),
        ("open-settings", "Open settings", "\u{2318},"),
    ];

    fn ids(keys: &[Key]) -> Vec<&'static str> {
        keys.iter().map(|key| key.id).collect()
    }

    #[test]
    fn the_first_three_of_the_list_are_named_in_the_order_they_are_offered() {
        let named = worth_knowing(keymap(&ALL));
        assert_eq!(ids(&named), ["command-palette", "new-thread", "go-to-tab"]);
        assert_eq!(named[1], Key { id: "new-thread", what: "New Thread".to_string(), keys: "\u{2318}N".to_string() });
    }

    #[test]
    fn a_key_the_person_took_away_is_passed_over_for_the_next_one_and_never_named() {
        let mut rows = ALL.to_vec();
        rows.retain(|(id, _, _)| *id != "new-thread");
        assert_eq!(ids(&worth_knowing(keymap(&rows))), ["command-palette", "go-to-tab", "show-all-tabs"]);
        rows.retain(|(id, _, _)| *id != "command-palette" && *id != "go-to-tab");
        assert_eq!(ids(&worth_knowing(keymap(&rows))), ["show-all-tabs", "open-settings"], "fewer than three are left, so fewer are named");
    }

    #[test]
    fn a_person_who_took_every_key_away_sees_no_line_and_a_blank_key_is_none() {
        assert!(worth_knowing(keymap(&[])).is_empty());
        let blanks = [("command-palette", "Command palette", "  "), ("new-thread", "  ", "\u{2318}N"), ("open-settings", "Open settings", "\u{2318},")];
        assert_eq!(ids(&worth_knowing(keymap(&blanks))), ["open-settings"], "a command with no keys and one with no title are not named");
    }

    #[test]
    fn the_keys_are_the_persons_own_so_a_moved_key_is_named_as_it_is_now() {
        let mut rows = ALL.to_vec();
        rows[1] = ("new-thread", "New Thread", "\u{2303}T");
        let named = worth_knowing(keymap(&rows));
        assert_eq!(named[1].keys, "\u{2303}T");
        assert!(named.len() <= MOST);
    }
}
