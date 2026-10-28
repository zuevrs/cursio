//! The presets of keys (k4 of `build83_keys_layer`): the keys another terminal has for the commands that Cursio has too, as data. A preset ADDS its
//! keys to the commands: a key that a command has stays, so nothing a person uses stops working, and a key that another command has is not taken
//! from it (the page says which). Applying one writes `[keys]` rows like any edit, so it can be undone one command at a time or all at once, and
//! the file stays what the person reads.
//!
//! Only keys that the terminal's own documentation lists are here. A key that was not sure is left out and not guessed; each preset says in a
//! comment where its keys were read from, and what it has that Cursio has no command for is not listed.

use super::edit::{self, Token};
use super::table::{Row, row_of, ROWS};
use crate::config::KeysConfig;

/// Another terminal's keys.
#[derive(Debug)]
pub struct Preset {
    pub id: &'static str,
    pub name: &'static str,
    /// Where the keys were read from, in a line a person can look up.
    pub source: &'static str,
    /// A command and every key the terminal has for it, as the file writes them.
    pub rows: &'static [(&'static str, &'static [&'static str])],
}

/// The keys Cursio gives: no rows, and applying it puts every command back.
pub const CURSIO: Preset = Preset { id: "cursio", name: "Cursio", source: "the keys Cursio gives", rows: &[] };

/// Ghostty on macOS. Source: Ghostty's documentation of its default key bindings (ghostty.org/docs/config/keybind) and the defaults of its
/// `src/config/Config.zig`, version 1.2: new_tab, close_surface, close_tab, new_split:right and :down, goto_split (previous, next, the four
/// directions), resize_split, equalize_splits, toggle_split_zoom, next_tab and previous_tab, goto_tab 1 to 8, copy, paste, select_all,
/// clear_screen, the three font sizes, open_config and quit. `cmd+9` is "last tab" there and is not Cursio's Tab 9, so it is not here. Left out
/// because it was not sure: whether `ctrl+tab` and `ctrl+shift+tab`, the command palette and the search keys are in the version asked about.
pub const GHOSTTY: Preset = Preset {
    id: "ghostty",
    name: "Ghostty",
    source: "Ghostty's documented default keys (ghostty.org/docs/config/keybind)",
    rows: &[
        ("new-tab", &["cmd-t"]),
        ("close-pane", &["cmd-w"]),
        ("close-tab", &["alt-cmd-w"]),
        ("split-right", &["cmd-d"]),
        ("split-down", &["cmd-shift-d"]),
        ("next-tab", &["cmd-shift-]"]),
        ("previous-tab", &["cmd-shift-["]),
        ("next-pane", &["cmd-]"]),
        ("previous-pane", &["cmd-["]),
        ("focus-pane-left", &["alt-cmd-left"]),
        ("focus-pane-right", &["alt-cmd-right"]),
        ("focus-pane-up", &["alt-cmd-up"]),
        ("focus-pane-down", &["alt-cmd-down"]),
        ("resize-pane-left", &["ctrl-cmd-left"]),
        ("resize-pane-right", &["ctrl-cmd-right"]),
        ("resize-pane-up", &["ctrl-cmd-up"]),
        ("resize-pane-down", &["ctrl-cmd-down"]),
        ("equalize-panes", &["ctrl-cmd-="]),
        ("zoom-pane", &["cmd-shift-enter"]),
        ("copy", &["cmd-c"]),
        ("paste", &["cmd-v"]),
        ("select-all", &["cmd-a"]),
        ("clear-screen", &["cmd-k"]),
        ("bigger-text", &["cmd-+", "cmd-="]),
        ("smaller-text", &["cmd--"]),
        ("actual-text-size", &["cmd-0"]),
        ("open-settings", &["cmd-,"]),
        ("quit", &["cmd-q"]),
        ("tab-1", &["cmd-1"]),
        ("tab-2", &["cmd-2"]),
        ("tab-3", &["cmd-3"]),
        ("tab-4", &["cmd-4"]),
        ("tab-5", &["cmd-5"]),
        ("tab-6", &["cmd-6"]),
        ("tab-7", &["cmd-7"]),
        ("tab-8", &["cmd-8"]),
    ],
};

/// kitty. Source: kitty's documentation of its default shortcuts (sw.kovidgoyal.net/kitty/conf/, "Keyboard shortcuts") and the defaults of
/// `kitty.conf`, where `kitty_mod` is Control and Shift: copy_to_clipboard, paste_from_clipboard, new_tab, close_tab, close_window (a kitty
/// window is what Cursio calls a pane), next_window and previous_window, next_tab and previous_tab, move_tab_forward and backward, and the font
/// size. The keys that kitty has with Command on a Mac are here where they are sure (copy, paste, new tab, close tab, the tabs). Left out
/// because they were not sure: the Command key that closes a window, the keys that jump to the previous and next prompt, the one that sets a
/// tab's title, and the ones for the first to the ninth window (kitty's windows are panes, not tabs).
pub const KITTY: Preset = Preset {
    id: "kitty",
    name: "kitty",
    source: "kitty's documented default shortcuts (sw.kovidgoyal.net/kitty/conf)",
    rows: &[
        ("copy", &["cmd-c", "ctrl-shift-c"]),
        ("paste", &["cmd-v", "ctrl-shift-v"]),
        ("new-tab", &["cmd-t", "ctrl-shift-t"]),
        ("close-tab", &["cmd-w", "ctrl-shift-q"]),
        ("close-pane", &["ctrl-shift-w"]),
        ("next-tab", &["cmd-shift-]", "ctrl-shift-right"]),
        ("previous-tab", &["cmd-shift-[", "ctrl-shift-left"]),
        ("next-pane", &["ctrl-shift-]"]),
        ("previous-pane", &["ctrl-shift-["]),
        ("move-tab-right", &["ctrl-shift-."]),
        ("move-tab-left", &["ctrl-shift-,"]),
        ("bigger-text", &["cmd-+", "ctrl-shift-="]),
        ("smaller-text", &["cmd--", "ctrl-shift--"]),
        ("actual-text-size", &["cmd-0", "ctrl-shift-backspace"]),
    ],
};

/// Every preset, in the order the page lists them.
pub const ALL: &[&Preset] = &[&CURSIO, &GHOSTTY, &KITTY];

/// The preset with this id.
pub fn by_id(id: &str) -> Option<&'static Preset> {
    ALL.iter().copied().find(|preset| preset.id == id)
}

/// A command whose keys change when a preset is applied: the keys it gains, and for Cursio's own the keys it loses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Move {
    pub row: &'static Row,
    pub gained: Vec<Token>,
    pub lost: Vec<Token>,
}

/// A key of the preset that is not given, because another command has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Left {
    pub row: &'static Row,
    pub token: Token,
    pub other: &'static Row,
}

/// What applying a preset would do, before it is done.
#[derive(Clone, Debug)]
pub struct Plan {
    pub preset: &'static Preset,
    /// The commands whose keys change.
    pub moves: Vec<Move>,
    /// How many commands already have every key the preset has for them.
    pub same: usize,
    /// How many commands that can be changed have no key in the preset: they keep theirs.
    pub kept: usize,
    /// The keys that are not given, and why.
    pub left: Vec<Left>,
    /// What to write in the file: each command that changes, with its whole list, or none when that list is the table's own.
    pub rows: Vec<(&'static str, Option<Vec<String>>)>,
    /// Whether applying it is putting every key back (the preset is Cursio's).
    pub restore: bool,
}

/// The other command that has `token` once it is given to `row` in `trial`, where both can be pressed: the key is not free.
fn held_by_another(trial: &KeysConfig, row: &Row, token: &Token) -> Option<&'static Row> {
    let wanted = edit::same_token(token);
    edit::clashes(trial).into_iter().find_map(|(first, second, chord)| {
        if Token::Chord(chord) != wanted {
            None
        } else if first.id == row.id {
            Some(second)
        } else if second.id == row.id {
            Some(first)
        } else {
            None
        }
    })
}

/// What applying `preset` to the keys as `keys` has them would do. A key that the command has already is not added twice; a key that another
/// command has is left out and told; the other keys of the command stay where they are.
pub fn plan(preset: &'static Preset, keys: &KeysConfig) -> Plan {
    let mut plan = Plan { preset, moves: Vec::new(), same: 0, kept: 0, left: Vec::new(), rows: Vec::new(), restore: preset.rows.is_empty() };
    if plan.restore {
        for row in ROWS.iter().filter(|row| row.rebindable) {
            if edit::is_changed(row, keys) {
                let now = edit::tokens_of(row, keys);
                let was = edit::default_tokens(row);
                plan.moves.push(Move { row, gained: was.iter().filter(|token| !now.contains(token)).cloned().collect(), lost: now.iter().filter(|token| !was.contains(token)).cloned().collect() });
            } else {
                plan.same += 1;
            }
        }
        return plan;
    }
    let mut proposed = keys.clone();
    for (id, words) in preset.rows {
        let Some(row) = row_of(id).filter(|row| row.rebindable) else { continue };
        let mut list = edit::tokens_of(row, &proposed);
        let before = list.clone();
        let mut blocked = false;
        for token in words.iter().filter_map(|word| Token::parse(word)) {
            if list.iter().any(|held| edit::same_token(held) == edit::same_token(&token)) {
                continue;
            }
            let mut trial = proposed.clone();
            let mut with = list.clone();
            with.push(token.clone());
            trial.rows.insert(row.id.to_string(), with.iter().map(Token::unparse).collect());
            match held_by_another(&trial, row, &token) {
                Some(other) => {
                    blocked = true;
                    plan.left.push(Left { row, token, other });
                }
                None => list = with,
            }
        }
        if list == before {
            // Nothing to add: the command has every key of the preset, or it could not be given the ones it lacks (which `left` says).
            plan.same += usize::from(!blocked);
        } else {
            plan.moves.push(Move { row, gained: list.iter().filter(|token| !before.contains(token)).cloned().collect(), lost: Vec::new() });
            proposed.rows.insert(row.id.to_string(), list.iter().map(Token::unparse).collect());
            plan.rows.push((row.id, edit::stored(row, &list)));
        }
    }
    plan.kept = ROWS.iter().filter(|row| row.rebindable && !preset.rows.iter().any(|(id, _)| *id == row.id)).count();
    plan
}

impl Plan {
    /// The sentence over the list of what changes.
    pub fn summary(&self) -> String {
        let count = |number: usize, one: &str, many: &str| format!("{number} {}", if number == 1 { one } else { many });
        if self.restore {
            return if self.moves.is_empty() {
                "Every command has the keys Cursio gives it".to_string()
            } else {
                format!("{} go back to the keys Cursio gives", count(self.moves.len(), "command", "commands"))
            };
        }
        let mut parts: Vec<String> = Vec::new();
        parts.push(if self.moves.is_empty() {
            "No command changes".to_string()
        } else {
            format!("{} {}", count(self.moves.len(), "command", "commands"), if self.moves.len() == 1 { "changes" } else { "change" })
        });
        if self.same > 0 {
            parts.push(format!("{} already {} these keys", count(self.same, "command", "commands"), if self.same == 1 { "has" } else { "have" }));
        }
        if !self.left.is_empty() {
            parts.push(format!("{} not added because another command has it", count(self.left.len(), "key is", "keys are")));
        }
        if self.kept > 0 {
            parts.push(format!("{} {} theirs because {} has none for {}", count(self.kept, "command", "commands"), if self.kept == 1 { "keeps" } else { "keep" }, self.preset.name, if self.kept == 1 { "it" } else { "them" }));
        }
        parts.join("; ")
    }

    /// One line for each command that changes, and one for each key that is not given.
    pub fn lines(&self) -> Vec<String> {
        let glyphs = |tokens: &[Token]| tokens.iter().map(Token::glyphs).collect::<Vec<_>>().join(" ");
        let mut out: Vec<String> = self
            .moves
            .iter()
            .map(|one| match (one.gained.is_empty(), one.lost.is_empty()) {
                (false, true) => format!("{} gets {}", one.row.words, glyphs(&one.gained)),
                (true, false) => format!("{} loses {}", one.row.words, glyphs(&one.lost)),
                _ => format!("{} gets {} and loses {}", one.row.words, glyphs(&one.gained), glyphs(&one.lost)),
            })
            .collect();
        out.extend(self.left.iter().map(|one| format!("{} does not get {}: {} has it", one.row.words, one.token.glyphs(), one.other.words)));
        out
    }
}

/// Which preset the keys are: Cursio's when no command has other keys than the table's, a preset's when the keys are exactly what applying it to
/// the table's keys writes, and none (a person's own) otherwise.
pub fn current(keys: &KeysConfig) -> Option<&'static Preset> {
    let changed: Vec<&'static Row> = ROWS.iter().filter(|row| edit::is_changed(row, keys)).collect();
    if changed.is_empty() {
        return Some(&CURSIO);
    }
    ALL.iter().copied().filter(|preset| !preset.rows.is_empty()).find(|preset| {
        let written = plan(preset, &KeysConfig::default());
        let wanted: Vec<(&str, Vec<String>)> = written.rows.iter().filter_map(|(id, words)| words.clone().map(|words| (*id, words))).collect();
        wanted.len() == changed.len()
            && wanted.iter().all(|(id, words)| row_of(id).is_some_and(|row| edit::tokens_of(row, keys).iter().map(Token::unparse).collect::<Vec<_>>() == *words))
    })
}
