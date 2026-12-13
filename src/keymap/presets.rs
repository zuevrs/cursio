//! The presets of keys (k4 of `build83_keys_layer`): the keys another terminal has for the commands that Cursio has too, as data. A preset ADDS its
//! keys to the commands: a key that a command has stays, so nothing a person uses stops working, and a key that another command has is not taken
//! from it (the page says which). Applying one writes `[keys]` rows like any edit, so it can be undone one command at a time or all at once, and
//! the file stays what the person reads.
//!
//! Only keys that the terminal's own documentation lists are here. A key that was not sure is left out and not guessed; each preset says in a
//! comment where its keys were read from, and what it has that Cursio has no command for is not listed. tmux is the one whose keys are a prefix
//! and a second key, so applying it also sets the prefix (`keymap_prefix`, `chains.rs`).

use super::chains;
use super::chord::Chord;
use super::edit::{self, Token};
use super::table::{self, Row, row_of};
use crate::config::KeysConfig;
use std::sync::OnceLock;

/// Another terminal's keys.
#[derive(Debug)]
pub struct Preset {
    pub id: &'static str,
    /// The terminal's own name, which is the same in every language.
    pub name: &'static str,
    /// Where the keys were read from, in a line a person can look up. The English text is the key of the language layer: the window that shows it
    /// asks `tr!` for it.
    pub source: &'static str,
    /// A command and every key the terminal has for it, as the file writes them.
    pub rows: &'static [(&'static str, &'static [&'static str])],
    /// The prefix the keys after it need, as the file writes it. Only tmux has one.
    pub prefix: Option<&'static str>,
}

/// The keys Cursio gives: no rows, and applying it puts every command back and takes the prefix away.
pub const CURSIO: Preset = Preset { id: "cursio", name: "Cursio", source: tr_const!("the keys Cursio gives"), rows: &[], prefix: None };

/// Ghostty on macOS. Source: Ghostty's documentation of its default key bindings (ghostty.org/docs/config/keybind) and the defaults of its
/// `src/config/Config.zig`, version 1.2: new_tab, close_surface, close_tab, new_split:right and :down, goto_split (previous, next, the four
/// directions), resize_split, equalize_splits, toggle_split_zoom, next_tab and previous_tab, goto_tab 1 to 8, copy, paste, select_all,
/// clear_screen, the three font sizes, open_config and quit. `cmd+9` is "last tab" there and is not Cursio's Tab 9, so it is not here. Left out
/// because it was not sure: whether `ctrl+tab` and `ctrl+shift+tab`, the command palette and the search keys are in the version asked about.
pub const GHOSTTY: Preset = Preset {
    id: "ghostty",
    name: "Ghostty",
    source: tr_const!("Ghostty's documented default keys (ghostty.org/docs/config/keybind)"),
    prefix: None,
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
    source: tr_const!("kitty's documented default shortcuts (sw.kovidgoyal.net/kitty/conf)"),
    prefix: None,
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

/// tmux. Source: tmux's own table of the keys after its prefix, `tmux list-keys -T prefix` of tmux 3.6a, and the prefix `C-b` that it starts with.
/// The keys are the ones `chains::SET` lists, and that file says which of tmux's keys are not here and why (the digits, the resize keys, `l`).
/// Applying it sets the prefix to `ctrl-b`, so every command in the list has its key after it. The keys the commands have stay.
pub const TMUX: Preset = Preset {
    id: "tmux",
    name: "tmux",
    source: tr_const!("tmux's own keys after its prefix (tmux list-keys -T prefix, tmux 3.6a)"),
    prefix: Some("ctrl-b"),
    rows: chains::SET,
};

/// Every preset, in the order the page lists them.
pub const ALL: &[&Preset] = &[&CURSIO, &GHOSTTY, &KITTY, &TMUX];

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
    /// What happens to the prefix.
    pub prefix: PrefixMove,
    /// The prefix once it is applied, for the lines that draw a key after it.
    pub prefix_after: Option<Chord>,
}

/// What applying a preset does to the prefix.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PrefixMove {
    /// The prefix is as it was.
    Keep,
    /// The prefix becomes this key.
    Set(&'static str),
    /// There is no prefix after it.
    Off,
}

/// The other command that has `token` once it is given to `row` in `trial`, where both can be pressed: the key is not free. A key after the prefix
/// is free when no other command has it after the prefix.
fn held_by_another(trial: &KeysConfig, row: &Row, token: &Token) -> Option<&'static Row> {
    if let Token::Chain(chord) = token {
        return edit::chain_taken_by(trial, row, chord);
    }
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
/// command has is left out and told; the other keys of the command stay where they are. A preset with a prefix (tmux) sets it first, so that the
/// commands that have a key after it by default are counted as the ones that change.
pub fn plan(preset: &'static Preset, keys: &KeysConfig) -> Plan {
    let restore = preset.id == CURSIO.id;
    let mut plan = Plan {
        preset,
        moves: Vec::new(),
        same: 0,
        kept: 0,
        left: Vec::new(),
        rows: Vec::new(),
        restore,
        prefix: PrefixMove::Keep,
        prefix_after: chains::prefix_of(keys),
    };
    if restore {
        // Every command goes back to the table's own keys, and with no prefix there is no key after it.
        let mut bare = keys.clone();
        bare.prefix = None;
        if keys.prefix.is_some() {
            plan.prefix = PrefixMove::Off;
        }
        plan.prefix_after = None;
        for row in table::all().iter().filter(|row| row.rebindable) {
            let now = edit::tokens_of(row, keys);
            let was = edit::default_tokens(row, &bare);
            if now == was {
                // The rows made for the palette's commands (`commands.rs`) have no key until a person gives one, so they have none to keep and are no part of this count.
                plan.same += usize::from(row.command.is_none());
            } else {
                plan.moves.push(Move {
                    row,
                    gained: was.iter().filter(|token| !now.contains(token)).cloned().collect(),
                    lost: now.iter().filter(|token| !was.contains(token)).cloned().collect(),
                });
            }
        }
        return plan;
    }
    let mut proposed = keys.clone();
    if let Some(prefix) = preset.prefix
        && keys.prefix.as_deref() != Some(prefix)
    {
        proposed.prefix = Some(prefix.to_string());
        plan.prefix = PrefixMove::Set(prefix);
        plan.prefix_after = Chord::parse(prefix);
    }
    for (id, words) in preset.rows {
        let Some(row) = row_of(id).filter(|row| row.rebindable) else { continue };
        let now = edit::tokens_of(row, keys);
        let base = edit::tokens_of(row, &proposed);
        let mut list = base.clone();
        let mut blocked = false;
        let mut dropped: Vec<Token> = Vec::new();
        // A key after the prefix that the table gives by default and a person already gave another command is theirs: it is not taken.
        if !proposed.rows.contains_key(row.id) {
            for token in base.iter().filter(|token| token.is_chain()) {
                if let Some(other) = held_by_another(&proposed, row, token) {
                    list.retain(|held| held != token);
                    dropped.push(edit::same_token(token));
                    blocked = true;
                    plan.left.push(Left { row, token: token.clone(), other });
                }
            }
        }
        for token in words.iter().filter_map(|word| Token::parse(word)) {
            if list.iter().any(|held| edit::same_token(held) == edit::same_token(&token)) || dropped.contains(&edit::same_token(&token)) {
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
        if list != base {
            proposed.rows.insert(row.id.to_string(), list.iter().map(Token::unparse).collect());
            plan.rows.push((row.id, edit::stored(row, &proposed, &list)));
        }
        if list == now {
            // Nothing to add: the command has every key of the preset, or it could not be given the ones it lacks (which `left` says).
            plan.same += usize::from(!blocked);
        } else {
            plan.moves.push(Move {
                row,
                gained: list.iter().filter(|token| !now.contains(token)).cloned().collect(),
                lost: now.iter().filter(|token| !list.contains(token)).cloned().collect(),
            });
        }
    }
    // The commands that the preset says nothing of and that have a key to keep: a row made for a palette command has none, and a preset names no such row.
    plan.kept = table::all().iter().filter(|row| row.rebindable && row.command.is_none() && !preset.rows.iter().any(|(id, _)| *id == row.id)).count();
    plan
}

/// The keys as they are after `plan` is applied to `now`: what the file would say, so that a test (and `current`) can ask what a command has.
pub fn applied(plan: &Plan, now: &KeysConfig) -> KeysConfig {
    let mut out = now.clone();
    if plan.restore {
        // What Restore leaves in the file: the entries that type a key (`send.rs`) and the ones that turn a key mode on or off (`modes.rs`) are no
        // command's keys.
        out.rows.retain(|id, _| id.starts_with(super::send::PREFIX) || id.starts_with(crate::config_edit::KEY_MODE_PREFIX));
    }
    match &plan.prefix {
        PrefixMove::Keep => {}
        PrefixMove::Set(prefix) => out.prefix = Some(prefix.to_string()),
        PrefixMove::Off => out.prefix = None,
    }
    for (id, words) in &plan.rows {
        match words {
            Some(words) => {
                out.rows.insert(id.to_string(), words.clone());
            }
            None => {
                out.rows.remove(*id);
            }
        }
    }
    out
}

impl Plan {
    /// The sentence over the list of what changes.
    pub fn summary(&self) -> String {
        // Each clause is one whole sentence for each count: the verb and the pronoun follow the count, and a language puts the number where its own
        // sentence has it.
        if self.restore {
            let first = if self.moves.is_empty() {
                tr!("Every command has the keys Cursio gives it").to_string()
            } else {
                tr_n!(self.moves.len(), "{n} command goes back to the keys Cursio gives", "{n} commands go back to the keys Cursio gives")
            };
            return if self.prefix == PrefixMove::Off { tr_f!("{first}; the prefix is taken away", first = first) } else { first };
        }
        let mut parts: Vec<String> = Vec::new();
        if let (PrefixMove::Set(_), Some(prefix)) = (&self.prefix, &self.prefix_after) {
            parts.push(tr_f!("The prefix becomes {}", prefix.glyphs()));
        }
        parts.push(if self.moves.is_empty() {
            tr!("No command changes").to_string()
        } else {
            tr_n!(self.moves.len(), "{n} command changes", "{n} commands change")
        });
        if self.same > 0 {
            parts.push(tr_n!(self.same, "{n} command already has these keys", "{n} commands already have these keys"));
        }
        if !self.left.is_empty() {
            parts.push(tr_n!(self.left.len(), "{n} key is not added because another command has it", "{n} keys are not added because another command has it"));
        }
        if self.kept > 0 {
            parts.push(tr_n!(
                self.kept,
                "{n} command keeps theirs because {name} has none for it",
                "{n} commands keep theirs because {name} has none for them",
                name = self.preset.name
            ));
        }
        parts.join("; ")
    }

    /// One line for each command that changes, and one for each key that is not given.
    pub fn lines(&self) -> Vec<String> {
        let prefix = self.prefix_after.as_ref();
        let glyphs = |tokens: &[Token]| tokens.iter().map(|token| token.glyphs_after(prefix)).collect::<Vec<_>>().join(" ");
        let mut out: Vec<String> = Vec::new();
        match (&self.prefix, prefix) {
            (PrefixMove::Set(_), Some(prefix)) => {
                out.push(tr_f!("The prefix becomes {}: a terminal pane no longer gets that key unless it is pressed twice", prefix.glyphs()))
            }
            (PrefixMove::Off, _) => out.push(tr!("The prefix is taken away: a terminal pane gets its key again").to_string()),
            _ => {}
        }
        out.extend(self.moves.iter().map(|one| match (one.gained.is_empty(), one.lost.is_empty()) {
            (false, true) => tr_f!("{} gets {}", tr!(one.row.words), glyphs(&one.gained)),
            (true, false) => tr_f!("{} loses {}", tr!(one.row.words), glyphs(&one.lost)),
            _ => tr_f!("{} gets {} and loses {}", tr!(one.row.words), glyphs(&one.gained), glyphs(&one.lost)),
        }));
        out.extend(
            self.left
                .iter()
                .map(|one| tr_f!("{} does not get {}: {} has it", tr!(one.row.words), one.token.glyphs_after(prefix), tr!(one.other.words))),
        );
        out
    }
}

/// Whether two sets of keys give every command the same keys and have the same prefix.
fn same_keys(a: &KeysConfig, b: &KeysConfig) -> bool {
    chains::prefix_of(a) == chains::prefix_of(b) && table::all().iter().filter(|row| row.rebindable).all(|row| edit::tokens_of(row, a) == edit::tokens_of(row, b))
}

/// The keys that each preset makes of the table's own: worked out once, as they do not depend on anything a person changes.
fn made() -> &'static Vec<(&'static Preset, KeysConfig)> {
    static MADE: OnceLock<Vec<(&'static Preset, KeysConfig)>> = OnceLock::new();
    MADE.get_or_init(|| {
        let table = KeysConfig::default();
        ALL.iter().map(|preset| (*preset, applied(&plan(preset, &table), &table))).collect()
    })
}

/// Which preset the keys are: Cursio's when no command has other keys than the table's and there is no prefix, another preset's when the keys and
/// the prefix are exactly what applying it to the table's keys makes, and none (a person's own) otherwise.
pub fn current(keys: &KeysConfig) -> Option<&'static Preset> {
    made().iter().find(|(_, made)| same_keys(made, keys)).map(|(preset, _)| *preset)
}

// ---- the keys of another terminal, as a person's own file has them ---------------------------------------------------------------------------

/// A key of another terminal that has a command of Cursio's, to be brought along: the command's id, the word to give it (`cmd-t`, `prefix c`), and
/// for a key after a prefix the prefix of the file it came from, so that two files with different prefixes are not mixed.
#[derive(Clone, Copy, Debug)]
pub struct Wanted<'a> {
    pub id: &'a str,
    pub word: &'a str,
    pub prefix: Option<&'a str>,
}

/// What becomes of one key that is brought along.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fate {
    /// It is written.
    Added,
    /// The command has this key already.
    Has,
    /// The person chose the keys of this command in `[keys]`, and they stay as they are.
    Theirs,
    /// Another command has this key: its name, in the words of the palette.
    Taken(&'static str),
    /// Cursio cannot change the keys of this command, or the word is no key.
    Fixed,
    /// The key follows a prefix, and there is none to follow.
    NoPrefix,
    /// The key follows the prefix of another file than the one that set Cursio's prefix in this run.
    OtherPrefix,
}

impl Fate {
    /// Whether the key is written.
    pub fn is_added(&self) -> bool {
        *self == Fate::Added
    }

    /// The remark for a row, none when the key simply comes along. A sentence with a capital and no full stop.
    pub fn remark(&self) -> Option<String> {
        match self {
            Fate::Added => None,
            Fate::Has => Some(tr!("Cursio has this key for it already").to_string()),
            Fate::Theirs => Some(tr!("You chose keys for this command, and they stay").to_string()),
            // `other` is the English key of the command's row, which the language layer is asked for here.
            Fate::Taken(other) => Some(tr_f!("Not added: {other} has this key", other = tr!(*other))),
            Fate::Fixed => Some(tr!("Not added: Cursio does not let this command's keys be changed").to_string()),
            Fate::NoPrefix => Some(tr!("Not added: there is no prefix for it to follow").to_string()),
            Fate::OtherPrefix => Some(tr!("Not added: it follows the prefix of another terminal than the one chosen").to_string()),
        }
    }
}

/// What bringing keys along would do to `[keys]`, before anything is written.
#[derive(Clone, Debug, Default)]
pub struct Brought {
    /// What becomes of each key asked, in the order asked.
    pub fates: Vec<Fate>,
    /// What to write: each command that gains a key, with its whole list (a row of `[keys]` replaces the command's keys, so the list has the ones it
    /// had). A key after the prefix that Cursio gives the command anyway once there is a prefix has no row: the prefix is all it needs.
    pub rows: Vec<(&'static str, Vec<String>)>,
    /// The key to give `keymap_prefix`, when a person has none and a key needs one.
    pub prefix: Option<String>,
}

impl Brought {
    /// How many keys are written.
    pub fn added(&self) -> usize {
        self.fates.iter().filter(|fate| fate.is_added()).count()
    }
}

/// What bringing `wanted` along to the keys as `keys` has them would do. Nothing a person has is taken away: a command they gave keys to in `[keys]`
/// stays as it is, a key that the command has stays, a key that another command has is not given again, and the other keys of the command are in the
/// list that is written. A key after a prefix needs one: the person's own, or the one of the first file that has such a key when they have none
/// (the prefix is then written with the keys, and only when a key that needs it is).
pub fn bring(keys: &KeysConfig, wanted: &[Wanted<'_>]) -> Brought {
    let chain = |ask: &Wanted<'_>| ask.word.starts_with("prefix ");
    let first = wanted.iter().find(|ask| chain(ask)).and_then(|ask| ask.prefix).and_then(Chord::parse);
    let Some(first) = first.filter(|_| keys.prefix.is_none()) else {
        return bring_with(keys, wanted, None);
    };
    let with = bring_with(keys, wanted, Some(first.clone()));
    if with.fates.iter().zip(wanted).any(|(fate, ask)| fate.is_added() && chain(ask)) {
        return Brought { prefix: Some(first.unparse()), ..with };
    }
    // No key that follows the prefix is written, so the prefix is not set and the lists are worked out again without it.
    let mut without = bring_with(keys, wanted, None);
    for ((fate, before), ask) in without.fates.iter_mut().zip(&with.fates).zip(wanted) {
        if chain(ask) && *fate == Fate::NoPrefix {
            *fate = before.clone();
        }
    }
    without
}

/// `bring` with the prefix that a person who has none is given, if any.
fn bring_with(keys: &KeysConfig, wanted: &[Wanted<'_>], prefix: Option<Chord>) -> Brought {
    let mut out = Brought::default();
    let mut proposed = keys.clone();
    let own_prefix = keys.prefix.is_some();
    if let (false, Some(prefix)) = (own_prefix, &prefix) {
        proposed.prefix = Some(prefix.unparse());
    }
    let mut touched: Vec<&'static Row> = Vec::new();
    for ask in wanted {
        let (Some(row), Some(token)) = (row_of(ask.id).filter(|row| row.rebindable), Token::parse(ask.word)) else {
            out.fates.push(Fate::Fixed);
            continue;
        };
        if keys.rows.contains_key(row.id) {
            out.fates.push(Fate::Theirs);
            continue;
        }
        if token.is_chain() && !own_prefix {
            match (&prefix, ask.prefix.and_then(Chord::parse)) {
                (None, _) => {
                    out.fates.push(Fate::NoPrefix);
                    continue;
                }
                (Some(chosen), Some(theirs)) if edit::same_key(chosen) == edit::same_key(&theirs) => {}
                _ => {
                    out.fates.push(Fate::OtherPrefix);
                    continue;
                }
            }
        }
        let mut with = edit::tokens_of(row, &proposed);
        if with.iter().any(|held| edit::same_token(held) == edit::same_token(&token)) {
            // A key after the prefix that Cursio gives a command once there is a prefix is there when the prefix is: it comes along with the
            // prefix, and no row is written for it.
            let without = edit::tokens_of(row, keys);
            let comes_with_the_prefix = token.is_chain() && !own_prefix && !without.iter().any(|held| edit::same_token(held) == edit::same_token(&token));
            out.fates.push(if comes_with_the_prefix { Fate::Added } else { Fate::Has });
            continue;
        }
        with.push(token.clone());
        let mut trial = proposed.clone();
        trial.rows.insert(row.id.to_string(), with.iter().map(Token::unparse).collect());
        match held_by_another(&trial, row, &token) {
            Some(other) => out.fates.push(Fate::Taken(other.words)),
            None => {
                proposed = trial;
                if !touched.iter().any(|seen| seen.id == row.id) {
                    touched.push(row);
                }
                out.fates.push(Fate::Added);
            }
        }
    }
    out.rows = touched.iter().filter_map(|row| proposed.rows.get(row.id).map(|list| (row.id, list.clone()))).collect();
    out
}

/// What Cursio says when it has read the config again and the keys in it are not what they were (an agent or a hand wrote them): how many keys it
/// took, and how many things it left out (`edit::problems` says each, a line apiece: a command that is none, a word that is no key, two commands
/// with one key). A key is a word of a command that exists, can be changed, and is written as a key.
pub fn read_line(keys: &KeysConfig) -> String {
    let taken: usize = keys
        .rows
        .iter()
        .filter(|(id, _)| row_of(id).is_some_and(|row| row.rebindable))
        .map(|(_, words)| words.iter().filter(|word| Token::parse(word).is_some()).count())
        .sum();
    let left = edit::problems(keys).len();
    if left == 0 {
        tr_n!(taken, "Read {n} key from your settings file", "Read {n} keys from your settings file")
    } else {
        tr_n!(taken, "Read {n} key from your settings file, {left} left out", "Read {n} keys from your settings file, {left} left out", left = left)
    }
}

#[cfg(test)]
mod bring_tests;

#[cfg(test)]
mod language_tests;
