//! The keys of the window on Windows (`windows.rs`): that every command of the table has its Windows key or says why it has none, that the keys are ones
//! that Windows can give a program and a hand can press, and that no two commands that can have the keyboard together share one. `windows_audit.txt` is
//! the list, one line for each command of the table, and the first test is the one that reads it. These run on every system: the table is data.

// What only the three tests of a window use (`offscreen`: the test context of the window library is there only in that build, b2247) is named only in that build.
#[cfg(feature = "offscreen")]
use super::bindings::{assemble, bindings};
use super::chord::Chord;
use super::edit::{overlap, take_turns};
use super::table::{Bind, ROWS};
#[cfg(feature = "offscreen")]
use super::table::Row;
use super::windows::{ENTRIES, Plan, arrives_as, as_a_pc, home_chords, other_than_secondary_as, plan_of, secondary_alone_as, secondary_as, windows_keys};
#[cfg(feature = "offscreen")]
use super::windows::chords_in;
#[cfg(feature = "offscreen")]
use crate::config::KeysConfig;
#[cfg(feature = "offscreen")]
use gpui_kit::KeyBinding;
use gpui_kit::Modifiers;
use std::collections::HashSet;

/// The places of a command as one cell of the audit: each context with the chords it has there (`any` where it works wherever the keyboard is).
fn places(binds: &[Bind]) -> String {
    binds
        .iter()
        .map(|bind| format!("{}: {}", if bind.context.is_empty() { "any" } else { bind.context }, bind.chords.join(" ")))
        .collect::<Vec<_>>()
        .join("; ")
}

/// What `windows_audit.txt` says: one line for each command of the table, in its order, with the Mac's chords and then the Windows chords or the reason
/// that there are none.
pub(super) fn audit() -> String {
    let mut out = String::from("# command | the Mac's chords | the Windows chords, or why it has none (`windows.rs`, read by `windows_tests`)\n");
    for row in ROWS {
        let windows = match plan_of(row.id) {
            Some(Plan::Keys(binds)) => places(binds),
            Some(Plan::NoKey(why)) => format!("no key: {why}"),
            None => "NOT DECIDED".to_string(),
        };
        out.push_str(&format!("{} | {} | {windows}\n", row.id, places(row.binds)));
    }
    out
}

/// The chords of every command that has any on Windows: the command's id, the context, the chord as the table writes it.
fn every_chord() -> Vec<(&'static str, &'static str, &'static str)> {
    let mut all = Vec::new();
    for entry in ENTRIES {
        if let Plan::Keys(binds) = &entry.plan {
            for bind in *binds {
                for chord in bind.chords {
                    all.push((entry.id, bind.context, *chord));
                }
            }
        }
    }
    all
}

/// The bindings as `chord TAB action TAB context` lines.
#[cfg(feature = "offscreen")]
fn lines(all: &[KeyBinding]) -> Vec<String> {
    all.iter()
        .map(|binding| {
            let chord = binding.keystrokes().iter().map(|stroke| stroke.inner().unparse(crate::testkit::keys::MAC)).collect::<Vec<_>>().join(" ");
            let context = binding.predicate().map(|predicate| predicate.to_string()).unwrap_or_default();
            format!("{chord}\t{}\t{context}", binding.action().name())
        })
        .collect()
}

#[cfg(feature = "offscreen")]
fn given(rows: &[(&str, &[&str])]) -> KeysConfig {
    KeysConfig { rows: rows.iter().map(|(id, chords)| (id.to_string(), chords.iter().map(|chord| chord.to_string()).collect())).collect(), ..KeysConfig::default() }
}

#[test]
fn every_command_of_the_table_has_its_windows_key_or_its_reason_and_the_audit_lists_them() {
    let undecided: Vec<&str> = ROWS.iter().map(|row| row.id).filter(|id| plan_of(id).is_none()).collect();
    assert!(undecided.is_empty(), "these commands of the table have neither a Windows key nor a reason in windows.rs: {undecided:?}");
    let known: HashSet<&str> = ROWS.iter().map(|row| row.id).collect();
    let mut seen = HashSet::new();
    for entry in ENTRIES {
        assert!(known.contains(entry.id), "{} is not a command of the table", entry.id);
        assert!(seen.insert(entry.id), "{} is decided twice", entry.id);
        if let Plan::NoKey(why) = &entry.plan {
            assert!(why.split_whitespace().count() >= 4 && !why.ends_with('.'), "{}: a reason is a sentence of words, with no full stop: {why:?}", entry.id);
        }
    }
    // The file may have been written with the line ends of the system that checked it out.
    let written = include_str!("windows_audit.txt").replace("\r\n", "\n");
    assert_eq!(audit(), written, "windows_audit.txt is the list of the commands with their Windows keys: when a key changed on purpose, the file changes with it");
}

#[test]
fn the_keys_are_ones_that_windows_can_give_a_program_and_that_a_hand_can_press() {
    // What the system takes before a program is asked.
    const SYSTEM: [&str; 7] = ["alt-f4", "alt-tab", "alt-shift-tab", "alt-space", "alt-escape", "ctrl-escape", "ctrl-shift-escape"];
    for (id, context, text) in every_chord() {
        let chord = Chord::parse(text).unwrap_or_else(|| panic!("{id}: {text} is not a chord"));
        assert_eq!(chord.unparse(), text, "{id}: windows.rs writes {text} as GPUI does not");
        assert!(!chord.mods.cmd, "{id}: {text} has the Windows key in it, which the system keeps for itself");
        assert!(!SYSTEM.contains(&text), "{id}: {text} is a key that the system takes");
        // Control with Alt and a character is what a keyboard with an AltGr key sends for the character on that key.
        assert!(!(chord.mods.ctrl && chord.mods.alt && chord.is_char_key()), "{id}: {text} is AltGr and a character on some keyboards");
        // A letter with Control alone, or with Alt alone, is what a shell or an editor in a pane is given: the commands carry Shift as well.
        let letter = chord.key.len() == 1 && chord.key.chars().all(|c| c.is_ascii_lowercase());
        assert!(!(letter && (chord.mods.ctrl || chord.mods.alt) && !chord.mods.shift), "{id} in {context:?}: {text} is a key that a program in a pane uses");
    }
}

#[test]
fn no_two_commands_share_a_chord_where_both_can_have_the_keyboard() {
    let all = every_chord();
    for (at, (first, first_context, first_chord)) in all.iter().enumerate() {
        for (second, second_context, second_chord) in &all[at + 1..] {
            // Mended to the NEW fact: a pane where a shell waits is inside the window now (`edit::overlap`), and Find next and Go to recent folder, which share the one chord on purpose, take turns on it.
            if first != second && first_chord == second_chord && !take_turns(first, second) {
                assert!(
                    !overlap(first_context, second_context),
                    "{first_chord} is both {first} (in {first_context:?}) and {second} (in {second_context:?}), and one press would reach both places"
                );
            }
        }
    }
}

/// Whether `chord` is Alt and one letter, nothing else held: the key that a shell or an editor in a pane is given on a PC, so that no command of the table has it there.
#[cfg(feature = "offscreen")]
fn alt_with_a_letter_alone(chord: &str) -> bool {
    Chord::parse(chord).is_some_and(|chord| chord.mods.alt && !chord.mods.ctrl && !chord.mods.shift && !chord.mods.cmd && chord.key.len() == 1 && chord.key.chars().all(|c| c.is_ascii_lowercase()))
}

#[cfg(feature = "offscreen")]
#[gpui_kit::test]
fn windows_has_a_key_in_each_context_where_the_mac_has_one_and_none_where_it_has_said_why(cx: &mut gpui_kit::TestAppContext) {
    for row in ROWS {
        match plan_of(row.id).expect("every command is decided") {
            Plan::Keys(binds) => {
                let theirs: Vec<&str> = binds.iter().map(|bind| bind.context).collect();
                let mine: Vec<&str> = row.contexts().collect();
                assert_eq!(theirs, mine, "{}: Windows has its keys in the Mac's contexts, in the Mac's order", row.id);
                assert!(binds.iter().all(|bind| !bind.chords.is_empty()), "{} has a context with no chord", row.id);
                assert!(row.hint < binds[0].chords.len(), "{}: the hint is the chord that is not there", row.id);
            }
            // Mended to the NEW fact of the three Option keys of a Thread (`thread-next-model`, `thread-next-thinking`, `thread-switch-fast`): a Mac key that is Alt with one letter has no Command in it and
            // yet no key here, for a program in a pane is given that key on a PC (the test of the keys that a hand can press refuses it).
            Plan::NoKey(_) => assert!(
                row.default_chords().iter().all(|chord| chord.contains("cmd") || alt_with_a_letter_alone(chord)),
                "{}: has no key, though its Mac key has no Command in it and is no Alt with a letter alone",
                row.id
            ),
        }
    }
    let default = KeysConfig::default();
    let on_windows = cx.update(|cx| assemble(&default, chords_in, cx));
    let on_mac = cx.update(|cx| bindings(&default, cx));
    let kept = |binding: &&KeyBinding| ROWS.iter().filter(|row| matches!(plan_of(row.id), Some(Plan::NoKey(_)))).all(|row| binding.action().name() != name_of(row));
    let pairs = |all: &[KeyBinding]| -> Vec<(String, String)> {
        let mut pairs: Vec<(String, String)> = all
            .iter()
            .filter(|binding| kept(binding))
            .map(|binding| (binding.action().name().to_string(), binding.predicate().map(|predicate| predicate.to_string()).unwrap_or_default()))
            .collect();
        pairs.sort();
        pairs.dedup();
        pairs
    };
    assert_eq!(pairs(&on_windows), pairs(&on_mac), "Windows binds the same commands in the same contexts as the Mac does, the ones with no key apart");
    let written = lines(&on_windows);
    assert!(written.contains(&"ctrl-shift-t\tcursio::NewTab\tWorkspace".to_string()), "{written:#?}");
    assert!(!written.iter().any(|line| line.split('\t').next().is_some_and(|chord| chord.split('-').any(|word| word == "cmd"))), "no chord of the keymap has the Windows key");
}

/// The name that GPUI gives the action of a command: what `(row.make)()` is.
#[cfg(feature = "offscreen")]
fn name_of(row: &Row) -> &'static str {
    (row.make)().name()
}

#[cfg(feature = "offscreen")]
#[gpui_kit::test]
fn a_chord_that_the_file_gives_is_bound_as_on_the_mac_and_the_commands_it_leaves_have_their_windows_keys(cx: &mut gpui_kit::TestAppContext) {
    let own = cx.update(|cx| lines(&assemble(&given(&[("split-right", &["ctrl-alt-j"])]), chords_in, cx)));
    assert!(own.contains(&"ctrl-alt-j\tcursio::SplitRight\tWorkspace".to_string()), "the file's chord works");
    assert!(!own.iter().any(|line| line.contains("cursio::SplitRight") && !line.starts_with("ctrl-alt-j")), "and it is the only one for the command");
    assert!(own.contains(&"alt-shift-d\tcursio::SplitDown\tWorkspace".to_string()), "the commands that the file does not name keep their Windows keys");
    // With the palette open the new chord does nothing, as the old one did.
    assert!(own.contains(&"ctrl-alt-j\tzed::NoAction\tPalette".to_string()));
}

/// Control-C and Control-V in a pane, for each state of the two things that tell (something selected or not, a program on the alt screen or not).
/// The view asks `press` and does what it says, so this table is the whole of the decision.
#[test]
fn control_c_copies_only_what_is_selected_and_control_v_pastes_unless_a_program_has_the_screen() {
    use super::windows::{Control, PaneDo::{Copy, Paste, Send}, press};
    // The key, whether something is selected, whether a program has the screen to itself, and what comes of the press.
    let table = [
        (Control::C, false, false, Send),
        (Control::C, false, true, Send),
        (Control::C, true, false, Copy),
        (Control::C, true, true, Copy),
        (Control::V, false, false, Paste),
        (Control::V, true, false, Paste),
        (Control::V, false, true, Send),
        (Control::V, true, true, Send),
    ];
    for (control, selection, alt_screen, want) in table {
        assert_eq!(press(control, selection, alt_screen), want, "{control:?}, selection {selection}, alt screen {alt_screen}");
    }
    // The two chords that always copy and always paste are commands of the table, in the pane's context, and not a decision of the key's.
    let chords = every_chord();
    assert!(chords.contains(&("copy", "Terminal", "ctrl-shift-c")) && chords.contains(&("paste", "Terminal", "ctrl-shift-v")));
    assert!(!chords.iter().any(|(_, _, chord)| matches!(*chord, "ctrl-c" | "ctrl-v")), "a command must not take the two keys that the pane decides");
}

fn held(control: bool, alt: bool, shift: bool, platform: bool) -> Modifiers {
    Modifiers { control, alt, shift, platform, function: false }
}

/// The secondary key (`windows::secondary`) is the one that the handlers that are given a key by hand read, and the only place that says which of the four it is.
#[test]
fn the_secondary_key_is_control_on_a_pc_and_command_on_a_mac_and_the_other_systems_is_the_one_that_is_passed_on() {
    let (control, command) = (held(true, false, false, false), held(false, false, false, true));
    assert!(secondary_as(true, &control) && !secondary_as(true, &command));
    assert!(secondary_as(false, &command) && !secondary_as(false, &control));
    assert!(!secondary_as(true, &Modifiers::none()) && !secondary_as(false, &Modifiers::none()));
    // The other system's is the shell's Control on a Mac, and the system's own Windows key on a PC.
    assert!(other_than_secondary_as(false, &control) && other_than_secondary_as(true, &command));
    assert!(!other_than_secondary_as(false, &command) && !other_than_secondary_as(true, &control));
}

#[test]
fn the_secondary_key_alone_is_the_one_chord_with_nothing_else_held() {
    for pc in [false, true] {
        let (mine, other) = if pc { (held(true, false, false, false), held(false, false, false, true)) } else { (held(false, false, false, true), held(true, false, false, false)) };
        assert!(secondary_alone_as(pc, &mine), "pc {pc}: the secondary key alone");
        assert!(!secondary_alone_as(pc, &other), "pc {pc}: the other system's key is not it");
        assert!(!secondary_alone_as(pc, &Modifiers { shift: true, ..mine }), "pc {pc}: with Shift it is another chord");
        assert!(!secondary_alone_as(pc, &Modifiers { alt: true, ..mine }), "pc {pc}: with Alt it is another chord");
        assert!(!secondary_alone_as(pc, &Modifiers { control: true, platform: true, ..mine }), "pc {pc}: both of them is another chord");
    }
}

#[test]
fn the_window_of_a_test_is_a_macs_unless_the_body_says_it_is_a_pcs_and_it_is_one_again_when_the_body_ends_or_fails() {
    assert!(!windows_keys(), "a test is a Mac's window on every system");
    as_a_pc(|| assert!(windows_keys()));
    assert!(!windows_keys());
    let failed = std::panic::catch_unwind(|| as_a_pc(|| panic!("a body that fails")));
    assert!(failed.is_err());
    assert!(!windows_keys(), "a body that failed does not leave the thread a PC's");
    as_a_pc(|| {
        as_a_pc(|| ());
        assert!(windows_keys(), "the body inside ends and the outer one is still a PC's");
    });
    assert!(!windows_keys());
}

/// Everything that the window binds on Windows from the table: not one chord of it names the Windows key (`cmd`), which the system keeps for itself.
#[cfg(feature = "offscreen")]
#[gpui_kit::test]
fn no_binding_that_the_table_gives_a_pc_names_the_windows_key(cx: &mut gpui_kit::TestAppContext) {
    let bound = cx.update(|cx| assemble(&KeysConfig::default(), chords_in, cx));
    assert!(bound.len() > 100, "the window's keys are bound: {}", bound.len());
    let named: Vec<String> = bound
        .iter()
        .flat_map(|binding| {
            binding.keystrokes().iter().filter(|stroke| stroke.modifiers().platform).map(move |stroke| format!("{} -> {}", stroke.inner().unparse(crate::testkit::keys::MAC), binding.action().name()))
        })
        .collect();
    assert!(named.is_empty(), "these bindings name the Windows key: {named:?}");
}

/// A sign that a handler reads by hand (`ctrl-.` returns the keyboard from the browser to the terminal) is the key of its place on a Russian keyboard too: the key that is the
/// full stop on a US keyboard types `ю` there and arrives as `ctrl-ю`, and the handler asks the layout where the sign is (`windows::arrives_as`).
#[test]
fn a_sign_that_a_handler_reads_by_hand_is_met_at_the_key_of_its_place_on_a_russian_keyboard_first_and_on_the_others() {
    use super::win_layout_fixtures_tests::layouts;
    let control = held(true, false, false, false);
    let dot = Chord::parse("ctrl-.").expect("a chord");
    let all = layouts();
    let russian = &all.iter().find(|(who, _, _)| *who == "Russian").expect("the Russian layout").2;
    assert_eq!(russian.twins_of(&dot), vec![Chord::parse("ctrl-ю").expect("a chord")], "the key of the full stop of a US keyboard types ю on a Russian one");
    assert!(arrives_as(true, Some(russian), ".", "ю", &control), "Ctrl and that key is Ctrl and the full stop on a Russian keyboard");
    assert!(arrives_as(true, Some(russian), ".", ".", &control), "and the key that types the full stop there is too");
    assert!(!arrives_as(true, Some(russian), ".", "б", &control), "the key of the comma is not it");
    assert!(!arrives_as(true, Some(russian), ".", "q", &control));
    // A Mac, and a window with no layout told, ask nothing of the layout.
    assert!(!arrives_as(false, Some(russian), ".", "ю", &held(false, false, false, true)));
    assert!(!arrives_as(true, None, ".", "ю", &control));
    // On every layout each key that stands for the sign in the keymap is one that the handler reads, and a key that the keymap does not bind beside it is not.
    for (who, _, layout) in &all {
        for twin in layout.twins_of(&dot) {
            assert!(arrives_as(true, Some(layout), ".", &twin.key, &control), "{who}: {} is bound beside ctrl-. and the handler reads it", twin.key);
        }
        assert!(arrives_as(true, Some(layout), ".", ".", &control), "{who}: the sign as written is always read");
        assert!(!arrives_as(true, Some(layout), ".", "\u{0}", &control), "{who}");
    }
}

/// The keys of the pane as Windows Terminal has them (k5 of `build205_win_native_keys`): Control-Shift-C and Control-Shift-V first, as before, and Control-Insert and Shift-Insert
/// beside them, in the pane and nowhere else; Control-Shift-T is New tab and no other command's, and New terminal is Alt-Shift-N (the Mac's Option-Command-T has no form with
/// Control and Alt, which is AltGr). Alt-Enter and F11 are no command's: a program in the pane hears them.
#[test]
fn the_pane_has_the_insert_pair_beside_the_shifted_letters_and_control_shift_t_is_new_tab_alone() {
    let chords = every_chord();
    let of = |id: &str, context: &str| -> Vec<&str> { chords.iter().filter(|(who, place, _)| *who == id && *place == context).map(|(_, _, chord)| *chord).collect() };
    assert_eq!(of("copy", "Terminal"), ["ctrl-shift-c", "ctrl-insert"]);
    assert_eq!(of("paste", "Terminal"), ["ctrl-shift-v", "shift-insert"]);
    assert_eq!(home_chords("copy"), ["ctrl-shift-c", "ctrl-insert"], "the hint of Copy is the first chord");
    assert_eq!(home_chords("paste"), ["ctrl-shift-v", "shift-insert"], "the hint of Paste is the first chord");
    for chord in ["ctrl-insert", "shift-insert"] {
        let owners: Vec<_> = chords.iter().filter(|(_, _, one)| *one == chord).collect();
        assert_eq!(owners.len(), 1, "{chord} is one command's: {owners:?}");
        assert_eq!(owners[0].1, "Terminal", "{chord} is the pane's alone");
    }
    // New tab has Control, Shift and T, and nothing else has them; New terminal has the letter of New thread's pair.
    let t: Vec<_> = chords.iter().filter(|(_, _, chord)| *chord == "ctrl-shift-t").collect();
    assert_eq!(t, [&("new-tab", "Workspace", "ctrl-shift-t")]);
    assert_eq!(of("new-terminal", "Workspace"), ["alt-shift-n"]);
    assert_eq!(of("reopen-closed-tab", "Workspace"), ["alt-shift-t"], "the Mac's Option-Shift-T has its twin on Alt and Shift as well");
    // No command has Alt and Enter or F11 (the keys that Windows Terminal makes the full screen of): the program hears both.
    assert!(!chords.iter().any(|(_, _, chord)| matches!(*chord, "alt-enter" | "f11")), "a program in a pane is given Alt-Enter and F11");
    // The Mac's rows are what they were.
    let mac = |id: &str| ROWS.iter().find(|row| row.id == id).expect("a row").default_chords();
    assert_eq!(mac("copy"), ["cmd-c"]);
    assert_eq!(mac("paste"), ["cmd-v"]);
    assert_eq!(mac("new-tab"), ["cmd-t"]);
}

/// What a click of the right button does in a pane: on a Mac the menu, as always; on a PC what Windows Terminal does (copy what is selected, paste when nothing is), and the menu
/// with Shift. A pane that a program has the mouse in is not asked: the click is the program's, unless Shift is held.
#[test]
fn a_right_click_is_the_menu_on_a_mac_and_copies_or_pastes_on_a_pc_and_the_menu_with_shift() {
    use super::windows::{RightClick::{Copy, Menu, Paste}, right_click, right_click_as};
    // Whether the window is a PC's, whether something is selected, whether Shift is held, and what comes of the click.
    let table = [
        (true, false, false, Paste),
        (true, true, false, Copy),
        (true, false, true, Menu),
        (true, true, true, Menu),
        (false, false, false, Menu),
        (false, true, false, Menu),
        (false, false, true, Menu),
        (false, true, true, Menu),
    ];
    for (pc, selection, shift, want) in table {
        assert_eq!(right_click_as(pc, selection, shift), want, "pc {pc}, selection {selection}, shift {shift}");
    }
    assert_eq!(right_click(false, false), Menu, "the window of a test is a Mac's");
    as_a_pc(|| {
        assert_eq!(right_click(false, false), Paste);
        assert_eq!(right_click(true, false), Copy);
        assert_eq!(right_click(true, true), Menu);
    });
}
