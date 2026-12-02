//! The keymap's bindings, made from the table (`table.rs`) and from what a person changed (`config::KeysConfig`).
//!
//! `bindings` is what `app.rs` binds after the component library's own keys: on a PC Control-C kept for the pane, then for each row its chords in each context it works in, then the chord of
//! each row that is quiet while the palette is open or a menu is (the same chords, once for each of those places), then Tab where a context keeps it. A row that the file names takes the file's chords in every
//! context of the row; a row it names with no chord has none.

use super::chord::Chord;
use super::table::{self, Row, CONTROL_C_STAYS_IN, F4_STAYS_IN, F6_STAYS_IN, MENUS_ARE_QUIET_IN, TAB_STAYS_IN};
use crate::config::KeysConfig;
use gpui_kit::{Action, App, KeyBinding, KeyBindingContextPredicate, NoAction};
use std::rc::Rc;

/// One binding of `chord` (as GPUI writes keys) to `action` in `context` (`""` for none). Nothing when the chord is not one GPUI reads or the
/// context is not a context expression. A chord comes from the table or from a person's file, so it is never a static string: GPUI reads it
/// with the app's own host (`KeyBinding::load`), and it is no `use_key_equivalents` binding, as before.
pub fn bind(chord: &str, action: Box<dyn Action>, context: &str, cx: &App) -> Option<KeyBinding> {
    let predicate = if context.is_empty() { None } else { Some(Rc::new(KeyBindingContextPredicate::parse(context).ok()?)) };
    KeyBinding::load(chord, action, predicate, false, None, cx).ok()
}

/// The chords of a row that the file gave it, when it gave it any: each as GPUI writes it, the ones that are not a single chord (a chain after
/// the prefix, a double tap) left to the other readers of the table. A command that is not rebindable ignores the file.
pub fn given<'a>(row: &Row, keys: &'a KeysConfig) -> Option<&'a Vec<String>> {
    keys.rows.get(row.id).filter(|_| row.rebindable)
}

/// The chords that work in one context of a row: the file's when it has them, else the table's.
pub fn chords_in(row: &Row, context: &str, keys: &KeysConfig) -> Vec<String> {
    match given(row, keys) {
        Some(list) => list.iter().filter_map(|word| Chord::parse(word)).map(|chord| chord.unparse()).collect(),
        None => row.binds.iter().filter(|bind| bind.context == context).flat_map(|bind| bind.chords.iter().map(|chord| chord.to_string())).collect(),
    }
}

/// Every binding of the table, in the order they go into the keymap.
pub fn bindings(keys: &KeysConfig, cx: &App) -> Vec<KeyBinding> {
    assemble(keys, chords_in, cx)
}

/// The same steps over another way to say which chords a row has in a context: Windows has its own (`windows.rs`).
pub fn assemble(keys: &KeysConfig, chords_in: impl Fn(&Row, &str, &KeysConfig) -> Vec<String>, cx: &App) -> Vec<KeyBinding> {
    let mut all = Vec::new();
    // On a PC the pane reads Control-C itself, and the library's Copy for the key would take it first: the key is let through to the pane before any other binding is made, so that a
    // chord that the table or a person gives it in the pane is theirs over this.
    if super::windows::windows_keys() {
        for context in CONTROL_C_STAYS_IN {
            all.extend(bind("ctrl-c", Box::new(NoAction), context, cx));
        }
    }
    for row in table::all() {
        for place in row.binds {
            for chord in chords_in(row, place.context, keys) {
                all.extend(bind(&chord, row.action(), place.context, cx));
            }
        }
    }
    // With the palette open the keys belong to it: shortcuts that would change the window behind it do nothing, and tab moves in its list.
    let quiet: Vec<String> = table::all().iter().filter(|row| row.quiet && row.contexts().any(|context| context == "Workspace")).flat_map(|row| chords_in(row, "Workspace", keys)).collect();
    for chord in &quiet {
        all.extend(bind(chord, Box::new(NoAction), "Palette", cx));
    }
    // And with a menu open over the panes (the model's, the mode's): the same keys, so that none of them acts behind a menu that is being chosen in (b4778).
    for context in MENUS_ARE_QUIET_IN {
        for chord in &quiet {
            all.extend(bind(chord, Box::new(NoAction), context, cx));
        }
    }
    for chord in ["tab", "shift-tab"] {
        for context in TAB_STAYS_IN {
            all.extend(bind(chord, Box::new(NoAction), context, cx));
        }
    }
    // A program in a terminal owns F6: the plain keys of the areas are let through to it, and the keys of the areas there carry Option.
    for chord in ["f6", "shift-f6"] {
        for context in F6_STAYS_IN {
            all.extend(bind(chord, Box::new(NoAction), context, cx));
        }
    }
    // And F4: the keys of the search's results are the window's where no program reads the keys itself.
    for chord in ["f4", "shift-f4"] {
        for context in F4_STAYS_IN {
            all.extend(bind(chord, Box::new(NoAction), context, cx));
        }
    }
    // The entries that type a key come last, so that a chord that a person gave one is not taken by a command's default of an older context.
    all.extend(super::send::bindings(keys, cx));
    // So do the entries that turn a key mode on or off (`modes.rs`), for the same reason.
    all.extend(super::modes::bindings(keys, cx));
    // And the keys that run a program (`scripts.rs`), last of all: a key that a person gave a program is theirs over a command's default.
    all.extend(super::scripts::bindings(keys, cx));
    // The keys that run several commands (`run_commands.rs`) come after those, for the same reason.
    all.extend(super::run_commands::bindings(keys, cx));
    all
}
