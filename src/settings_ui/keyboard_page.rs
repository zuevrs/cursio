//! The Keyboard page of the settings: every command of the window and the keys that run it. A command is a row, and its keys are caps that a
//! press records over; a key can be added, taken away, or put back as Cursio gives it; one that another command has says which, and offers to take
//! it from there. What the keys are is `keymap::table`, what a person changed is the `[keys]` table of the config, and the rules of an edit are
//! `keymap::edit`: this file draws them and holds the state of a recording, nothing else.
//!
//! A recording hears the keyboard through the app's key interceptor and not through the page's own key listener. A key that has a binding (⌘W, ⌘T,
//! the keys of the palette) would be run by the keymap before any listener of the page heard it, and a key that is being recorded must not run: the
//! interceptor is the one place that is asked first, and it can say that the press is the page's and nobody else's.

use super::*;
use crate::keymap::chains;
use crate::keymap::chord::{Chord, Mods};
use crate::keymap::conflict::{self, Hold};
use crate::keymap::edit::{self, Heard, Token};
use crate::keymap::listen;
use crate::keymap::presets::{self, Preset, PrefixMove};
use crate::keymap::remap;
use crate::keymap::table::{self, Group, Row, row_of};
use crate::keymap::taps::{self, Tap};
use gpui_kit::Keystroke;
use std::time::Instant;
use crate::design::{Form, Lit};

/// The words that find a command on the page, besides its name.
const KEY_WORDS: &str = "keyboard shortcut shortcuts key keys chord command bind rebind record";

/// The box that narrows the list of commands under it, the first thing under `Commands`. Nothing is written: what is typed is the page's own and goes with the window,
/// and an empty box is the whole list, as it always was.
const FILTER_TITLE: &str = tr_const!("Filter");
const FILTER_WORDS: &str = "keyboard shortcuts filter find narrow search list commands keys type";
/// What the button beside the box says, and what the box says while it listens for a shortcut.
const FIND_TIP: &str = tr_const!("Find by pressing the keys");
const FIND_HINT: &str = tr_const!("Press the keys to find who has them. Esc cancels, Backspace clears.");

/// What the list says when the filter leaves no command.
const FILTER_NONE: &str = tr_const!("No command has these words");
/// And when what was typed is a key that no command has.
const FILTER_NO_KEY: &str = tr_const!("No command has this key");

/// The commands that the filter keeps when `typed` is in it: none of them narrowed (`None`) while nothing is typed, else the ids of those that have every word that was
/// typed in their name, the name of their group, their id (`new-tab` is `new tab`) or the keys they have now, as the page says them; the prefix, the switch of its hints and the switch that keeps the last text of the palette are three of them (`PREFIX_ID`, `HINTS_ID`, `KEEPS_ID`).
/// The words are matched as the search of the settings matches them (`settings_search::rank`), so that a filter and a search that are given the same words keep the same
/// commands. A key typed with a modifier (`cmd+k`, `⇧⌘P`: `Chord::typed`) keeps the commands whose row shows it, or a sequence that begins with it (a row shows the keys of its home context,
/// not those that it has in a Thread or in the palette), and the prefix when it is the key of the prefix; where none has it the text is read as words, as anything else is.
pub(super) fn narrowed(typed: &str, keys: &crate::config::KeysConfig) -> Option<std::collections::HashSet<&'static str>> {
    if typed.trim().is_empty() {
        return None;
    }
    // Every row of the table counts, the commands that only have a row made for them (`keymap/commands.rs`, b3549) as well: the page lists them under `More commands`.
    let all = table::all();
    if let Some(chord) = Chord::typed(typed) {
        let mut bound: std::collections::HashSet<&'static str> =
            all.iter().filter(|row| edit::tokens_of(row, keys).iter().any(|token| begins_with(token, &chord))).map(|row| row.id).collect();
        if keys.prefix.as_deref().and_then(Chord::parse).is_some_and(|prefix| prefix == chord) {
            bound.insert(PREFIX_ID);
        }
        if !bound.is_empty() {
            return Some(bound);
        }
    }
    let said: Vec<String> = all.iter().map(|row| edit::tokens_of(row, keys).iter().map(Token::glyphs).collect::<Vec<_>>().join(" ")).collect();
    let ids: Vec<String> = all.iter().map(|row| row.id.replace('-', " ")).collect();
    let mut entries: Vec<settings_search::Entry> = all
        .iter()
        .enumerate()
        .map(|(at, row)| settings_search::Entry { page: row.group.words(), label: row.title(), detail: &said[at], keywords: &ids[at] })
        .collect();
    entries.push(settings_search::Entry { page: "", label: tr!(PREFIX_TITLE), detail: "", keywords: PREFIX_WORDS });
    entries.push(settings_search::Entry { page: "", label: tr!(HINTS_TITLE), detail: "", keywords: HINTS_WORDS });
    entries.push(settings_search::Entry { page: "", label: tr!(KEEPS_TITLE), detail: "", keywords: KEEPS_WORDS });
    entries.push(settings_search::Entry { page: "", label: tr!(PANES_TITLE), detail: "", keywords: PANES_WORDS });
    let hits = settings_search::rank(typed, &entries);
    let own = |index: usize| match index - all.len() {
        0 => PREFIX_ID,
        1 => HINTS_ID,
        2 => KEEPS_ID,
        _ => PANES_ID,
    };
    Some(hits.iter().map(|hit| all.get(hit.index).map_or_else(|| own(hit.index), |row| row.id)).collect())
}

/// Whether a key of a command is `chord`, or a sequence that begins with it, or the key after the prefix that is it. Keys are compared as the keymap compares them (`edit::same_key`): Shift
/// with a sign and the shifted sign are one key, so a key that was pressed and a key that was typed find the same commands.
fn begins_with(token: &Token, chord: &Chord) -> bool {
    let same = |own: &Chord| edit::same_key(own) == edit::same_key(chord);
    match token {
        Token::Chord(own) | Token::Chain(own) => same(own),
        Token::Sequence(chords) => chords.first().is_some_and(same),
        Token::Double(_) => false,
    }
}

/// What a pressed key is written as in the box `Filter`, so that the box reads it as that key again (`Chord::typed`) and the list is the commands that have it: the key as the page draws it
/// (`⇧⌘P` on a Mac, `Ctrl+Shift+P` on a PC) where that reads back as the same key, else the way the file writes it.
pub(super) fn query_of(chord: &Chord) -> String {
    let drawn = chord.glyphs();
    if Chord::typed(&drawn).is_some_and(|read| edit::same_key(&read) == edit::same_key(chord)) { drawn } else { chord.unparse() }
}

/// Key caps for a row that stands on a card of the page. The shared `controls::keys` fills a cap one step over what FLOATS (a tooltip, the footer of the
/// palette); on a card of a Light scheme that is the card's own colour and the cap is no box (seen in the first pictures of the page, 2026-10-28). A cap here
/// takes the step of the card's tone, as anything that stands on a card does.
fn card_keys(glyphs: &str, theme: &Theme) -> Div {
    controls::keys_over(glyphs, theme.text_faint, design::hover(theme, Tone::Card))
}

/// What a search is given of the Keyboard page's own rows (`searchable_of`) that stand in its list: the filter, and one row for each command that the table writes a row for (the commands
/// that only have a row made for them, `keymap/commands.rs`, are on the page and no search lists them: `key_row`).
pub(super) fn entries() -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
    // In the order the page draws them: the filter, then group by group the commands.
    let mut all: Vec<_> = vec![(tr!(FILTER_TITLE), String::new(), FILTER_WORDS, None)];
    all.extend(
        Group::ALL
            .into_iter()
            .flat_map(|group| table::all().iter().filter(move |row| row.group == group && row.command.is_none()))
            .map(|row| (row.title(), if row.rebindable { String::new() } else { tr!(FIXED).to_string() }, KEY_WORDS, None)),
    );
    all
}

/// The commands that are one family in a search: the ones that differ in a number or a direction. A search for `tab` lists the family once, under its name, and a press on it goes to the
/// first command of the family, whose row is lit; the page itself still has one row for each command, each with its own keys.
const FAMILIES: [(&str, &[&str]); 5] = [
    (tr_const!("Go to tab 1-9"), &["tab-1", "tab-2", "tab-3", "tab-4", "tab-5", "tab-6", "tab-7", "tab-8", "tab-9"]),
    (tr_const!("Move tab"), &["move-tab-left", "move-tab-right", "move-tab-up", "move-tab-down"]),
    (tr_const!("Focus pane"), &["focus-pane-left", "focus-pane-right", "focus-pane-up", "focus-pane-down"]),
    (tr_const!("Resize pane"), &["resize-pane-left", "resize-pane-right", "resize-pane-up", "resize-pane-down"]),
    (tr_const!("Move pane"), &["move-pane-left", "move-pane-right", "move-pane-up", "move-pane-down"]),
];

/// The name that stands in a search for the family that the command `id` is one of, in the words of the window (the tests ask it; the page asks `first_of_family`).
#[cfg(test)]
pub(super) fn family_label(id: &str) -> Option<&'static str> {
    FAMILIES.iter().find(|(_, ids)| ids.contains(&id)).map(|(label, _)| tr!(*label))
}

/// The family that the command called `title` is one of, with its name in a search and whether it is the first of the family, the one that a press on the family goes to (the walk of every row
/// of Settings asks it: a family is one result, so only its first command is typed and gone to).
#[cfg(test)]
pub(super) fn family_of_title(title: &str) -> Option<(&'static str, bool)> {
    FAMILIES.iter().find_map(|(label, ids)| {
        let at = ids.iter().position(|id| table::row_of(id).is_some_and(|row| row.title() == title))?;
        Some((tr!(*label), at == 0))
    })
}

/// The title of the first command of the family that the search result `title` stands for: where a press on it goes. None for a title that is no family's.
pub(super) fn first_of_family(title: &str) -> Option<&'static str> {
    FAMILIES.iter().find(|(label, _)| tr!(*label) == title).and_then(|(_, ids)| table::row_of(ids[0])).map(|row| row.title())
}

/// What a search found, with each family told once: the first of its commands that was found stands for all of them, under the name of the family and with no letters marked (they are
/// the letters of the command's own name).
pub(super) fn one_result_for_each_family(found: Vec<super::Found>) -> Vec<super::Found> {
    let mut told: Vec<&'static str> = Vec::new();
    found
        .into_iter()
        .filter_map(|hit| {
            let family = (hit.page == Page::Shortcuts)
                .then(|| FAMILIES.iter().find(|(_, ids)| ids.iter().any(|id| table::row_of(id).is_some_and(|row| row.title() == hit.title))))
                .flatten();
            let Some((label, _)) = family else { return Some(hit) };
            let label = tr!(*label);
            if told.contains(&label) {
                return None;
            }
            told.push(label);
            Some(super::Found { title: label, detail: SharedString::default(), marks: Vec::new(), card: None, ..hit })
        })
        .collect()
}

/// The name that the page had before it was called Keyboard, which a person who knows it still types.
const OLD_NAME: &str = "shortcuts";

/// Whether what was typed (trimmed, lower case) is meant for the Keyboard page and not for a setting that has the same word as one of its commands (`tab`, `pane`, `split`): from three
/// letters it is the start of the page's old name (its present name is `called` by the search itself), or it is the whole title of one of the commands that were found.
pub(super) fn is_meant<'a>(typed: &str, titles: impl IntoIterator<Item = &'a str>) -> bool {
    (typed.chars().count() >= 3 && OLD_NAME.starts_with(typed)) || titles.into_iter().any(|title| title.to_lowercase() == typed)
}

/// What a search is given of the rows behind `More`, in the order of `keys_more_rows`: the prefix and the three switches of the palette and of the sequences, the presets, and the line
/// that puts every key back.
pub(super) fn more_entries(config: &Config) -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
    let fold = Some(MORE_ID);
    let mut entries = vec![
        (tr!(PREFIX_TITLE), tr!(PREFIX_OFF).to_string(), PREFIX_WORDS, fold),
        (tr!(HINTS_TITLE), tr!(HINTS_ABOUT).to_string(), HINTS_WORDS, fold),
        (tr!(KEEPS_TITLE), tr!(KEEPS_ABOUT).to_string(), KEEPS_WORDS, fold),
        (tr!(PANES_TITLE), tr!(PANES_ABOUT).to_string(), PANES_WORDS, fold),
        (tr!(PRESET_TITLE), key_preset_about(&config.keys).to_string(), PRESET_WORDS, fold),
    ];
    // The line that puts every key back is drawn once a key has been changed (`keys_more_rows`), so a search finds it only then.
    if keys_changed(config) {
        entries.push((tr!(RESTORE_TITLE), tr!("Every command has the keys Cursio gives it").to_string(), "keyboard shortcuts reset defaults restore undo all keys", fold));
    }
    entries
}

/// Whether any command has other keys than Cursio gives it, so that `Restore all defaults` has something to put back. An entry that types a key or turns a key mode on or off is no command's key
/// and Restore leaves it, so it is not something to restore.
fn keys_changed(config: &Config) -> bool {
    table::all().iter().any(|row| edit::is_changed(row, &config.keys))
        || config.keys.rows.keys().any(|id| !id.starts_with(crate::keymap::send::PREFIX) && !id.starts_with(crate::config_edit::KEY_MODE_PREFIX))
        || config.keys.prefix.is_some()
}

/// The folds of the page that hold something that was set, which are open when the page is: the panel's own rows while its switch is on, and `More` while a prefix is set, a switch of it is
/// not as it starts or the icon of the menu bar is clicked another way.
pub(super) fn folds_set(config: &crate::config::Config) -> Vec<&'static str> {
    let mut open = Vec::new();
    if config.quick_terminal.enabled && !mac_only::hides_rows() {
        open.push(QUICK_ID);
    }
    let start = crate::config::Config::default();
    if config.keys.prefix.is_some()
        || config.chain_hints != start.chain_hints
        || config.palette_keeps_text != start.palette_keeps_text
        || config.palette_panes != start.palette_panes
        || config.menubar_click != start.menubar_click
        || (config.region.enabled && config.region.talk != start.region.talk)
    {
        open.push(MORE_ID);
    }
    open
}

/// The row of the prefix, the key that starts a chain as tmux's ⌃B does, and what it says while no prefix is set. Its id is what a recording of it
/// is called, so that its probe names are the ones of a command's (`key-record-prefix`).
const PREFIX_TITLE: &str = tr_const!("Prefix");
const PREFIX_ID: &str = "prefix";
const HINTS_ID: &str = "hints";
const KEEPS_ID: &str = "keeps";
const PANES_ID: &str = "panes";
const PREFIX_WORDS: &str = "keyboard shortcuts prefix tmux chain chains leader second key two keys";
const PREFIX_OFF: &str = tr_const!("Off. Press a prefix, then a second key, to run a command, as tmux does");

/// The row of the key sequence hints, right under the prefix: one switch for the card at the foot of the panes that lists what the next key does while a
/// prefix or the first key of a sequence is waited for (`chain_hints`). It says what off is, as the other switches of Settings do.
const HINTS_TITLE: &str = tr_const!("Key sequence hints");
const HINTS_ABOUT: &str = tr_const!("A card lists what the next key does while a prefix is waited for");
const HINTS_WORDS: &str = "keyboard shortcuts key sequence hints chain chains prefix card chip leader second key two keys which-key";

/// The row of the palette that keeps its last text, under the key sequence hints: one switch (`palette_keeps_text`, off unless the file says `true`).
const KEEPS_TITLE: &str = tr_const!("Keep palette text");
const KEEPS_ABOUT: &str = tr_const!("The palette opens with its last words selected; typing replaces them");
const KEEPS_WORDS: &str = "keyboard shortcuts command palette search one search keep remember last text typed words input preserve open empty";

/// The row of the palette that lists panes, under the one that keeps its last text: one switch (`palette_panes`, off unless the file says `true`).
const PANES_TITLE: &str = tr_const!("Panes in palette");
const PANES_ABOUT: &str = tr_const!("Each pane of a tab that has several gets a row in the palette, to go straight to it");
const PANES_WORDS: &str = "keyboard shortcuts command palette search one search go to anything panes pane split tab tabs list rows show";

/// The rows whose names cannot say what each of their states does (a panel that drops over every app, a prefix, a hint, text that is kept, panes that are listed, a talk after a picture), so that
/// the line under the name is drawn and not left as a tip. A test holds each name to a row (`window_tests/drawn_lines.rs`). `Dictation key` is the way to the key (a button of another page's
/// name stands where a key would), so its line says where the key is set.
pub(super) const DRAWN_ROWS: [&str; 7] = [tr_const!("Quick terminal"), PREFIX_TITLE, HINTS_TITLE, KEEPS_TITLE, PANES_TITLE, TALK_TITLE, tr_const!("Dictation key")];
/// The row of the talk after the picture of the screen (`region.talk`): the key `Point at screen` draws a frame, and this says that the words that are said once it is drawn follow the picture.
pub(super) const TALK_TITLE: &str = tr_const!("Talk after picture");
pub(super) const TALK_ABOUT: &str = tr_const!("With Dictation on, what you say once the frame is drawn is typed after the picture");

/// What a recording says under the row: what to press, and with `over` that Backspace takes the key away. It is kept to one line at the widths of the page; that a modifier can be
/// tapped twice is the tip of the box that waits for keys (`taps_tip_as`).
pub(super) fn recording_words(over: bool) -> String {
    if over { tr!("Press the keys. Esc cancels, Backspace removes.").to_string() } else { tr!("Press the keys. Esc cancels.").to_string() }
}

/// What the box that waits for keys says while the pointer rests on it: a modifier can be tapped twice instead, for a window of a PC (`pc`) or not, so that one test says both. A modifier is
/// named as the keys of the system say it (`Tap::glyph`: a Mac's four glyphs, and on a PC the words on its caps), and on a PC the Windows key is not among them: the system keeps it and a
/// tap of it never reaches the page.
pub(super) fn taps_tip_as(pc: bool) -> String {
    let named: Vec<String> = Tap::ALL.into_iter().filter(|tap| !(pc && *tap == Tap::Cmd)).map(|tap| tap.glyph_as(pc)).collect();
    let Some((last, first)) = named.split_last() else { return String::new() };
    let taps = tr_f!("{} or {last}", first.join(", "), last = last);
    tr_f!("Or tap {taps} twice", taps = taps)
}

/// What a command says under its name when its keys cannot be changed here.
const FIXED: &str = tr_const!("Fixed: this key is not changed here");

/// The row that puts every command's keys back.
const RESTORE_TITLE: &str = tr_const!("Restore all defaults");

/// A key that was recorded and is waiting to be put on a command that another one has: the page asks first.
#[derive(Clone, Debug)]
pub(super) struct Pending {
    pub id: &'static str,
    pub at: Option<usize>,
    pub token: Token,
    /// The press as the keymap heard it, for finding which key of the other command it was.
    pub press: crate::keymap::chord::Chord,
    /// The command that the page names first: the first of `held`.
    pub other: &'static str,
    /// Every command that stands in the way of the key, each once for each way, the ones that have the very same key first (`keys_in_the_way`). The page names the first, jumps to it
    /// and, when the key is the same, offers to take it from them all.
    pub held: Vec<conflict::Holder>,
}

/// Which key of which command is being recorded: `at` is the one that the next press replaces, none for a key that is added.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Recording {
    pub id: &'static str,
    pub at: Option<usize>,
    /// The prefix was pressed while a key was added: the next press is the key after it, not a chord of its own.
    pub chain: bool,
}

/// A key that was put on a command on this page, and the way back (`keymap::remap`): the row says what was done under its name and has Undo until the next edit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct KeysUndo {
    pub id: &'static str,
    /// What the line says, `Remapped New tab to ⌘T`: the words that the palette's line at the foot of the window says too.
    pub words: String,
    /// What the file kept for the commands that the edit changed, each as it was.
    pub before: remap::Lines,
}

/// What the page holds besides the config: the recording, the question of a conflict, the notes under rows, and the keys that were warned of.
#[derive(Default)]
pub(super) struct KeysPage {
    pub recording: Option<Recording>,
    /// Why what was pressed last is not a shortcut, while it is recorded.
    pub refused: Option<&'static str>,
    pub pending: Option<Pending>,
    /// A sentence under a command's row: what its last edit cost, until another recording begins.
    pub notes: std::collections::HashMap<&'static str, String>,
    /// The keys that a person was told once that programs use; each is told once.
    pub warned: std::collections::HashSet<String>,
    /// While a recording hears the keyboard; let go of when it ends.
    pub hearing: Option<Subscription>,
    /// While a recording hears the keyboard, the window is not listened to for the keys that run commands (a double tap of the modifier that is
    /// being recorded must not run the command that has it); let go of with `hearing`.
    pub hold: Option<listen::Hold>,
    /// The modifier that was tapped once while a key is recorded, and when: the next tap of it within `taps::DOUBLE` is the double tap.
    pub tapped: Option<(Tap, Instant)>,
    /// The preset that is looked at and has not been applied: what it would change is shown, and nothing is written yet.
    pub preview: Option<&'static str>,
    /// The command whose row the pointer is on (the id of the prefix for its row): only that row draws its `+` (`key_add`).
    pub pointed: Option<&'static str>,
    /// The last key that was put on a command here: its row says so with Undo, until a recording begins or the keys are put back some other way.
    pub undo: Option<KeysUndo>,
    /// `Restore` was pressed once and waits for the press that does it, as the Reset of the Browser does: its word and its fill say so while the question stands. Any other change of the page, a
    /// recording or leaving the page drops it.
    pub restore_asked: bool,
    /// The box `Filter` listens for a shortcut (`keys_find`): the next one that is pressed becomes the words of the box, and nothing else happens with it.
    pub finding: bool,
    /// Why what was pressed last cannot be asked about, while the box listens.
    pub find_refused: Option<&'static str>,
    /// While the box hears the keyboard, as a recording does, so that no press runs a command or changes a key; let go of when it ends.
    pub find_hearing: Option<Subscription>,
    pub find_hold: Option<listen::Hold>,
}

impl SettingsView {
    /// A command's row: its name, its keys as caps, and what can be done to them. It is the calm row of every other page (one line, 36 high, a rule between two), so that the groups of
    /// commands read as the card `Anywhere` does.
    fn key_row(&self, row: &'static Row, cx: &mut Context<Self>) -> Item {
        let detail = self.key_detail(row);
        let item = self.row_told(row.title(), detail, KEY_WORDS, self.key_control(row, cx));
        match calm::calmed(self.key_pointed(row.id, item, cx)) {
            // A command that the table writes no row for is on the page for a person who goes to it, but no search lists it: a hundred and thirty rows more would be a hundred and thirty
            // more answers to every word, and the palette's `Change keybinding...` comes to the row by its id.
            #[cfg(test)]
            Item::Row(made) if row.command.is_some() => Item::Row(super::Row { searched: false, ..made }),
            other => other,
        }
    }

    /// The row, told when the pointer is on it and when it is not: the `+` of a command is drawn for the row that is pointed at (and for the one
    /// that has the keyboard or is being recorded), so that ninety commands do not have ninety of them at rest. The row that is left clears
    /// the name only if it is still its own, so that two rows told in either order leave the one that is pointed at.
    fn key_pointed(&self, id: &'static str, item: Item, cx: &mut Context<Self>) -> Item {
        let Item::Row(row) = item else { return item };
        let this = cx.entity();
        let pointed: super::Pointed = std::rc::Rc::new(move |on, _, cx| {
            this.update(cx, |this, cx| {
                let was = this.keys_page.pointed;
                this.keys_page.pointed = if on { Some(id) } else if was == Some(id) { None } else { was };
                if this.keys_page.pointed != was {
                    cx.notify();
                }
            });
        });
        Item::Row(super::Row { pointed: Some(pointed), ..row })
    }

    /// Whether the `+` of this command is drawn: the pointer is on its row, the keyboard is on the `+` itself, or a key is being recorded for it
    /// (the button that was pressed does not go away under the hand that pressed it).
    fn key_plus_shown(&self, id: &'static str, cx: &mut Context<Self>) -> bool {
        let stop = self.stop(&format!("key-record-{id}"), cx);
        self.keys_page.pointed == Some(id) || self.held(&stop) || self.keys_page.recording.is_some_and(|recording| recording.id == id)
    }

    /// The words under a command's name: what to press while it is recorded, why a press was refused, the question of a conflict, or what the last
    /// edit cost. A command at rest says nothing.
    pub(super) fn key_detail(&self, row: &'static Row) -> Option<(SharedString, Hsla)> {
        let page = &self.keys_page;
        let theme = &self.theme;
        if let Some(pending) = page.pending.as_ref().filter(|pending| pending.id == row.id) {
            return Some((SharedString::from(self.keys_question(pending)), theme.warn));
        }
        // The command that a question is about says so, with the way back to the row that asks (`key_control`).
        if let Some(pending) = page.pending.as_ref().filter(|pending| pending.held.iter().any(|holder| holder.row.id == row.id)) {
            let keys = pending.token.glyphs_after(chains::prefix_of(&self.config.keys).as_ref());
            let asking = if pending.id == PREFIX_ID { tr!(PREFIX_TITLE) } else { row_of(pending.id).map_or(tr!("another command"), |asking| asking.title()) };
            return Some((SharedString::from(tr_f!("{asking} wants {keys}", asking = asking, keys = keys)), theme.warn));
        }
        if let Some(recording) = page.recording.filter(|recording| recording.id == row.id) {
            return Some(match page.refused {
                Some(why) => (SharedString::from(why), theme.danger),
                None if recording.chain => (SharedString::from(tr!("Now the key after the prefix. Esc cancels.")), theme.text),
                None if recording.at.is_some() => (SharedString::from(recording_words(true)), theme.text),
                None => (SharedString::from(recording_words(false)), theme.text),
            });
        }
        if !row.rebindable {
            return Some((SharedString::from(tr!(FIXED)), theme.text_dim));
        }
        // A key that was put on the command just now says so, with the Undo that stands beside its keys; what that key costs, when it costs something, follows.
        let done = page.undo.as_ref().filter(|undo| undo.id == row.id).map(|undo| undo.words.as_str());
        match (done, page.notes.get(row.id)) {
            (Some(done), Some(note)) => return Some((SharedString::from(format!("{done}. {note}")), theme.warn)),
            (Some(done), None) => return Some((SharedString::from(done.to_string()), theme.text_dim)),
            _ => {}
        }
        // At rest a row says what its keys do that is not plain: a key that waits for a longer one, or a sequence (k4 of `build184`).
        page.notes
            .get(row.id)
            .map(|note| (SharedString::from(note.clone()), theme.warn))
            .or_else(|| edit::wait_words(row, &self.config.keys).map(|words| (SharedString::from(words), theme.warn)))
            .or_else(|| edit::sequence_words(row, &self.config.keys).map(|words| (SharedString::from(words), theme.text_dim)))
    }

    /// The keys of a command and the buttons beside them.
    fn key_control(&self, row: &'static Row, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let id = row.id;
        let tokens = edit::tokens_of(row, &self.config.keys);
        let recording = self.keys_page.recording.filter(|recording| recording.id == id);
        let pending = self.keys_page.pending.as_ref().filter(|pending| pending.id == id);
        let mut cluster = div().flex().flex_wrap().items_center().justify_end().gap(px(4.0)).relative();
        for (at, token) in tokens.iter().enumerate() {
            let here = recording.is_some_and(|recording| recording.at == Some(at));
            cluster = cluster.child(if here {
                self.key_recording_well(id, cx)
            } else if row.rebindable {
                self.key_chip(id, at, token, cx)
            } else {
                div().flex_none().flex().items_center().h(px(controls::HIT)).child(card_keys(&token.glyphs(), &theme)).into_any_element()
            });
        }
        if tokens.is_empty() && recording.is_none_or(|recording| recording.at.is_some()) {
            cluster = cluster.child(div().flex_none().text_size(px(12.5)).text_color(theme.text_faint).child(tr!("No key")));
        }
        if recording.is_some_and(|recording| recording.at.is_none()) {
            cluster = cluster.child(self.key_recording_well(id, cx));
        }
        if row.rebindable {
            let shown = self.key_plus_shown(id, cx);
            cluster = cluster.child(self.key_add(id, shown, cx));
        }
        if recording.is_some_and(|recording| recording.at.is_some()) {
            cluster = cluster.child(named(
                widgets::button(SharedString::from(format!("key-remove-{id}")), tr!("Remove"), Kind::Quiet, theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.keys_remove_recorded(cx))),
                move || format!("key-remove-{id}"),
            ));
        }
        if let Some(pending) = pending {
            cluster = self.key_answers(cluster, pending, cx);
        }
        // The command that a question is about has the way back to the row that asks.
        if let Some(asking) = self.keys_page.pending.as_ref().filter(|pending| pending.id != id && pending.held.iter().any(|holder| holder.row.id == id)).map(|pending| pending.id) {
            cluster = cluster.child(named(
                widgets::button(SharedString::from(format!("key-back-{id}")), tr!("Back"), Kind::Quiet, theme)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.keys_show(asking, window, cx))),
                move || format!("key-back-{id}"),
            ));
        }
        if self.keys_page.undo.as_ref().is_some_and(|undo| undo.id == id) && recording.is_none() && pending.is_none() {
            cluster = cluster.child(named(
                widgets::button(SharedString::from(format!("key-undo-{id}")), tr!("Undo"), Kind::Quiet, theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.keys_undo(cx))),
                move || format!("key-undo-{id}"),
            ));
        }
        if edit::is_changed(row, &self.config.keys) && recording.is_none() && pending.is_none() {
            cluster = cluster.child(named(
                widgets::button(SharedString::from(format!("key-reset-{id}")), tr!("Reset"), Kind::Quiet, theme)
                    .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| this.keys_reset(id, event.is_keyboard(), window, cx))),
                move || format!("key-reset-{id}"),
            ));
        }
        named(cluster.children(self.key_row_mark(id)), move || format!("key-row-{id}")).into_any_element()
    }

    /// The mark that says where the row of a command stands while the page is asked to be taken to it (`bring.rs`); a row that nobody asked for has none, and a page of a hundred rows asks
    /// nothing of each.
    fn key_row_mark(&self, id: &str) -> Option<AnyElement> {
        self.bring.is_some().then(|| self.bring_mark(&format!("key-row-{id}"))).flatten()
    }

    /// One key of a command, as the caps a Mac draws it with: a press on it records another key in its place.
    fn key_chip(&self, id: &'static str, at: usize, token: &Token, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let chip = div()
            .id(SharedString::from(format!("key-chord-{id}-{at}")))
            .h(px(controls::HIT))
            .px(px(4.0))
            .flex_none()
            .flex()
            .items_center()
            .cursor_pointer()
            .lit(&theme, Lit::Chip)
            .child(self.key_caps(token))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.keys_record(id, Some(at), window, cx)));
        named(chip, move || format!("key-chord-{id}-{at}")).into_any_element()
    }

    /// The caps of one key: a chord is its modifiers and its key; a key after the prefix is the prefix's caps and then its own, a gap between, so that
    /// it reads as two presses.
    fn key_caps(&self, token: &Token) -> Div {
        let theme = self.theme;
        match token {
            Token::Chord(chord) => card_keys(&chord.glyphs(), &theme),
            // The modifier's cap twice: two taps.
            Token::Double(_) => card_keys(&token.glyphs(), &theme),
            Token::Chain(chord) => {
                let prefix = chains::prefix_of(&self.config.keys).map_or_else(|| tr!("Prefix").to_string(), |prefix| prefix.glyphs());
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(controls::XS))
                    .child(card_keys(&prefix, &theme))
                    .child(card_keys(&chord.glyphs(), &theme))
            }
            // A sequence reads as the presses it is: the caps of each chord, one after another with a gap between.
            Token::Sequence(chords) => div().flex_none().flex().items_center().gap(px(controls::XS)).children(chords.iter().map(|chord| card_keys(&chord.glyphs(), &theme))),
        }
    }

    /// The box that stands where a key is being recorded: the field's own well, with the ring, saying what it waits for.
    fn key_recording_well(&self, id: &'static str, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let state = if self.keys_page.refused.is_some() { controls::FieldState::Refused } else { controls::FieldState::Focused };
        let well = controls::field_well(&theme, state)
            .id(SharedString::from(format!("key-recording-{id}")))
            .flex_none()
            .h(px(controls::HIT + 4.0))
            .px(px(10.0))
            .text_color(theme.text)
            .cursor_pointer()
            .relative()
            .child(tr!("Press the keys\u{2026}"))
            .children(self.bring_mark(&format!("key-recording-{id}")))
            .tooltip(widgets::tip_of(taps_tip_as(crate::keymap::windows::windows_keys()), None, theme))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.keys_stop(cx)));
        named(well, move || format!("key-recording-{id}")).into_any_element()
    }

    /// The button that adds a key to a command: a stop of the Tab key, so that a hand on the keyboard reaches it; Enter or Space begins recording.
    /// It is always in its place, so that a row does not move when it appears, but it is DRAWN (and has its name `key-record-ID` for the scripts)
    /// only while `shown`: at rest it is clear, and the Tab key still stops on it, and the stop is what shows it.
    fn key_add(&self, id: &'static str, shown: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let button = controls::icon_button(SharedString::from(format!("key-add-{id}")), assets::PLUS, theme)
            .on(Tone::Card)
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.keys_record(id, None, window, cx)));
        let button = if shown { named(button, move || format!("key-record-{id}")).into_any_element() } else { button.into_any_element() };
        let stop = self.stop_of(
            &format!("key-record-{id}"),
            Form::Chip.corner(),
            move |this, event, window, cx| {
                if !matches!(event.keystroke.key.as_str(), "enter" | "space") {
                    return false;
                }
                this.keys_record(id, None, window, cx);
                true
            },
            button,
            cx,
        );
        if shown { stop.into_any_element() } else { stop.opacity(0.0).into_any_element() }
    }

    /// The box `Filter`, first under `Commands`: it narrows the commands below it (`narrowed`) and is as wide as the page, as a box that finds is.
    pub(super) fn keys_filter_item(&self, window: &Window, cx: &mut Context<Self>) -> Item {
        let theme = self.theme;
        let finding = self.keys_page.finding;
        let field = self.text_box("keys-filter", &self.keys_filter, false, window, cx).flex_1().min_w_0();
        // The button that makes the box listen for a shortcut: what the box finds by its words it finds by a key too, with the key pressed in place of typed. A stop of the Tab key, as the `+`
        // of a command is; Enter or Space presses it.
        let button = controls::icon_button(SharedString::from("keys-find"), assets::KEYBOARD, theme)
            .on(Tone::Card)
            .selected(finding)
            .tip(tr!(FIND_TIP), None)
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.keys_find(window, cx)));
        let stop = self.stop_of(
            "keys-find",
            Form::Chip.corner(),
            move |this, event, window, cx| {
                if !matches!(event.keystroke.key.as_str(), "enter" | "space") {
                    return false;
                }
                this.keys_find(window, cx);
                true
            },
            named(button, || "keys-find".to_string()),
            cx,
        );
        let line = div().w_full().flex().items_center().gap(px(controls::SM)).child(field).child(stop);
        // What to press while the box listens, or why what was pressed cannot be asked about.
        let hint = finding.then(|| {
            let (words, ink) = match self.keys_page.find_refused {
                Some(why) => (why, theme.danger),
                None => (tr!(FIND_HINT), theme.text_dim),
            };
            named(div().w_full().px(px(controls::XS)).text_size(px(12.5)).text_color(ink).child(words), || "keys-find-hint".to_string())
        });
        let body = div().w_full().flex().flex_col().gap(px(controls::XS)).child(line).children(hint);
        Item::Block { label: tr!(FILTER_TITLE), #[cfg(test)] words: FILTER_WORDS, body: body.into_any_element() }
    }

    /// Types into the filter, in place of what was there. Only the window tests type into it: no script step names this field, so it is not built into the app (a method nobody calls
    /// there is a fault of `clippy -D warnings`).
    #[cfg(all(test, feature = "offscreen"))]
    pub fn type_keys_filter(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.keys_filter.update(cx, |field, cx| {
            field.clear(window, cx);
            field.type_text(text, window, cx);
        });
    }

    /// What the file got wrong in its keys, said once, in the banner that opens the page (b3525), with the way to the file at its end. There is none while the table is right.
    pub(super) fn keys_problems_banner(&self, cx: &mut Context<Self>) -> Option<Item> {
        self.keys_banner(&edit::problems(&self.config.keys), cx)
    }

    /// What the page lists of the commands, under the head `Commands` and the box that narrows them: the rows of each group under its heading, and the keys of the file's own modes and programs.
    /// What is typed in the filter keeps the commands that have its words (`narrowed`) and the heading of a group none of whose commands stay is not drawn; where none stays the list says so.
    pub(super) fn keyboard_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let typed = self.keys_filter.read(cx).text().to_string();
        let kept = narrowed(&typed, &self.config.keys);
        let stays = |id: &str| kept.as_ref().is_none_or(|ids| ids.contains(id));
        let mut items: Vec<Item> = Vec::new();
        let mut listed = 0;
        for group in Group::ALL {
            let rows: Vec<&'static Row> = table::all().iter().filter(|row| row.group == group && stays(row.id)).collect();
            if rows.is_empty() {
                continue;
            }
            items.push(Item::Heading(group.words()));
            listed += rows.len();
            items.extend(rows.into_iter().map(|row| self.key_row(row, cx)));
        }
        if listed == 0 {
            items.push(Item::About(if Chord::typed(&typed).is_some() { tr!(FILTER_NO_KEY) } else { tr!(FILTER_NONE) }));
        }
        items.extend(self.key_extra_items());
        items
    }

    /// The rows behind `More`, which a person seldom wants: the prefix and the switches of the key sequences and of the palette, the presets, and the line that puts every key back.
    pub(super) fn keys_more_rows(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let mut rows = vec![self.key_prefix_row(cx), self.key_hints_row(cx), self.key_keeps_row(cx), self.key_panes_row(cx)];
        rows.extend(self.key_preset_items(cx));
        // A line whose button would stand in no place is no row: it is drawn once a key has been changed.
        if keys_changed(&self.config) {
            let asked = self.keys_page.restore_asked;
            rows.push(self.row(
                tr!(RESTORE_TITLE),
                tr!("Every command has the keys Cursio gives it"),
                "keyboard shortcuts reset defaults restore undo all keys",
                // It puts every command's keys back and asks first: the first press says so in the button, and the second does it.
                named(
                    controls::destructive_button("key-restore-all", if asked { tr!("Sure? Restore") } else { tr!("Restore") }, asked, self.theme)
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.keys_restore_all(cx))),
                    || "key-restore-all".to_string(),
                ),
            ));
        }
        calm::calmed_all(rows)
    }

    /// For the scripts: what the page is doing about the keys, in a line each, and nothing while it is at rest and the file says nothing of them.
    pub(super) fn keys_describe(&self) -> String {
        let page = &self.keys_page;
        let mut out = String::new();
        for (id, words) in &self.config.keys.rows {
            out.push_str(&format!("  keys: {id} = {}\n", if words.is_empty() { "none".to_string() } else { words.join(", ") }));
        }
        if let Some(prefix) = &self.config.keys.prefix {
            out.push_str(&format!("  keys: prefix = {prefix}\n"));
        }
        // What a press that was refused is told with, after the line of what listens.
        let refused = |why: Option<&str>| why.map(|why| format!(" (refused: {why})")).unwrap_or_default();
        if let Some(recording) = page.recording {
            let place = recording.at.map_or("adding".to_string(), |at| format!("replacing {at}"));
            let after = if recording.chain { ", after the prefix" } else { "" };
            out.push_str(&format!("  keys: recording {} ({place}{after}){}\n", recording.id, refused(page.refused)));
        }
        if page.finding {
            out.push_str(&format!("  keys: finding by key{}\n", refused(page.find_refused)));
        }
        if let Some(preset) = page.preview.and_then(presets::by_id) {
            out.push_str(&format!("  keys: looking at {}: {}\n", preset.id, presets::plan(preset, &self.config.keys).summary()));
        }
        for wait in edit::waits(&self.config.keys) {
            out.push_str(&format!("  keys: {} waits at {} for {}\n", wait.short.id, edit::path_glyphs(&wait.short_path), wait.long.id));
        }
        if let Some(pending) = &page.pending {
            let waits = pending.held.first().is_some_and(|first| first.hold != Hold::Same);
            if waits {
                out.push_str(&format!("  keys: asking whether {} takes {}, which waits with {}\n", pending.id, pending.token.glyphs(), pending.other));
            } else {
                out.push_str(&format!("  keys: asking whether {} takes {} from {}\n", pending.id, pending.token.glyphs(), pending.other));
            }
        }
        let mut notes: Vec<_> = page.notes.iter().collect();
        notes.sort();
        for (id, note) in notes {
            out.push_str(&format!("  keys: note under {id}: {note}\n"));
        }
        if let Some(undo) = &page.undo {
            out.push_str(&format!("  keys: undo of {}: {}\n", undo.id, undo.words));
        }
        if page.restore_asked {
            out.push_str("  keys: restore asked once\n");
        }
        out
    }

    // ---- recording ------------------------------------------------------------------------------------------------------------------------

    /// Begins to record a key for a command: the next press replaces the key at `at`, or is added when `at` is none. A press on the same place
    /// again leaves it.
    pub(super) fn keys_record(&mut self, id: &'static str, at: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        // A key that is recorded over is a key after the prefix when the key it replaces is.
        let chain = row_of(id).zip(at).is_some_and(|(row, at)| edit::tokens_of(row, &self.config.keys).get(at).is_some_and(Token::is_chain));
        let wanted = Recording { id, at, chain };
        if self.keys_page.recording.is_some_and(|now| now.id == id && now.at == at) {
            self.keys_stop(cx);
            return;
        }
        // One recording at a time: the one of a key that works from anywhere (the other box of this page) is left, and so is the box that listens for a shortcut to find.
        if self.recording.is_some() {
            self.stop_recording(cx);
        }
        self.keys_find_stop(cx);
        let begun = self.keys_page.recording.is_none();
        self.keys_page.recording = Some(wanted);
        self.keys_page.refused = None;
        self.keys_page.pending = None;
        self.keys_page.tapped = None;
        self.keys_page.notes.clear();
        self.keys_page.undo = None;
        self.keys_page.restore_asked = false;
        let (this, window_handle) = (cx.weak_entity(), window.window_handle());
        self.keys_page.hold = Some(listen::hold(window_handle));
        // The press is ours before the keymap runs it: ⌘W recorded does not close anything.
        self.keys_page.hearing = Some(cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle() != window_handle {
                return;
            }
            let Some(this) = this.upgrade() else { return };
            if this.update(cx, |this, cx| this.keys_heard(&event.keystroke, cx)) {
                cx.stop_propagation();
            }
        }));
        window.focus(&self.focus, cx);
        if begun {
            cx.emit(SettingsEvent::Recording(true));
        }
        cx.notify();
    }

    /// The door of the palette's `Change keybinding...` (build104, t2): the page opens and the command's row is recording, over its first key
    /// where it has one (a change) and as a new key where it has none; the page is taken to the row when the row is not in sight. A command that
    /// has no row, or whose keys are fixed, is left alone.
    pub fn show_key_recording(&mut self, id: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = row_of(id).filter(|row| row.rebindable) else { return };
        self.go(Page::Shortcuts, window, cx);
        let at = (!edit::tokens_of(row, &self.config.keys).is_empty()).then_some(0);
        self.keys_record(id, at, window, cx);
        // The box that a recording draws in the row is what the page is taken to.
        self.bring_into_sight(Page::Shortcuts, format!("key-recording-{id}"));
        cx.notify();
    }

    /// Ends a recording and leaves the keys as they are.
    pub(super) fn keys_stop(&mut self, cx: &mut Context<Self>) {
        // The box that listens for a shortcut to find goes with a recording and with leaving the page, for it hears the keyboard the same way.
        self.keys_find_stop(cx);
        // The question of `Restore` goes with whatever ends a recording or leaves the page (`go` ends here too).
        if std::mem::take(&mut self.keys_page.restore_asked) {
            cx.notify();
        }
        if self.keys_page.recording.take().is_some() {
            self.keys_page.refused = None;
            self.keys_page.hearing = None;
            self.keys_page.hold = None;
            self.keys_page.tapped = None;
            cx.emit(SettingsEvent::Recording(false));
            cx.notify();
        }
    }

    /// The box `Filter` listens for a shortcut: the next key pressed is asked about (`Which commands have it?`) and is the words of the box, and the keyboard is the page's own until it comes, as
    /// a recording's is: no command runs, no key of any command changes, and what was typed in the box is not lost (the key replaces it as a paste would, and Undo brings it back). A press on
    /// the button again, or Esc, leaves it.
    pub(super) fn keys_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.keys_page.finding {
            self.keys_find_stop(cx);
            return;
        }
        // One thing listens at a time: a recording of a key of a command, or of the other box of the page, is left.
        self.keys_stop(cx);
        if self.recording.is_some() {
            self.stop_recording(cx);
        }
        self.keys_page.finding = true;
        self.keys_page.find_refused = None;
        let (this, window_handle) = (cx.weak_entity(), window.window_handle());
        self.keys_page.find_hold = Some(listen::hold(window_handle));
        self.keys_page.find_hearing = Some(cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle() != window_handle {
                return;
            }
            let Some(this) = this.upgrade() else { return };
            if this.update(cx, |this, cx| this.keys_found(&event.keystroke, window, cx)) {
                cx.stop_propagation();
            }
        }));
        window.focus(&self.focus, cx);
        // The shortcuts of the app stand still while the box listens (what was left of a recording said they could run again a moment ago).
        cx.emit(SettingsEvent::Recording(true));
        cx.notify();
    }

    /// Ends the listening of the box `Filter` and leaves the words that it has.
    pub(super) fn keys_find_stop(&mut self, cx: &mut Context<Self>) {
        if !std::mem::take(&mut self.keys_page.finding) {
            return;
        }
        self.keys_page.find_refused = None;
        self.keys_page.find_hearing = None;
        self.keys_page.find_hold = None;
        cx.emit(SettingsEvent::Recording(false));
        cx.notify();
    }

    /// A press while the box `Filter` listens. Whether the page took it: a modifier alone is nobody's yet, and everything else is. A shortcut is heard as a recording hears it (`edit::hear`: the
    /// keyboard in use, the keys that Windows keeps, AltGr), so it is the key that the table writes and the commands that have it are found; a press that is no shortcut says why under the box.
    fn keys_found(&mut self, press: &Keystroke, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.keys_page.finding {
            return false;
        }
        let layout = crate::app::keyboard_layout(cx);
        match edit::hear(press, layout.as_ref()) {
            Heard::Waiting | Heard::Tapped(_) => false,
            Heard::Cancel => {
                // Back to the button that was pressed, where the keyboard was.
                self.keys_find_stop(cx);
                let stop = self.stop("keys-find", cx);
                window.focus(&stop, cx);
                true
            }
            Heard::Remove => {
                self.keys_find_stop(cx);
                self.keys_filter.update(cx, |field, cx| field.erase(window, cx));
                let focus = self.keys_filter.read(cx).focus.clone();
                window.focus(&focus, cx);
                true
            }
            Heard::Refused(why) => {
                self.keys_page.find_refused = Some(why);
                cx.notify();
                true
            }
            Heard::Chord(chord) => {
                self.keys_find_stop(cx);
                let words = query_of(&chord);
                self.keys_filter.update(cx, |field, cx| {
                    field.select_all(window, cx);
                    field.type_text(&words, window, cx);
                });
                let focus = self.keys_filter.read(cx).focus.clone();
                window.focus(&focus, cx);
                true
            }
        }
    }

    /// A press while a key is recorded. Whether the page took it: a modifier alone is nobody's yet, and everything else is.
    fn keys_heard(&mut self, press: &Keystroke, cx: &mut Context<Self>) -> bool {
        let Some(recording) = self.keys_page.recording else { return false };
        // A tap is counted from the press before it, and any other press ends the count.
        let tapped = self.keys_page.tapped.take();
        let layout = crate::app::keyboard_layout(cx);
        if recording.id == PREFIX_ID {
            return self.keys_heard_prefix(press, layout.as_ref(), cx);
        }
        let Some(row) = row_of(recording.id) else { return false };
        if recording.chain {
            return self.keys_heard_chain(row, recording.at, press, cx);
        }
        match edit::hear(press, layout.as_ref()) {
            Heard::Waiting => false,
            Heard::Tapped(tap) => {
                let now = crate::widgets::now();
                if tapped.is_some_and(|(first, at)| first == tap && taps::is_double(at, now)) {
                    self.keys_double(row, recording.at, tap, cx);
                    return true;
                }
                // The first tap: nobody's yet, and the second is waited for.
                self.keys_page.tapped = Some((tap, now));
                false
            }
            Heard::Cancel => {
                self.keys_stop(cx);
                true
            }
            Heard::Remove => {
                self.keys_remove_recorded(cx);
                true
            }
            Heard::Refused(why) => {
                self.keys_page.refused = Some(why);
                cx.notify();
                true
            }
            Heard::Chord(chord) => {
                // The prefix pressed over a key that is added starts a chain: the next press is the key after it.
                let arrived = Chord::new(edit::mods_of(press), &press.key);
                let starts = recording.at.is_none() && chains::prefix_of(&self.config.keys).is_some_and(|prefix| chains::is_prefix(&prefix, &arrived, layout.as_ref()));
                if starts {
                    self.keys_page.recording = Some(Recording { chain: true, ..recording });
                    self.keys_page.refused = None;
                    cx.notify();
                } else {
                    self.keys_chord(row, recording.at, chord, press, cx);
                }
                true
            }
        }
    }

    /// A press while the prefix is recorded: a shortcut becomes the prefix, Backspace turns it off.
    fn keys_heard_prefix(&mut self, press: &Keystroke, layout: Option<&crate::keymap::layout::Layout>, cx: &mut Context<Self>) -> bool {
        match edit::hear(press, layout) {
            // A prefix is a key; a modifier tapped is none.
            Heard::Waiting | Heard::Tapped(_) => false,
            Heard::Cancel => {
                self.keys_stop(cx);
                true
            }
            Heard::Remove => {
                self.keys_remove_recorded(cx);
                true
            }
            Heard::Refused(why) => {
                self.keys_page.refused = Some(why);
                cx.notify();
                true
            }
            Heard::Chord(chord) => {
                // A command that has the chord where a terminal pane has the keyboard no longer gets it there: the page says so before the key is the prefix, and the person decides.
                let held: Vec<conflict::Holder> = edit::prefix_holders(&self.config.keys, &chord)
                    .into_iter()
                    .map(|row| conflict::Holder { row, hold: Hold::Same, path: vec![chord.clone()] })
                    .collect();
                if !held.is_empty() {
                    self.keys_ask(PREFIX_ID, None, Token::Chord(chord.clone()), chord, held, cx);
                    return true;
                }
                self.keys_stop(cx);
                self.pick(Pick::KeymapPrefix(Some(chord.unparse())), cx);
                true
            }
        }
    }

    /// A press while the key after the prefix is recorded: any key is one (a plain letter, a sign, an arrow), since the program in the pane
    /// does not get the key after a prefix.
    fn keys_heard_chain(&mut self, row: &'static Row, at: Option<usize>, press: &Keystroke, cx: &mut Context<Self>) -> bool {
        let mods = edit::mods_of(press);
        match press.key.as_str() {
            "escape" if mods == Mods::NONE => {
                self.keys_stop(cx);
                true
            }
            "backspace" | "delete" if mods == Mods::NONE => {
                self.keys_remove_recorded(cx);
                true
            }
            key if chains::is_modifier(key) => false,
            key => {
                let chord = Chord::new(mods, key);
                if Chord::parse(&chord.unparse()).as_ref() != Some(&chord) {
                    self.keys_page.refused = Some(tr!("That key cannot be used for a shortcut"));
                    cx.notify();
                    return true;
                }
                self.keys_chain(row, at, chord, cx);
                true
            }
        }
    }

    /// A key after the prefix was pressed for a command: it is put on it, or the page asks first when another command has it.
    fn keys_chain(&mut self, row: &'static Row, at: Option<usize>, chord: Chord, cx: &mut Context<Self>) {
        let list = edit::tokens_of(row, &self.config.keys);
        let token = Token::Chain(chord.clone());
        if list.contains(&token) {
            self.keys_stop(cx);
            return;
        }
        let live: Vec<&'static Row> = edit::chain_taken_by(&self.config.keys, row, &chord).into_iter().collect();
        let held = self.keys_in_the_way(row, &token, &live, &chord);
        if !held.is_empty() {
            self.keys_ask(row.id, at, token, chord, held, cx);
            return;
        }
        self.keys_stop(cx);
        let put = token.clone();
        self.keys_commit(row, edit::with(&list, at, token), Some(&put), cx);
    }

    /// A modifier was tapped twice for a command: it is put on it, or the page asks first when another command has it.
    fn keys_double(&mut self, row: &'static Row, at: Option<usize>, tap: Tap, cx: &mut Context<Self>) {
        let list = edit::tokens_of(row, &self.config.keys);
        let token = Token::Double(tap);
        if list.contains(&token) {
            self.keys_stop(cx);
            return;
        }
        let live: Vec<&'static Row> = edit::double_taken_by(&self.config.keys, row, tap).into_iter().collect();
        let held = self.keys_in_the_way(row, &token, &live, &Chord::new(Mods::NONE, tap.key()));
        if !held.is_empty() {
            self.keys_ask(row.id, at, token, Chord::new(Mods::NONE, tap.key()), held, cx);
            return;
        }
        self.keys_stop(cx);
        let put = token.clone();
        self.keys_commit(row, edit::with(&list, at, token), Some(&put), cx);
    }

    /// A shortcut was pressed for a command: it is put on it, or the page asks first when another command has it.
    fn keys_chord(&mut self, row: &'static Row, at: Option<usize>, chord: crate::keymap::chord::Chord, press: &Keystroke, cx: &mut Context<Self>) {
        let list = edit::tokens_of(row, &self.config.keys);
        let token = Token::Chord(chord.clone());
        // The key it already has, or one that it has in another place of its list: nothing changes.
        if list.contains(&token) {
            self.keys_stop(cx);
            return;
        }
        let live = edit::holders(cx, row, press);
        let arrived = crate::keymap::chord::Chord::new(edit::mods_of(press), &press.key);
        let held = self.keys_in_the_way(row, &token, &live, &arrived);
        if !held.is_empty() {
            self.keys_ask(row.id, at, token, arrived, held, cx);
            return;
        }
        self.keys_stop(cx);
        self.keys_commit(row, edit::with(&list, at, token.clone()), Some(&token), cx);
        self.keys_warn(row.id, &token);
    }

    /// Says once what a key costs: that the system keeps it, so that the window may never be given it, or that programs in a pane use it too.
    fn keys_warn(&mut self, id: &'static str, token: &Token) {
        if let Some(words) = crate::keymap::reserved::care(token).or_else(|| edit::care(token))
            && self.keys_page.warned.insert(token.unparse())
        {
            self.keys_page.notes.insert(id, words);
        }
    }

    /// Writes a command's list of keys: nothing in the file when it is the table's own. `put` is the key that was put on the command, when one was (and not when one was taken away):
    /// the row says so under its name with Undo, which writes what the file kept before.
    fn keys_commit(&mut self, row: &'static Row, list: Vec<Token>, put: Option<&Token>, cx: &mut Context<Self>) {
        let now = vec![(row.id, edit::stored(row, &self.config.keys, &list))];
        self.keys_page.undo = put.map(|token| KeysUndo { id: row.id, words: remap::words(row, token), before: remap::before(&self.config.keys, &now) });
        self.pick(Pick::Keys(now), cx);
    }

    /// The Undo beside a row that a key was put on: the commands the edit changed have the keys the file kept for them before.
    fn keys_undo(&mut self, cx: &mut Context<Self>) {
        let Some(undo) = self.keys_page.undo.take() else { return };
        self.keys_page.notes.clear();
        self.pick(Pick::Keys(undo.before), cx);
        cx.notify();
    }

    /// Takes away the key that is being recorded over.
    fn keys_remove_recorded(&mut self, cx: &mut Context<Self>) {
        let Some(recording) = self.keys_page.recording else { return };
        self.keys_stop(cx);
        if recording.id == PREFIX_ID {
            if recording.at.is_some() {
                self.pick(Pick::KeymapPrefix(None), cx);
            }
            return;
        }
        let (Some(row), Some(at)) = (row_of(recording.id), recording.at) else { return };
        let list = edit::tokens_of(row, &self.config.keys);
        self.keys_commit(row, edit::without(&list, at), None, cx);
    }

    /// The command keeps the key and takes it from the other one, which loses it.
    fn keys_replace(&mut self, cx: &mut Context<Self>) {
        let Some(pending) = self.keys_page.pending.take() else { return };
        let Some(row) = row_of(pending.id) else { return };
        let layout = crate::app::keyboard_layout(cx);
        // The key is taken from every command that has it, not only the one the page names: a key that one of them keeps is not the command's.
        let mut rows = Vec::new();
        for holder in pending.held.iter().filter(|holder| holder.hold == Hold::Same) {
            let theirs: Vec<Token> = edit::tokens_of(holder.row, &self.config.keys)
                .into_iter()
                .filter(|held| !edit::runs_on(held, &pending.token, &pending.press, layout.as_ref()))
                .collect();
            rows.push((holder.row.id, edit::stored(holder.row, &self.config.keys, &theirs)));
        }
        let mine = edit::with(&edit::tokens_of(row, &self.config.keys), pending.at, pending.token.clone());
        rows.push((row.id, edit::stored(row, &self.config.keys, &mine)));
        self.keys_warn(row.id, &pending.token);
        self.keys_page.undo = Some(KeysUndo { id: row.id, words: remap::words(row, &pending.token), before: remap::before(&self.config.keys, &rows) });
        self.pick(Pick::Keys(rows), cx);
    }

    /// Leaves the question of a conflict as it is: nothing changes.
    fn keys_cancel(&mut self, cx: &mut Context<Self>) {
        if self.keys_page.pending.take().is_some() {
            cx.notify();
        }
    }

    /// The key is kept with what stands in the way of it, when nothing is lost by that: the commands that wait for each other keep their keys (the shorter key runs when the time for the
    /// next one is over), and a chord that becomes the prefix is still the key of the commands that have it, where a terminal pane does not give it to them.
    fn keys_keep(&mut self, cx: &mut Context<Self>) {
        let Some(pending) = self.keys_page.pending.take() else { return };
        if pending.id == PREFIX_ID {
            if let Token::Chord(chord) = &pending.token {
                self.pick(Pick::KeymapPrefix(Some(chord.unparse())), cx);
            }
            return;
        }
        let Some(row) = row_of(pending.id) else { return };
        let list = edit::tokens_of(row, &self.config.keys);
        self.keys_commit(row, edit::with(&list, pending.at, pending.token.clone()), Some(&pending.token), cx);
        self.keys_warn(row.id, &pending.token);
    }

    /// What stands in the way of `token` for `row` before it is saved: what the file's own passes find (`conflict::holders_of`) joined with the commands that the keymap runs on the press where it
    /// is heard (`live`: the keyboard in use, a key that arrives as another). Each command once for each way. The commands that have the same key come first, the ones that cannot be changed
    /// before the ones that can, then the order of the table, and the waits come last.
    fn keys_in_the_way(&self, row: &'static Row, token: &Token, live: &[&'static Row], press: &Chord) -> Vec<conflict::Holder> {
        let mut found: Vec<conflict::Holder> = live.iter().map(|&other| conflict::Holder { row: other, hold: Hold::Same, path: vec![press.clone()] }).collect();
        for holder in conflict::holders_of(&self.config.keys, row, token) {
            if !found.iter().any(|known| known.row.id == holder.row.id && known.hold == holder.hold) {
                found.push(holder);
            }
        }
        found.sort_by_key(|held| (held.hold, held.row.rebindable, table::all().iter().position(|each| each.id == held.row.id)));
        found
    }

    /// The page asks about a key that something stands in the way of: nothing is written, and the key the command had stays, until the answer.
    fn keys_ask(&mut self, id: &'static str, at: Option<usize>, token: Token, press: Chord, held: Vec<conflict::Holder>, cx: &mut Context<Self>) {
        let Some(other) = held.first().map(|first| first.row.id) else { return };
        self.keys_stop(cx);
        self.keys_page.pending = Some(Pending { id, at, token, press, other, held });
        cx.notify();
    }

    /// The question of a conflict in words, under the row that was recorded: who has the key, or what waits for it, and what the system keeps of it.
    pub(super) fn keys_question(&self, pending: &Pending) -> String {
        let keys = pending.token.glyphs_after(chains::prefix_of(&self.config.keys).as_ref());
        let Some(first) = pending.held.first() else { return String::new() };
        let other = first.row.title();
        let more = pending.held.iter().filter(|holder| holder.hold == Hold::Same && holder.row.id != first.row.id).count();
        let mut words = match first.hold {
            Hold::Same if pending.id == PREFIX_ID => tr_f!("{keys} is also a key of {other}: in a terminal pane the prefix is heard first", keys = keys, other = other),
            Hold::Same if more > 0 => tr_f!("{keys} is used by {other} and {more} more", keys = keys, other = other, more = more),
            Hold::Same => tr_f!("{keys} is used by {other}", keys = keys, other = other),
            Hold::Starts => tr_f!("{keys} would wait for the next key: {other} has {long}", keys = keys, other = other, long = edit::path_glyphs(&first.path)),
            Hold::Follows => tr_f!("{keys} goes on from the key of {other}, which would then wait for it", keys = keys, other = other),
        };
        if let Token::Chord(chord) = &pending.token
            && let Some(owner) = crate::keymap::reserved::owner_of(chord)
        {
            words.push_str(". ");
            words.push_str(&tr_f!("macOS also keeps {keys} for {owner}", keys = chord.glyphs(), owner = tr!(owner)));
        }
        words
    }

    /// The buttons of a question: take the key from the commands that have it (when none of them is out of reach), keep both (when they only wait, or for a prefix), go to the command to see it
    /// where it stands, or leave things as they were.
    fn key_answers(&self, mut cluster: Div, pending: &Pending, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let id = pending.id;
        let same = pending.held.first().is_some_and(|first| first.hold == Hold::Same);
        let can_replace = id != PREFIX_ID && same && pending.held.iter().filter(|holder| holder.hold == Hold::Same).all(|holder| holder.row.rebindable);
        let can_keep = id == PREFIX_ID || !same;
        if can_replace {
            cluster = cluster.child(named(
                widgets::button(SharedString::from(format!("key-replace-{id}")), tr!("Replace"), Kind::Secondary, theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.keys_replace(cx))),
                move || format!("key-replace-{id}"),
            ));
        }
        if can_keep {
            cluster = cluster.child(named(
                widgets::button(SharedString::from(format!("key-keep-{id}")), tr!("Keep both"), Kind::Secondary, theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.keys_keep(cx))),
                move || format!("key-keep-{id}"),
            ));
        }
        if let Some(other) = pending.held.first().map(|first| first.row.id) {
            cluster = cluster.child(named(
                widgets::button(SharedString::from(format!("key-show-{id}")), tr!("Show"), Kind::Quiet, theme)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.keys_show(other, window, cx))),
                move || format!("key-show-{id}"),
            ));
        }
        cluster.child(named(
            widgets::button(SharedString::from(format!("key-cancel-{id}")), tr!("Cancel"), Kind::Quiet, theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.keys_cancel(cx))),
            move || format!("key-cancel-{id}"),
        ))
    }

    /// Takes the page to a command and lights its row for a moment: what `Show` does for the command that has a key, and `Back` for the one that asked. A command that the box `Filter` leaves out
    /// is not on the page, so the box is emptied first; the keys that the box had are one Undo away in the box itself.
    pub(super) fn keys_show(&mut self, id: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let title = if id == PREFIX_ID {
            tr!(PREFIX_TITLE)
        } else {
            match row_of(id) {
                Some(row) => row.title(),
                None => return,
            }
        };
        let typed = self.keys_filter.read(cx).text().to_string();
        if narrowed(&typed, &self.config.keys).is_some_and(|kept| !kept.contains(id)) {
            self.keys_filter.update(cx, |field, cx| field.erase(window, cx));
        }
        // The row is lit where it stands, and the page is taken to it (what a row picked from a search gets).
        self.light_row(Page::Shortcuts, title, window, cx);
    }

    /// Puts one command's keys back as Cursio gives them. The button goes with the press, so a press of a KEY on it (`by_key`) takes the keyboard on from it (`keys_keyboard_stays`), and the
    /// page keeps the row in sight: the lines over the rows that tell of a clash go with the clash that the Reset ends (or come with one that it makes), which moves the row under the head.
    fn keys_reset(&mut self, id: &'static str, by_key: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.keys_page.notes.clear();
        self.keys_page.undo = None;
        if by_key {
            self.keys_keyboard_stays(id, window, cx);
        }
        self.bring_into_sight(Page::Shortcuts, format!("key-row-{id}"));
        if id == PREFIX_ID {
            self.pick(Pick::KeymapPrefix(None), cx);
            return;
        }
        self.pick(Pick::Keys(vec![(id, None)]), cx);
    }

    /// Where the keyboard goes when the button of a command's row that has it goes with its press: the `+` of the row, which every command that can be changed has in its place whether it is
    /// drawn or not, so that Tab and Shift-Tab go on from that command and Enter records a key for it again; or the box `Filter` when the box leaves the command out of the list once its
    /// keys are put back (a key that was found is not the command's any more), where the box is what the person was working in. A keyboard left on what is not drawn reaches no key.
    fn keys_keyboard_stays(&mut self, id: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.keys_filter.read(cx).text().to_string();
        let mut put_back = self.config.keys.clone();
        if id == PREFIX_ID {
            put_back.prefix = None;
        } else {
            put_back.rows.remove(id);
        }
        let listed = narrowed(&typed, &put_back).is_none_or(|kept| kept.contains(id));
        let stays = if listed { self.stop(&format!("key-record-{id}"), cx) } else { self.keys_filter.read(cx).focus.clone() };
        window.focus(&stays, cx);
    }

    /// Puts every command's keys back: `[keys]` leaves the file. The first press only asks (the button says `Sure?`), and the press after it does the work.
    fn keys_restore_all(&mut self, cx: &mut Context<Self>) {
        if !self.keys_page.restore_asked {
            self.keys_page.restore_asked = true;
            cx.notify();
            return;
        }
        self.keys_page.restore_asked = false;
        self.keys_page.notes.clear();
        self.keys_page.undo = None;
        self.keys_page.pending = None;
        self.pick(Pick::KeysRestore, cx);
        // The keys after the prefix are among the keys Cursio gives only while a prefix is set: with every key put back, there is none.
        if self.config.keys.prefix.is_some() {
            self.pick(Pick::KeymapPrefix(None), cx);
        }
    }
}

// ---- presets --------------------------------------------------------------------------------------------------------------------------------

/// What the block of presets is called, and the words that find it besides.
const PRESET_TITLE: &str = tr_const!("Preset");
const PRESET_WORDS: &str = "keyboard shortcuts preset presets ghostty kitty tmux zellij herdr terminal keys another terminal apply back to cursio import moving in config file";

/// How many lines of what changes are drawn before the rest is counted.
const PRESET_LINES: usize = 12;

/// What is said of the choices of presets: whose keys these are now. The row says it under its name and the search reads the same line.
fn key_preset_about(keys: &crate::config::KeysConfig) -> &'static str {
    match presets::current(keys) {
        Some(now) if now.id == "cursio" => {
            tr!("Start from another terminal's keys; changes show first")
        }
        Some(_) => tr!("Another preset adds its keys to these"),
        None => tr!("A preset adds its keys to yours and takes none away"),
    }
}

impl SettingsView {
    /// The presets: the keys of another terminal, looked at before they are applied. One row, as every setting is, behind `More` over the groups of commands, because a preset chooses all the
    /// keys of the groups at once; what the one that is looked at would change stands under it.
    pub(super) fn key_preset_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let looked_at = self.keys_page.preview.and_then(presets::by_id);
        let lit = looked_at.or_else(|| presets::current(&self.config.keys));
        let bar = self.key_preset_bar(lit.map(|preset| preset.id), cx);
        let about = Some((SharedString::from(key_preset_about(&self.config.keys)), self.theme.text_dim));
        let mut items = calm::calmed_all(vec![self.row_told(tr!(PRESET_TITLE), about, PRESET_WORDS, bar)]);
        if let Some(preset) = looked_at {
            items.push(Item::Block { label: "", #[cfg(test)] words: "", body: self.key_preset_preview(preset, cx).into_any_element() });
        }
        items
    }

    /// The choices, as the library's row of them: one stop of the Tab key, the arrows choose inside it. A choice only looks; nothing is written
    /// until Apply.
    fn key_preset_bar(&self, lit: Option<&'static str>, cx: &mut Context<Self>) -> Stateful<Div> {
        let chosen = lit.and_then(|id| presets::ALL.iter().position(|preset| preset.id == id));
        let theme = self.theme;
        let words = presets::ALL
            .iter()
            .map(|preset| controls::Word { label: SharedString::from(preset.name), probe: format!("key-preset-{}", preset.id), tip: None })
            .collect();
        let this = cx.entity();
        let bar = controls::words_track("key-preset", words, chosen, theme, move |ix, _, cx| this.update(cx, |this, cx| this.keys_preview(ix, cx)));
        self.stop_of(
            "key-preset",
            Form::Control.corner(),
            move |this, event, _, cx| {
                let Some(to) = keys::choice_key(event.keystroke.key.as_str(), chosen.unwrap_or(0), presets::ALL.len(), event.is_held) else {
                    return false;
                };
                if Some(to) != chosen {
                    this.keys_preview(to, cx);
                }
                true
            },
            bar,
            cx,
        )
    }

    /// What the preset would change, in words, with its source and the two buttons.
    fn key_preset_preview(&self, preset: &'static Preset, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let plan = presets::plan(preset, &self.config.keys);
        let lines = plan.lines();
        let more = lines.len().saturating_sub(PRESET_LINES);
        let text = |line: String| div().text_size(px(12.5)).text_color(theme.text_dim).child(SharedString::from(line));
        let mut card = div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::XS))
            .px(px(controls::MD))
            .child(named(div().text_size(px(13.0)).text_color(theme.text).child(SharedString::from(plan.summary())), || "key-preset-summary".to_string()));
        card = card.children(lines.into_iter().take(PRESET_LINES).map(text));
        if more > 0 {
            card = card.child(text(tr_f!("and {more} more", more = more)));
        }
        if !plan.restore {
            card = card.child(text(tr_f!("Keys from {}", preset.source)));
        }
        let apply = if plan.restore { tr!("Back to Cursio") } else { tr!("Apply") };
        let buttons = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(controls::SM))
            .when(!plan.moves.is_empty() || plan.prefix != PrefixMove::Keep, |row| {
                row.child(named(
                    widgets::button("key-preset-apply", apply, Kind::Primary, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.keys_apply_preset(cx))),
                    || "key-preset-apply".to_string(),
                ))
            })
            .child(named(
                widgets::button("key-preset-cancel", if plan.moves.is_empty() && plan.prefix == PrefixMove::Keep { tr!("Close") } else { tr!("Cancel") }, Kind::Quiet, theme)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.keys_cancel_preset(cx))),
                || "key-preset-cancel".to_string(),
            ));
        div().flex_none().flex().flex_col().gap(px(controls::SM)).child(card).child(div().px(px(controls::MD)).child(buttons))
    }

    /// A choice of the row was pressed: look at that preset, or at nothing when it is the one the keys already are.
    pub(super) fn keys_preview(&mut self, at: usize, cx: &mut Context<Self>) {
        let Some(preset) = presets::ALL.get(at) else { return };
        let now = presets::current(&self.config.keys).map(|preset| preset.id);
        self.keys_page.preview = (now != Some(preset.id)).then_some(preset.id);
        cx.notify();
    }

    /// Apply: the keys the plan names are written as one pick, and Back to Cursio takes the whole table out.
    pub(super) fn keys_apply_preset(&mut self, cx: &mut Context<Self>) {
        let Some(preset) = self.keys_page.preview.and_then(presets::by_id) else { return };
        let plan = presets::plan(preset, &self.config.keys);
        self.keys_page.preview = None;
        self.keys_page.undo = None;
        self.keys_stop(cx);
        if plan.restore {
            self.pick(Pick::KeysRestore, cx);
        } else if !plan.rows.is_empty() {
            self.pick(Pick::Keys(plan.rows), cx);
        }
        match plan.prefix {
            PrefixMove::Keep => {}
            PrefixMove::Set(prefix) => self.pick(Pick::KeymapPrefix(Some(prefix.to_string())), cx),
            PrefixMove::Off => self.pick(Pick::KeymapPrefix(None), cx),
        }
        cx.notify();
    }

    /// Cancel: nothing was written, so nothing is undone.
    pub(super) fn keys_cancel_preset(&mut self, cx: &mut Context<Self>) {
        self.keys_page.preview = None;
        cx.notify();
    }
}

// ---- the prefix -----------------------------------------------------------------------------------------------------------------------------

/// What a key that people make their prefix says to a shell (tmux's is ⌃B, screen's ⌃A), said under the row, because a prefix takes the key from the
/// program in a pane.
fn shell_meaning(prefix: &Chord) -> Option<&'static str> {
    let plain = prefix.mods == Mods { ctrl: true, ..Mods::NONE };
    match (plain, prefix.key.as_str()) {
        (true, "b") => Some(tr!("back one character")),
        (true, "a") => Some(tr!("the start of the line")),
        (true, "e") => Some(tr!("the end of the line")),
        (true, "f") => Some(tr!("forward one character")),
        _ => None,
    }
}

impl SettingsView {
    /// The row of the prefix: the key that starts a chain of two, as tmux's does, and what it costs.
    fn key_prefix_row(&self, cx: &mut Context<Self>) -> Item {
        let detail = Some(self.key_prefix_detail());
        let item = self.row_told(tr!(PREFIX_TITLE), detail, PREFIX_WORDS, self.key_prefix_control(cx));
        self.key_pointed(PREFIX_ID, item, cx)
    }

    /// The row `Key sequence hints`: the switch of the card that lists what the next key does (`chain_hints`, on unless the file says `false`).
    fn key_hints_row(&self, cx: &mut Context<Self>) -> Item {
        let switch = self.switch("settings-chain-hints", self.config.chain_hints, Pick::ChainHints, cx);
        self.row(tr!(HINTS_TITLE), tr!(HINTS_ABOUT), HINTS_WORDS, switch)
    }

    /// The row `Keep palette text`: the switch of the palette that opens with the words of the last time (`palette_keeps_text`, off unless the file says `true`).
    fn key_keeps_row(&self, cx: &mut Context<Self>) -> Item {
        let switch = self.switch("settings-palette-keeps-text", self.config.palette_keeps_text, Pick::PaletteKeepsText, cx);
        self.row(tr!(KEEPS_TITLE), tr!(KEEPS_ABOUT), KEEPS_WORDS, switch)
    }

    /// The row `Panes in palette`: the switch of the one search that lists each pane of a tab that has several (`palette_panes`, off unless the file says `true`).
    fn key_panes_row(&self, cx: &mut Context<Self>) -> Item {
        let switch = self.switch("settings-palette-panes", self.config.palette_panes, Pick::PalettePanes, cx);
        self.row(tr!(PANES_TITLE), tr!(PANES_ABOUT), PANES_WORDS, switch)
    }

    /// What is said under the row: how to record it, why a press was refused, or while a prefix is set what it takes from the program in a pane.
    pub(super) fn key_prefix_detail(&self) -> (SharedString, Hsla) {
        let theme = &self.theme;
        if let Some(pending) = self.keys_page.pending.as_ref().filter(|pending| pending.id == PREFIX_ID) {
            return (SharedString::from(self.keys_question(pending)), theme.warn);
        }
        if self.keys_page.recording.is_some_and(|recording| recording.id == PREFIX_ID) {
            return match self.keys_page.refused {
                Some(why) => (SharedString::from(why), theme.danger),
                None => (SharedString::from(tr!("Press the key that starts a chain. Esc cancels, Backspace turns it off.")), theme.text),
            };
        }
        match chains::prefix_of(&self.config.keys) {
            None => (SharedString::from(tr!(PREFIX_OFF)), theme.text_dim),
            Some(prefix) => {
                let keys = prefix.glyphs();
                let lost = match shell_meaning(&prefix) {
                    Some(meaning) => tr_f!("a shell in a pane no longer gets it ({keys} means {meaning} there)", keys = keys, meaning = meaning),
                    None => tr!("a program in a pane no longer gets it").to_string(),
                };
                let words = tr_f!("Press {keys}, then the key of a command within a second and a half. While it is the prefix, {lost}: press it twice to send it", keys = keys, lost = lost);
                (SharedString::from(words), theme.warn)
            }
        }
    }

    /// The prefix as a cap and the buttons beside it: record one, take it away.
    fn key_prefix_control(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let id = PREFIX_ID;
        let prefix = chains::prefix_of(&self.config.keys);
        let recording = self.keys_page.recording.filter(|recording| recording.id == id);
        let mut cluster = div().flex().flex_wrap().items_center().justify_end().gap(px(4.0)).relative();
        cluster = match (&prefix, recording) {
            (_, Some(_)) => cluster.child(self.key_recording_well(id, cx)),
            (Some(prefix), None) => cluster.child(self.key_chip(id, 0, &Token::Chord(prefix.clone()), cx)),
            (None, None) => cluster.child(div().flex_none().text_size(px(12.5)).text_color(theme.text_faint).child(tr!("None"))),
        };
        if prefix.is_none() && recording.is_none() {
            let shown = self.key_plus_shown(id, cx);
            cluster = cluster.child(self.key_add(id, shown, cx));
        }
        if prefix.is_some() && recording.is_some() {
            cluster = cluster.child(named(
                widgets::button(SharedString::from(format!("key-remove-{id}")), tr!("Remove"), Kind::Quiet, theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.keys_remove_recorded(cx))),
                move || format!("key-remove-{id}"),
            ));
        }
        if let Some(pending) = self.keys_page.pending.as_ref().filter(|pending| pending.id == id) {
            cluster = self.key_answers(cluster, pending, cx);
        }
        if prefix.is_some() && recording.is_none() {
            cluster = cluster.child(named(
                widgets::button(SharedString::from(format!("key-reset-{id}")), tr!("Reset"), Kind::Quiet, theme)
                    .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| this.keys_reset(id, event.is_keyboard(), window, cx))),
                move || format!("key-reset-{id}"),
            ));
        }
        named(cluster.children(self.key_row_mark(id)), move || format!("key-row-{id}")).into_any_element()
    }
}

// ---- the key modes and the programs of the file (k4 of `build184`) ---------------------------------------------------------------------------

/// The word over the first card of the page: the keys that work while another app is in front (`design51`, his A835). Where the system has none of
/// them (Windows) the rows keep their names and say so, and the word still says what they are.
pub(super) const FIRST_CARD: &str = tr_const!("Anywhere");
/// The word over the list of commands and the box that narrows it.
pub(super) const COMMANDS_HEAD: &str = tr_const!("Commands");
/// The fold that holds the rows of the Quick Terminal under its switch (open while the switch is on), and the fold `More` at the foot of the page: what the scripts call them is `settings-advanced-ID`.
pub(super) const QUICK_ID: &str = "keyboard-quick";
pub(super) const MORE_ID: &str = "keyboard-more";

/// The two lists under the commands, read-only: the key modes and the programs that keys run, as the file writes them (`[[key_mode]]`, `[[key_run]]`). A
/// person changes them in the file; the page says what each is in words, so that a key that does something is never found by pressing it.
const KEY_MODES_TITLE: &str = tr_const!("Key modes");
const KEY_MODES_WORDS: &str = "keyboard key modes mode vim tmux overlay temporary keys leave escape";
const KEY_MODES_ABOUT: &str = tr_const!("Sets of keys that are on for a while.");
const KEY_RUNS_TITLE: &str = tr_const!("Keys that run a program");
const KEY_RUNS_WORDS: &str = "keyboard key run script program command shell background folder";
const KEY_RUNS_ABOUT: &str = tr_const!("Programs of your own that a key runs.");
const KEY_COMMANDS_TITLE: &str = tr_const!("Keys that run several commands");
const KEY_COMMANDS_WORDS: &str = "keyboard key commands several chain macro one after another sequence run";
const KEY_COMMANDS_ABOUT: &str = tr_const!("Commands that one key runs in order.");

/// What a search is given of the two lists, for the ones the file has.
pub(super) fn extra_entries(keys: &crate::config::KeysConfig) -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
    let mut all = Vec::new();
    if !crate::keymap::modes::Modes::of(keys).is_empty() {
        all.push((tr!(KEY_MODES_TITLE), String::new(), KEY_MODES_WORDS, None));
    }
    if !crate::keymap::scripts::Scripts::of(keys).is_empty() {
        all.push((tr!(KEY_RUNS_TITLE), String::new(), KEY_RUNS_WORDS, None));
    }
    if !crate::keymap::run_commands::Entries::of(keys).is_empty() {
        all.push((tr!(KEY_COMMANDS_TITLE), String::new(), KEY_COMMANDS_WORDS, None));
    }
    all
}

/// What a mode is, in words: what its keys do, how it ends, and, when it says so, that it takes keys where an agent is typed to too.
pub(super) fn mode_words(mode: &crate::keymap::modes::Mode) -> String {
    let keys = if mode.keys.is_empty() { tr!("It has no key that works").to_string() } else { mode.lines().join(", ") };
    let mut words = format!("{keys}. {}", mode.ending_words());
    if mode.takes_input {
        words.push_str(&format!(". {}", tr!("It takes keys where an agent is typed to too")));
    }
    words
}

/// What a program that a key runs is, in words: what it runs and where, and the folder when the file names one.
pub(super) fn script_words(script: &crate::keymap::scripts::Script) -> String {
    match &script.cwd {
        Some(folder) => tr_f!("{} (in the folder {folder})", script.says(), folder = folder),
        None => script.says(),
    }
}

impl SettingsView {
    /// The key modes and the programs of the file, each a heading with a card under it, and nothing while the file has none.
    pub(super) fn key_extra_items(&self) -> Vec<Item> {
        let mut items = Vec::new();
        let modes = crate::keymap::modes::Modes::of(&self.config.keys);
        if !modes.is_empty() {
            items.push(Item::Heading(tr!(KEY_MODES_TITLE)));
            items.push(Item::About(tr!(KEY_MODES_ABOUT)));
            items.push(Item::Block { label: tr!(KEY_MODES_TITLE), #[cfg(test)] words: KEY_MODES_WORDS, body: self.key_modes_card(&modes).into_any_element() });
        }
        let scripts = crate::keymap::scripts::Scripts::of(&self.config.keys);
        if !scripts.is_empty() {
            items.push(Item::Heading(tr!(KEY_RUNS_TITLE)));
            items.push(Item::About(tr!(KEY_RUNS_ABOUT)));
            items.push(Item::Block { label: tr!(KEY_RUNS_TITLE), #[cfg(test)] words: KEY_RUNS_WORDS, body: self.key_runs_card(&scripts).into_any_element() });
        }
        let commands = crate::keymap::run_commands::Entries::of(&self.config.keys);
        if !commands.is_empty() {
            items.push(Item::Heading(tr!(KEY_COMMANDS_TITLE)));
            items.push(Item::About(tr!(KEY_COMMANDS_ABOUT)));
            items.push(Item::Block { label: tr!(KEY_COMMANDS_TITLE), #[cfg(test)] words: KEY_COMMANDS_WORDS, body: self.key_commands_card(&commands).into_any_element() });
        }
        items
    }

    /// One line for each mode: its name over its keys in words, and the keys that turn it on at the right.
    fn key_modes_card(&self, modes: &crate::keymap::modes::Modes) -> Div {
        let rows: Vec<Div> = modes
            .iter()
            .enumerate()
            .map(|(at, mode)| {
                named(self.list_row().child(self.key_list_text(&mode.name, mode_words(mode))).child(self.key_mode_caps(&mode.name)), move || format!("key-mode-row-{at}"))
            })
            .collect();
        named(self.list_card(rows), || "key-modes".to_string())
    }

    /// One line for each program: its name over what it does, and its keys at the right.
    fn key_runs_card(&self, scripts: &crate::keymap::scripts::Scripts) -> Div {
        let theme = self.theme;
        let rows: Vec<Div> = scripts
            .iter()
            .enumerate()
            .map(|(at, script)| {
                let words = script_words(script);
                let caps = div().flex_none().flex().items_center().gap(px(controls::XS)).children(script.keys.iter().map(|chord| card_keys(&chord.glyphs(), &theme)));
                named(self.list_row().child(self.key_list_text(&script.name, words)).child(caps), move || format!("key-run-row-{at}"))
            })
            .collect();
        named(self.list_card(rows), || "key-runs".to_string())
    }

    /// One line for each entry that runs several commands: its name over what it runs, and its keys at the right.
    fn key_commands_card(&self, entries: &crate::keymap::run_commands::Entries) -> Div {
        let theme = self.theme;
        let rows: Vec<Div> = entries
            .iter()
            .enumerate()
            .map(|(at, entry)| {
                let caps = div().flex_none().flex().items_center().gap(px(controls::XS)).children(entry.keys.iter().map(|chord| card_keys(&chord.glyphs(), &theme)));
                named(self.list_row().child(self.key_list_text(&entry.name, entry.says())).child(caps), move || format!("key-commands-row-{at}"))
            })
            .collect();
        named(self.list_card(rows), || "key-commands".to_string())
    }

    /// A name over the words that say what it is, for a line of the lists.
    fn key_list_text(&self, name: &str, words: String) -> Div {
        let theme = self.theme;
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .child(div().min_w_0().truncate().text_size(px(13.5)).font_weight(crate::theme::medium()).text_color(theme.text).child(SharedString::from(name.to_string())))
            .child(div().min_w_0().text_size(px(12.0)).text_color(theme.text_dim).child(SharedString::from(words)))
    }

    /// The keys that turn a mode on as caps; a mode that has none says that it is turned on from the palette.
    fn key_mode_caps(&self, name: &str) -> Div {
        let theme = self.theme;
        let glyphs: Vec<String> = crate::keymap::modes::entries(&self.config.keys)
            .filter(|(_, entry, _)| matches!(entry, crate::keymap::modes::Entry::Enter(entered) if entered == name))
            .flat_map(|(_, _, words)| words.iter().filter_map(|word| Chord::parse(word)).map(|chord| chord.glyphs()).collect::<Vec<_>>())
            .collect();
        if glyphs.is_empty() {
            return div().flex_none().text_size(px(12.0)).text_color(theme.text_faint).child(tr!("From the palette"));
        }
        div().flex_none().flex().items_center().gap(px(controls::XS)).children(glyphs.iter().map(|glyphs| card_keys(glyphs, &theme)))
    }
}
