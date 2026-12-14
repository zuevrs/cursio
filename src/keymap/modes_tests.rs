//! Key modes (`modes.rs`, `config/key_modes.rs`; k2 of `build184`): how the file's table is read and refused in words, which keys a mode has at each
//! step, that leaving a mode restores the base table exactly, and where a mode's keys are and are not heard.

use super::bindings::bindings;
use super::chains::Armed;
use super::chord::Chord;
use super::edit;
use super::modes::{self, Does, Ending, Entry, Heard, Modes, Place, Pressed, Switch};
use super::table::{ROWS, row_of};
use crate::config::KeysConfig;
use crate::config::key_modes::{KeyModes, Until};

/// The keys of a file that says `text` (the TOML of the whole file) about modes and `[keys]`.
fn file(text: &str) -> KeysConfig {
    let table: toml::Table = toml::from_str(text).expect("a file that is TOML");
    let mut keys: KeysConfig = table.get("keys").cloned().map_or_else(KeysConfig::default, |keys| keys.try_into().expect("keys"));
    keys.modes = KeyModes::read(table.get("key_mode"));
    keys
}

fn chord(word: &str) -> Chord {
    Chord::parse(word).unwrap_or_else(|| panic!("{word} is a key"))
}

/// How many bindings the keymap makes for a file. The kit's loader reads the app's key mapper and its host, so it needs an app.
fn count_of(cx: &gpui_kit::TestAppContext, keys: &KeysConfig) -> usize {
    cx.update(|cx| bindings(keys, cx)).len()
}

const PANES: &str = r#"
[[key_mode]]
name = "panes"
[key_mode.keys]
h = "focus-pane-left"
l = "focus-pane-right"
q = "key-mode-leave"
"#;

// ---- the table ------------------------------------------------------------------------------------------------------------------------

#[test]
fn a_mode_is_read_as_it_is_written() {
    let keys = file(&format!("{PANES}\n[[key_mode]]\nname = \"one-shot\"\nuntil = \"new-tab\"\ntakes_input = true\n[key_mode.keys]\nn = \"new-tab\"\n"));
    assert_eq!(keys.modes.problems, Vec::<String>::new());
    let [panes, shot] = &keys.modes.modes[..] else { panic!("two modes: {:?}", keys.modes.modes) };
    assert_eq!((panes.name.as_str(), panes.until.clone(), panes.takes_input), ("panes", Until::Escape, false));
    let mut written: Vec<(&str, &str)> = panes.keys.iter().map(|key| (key.chord.as_str(), key.command.as_str())).collect();
    written.sort();
    assert_eq!(written, [("h", "focus-pane-left"), ("l", "focus-pane-right"), ("q", "key-mode-leave")]);
    assert_eq!((shot.name.as_str(), shot.until.clone(), shot.takes_input), ("one-shot", Until::Command("new-tab".into()), true));
    assert!(keys.modes.named("PANES").is_some(), "the case of a name does not matter to the command that says it");
}

/// A name is told by `fold::lower`, the one fold of every place that looks for a person's words: a capital that is made small as a letter and a mark (`İ`) is the letter, so `İstanbul` and `istanbul`
/// are one name to the twice-check of the file and to the command that says the name alike.
#[test]
fn a_name_is_the_same_name_in_either_spelling_of_a_letter_for_the_twice_check_and_the_command_alike() {
    let keys = file("[[key_mode]]\nname = \"İstanbul\"\n[[key_mode]]\nname = \"istanbul\"\n");
    assert_eq!(keys.modes.problems, ["key_mode \"istanbul\" is defined twice: the second is left out"]);
    assert_eq!(keys.modes.modes.len(), 1, "{:?}", keys.modes.modes);
    assert_eq!(keys.modes.named("ISTANBUL").map(|mode| mode.name.as_str()), Some("İstanbul"));
}

#[test]
fn no_table_is_no_modes_and_ships_none() {
    assert_eq!(file("").modes, KeyModes::default());
    assert!(Modes::of(&KeysConfig::default()).is_empty());
    assert!(modes::problems(&KeysConfig::default()).is_empty());
    assert!(edit::problems(&KeysConfig::default()).is_empty());
    assert!(ROWS.iter().all(|row| !row.id.starts_with(modes::ENTER_PREFIX) && row.id != modes::LEAVE), "no mode, and no way to enter or leave one, is a row of the table");
}

#[test]
fn what_cannot_be_read_is_left_out_and_said_in_words() {
    for (text, line) in [
        ("key_mode = 3\n", "key_mode is not a list of tables ([[key_mode]]): it is left out"),
        ("key_mode = [3]\n", "key_mode 1 is not a table: it is left out"),
        ("[[key_mode]]\nkeys = { h = \"next-tab\" }\n", "key_mode 1 has no name: it is left out"),
        ("[[key_mode]]\nname = \"\"\n", "key_mode 1 has an empty name: it is left out"),
        ("[[key_mode]]\nname = 3\n", "key_mode 1: name is not text: it is left out"),
        ("[[key_mode]]\nname = \"two words\"\n", "key_mode \"two words\": a name is letters, digits, - and _ (24 at most), so that key-mode:NAME can say it: it is left out"),
        ("[[key_mode]]\nname = \"a:b\"\n", "key_mode \"a:b\": a name is letters, digits, - and _ (24 at most), so that key-mode:NAME can say it: it is left out"),
        ("[[key_mode]]\nname = \"a\"\nuntil = 3\n", "key_mode \"a\": until is not escape or the id of a command: Escape ends it"),
        ("[[key_mode]]\nname = \"a\"\ntakes_input = \"yes\"\n", "key_mode \"a\": takes_input is not true or false: false is used"),
        ("[[key_mode]]\nname = \"a\"\nkeys = 3\n", "key_mode \"a\": keys is not a table of key = command: the mode has no keys"),
        ("[[key_mode]]\nname = \"a\"\n[key_mode.keys]\nh = 3\n", "key_mode \"a\": h is not the id of a command: it is left out"),
        ("[[key_mode]]\nname = \"a\"\nspeed = 3\n", "key_mode \"a\": speed is not a setting of a key mode (name, keys, until, takes_input): ignored, and left in the file"),
        ("[[key_mode]]\nname = \"a\"\n[[key_mode]]\nname = \"A\"\n", "key_mode \"A\" is defined twice: the second is left out"),
    ] {
        let read = file(text).modes;
        assert!(read.problems.contains(&line.to_string()), "{text:?} -> {:?}", read.problems);
    }
}

#[test]
fn a_table_that_is_wrong_does_not_take_the_others_with_it() {
    let keys = file(&format!("[[key_mode]]\nkeys = {{}}\n{PANES}\n[[key_mode]]\nname = \"bad name\"\n"));
    assert_eq!(keys.modes.modes.len(), 1);
    assert_eq!(keys.modes.modes[0].name, "panes");
    assert_eq!(keys.modes.problems.len(), 2, "{:?}", keys.modes.problems);
}

#[test]
fn the_most_of_modes_and_of_keys_is_held_to() {
    use crate::config::key_modes::{MOST_KEYS, MOST_MODES};
    let many: String = (0..MOST_MODES + 2).map(|at| format!("[[key_mode]]\nname = \"m{at}\"\n")).collect();
    let read = file(&many).modes;
    assert_eq!(read.modes.len(), MOST_MODES);
    assert!(read.problems.iter().any(|line| line.contains("more than 16 modes")), "{:?}", read.problems);
    let keys: String = (0..MOST_KEYS + 3).map(|at| format!("k{at} = \"next-tab\"\n")).collect();
    let read = file(&format!("[[key_mode]]\nname = \"a\"\n[key_mode.keys]\n{keys}")).modes;
    assert_eq!(read.modes[0].keys.len(), MOST_KEYS);
    assert!(read.problems.iter().any(|line| line.contains("more than 64 keys")), "{:?}", read.problems);
}

#[test]
fn the_config_hands_the_modes_to_the_keys_whole() {
    let config = crate::config::Config::parse(PANES).expect("a config");
    assert_eq!(config.keys.modes.modes.len(), 1);
    assert_eq!(config.keys.modes.modes[0].name, "panes");
    let none = crate::config::Config::parse("").expect("a config");
    assert_eq!(none.keys.modes, KeyModes::default());
}

// ---- what a mode's keys are, in words -----------------------------------------------------------------------------------------------

#[test]
fn the_modes_of_a_file_are_read_as_chords_and_commands() {
    let keys = file(PANES);
    let modes = Modes::of(&keys);
    let panes = modes.named("panes").expect("panes");
    assert_eq!(panes.keys.len(), 3);
    let mut lines = panes.lines();
    lines.sort();
    assert_eq!(lines, ["H Focus pane left", "L Focus pane right", "Q Leave key mode"]);
    let does_of = |word: &str| panes.keys.iter().find(|(held, _)| *held == chord(word)).map(|(_, does)| does.clone());
    assert_eq!(does_of("h"), Some(Does::Row(row_of("focus-pane-left").unwrap())));
    assert_eq!(does_of("q"), Some(Does::Leave));
    assert_eq!(panes.until, Ending::Escape);
    assert!(modes::problems(&keys).is_empty(), "{:?}", modes::problems(&keys));
}

#[test]
fn a_key_of_a_mode_that_is_not_one_is_left_out_and_said_in_words() {
    for (key, command, line) in [
        ("hh", "next-tab", "key_mode \"m\": hh is not a key (they are written like h or cmd-j): it is left out"),
        ("ctrl-a>b", "next-tab", "key_mode \"m\": ctrl-a>b is not a single chord: a key of a mode is one chord, like cmd-j: it is left out"),
        ("prefix c", "next-tab", "key_mode \"m\": prefix c is not a single chord: a key of a mode is one chord, like cmd-j: it is left out"),
        ("double-cmd", "next-tab", "key_mode \"m\": double-cmd is not a single chord: a key of a mode is one chord, like cmd-j: it is left out"),
        ("h", "nexttab", "key_mode \"m\": h runs nexttab, which is not a command (did you mean next-tab?): it is left out"),
        ("h", "nothing-like-it-at-all", "key_mode \"m\": h runs nothing-like-it-at-all, which is not a command: it is left out"),
        ("h", "key-mode:gone", "key_mode \"m\": h runs key-mode:gone, which is not a command: it is left out"),
    ] {
        let keys = file(&format!("[[key_mode]]\nname = \"m\"\n[key_mode.keys]\n\"{key}\" = \"{command}\"\n"));
        assert!(Modes::of(&keys).named("m").unwrap().keys.is_empty(), "{key} = {command}: it is left out");
        assert_eq!(modes::problems(&keys), [line], "{key} = {command}");
    }
}

#[test]
fn two_keys_of_a_mode_that_are_the_same_key_keep_the_first() {
    // Shift and 5 is the key that makes `%`: the table is read in the order of its names, so which of the two is first is read off what is kept.
    let keys = file("[[key_mode]]\nname = \"m\"\n[key_mode.keys]\n\"shift-5\" = \"next-tab\"\n\"%\" = \"previous-tab\"\n");
    let modes = Modes::of(&keys);
    let mode = modes.named("m").unwrap();
    assert_eq!(mode.keys.len(), 1);
    let (first, second) = if mode.keys[0].1 == Does::Row(row_of("next-tab").unwrap()) { ("shift-5", "%") } else { ("%", "shift-5") };
    assert_eq!(modes::problems(&keys), [format!("key_mode \"m\": {first} and {second} are the same key: the first is kept")]);
}

#[test]
fn until_is_escape_or_a_command_that_a_key_of_the_mode_does() {
    let ended = |until: &str| {
        let keys = file(&format!("[[key_mode]]\nname = \"m\"\nuntil = \"{until}\"\n[key_mode.keys]\nn = \"new-tab\"\nl = \"key-mode-leave\"\n"));
        (Modes::of(&keys).named("m").unwrap().until.clone(), modes::problems(&keys))
    };
    assert_eq!(ended("escape"), (Ending::Escape, vec![]));
    assert_eq!(ended("Escape"), (Ending::Escape, vec![]));
    assert_eq!(ended("new-tab"), (Ending::After(Does::Row(row_of("new-tab").unwrap())), vec![]));
    assert_eq!(ended("key-mode-leave"), (Ending::After(Does::Leave), vec![]));
    assert_eq!(ended("close-tab"), (Ending::Escape, vec!["key_mode \"m\": until is close-tab and no key of the mode does that: Escape ends it".to_string()]));
    assert_eq!(ended("nonsense"), (Ending::Escape, vec!["key_mode \"m\": until is nonsense, which is not a command: Escape ends it".to_string()]));
}

// ---- the active set, step by step ---------------------------------------------------------------------------------------------------

/// What `hear` says to the press of `word`, as one word, for a table of steps.
fn heard(mode: &modes::Mode, word: &str, place: Place) -> String {
    match mode.hear(&chord(word), place, None) {
        Heard::Pass => "pass".to_string(),
        Heard::Leave => "leave".to_string(),
        Heard::Do(does) => format!("do {}", modes::words_of(&does)),
    }
}

#[test]
fn a_mode_hears_its_keys_in_the_panes_and_passes_the_rest() {
    let modes = Modes::of(&file(PANES));
    let panes = modes.named("panes").unwrap();
    assert_eq!(heard(panes, "h", Place::Free), "do Focus pane left");
    assert_eq!(heard(panes, "l", Place::Free), "do Focus pane right");
    assert_eq!(heard(panes, "q", Place::Free), "do Leave key mode");
    assert_eq!(heard(panes, "x", Place::Free), "pass", "a key the mode has not is nobody's: it goes on");
    assert_eq!(heard(panes, "cmd-h", Place::Free), "pass", "the same letter with Command is another chord");
    assert_eq!(heard(panes, "escape", Place::Free), "leave");
    assert!(Chord::parse("shift").is_none(), "a modifier alone is no chord, so there is never one for a mode to hear");
}

#[test]
fn a_mode_never_hears_a_field_and_hears_an_agents_input_only_when_it_says_so() {
    let keys = file(&format!("{PANES}\n[[key_mode]]\nname = \"loud\"\ntakes_input = true\n[key_mode.keys]\nh = \"focus-pane-left\"\n"));
    let modes = Modes::of(&keys);
    let (panes, loud) = (modes.named("panes").unwrap(), modes.named("loud").unwrap());
    assert_eq!(heard(panes, "h", Place::AgentInput), "pass", "the agent keeps its key");
    assert_eq!(heard(panes, "escape", Place::AgentInput), "pass", "and its Escape: the chip is the way out there");
    assert_eq!(heard(loud, "h", Place::AgentInput), "do Focus pane left");
    for mode in [panes, loud] {
        assert_eq!(heard(mode, "h", Place::Text), "pass", "a field or a sheet is never the mode's");
        assert_eq!(heard(mode, "escape", Place::Text), "pass");
    }
}

#[test]
fn escape_is_a_modes_own_when_it_has_a_key_on_it_and_leaves_nothing_when_the_mode_ends_another_way() {
    let own = file("[[key_mode]]\nname = \"m\"\n[key_mode.keys]\nescape = \"next-tab\"\n");
    assert_eq!(heard(Modes::of(&own).named("m").unwrap(), "escape", Place::Free), "do Next tab");
    let until = file("[[key_mode]]\nname = \"m\"\nuntil = \"next-tab\"\n[key_mode.keys]\nn = \"next-tab\"\n");
    assert_eq!(heard(Modes::of(&until).named("m").unwrap(), "escape", Place::Free), "pass", "a mode that ends by a command is not ended by Escape");
}

#[test]
fn the_places_are_told_from_the_contexts_of_the_element_that_has_the_keyboard() {
    let place = |contexts: &[&str]| modes::place(|name| contexts.contains(&name));
    assert_eq!(place(&["Workspace"]), Place::Free);
    assert_eq!(place(&["Workspace", "Terminal"]), Place::Free, "a shell at its prompt is not an agent's input");
    assert_eq!(place(&["Workspace", "Terminal", "Raw"]), Place::AgentInput);
    assert_eq!(place(&["Workspace", "Chat", "Composer"]), Place::AgentInput);
    assert_eq!(place(&["Workspace", "Chat", "Composer", "Input"]), Place::AgentInput, "the field of a Thread is the agent's input, not any field");
    assert_eq!(place(&["Workspace", "Chat"]), Place::Free);
    assert_eq!(place(&["Workspace", "Input"]), Place::Text, "any other field of the window is text");
    for &text in modes::TEXT_PLACES {
        assert_eq!(place(&["Workspace", text]), Place::Text, "{text}");
        assert_eq!(place(&["Workspace", "Terminal", "Raw", text]), Place::Text, "{text}: a sheet over an agent is a sheet");
    }
}

#[test]
fn a_character_typed_into_a_field_is_the_fields_and_no_other_key_is() {
    let typed = |word: &str, contexts: &[&str]| modes::types_into_text(&chord(word), |name| contexts.contains(&name));
    let fields: [&[&str]; 4] =
        [&["Workspace", "Palette", "Input"], &["Workspace", "Field"], &["Workspace", "Input"], &["Workspace", "Chat", "Composer", "Input"]];
    for contexts in fields {
        for word in ["g", "shift-g", "7", "space"] {
            assert!(typed(word, contexts), "{word} in {contexts:?}");
        }
        for word in ["ctrl-g", "alt-g", "cmd-g", "ctrl-shift-g", "enter", "tab", "escape", "backspace", "left", "f5"] {
            assert!(!typed(word, contexts), "{word} in {contexts:?} is a key and types nothing");
        }
    }
    // Where nothing is typed to by the window: the panes, a program's own screen, the bare window.
    for contexts in [&["Workspace"][..], &["Workspace", "Terminal"], &["Workspace", "Terminal", "Raw"], &["Workspace", "Chat"]] {
        assert!(!typed("g", contexts), "g in {contexts:?}");
    }
}

fn step(switch: &mut Switch, modes: &Modes, word: &str) -> Pressed {
    switch.press(modes, &chord(word), Place::Free, None)
}

#[test]
fn the_active_set_at_each_step_and_leaving_it() {
    let keys = file(&format!("{PANES}\n[[key_mode]]\nname = \"tabs\"\n[key_mode.keys]\nh = \"previous-tab\"\nl = \"next-tab\"\nm = \"key-mode:panes\"\n\n[keys]\n\"key-mode:panes\" = \"ctrl-g\"\n"));
    let modes = Modes::of(&keys);
    let mut switch = Switch::default();
    let left = Pressed::Run(row_of("focus-pane-left").unwrap());
    // None is on: every key goes on as it is.
    assert_eq!(switch.active(), None);
    assert_eq!(step(&mut switch, &modes, "h"), Pressed::Pass);
    assert_eq!(step(&mut switch, &modes, "escape"), Pressed::Pass);
    // Turned on: its keys run, others go on.
    assert!(switch.enter(&modes, "PANES"));
    assert_eq!(switch.active(), Some("panes"), "the file's spelling is kept");
    assert_eq!(step(&mut switch, &modes, "h"), left);
    assert_eq!(step(&mut switch, &modes, "z"), Pressed::Pass);
    assert_eq!(switch.active(), Some("panes"), "a key that is not the mode's does not end it");
    // Escape leaves, and takes the press.
    assert_eq!(step(&mut switch, &modes, "escape"), Pressed::Taken);
    assert_eq!(switch.active(), None);
    assert_eq!(step(&mut switch, &modes, "h"), Pressed::Pass, "what it did is undone: the key is the base table's again");
    // Its own leave key, and a mode that turns another on.
    assert!(switch.enter(&modes, "panes"));
    assert_eq!(step(&mut switch, &modes, "q"), Pressed::Taken);
    assert_eq!(switch.active(), None);
    assert!(switch.enter(&modes, "tabs"));
    assert_eq!(step(&mut switch, &modes, "h"), Pressed::Run(row_of("previous-tab").unwrap()));
    assert_eq!(step(&mut switch, &modes, "m"), Pressed::Taken);
    assert_eq!(switch.active(), Some("panes"), "the mode that was turned on takes the place of the one that was on");
    assert_eq!(step(&mut switch, &modes, "h"), left);
    // A name that is no mode turns nothing on, and a mode that the file no longer has is off.
    assert!(!switch.enter(&modes, "gone"));
    assert_eq!(switch.active(), Some("panes"));
    assert_eq!(step(&mut switch, &Modes::default(), "h"), Pressed::Pass);
    assert_eq!(switch.active(), None);
    assert!(!switch.leave());
}

#[test]
fn a_mode_that_ends_after_a_command_ends_when_a_key_of_it_has_run_it() {
    let keys = file("[[key_mode]]\nname = \"once\"\nuntil = \"new-tab\"\n[key_mode.keys]\nn = \"new-tab\"\nh = \"focus-pane-left\"\n");
    let modes = Modes::of(&keys);
    let mut switch = Switch::default();
    assert!(switch.enter(&modes, "once"));
    assert_eq!(step(&mut switch, &modes, "h"), Pressed::Run(row_of("focus-pane-left").unwrap()));
    assert_eq!(switch.active(), Some("once"));
    assert_eq!(step(&mut switch, &modes, "n"), Pressed::Run(row_of("new-tab").unwrap()));
    assert_eq!(switch.active(), None, "the command ran and the mode is over");
}

#[gpui_kit::test]
fn leaving_a_mode_restores_the_base_table_exactly(cx: &mut gpui_kit::TestAppContext) {
    let keys = file(&format!("{PANES}\n[keys]\n\"key-mode:panes\" = [\"ctrl-g\", \"cmd-alt-g\"]\nnew-tab = [\"cmd-t\", \"ctrl-a>c\"]\n"));
    let base = (Armed::of(&keys), count_of(cx, &keys), edit::problems(&keys));
    let modes = Modes::of(&keys);
    let mut switch = Switch::default();
    for word in ["h", "escape", "q", "x"] {
        assert!(switch.enter(&modes, "panes"));
        step(&mut switch, &modes, word);
        // Whatever the mode did, the keymap's own tables are the ones that were made from the file: a mode adds nothing to them.
        assert_eq!((Armed::of(&keys), count_of(cx, &keys), edit::problems(&keys)), base, "after {word}");
        switch.leave();
    }
    assert_eq!(switch.active(), None);
}

// ---- the keys that turn a mode on and off -------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn an_entry_of_keys_turns_a_mode_on_by_the_chords_it_names(cx: &mut gpui_kit::TestAppContext) {
    // Mended to the new fact (b3565): Control-G is Go to line's key in the viewer of a file, where a mode's entry on it is told as a clash, so the entry takes Control-O.
    let keys = file(&format!("{PANES}\n[keys]\n\"key-mode:panes\" = [\"ctrl-o\", \"cmd-alt-g\"]\n"));
    assert_eq!(modes::problems(&keys), Vec::<String>::new());
    assert_eq!(
        modes::entries(&keys).map(|(id, entry, words)| (id, entry, words.len())).collect::<Vec<_>>(),
        [("key-mode:panes", Entry::Enter("panes".to_string()), 2)]
    );
    let all = count_of(cx, &keys);
    let plain = count_of(cx, &file(PANES));
    assert_eq!(all, plain + 2, "a binding for each chord, and nothing else");
    assert!(edit::problems(&keys).is_empty(), "{:?}", edit::problems(&keys));
}

#[gpui_kit::test]
fn the_entry_that_leaves_is_no_row_of_the_table_and_binds_the_chords_it_names(cx: &mut gpui_kit::TestAppContext) {
    assert!(row_of(modes::LEAVE).is_none(), "it names no command of the window, as send-KEY does not");
    let keys = file(&format!("{PANES}\n[keys]\nkey-mode-leave = [\"ctrl-h\", \"ctrl-j\"]\n"));
    assert_eq!(modes::entries(&keys).map(|(id, entry, _)| (id, entry)).collect::<Vec<_>>(), [("key-mode-leave", Entry::Leave)]);
    assert_eq!(count_of(cx, &keys), count_of(cx, &file(PANES)) + 2);
    assert!(edit::problems(&keys).is_empty(), "{:?}", edit::problems(&keys));
}

#[gpui_kit::test]
fn an_entry_for_a_mode_that_is_not_there_or_with_a_key_that_is_not_one_is_said_in_words(cx: &mut gpui_kit::TestAppContext) {
    let keys = file(&format!("{PANES}\n[keys]\n\"key-mode:gone\" = \"ctrl-g\"\n\"key-mode:panes\" = [\"ctrl-a>b\", \"nonsense key\", \"ctrl-h\"]\n"));
    let lines = modes::problems(&keys);
    assert!(lines.contains(&"keys.key-mode:gone: there is no key mode called gone: it is left out".to_string()), "{lines:?}");
    assert!(
        lines.contains(&"keys.key-mode:panes: \"ctrl-a>b\" is not a single chord: an entry for a key mode takes one chord at a time, like ctrl-g: it is left out".to_string()),
        "{lines:?}"
    );
    assert!(lines.contains(&"keys.key-mode:panes: \"nonsense key\" is not a key (they are written like ctrl-g): it is left out".to_string()), "{lines:?}");
    // The page's own list of what is wrong carries them too, and does not call the entry "not a command".
    let page = edit::problems(&keys);
    assert!(lines.iter().all(|line| page.contains(line)), "{page:?}");
    assert!(page.iter().all(|line| !line.contains("is not a command")), "{page:?}");
    assert_eq!(count_of(cx, &keys), count_of(cx, &file(PANES)) + 1, "only the one chord that is a key of the mode that is there");
}

#[test]
fn a_key_that_turns_a_mode_on_and_a_command_that_has_it_are_told_to_the_person() {
    let keys = file(&format!("{PANES}\n[keys]\n\"key-mode:panes\" = \"cmd-t\"\n"));
    let lines = modes::problems(&keys);
    assert_eq!(lines, ["keys.key-mode:panes and New tab both have \u{2318}T: only one of them runs"], "{lines:?}");
}
