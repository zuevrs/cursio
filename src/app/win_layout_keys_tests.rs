//! The window's keys on Windows, on the layouts of Windows (k3 of `build205_win_native_keys`): the chords that `keymap/windows.rs` binds, with the twins of a layout
//! bound beside them (`layout_keys::install`), and what a press makes of them. A press is what the key of the layout arrives as (`Layout::delivered`, which is GPUI's rule
//! on Windows once the cells are the ones that system gives: `keymap/win_layout_fixtures_tests.rs`), sent through GPUI's own keymap and, in the last tests, through
//! the input path of a window.
//!
//! The claim is the one of `layout_keys_tests` for a Mac: on that keyboard there is a key to press for every command of the window. The Windows table has twelve chords
//! with Shift and a sign (`ctrl-shift-]` for the next pane, `ctrl-shift-/` for the page of keys, `alt-shift--` for the interface's zoom out), and on EVERY layout a press with Shift on a sign arrives as the sign,
//! so before the twins no key made any of them: that is pinned first. A Russian keyboard has more: `ctrl-,` for Settings is a press of the key that types `б`.

use super::layout_keys::install;
use super::layout_keys_tests::{commands, held, keystroke_of, runs, some_press_runs};
use super::*;
use crate::keymap::chord::{Chord, Mods};
use crate::keymap::layout::{Layout, POSITIONS};
use crate::keymap::win_layout_fixtures_tests::layouts;
use gpui_kit::{Action, Keystroke, Modifiers, TestAppContext};

fn layout(who: &str) -> Layout {
    layouts().into_iter().find(|(name, _, _)| *name == who).unwrap_or_else(|| panic!("no layout {who}")).2
}

/// The keymap of a fresh app with the component library's keys, and then the window's own as Windows binds them (the chords of `keymap/windows.rs`, and the keys of a text
/// field); how many are the library's.
fn bound(cx: &mut TestAppContext) -> usize {
    cx.update(|cx| {
        gpui_kit::init(cx);
        let library = cx.key_bindings().borrow().bindings().count();
        let mut bindings = crate::keymap::bindings::assemble(&crate::config::KeysConfig::default(), crate::keymap::windows::chords_in, cx);
        bindings.extend(field_keys_as(true));
        cx.bind_keys(bindings);
        library
    })
}

/// The chords of the Windows table with Shift and a sign: no press arrives as one of them, whatever the layout.
/// Mended to the new fact (b3537): `alt-shift-,` of Open diagnostics is the twelfth, and the checks below hold it to the rest.
// Mended to the new fact (b3579 on the stack): the page of keys (`Show keyboard shortcuts`) has the Mac's `ctrl-shift-/` there too, so the table has thirteen of these and not twelve.
const SHIFT_SIGNS: [&str; 13] = [
    "alt-shift-+", "alt-shift--", "alt-shift-,", "alt-shift-0", "alt-shift-=", "alt-shift-[", "alt-shift-]", "ctrl-shift-,", "ctrl-shift-.", "ctrl-shift-/", "ctrl-shift-[", "ctrl-shift-\\", "ctrl-shift-]",
];

#[gpui_kit::test]
fn without_the_twins_a_chord_with_shift_and_a_sign_has_no_key_on_any_layout(cx: &mut TestAppContext) {
    // What was true before k3, kept as a pin that the checks below can fail: GPUI spends Shift on a sign (`ctrl-}`), so `ctrl-shift-]` was matched by no press.
    let library = bound(cx);
    let mut expected: Vec<String> = SHIFT_SIGNS.iter().map(|chord| chord.to_string()).collect();
    expected.sort();
    for (who, _, layout) in layouts() {
        let mut lacking: Vec<String> = Vec::new();
        for (chord, action, context) in commands(cx, library) {
            if chord.is_char_key() && chord.mods.shift && !chord.key.chars().all(|c| c.is_ascii_alphabetic()) && !some_press_runs(cx, &layout, &chord, action.as_ref(), &context) {
                lacking.push(chord.unparse());
            }
        }
        lacking.sort();
        lacking.dedup();
        assert_eq!(lacking, expected, "{who}");
    }
}

/// The commands that have no key on a layout, as `every_command_has_a_key_on` words them. A twin never takes a chord that another binding of the context has, and
/// on a German keyboard the comma with Shift is a semicolon: the press that was to be `ctrl-shift-,` (Move tab left) is `ctrl-;`, which Ask on the side has. Move tab left is
/// still in the palette and in the menu, and a person can give it another key in the file. The list is exact: a row that is no longer true fails the test, as a new one does.
///
/// On a Dvorak keyboard the key of the slash arrives with Control and Shift as `ctrl-?`, which is also the twin by place of Previous pane (`ctrl-shift-[`: the key of the bracket
/// on a US keyboard is where that keyboard has the slash). The keymap gives a chord to the later of two bindings at one depth, and with nothing deeper than the window in the focus
/// (which is the stack that this test asks with) that is the twin of Previous pane. A binding with no context counts as the deepest, so with a pane in front the same key opens the
/// page of keys, and Previous pane keeps the key at its own bracket either way. Both bindings of the page, the chord and its twin, are named here.
fn stranded_on(who: &str) -> Vec<&'static str> {
    match who {
        "German" => vec![r#"ctrl-shift-, -> cursio::MoveTabLeft in "Workspace""#],
        "Dvorak" => vec![r#"ctrl-shift-/ -> cursio::ShowKeyboardShortcuts in """#, r#"ctrl-? -> cursio::ShowKeyboardShortcuts in """#],
        _ => Vec::new(),
    }
}

/// The check of one layout: with its twins bound, every command of the window has a press that runs it where it is bound.
fn every_command_has_a_key_on(who: &str, cx: &mut TestAppContext) {
    let library = bound(cx);
    let layout = layout(who);
    cx.update(|cx| install(cx, library, Some(&layout)));
    let mut stranded = Vec::new();
    for (chord, action, context) in commands(cx, library) {
        if !some_press_runs(cx, &layout, &chord, action.as_ref(), &context) {
            stranded.push(format!("{} -> {} in {context:?}", chord.unparse(), action.name()));
        }
    }
    assert_eq!(stranded, stranded_on(who), "{who}: no key runs these");
}

#[gpui_kit::test]
fn every_command_has_a_key_on_the_us_layout(cx: &mut TestAppContext) {
    every_command_has_a_key_on("US", cx);
}

#[gpui_kit::test]
fn every_command_has_a_key_on_the_russian_layout(cx: &mut TestAppContext) {
    every_command_has_a_key_on("Russian", cx);
}

#[gpui_kit::test]
fn every_command_has_a_key_on_the_ukrainian_layout(cx: &mut TestAppContext) {
    every_command_has_a_key_on("Ukrainian", cx);
}

#[gpui_kit::test]
fn every_command_has_a_key_on_the_german_layout(cx: &mut TestAppContext) {
    every_command_has_a_key_on("German", cx);
}

#[gpui_kit::test]
fn every_command_has_a_key_on_the_french_layout(cx: &mut TestAppContext) {
    every_command_has_a_key_on("French", cx);
}

#[gpui_kit::test]
fn every_command_has_a_key_on_the_greek_layout(cx: &mut TestAppContext) {
    every_command_has_a_key_on("Greek", cx);
}

#[gpui_kit::test]
fn every_command_has_a_key_on_the_hebrew_layout(cx: &mut TestAppContext) {
    every_command_has_a_key_on("Hebrew", cx);
}

#[gpui_kit::test]
fn every_command_has_a_key_on_the_polish_layout(cx: &mut TestAppContext) {
    every_command_has_a_key_on("Polish", cx);
}

#[gpui_kit::test]
fn every_command_has_a_key_on_the_dvorak_layout(cx: &mut TestAppContext) {
    every_command_has_a_key_on("Dvorak", cx);
}

/// The twins that a layout has for a chord of the window and the keymap does not bind, one row for each as `(layout, what the keymap does instead)`. A twin is a chord that a press arrives as, and it is
/// left out (`layout_keys::twins`, which says nothing of it) when the press would run another command of the context: the twin is a chord that another command has itself, or the twin of an earlier command
/// of the table took it first (the table is read in its order, and the first twin of each command is bound before the second of any). The command whose twin it was has its chord as it is written, and often
/// another key of the layout, but a key that a person looks for on the layout is not where the twin said, and nothing told them. The list is exact: a row that is no longer true fails the test, as a new one does,
/// so two commands that come to want one twin are told here and never left to the order of the table alone. A row says the chord, the command and the context it is bound in, then the twin that is left out
/// and the command that the keymap runs by that twin there. Every command of a row still has a key on its layout (`every_command_has_a_key_on`), but the German Move tab left, which has none (`stranded_on`).
const REFUSED: &[(&str, &str)] = &[
    // The comma is typed with Shift on the key of the US slash: the twin of Move tab right is Open settings' own chord.
    ("Russian", r#"ctrl-shift-. -> cursio::MoveTabRight in "Workspace": ctrl-, runs cursio::OpenSettings there"#),
    ("Ukrainian", r#"ctrl-shift-. -> cursio::MoveTabRight in "Workspace": ctrl-, runs cursio::OpenSettings there"#),
    // The semicolon is typed with Shift on the comma key (Ask on the side's chord), and the star with Shift on the plus key (the chord of Next computer).
    ("German", r#"ctrl-shift-, -> cursio::MoveTabLeft in "Workspace": ctrl-; runs cursio::AskOnTheSide there"#),
    ("German", r#"alt-shift-+ -> cursio::IncreaseUiScale in "Workspace": alt-* runs cursio::NextMachine there"#),
    // The semicolon is where the US comma is, and the minus is where the US 6 is (the digits are typed with Shift): the twins of Open settings and of Select tab 6 are chords of other commands.
    ("French", r#"ctrl-, -> cursio::OpenSettings in "Workspace": ctrl-; runs cursio::AskOnTheSide there"#),
    ("French", r#"ctrl-6 -> cursio::SelectTab in "Workspace": ctrl-- runs cursio::DecreaseFontSize there"#),
    // The two brackets are on each other's keys: a twin of Next pane is a twin of Previous pane, and the same for Next and Previous computer.
    ("Hebrew", r#"ctrl-shift-] -> cursio::FocusNextPane in "Workspace": ctrl-{ runs cursio::FocusPreviousPane there"#),
    ("Hebrew", r#"ctrl-shift-[ -> cursio::FocusPreviousPane in "Workspace": ctrl-} runs cursio::FocusNextPane there"#),
    ("Hebrew", r#"alt-shift-] -> cursio::NextMachine in "Workspace": alt-{ runs cursio::PreviousMachine there"#),
    ("Hebrew", r#"alt-shift-[ -> cursio::PreviousMachine in "Workspace": alt-} runs cursio::NextMachine there"#),
    // The brackets are on the keys of the US minus and equals, and the equals and the plus are on the key of the US right bracket: the twins of the chords with a bracket meet the chords of the size of the text
    // and of the interface (`-`, `=`, `+`), and the other way round.
    ("Dvorak", r#"ctrl-shift-] -> cursio::FocusNextPane in "Workspace": ctrl-+ runs cursio::IncreaseFontSize there"#),
    ("Dvorak", r#"alt-shift-] -> cursio::NextMachine in "Workspace": alt-+ runs cursio::IncreaseUiScale there"#),
    ("Dvorak", r#"ctrl-+ -> cursio::IncreaseFontSize in "Workspace": ctrl-} runs cursio::FocusNextPane there"#),
    ("Dvorak", r#"alt-shift-= -> cursio::IncreaseUiScale in "Workspace": alt-} runs cursio::NextMachine there"#),
    ("Dvorak", r#"alt-shift-+ -> cursio::IncreaseUiScale in "Workspace": alt-} runs cursio::NextMachine there"#),
    ("Dvorak", r#"alt-shift-- -> cursio::DecreaseUiScale in "Workspace": alt-{ runs cursio::PreviousMachine there"#),
];

/// The twins that the layouts of the fixtures have for the chords of the window and the keymap does not bind, as the rows of `REFUSED` word them: the chord and its command in the context it is bound in, the
/// twin, and the command that the keymap runs by the twin in that context.
fn refused_twins(cx: &mut TestAppContext) -> Vec<String> {
    let library = bound(cx);
    // The window's own commands as they are bound, before any twin is.
    let own = commands(cx, library);
    let mut refused = Vec::new();
    for (who, _, layout) in layouts() {
        cx.update(|cx| install(cx, library, Some(&layout)));
        let all = commands(cx, library);
        for (chord, action, context) in &own {
            for twin in layout.twins_of(chord) {
                let here = |other: &Chord, there: &String| *other == twin && there == context;
                if all.iter().any(|(other, what, there)| here(other, there) && what.partial_eq(action.as_ref())) {
                    continue;
                }
                let instead = all.iter().find(|(other, _, there)| here(other, there)).map_or("nothing", |(_, what, _)| what.name());
                refused.push(format!("{who}: {} -> {} in {context:?}: {} runs {instead} there", chord.unparse(), action.name(), twin.unparse()));
            }
        }
    }
    refused
}

#[gpui_kit::test]
fn a_twin_that_would_run_another_command_is_left_out_as_the_list_says_and_never_in_silence(cx: &mut TestAppContext) {
    let told: Vec<String> = REFUSED.iter().map(|(who, row)| format!("{who}: {row}")).collect();
    assert_eq!(refused_twins(cx), told, "the twins that no key is bound to on the layouts of the fixtures");
}

#[gpui_kit::test]
fn the_twins_are_replaced_when_the_layout_changes_and_gone_where_it_cannot_be_read(cx: &mut TestAppContext) {
    let library = bound(cx);
    let base = held(cx);
    let (russian, german) = (layout("Russian"), layout("German"));
    cx.update(|cx| install(cx, library, Some(&russian)));
    let with_russian = held(cx);
    assert!(with_russian > base, "the Russian layout has twins");
    cx.update(|cx| install(cx, library, Some(&german)));
    assert_ne!(held(cx), with_russian, "the keyboard changed: the old twins are gone and the new ones are in");
    cx.update(|cx| install(cx, library, None));
    assert_eq!(held(cx), base, "a layout that cannot be read leaves the keymap as it was bound");
    for _ in 0..3 {
        cx.update(|cx| install(cx, library, Some(&russian)));
        assert_eq!(held(cx), with_russian, "as often as it is asked, the keymap does not grow");
    }
}

#[gpui_kit::test]
fn a_twin_never_takes_a_chord_from_another_command_and_the_library_keeps_its_keys(cx: &mut TestAppContext) {
    let library = bound(cx);
    let before: Vec<_> = cx.update(|cx| cx.key_bindings().borrow().bindings().take(library).map(|binding| format!("{binding:?}")).collect());
    for (who, _, layout) in layouts() {
        cx.update(|cx| install(cx, library, Some(&layout)));
        let after: Vec<_> = cx.update(|cx| cx.key_bindings().borrow().bindings().take(library).map(|binding| format!("{binding:?}")).collect());
        assert_eq!(before, after, "{who}: the library's own keys are as they were");
        // The press that arrives as `ctrl-;` on a German keyboard is Ask on the side's, as it is on every keyboard: no twin took it from it.
        let press = Keystroke { modifiers: Modifiers::control(), key: ";".into(), key_char: None };
        let found = runs(cx, &press, "Workspace").expect("the chord is bound");
        assert!(found.partial_eq(&AskOnTheSide), "{who}");
    }
}

/// The press that a layout makes of a letter with the modifiers of `words` (`ctrl-shift`): the key whose name arrives as the letter. It is the key of that letter on a US keyboard on most layouts
/// (a Russian keyboard's `с` is the key of C, and GPUI names it by its Latin place), and another key on a few: the Z of a German keyboard is where a US keyboard has Y, and a Dvorak keyboard
/// has C and V in other places altogether.
fn letter(layout: &Layout, letter: &str, words: &str) -> Keystroke {
    (0..POSITIONS.len())
        .map(|position| keystroke_of(layout, position, with(words)))
        .find(|press| press.key == letter)
        .unwrap_or_else(|| panic!("no key of this layout arrives as {letter} with {words}"))
}

/// The modifiers of the words of a chord (`ctrl-shift`).
fn with(words: &str) -> Mods {
    words.split('-').fold(Mods::NONE, |mods, word| match word {
        "ctrl" => Mods { ctrl: true, ..mods },
        "alt" => Mods { alt: true, ..mods },
        "shift" => Mods { shift: true, ..mods },
        other => panic!("{other} is not a modifier"),
    })
}

/// The keystroke of a key that has a name (an arrow, Insert, F4), which is the same on every layout.
fn named(words: &str) -> Keystroke {
    crate::testkit::keys::parse(words).expect("a keystroke")
}

/// The layouts of the fixtures with the Russian one first: it is the first that every check of a key is made on.
fn russian_first() -> Vec<(&'static str, &'static str, Layout)> {
    let mut all = layouts();
    all.sort_by_key(|(who, _, _)| *who != "Russian");
    assert_eq!(all[0].0, "Russian", "the Russian layout is the first one asked");
    all
}

/// The keys of the pane on every layout, the Russian first (k5): the press that a layout makes of Control and Shift with the key of C is Copy, and with the key of V it is Paste;
/// Control with either key alone is bound to nothing, for the pane reads it (the interrupt, a copy of what is selected, the paste a program asks for); Control-Insert and
/// Shift-Insert are Copy and Paste in the pane and in no other context, a named key being the same on every layout; Control-Shift-T is New tab and Alt-Shift-N is New terminal.
#[gpui_kit::test]
fn the_panes_copy_and_paste_keys_are_met_on_the_russian_layout_first_and_on_the_others(cx: &mut TestAppContext) {
    let library = bound(cx);
    for (who, _, layout) in russian_first() {
        cx.update(|cx| install(cx, library, Some(&layout)));
        let met = |cx: &mut TestAppContext, key: &str, words: &str, context: &str, action: &dyn Action| {
            runs(cx, &letter(&layout, key, words), context).is_some_and(|ran| ran.partial_eq(action))
        };
        assert!(met(cx, "c", "ctrl-shift", "Terminal", &CopySelection), "{who}: Control, Shift and the key of C copy");
        assert!(met(cx, "v", "ctrl-shift", "Terminal", &PasteClipboard), "{who}: Control, Shift and the key of V paste");
        for key in ["c", "v"] {
            let found = runs(cx, &letter(&layout, key, "ctrl"), "Terminal");
            assert!(found.is_none(), "{who}: Control and {key} are the pane's own, and no command's: {:?}", found.map(|found| found.name()));
        }
        assert!(met(cx, "t", "ctrl-shift", "Terminal", &NewTab), "{who}: Control, Shift and the key of T open a tab");
        assert!(met(cx, "n", "alt-shift", "Terminal", &NewTerminal), "{who}: Alt, Shift and the key of N open a terminal");
        // The Insert pair: the key of its own name, the same on every layout, and the pane's alone.
        assert!(runs(cx, &named("ctrl-insert"), "Terminal").is_some_and(|ran| ran.partial_eq(&CopySelection)), "{who}: Control-Insert copies");
        assert!(runs(cx, &named("shift-insert"), "Terminal").is_some_and(|ran| ran.partial_eq(&PasteClipboard)), "{who}: Shift-Insert pastes");
        for words in ["ctrl-insert", "shift-insert"] {
            assert!(runs(cx, &named(words), "Workspace").is_none(), "{who}: {words} is the pane's alone");
        }
    }
}

/// AltGr (k4 of `build205_win_native_keys`): Windows sends Control and Alt together for a keyboard's Alt Gr, and the layouts that have one (the Polish, German and French ones among the
/// fixtures) type a character with it, so a command bound to Control-Alt and a character would be hit by a person typing `@` or `ł`, and could not be hit the other way (the Polish `ł`
/// is `ctrl-alt-l` to GPUI, which is Select last output on a Mac's `ctrl-alt-` chord of the same letter). The check is over what is bound with the twins of every layout, the Russian first:
/// no command of the window has Control and Alt with a character, and the ones that have both are the arrows (which no layout types) and a named key.
#[gpui_kit::test]
fn no_command_of_the_window_is_control_and_alt_with_a_character_on_any_layout(cx: &mut TestAppContext) {
    let library = bound(cx);
    for (who, _, layout) in russian_first() {
        cx.update(|cx| install(cx, library, Some(&layout)));
        let typed: Vec<String> = commands(cx, library)
            .into_iter()
            .filter(|(chord, _, _)| chord.mods.ctrl && chord.mods.alt && chord.is_char_key())
            .map(|(chord, action, context)| format!("{} -> {} in {context:?}", chord.unparse(), action.name()))
            .collect();
        assert!(typed.is_empty(), "{who}: a person types these with AltGr: {typed:?}");
    }
    // What is bound with both, and so what AltGr can reach: the arrows, which are the window's and are not typed (go back and forward, the panes moved, the output selected).
    let mut both: Vec<String> = commands(cx, library).into_iter().filter(|(chord, _, _)| chord.mods.ctrl && chord.mods.alt).map(|(chord, _, _)| chord.unparse()).collect();
    both.sort();
    assert_eq!(
        both,
        ["ctrl-alt-down", "ctrl-alt-left", "ctrl-alt-right", "ctrl-alt-shift-down", "ctrl-alt-shift-left", "ctrl-alt-shift-right", "ctrl-alt-shift-up", "ctrl-alt-up"],
        "the commands with Control and Alt are the arrows of Select output, Back and Forward and Move pane"
    );
}

/// The component library's own Control-Alt chords on Windows (k4): two, the arrows that add a cursor above and below in a text field (`gpui-base`, `input/base/state.rs`, line 211 and
/// line 215 of 0.7.3; lines 220 and 224 of 0.8.1). An arrow types nothing, so AltGr cannot reach them. A chord of a letter in a later version of the library is cured here with an `Unbind` in
/// `field_keys_as`, as the shell keys of a text field are, and never by a copy of the crate: this test is the one to fail when the library adds one.
#[cfg(windows)]
#[gpui_kit::test]
fn the_component_library_binds_control_and_alt_on_windows_only_with_the_two_arrows_that_add_a_cursor(cx: &mut TestAppContext) {
    let library = bound(cx);
    let kit: Vec<String> = cx.update(|cx| {
        cx.key_bindings()
            .borrow()
            .bindings()
            .take(library)
            .filter_map(|binding| {
                let [stroke] = binding.keystrokes() else { return None };
                let held = stroke.modifiers();
                (held.control && held.alt).then(|| format!("{} -> {}", stroke.inner().unparse(crate::testkit::keys::MAC), binding.action().name()))
            })
            .collect()
    });
    assert_eq!(kit.len(), 2, "the library's chords with Control and Alt: {kit:?}");
    assert!(kit.iter().all(|chord| chord.starts_with("ctrl-alt-up ->") || chord.starts_with("ctrl-alt-down ->")), "{kit:?}");
}

/// What the window adds to the keys of a text field on Windows (k6), the Russian layout first: Control-Insert copies, Shift-Insert pastes, Shift-Delete cuts, and Control-Shift-Z redoes. The
/// letter is the press that the layout makes of the key of Z under Control and Shift, and the others are keys with a name; none is a key of a context but the field's.
#[gpui_kit::test]
fn a_text_field_has_the_insert_pair_shift_delete_and_control_shift_z_on_every_layout(cx: &mut TestAppContext) {
    use gpui_kit::component::input::{Copy, Cut, Paste, Redo};
    let library = bound(cx);
    for (who, _, layout) in russian_first() {
        cx.update(|cx| install(cx, library, Some(&layout)));
        let redo = letter(&layout, "z", "ctrl-shift");
        assert!(runs(cx, &redo, "Input").is_some_and(|ran| ran.partial_eq(&Redo)), "{who}: Control, Shift and Z redo in a field");
        assert!(runs(cx, &named("ctrl-insert"), "Input").is_some_and(|ran| ran.partial_eq(&Copy)), "{who}: Control-Insert copies in a field");
        assert!(runs(cx, &named("shift-insert"), "Input").is_some_and(|ran| ran.partial_eq(&Paste)), "{who}: Shift-Insert pastes in a field");
        assert!(runs(cx, &named("shift-delete"), "Input").is_some_and(|ran| ran.partial_eq(&Cut)), "{who}: Shift-Delete cuts in a field");
        for words in ["shift-delete", "ctrl-shift-z"] {
            assert!(runs(cx, &named(words), "Workspace").is_none(), "{who}: {words} is a field's, not the window's");
        }
    }
}

/// The keys of a text field that a Windows program has and the component library has too (k6): the library's own, as they are on Windows (its table is per system, so this is the
/// Windows host's to check; the keys that the window adds are the test above). Each is looked up in the context a field is in.
#[cfg(windows)]
#[gpui_kit::test]
fn the_component_library_has_the_editing_keys_of_a_windows_field(cx: &mut TestAppContext) {
    use gpui_kit::component::input::{
        Copy, Cut, DeleteToNextWordEnd, DeleteToPreviousWordStart, MoveToEnd, MoveToNextWord, MoveToPreviousWord, MoveToStart, Paste, Redo, SelectAll, SelectToEnd,
        SelectToEndOfLine, SelectToNextWordEnd, SelectToPreviousWordStart, SelectToStart, SelectToStartOfLine, Undo,
    };
    bound(cx);
    let has: [(&str, Box<dyn Action>); 18] = [
        ("ctrl-a", Box::new(SelectAll)),
        ("ctrl-c", Box::new(Copy)),
        ("ctrl-x", Box::new(Cut)),
        ("ctrl-v", Box::new(Paste)),
        ("ctrl-z", Box::new(Undo)),
        ("ctrl-y", Box::new(Redo)),
        ("ctrl-backspace", Box::new(DeleteToPreviousWordStart)),
        ("ctrl-delete", Box::new(DeleteToNextWordEnd)),
        ("ctrl-left", Box::new(MoveToPreviousWord)),
        ("ctrl-right", Box::new(MoveToNextWord)),
        ("ctrl-home", Box::new(MoveToStart)),
        ("ctrl-end", Box::new(MoveToEnd)),
        ("ctrl-shift-left", Box::new(SelectToPreviousWordStart)),
        ("ctrl-shift-right", Box::new(SelectToNextWordEnd)),
        ("ctrl-shift-home", Box::new(SelectToStart)),
        ("ctrl-shift-end", Box::new(SelectToEnd)),
        ("shift-home", Box::new(SelectToStartOfLine)),
        ("shift-end", Box::new(SelectToEndOfLine)),
    ];
    for (words, action) in has {
        assert!(runs(cx, &named(words), "Input").is_some_and(|ran| ran.partial_eq(action.as_ref())), "{words} in a field");
    }
}

/// What a text field does not do on Windows, and the library alone could (k6): no key selects a page up or down with Shift (the library has the actions of the keys of a page
/// moving the cursor and none that selects), and none opens the field's own menu (`menu` and `shift-f10` are the window's: its context menu). A key added to the library
/// that reaches one of them fails here, and the row is mended to what the library does then.
#[gpui_kit::test]
fn the_keys_that_a_text_field_has_no_action_for_are_bound_to_nothing_in_it(cx: &mut TestAppContext) {
    bound(cx);
    for words in ["shift-pageup", "shift-pagedown", "ctrl-shift-pageup", "ctrl-pageup", "menu", "shift-f10"] {
        let found = runs(cx, &named(words), "Input");
        assert!(found.is_none(), "{words} in a field is nothing, and is {:?}", found.map(|found| found.name()));
    }
}

/// The keys of the dropdowns, the popover and the dialog of the component library (k6), which are the same on every system but for the main modifier: Escape closes a Popover, and Enter or
/// Space of it confirm; Up, Down, Enter, Ctrl-Enter (the secondary one) and Escape are those of a Select and of a Combobox; Escape and Enter are those of a Dialog. The list is exact. Alt-Down,
/// F4, Home, End and the page keys, which a Windows list has, are not the library's, and in the window the first is Focus pane down, since the context of the window is the root of every stack.
#[gpui_kit::test]
fn the_dropdowns_the_popover_and_the_dialog_of_the_library_have_the_keys_that_the_list_says(cx: &mut TestAppContext) {
    let library = bound(cx);
    let words_in = |cx: &mut TestAppContext, context: &str| -> Vec<String> {
        let mut words: Vec<String> = cx.update(|cx| {
            cx.key_bindings()
                .borrow()
                .bindings()
                .take(library)
                .filter(|binding| binding.predicate().is_some_and(|predicate| predicate.to_string() == context))
                .filter_map(|binding| {
                    let [stroke] = binding.keystrokes() else { return None };
                    Some(stroke.inner().unparse(crate::testkit::keys::MAC))
                })
                .collect()
        });
        words.sort();
        words
    };
    let mut select = vec!["up", "down", "enter", if cfg!(target_os = "macos") { "cmd-enter" } else { "ctrl-enter" }, "escape"];
    select.sort();
    assert_eq!(words_in(cx, "Popover"), ["enter", "escape", "space"], "the keys of a Popover");
    assert_eq!(words_in(cx, "Select"), select, "the keys of a Select");
    assert_eq!(words_in(cx, "Combobox"), select, "a Combobox has what a Select has");
    assert_eq!(words_in(cx, "Dialog"), ["enter", "escape"], "the keys of a Dialog");
    for words in ["alt-down", "f4", "home", "end", "pageup", "pagedown"] {
        for context in ["Select", "Combobox", "Popover"] {
            let found = runs(cx, &named(words), context);
            assert!(found.is_none(), "{words} in a {context} is the library's to bind, and is {:?}", found.map(|found| found.name()));
        }
    }
    let in_the_window = runs(cx, &named("alt-down"), "Workspace > Select").expect("bound by the window");
    assert!(in_the_window.partial_eq(&FocusPaneDown), "in a window the dropdown's Alt-Down is Focus pane down, which is not a gap of ours to close");
}

/// What a window that hears the actions of some commands is told, in words.
struct Probe {
    told: std::rc::Rc<std::cell::RefCell<Vec<String>>>,
    focus: gpui_kit::FocusHandle,
}

impl gpui_kit::Render for Probe {
    fn render(&mut self, _: &mut gpui_kit::Window, cx: &mut gpui_kit::Context<Self>) -> impl gpui_kit::IntoElement {
        use gpui_kit::{InteractiveElement as _, Styled as _, div};
        div()
            .key_context("Workspace")
            .track_focus(&self.focus)
            .size_full()
            .on_action(cx.listener(|this: &mut Probe, _: &FocusNextPane, _, _| this.told.borrow_mut().push("next pane".into())))
            .on_action(cx.listener(|this: &mut Probe, _: &FocusPreviousPane, _, _| this.told.borrow_mut().push("previous pane".into())))
            .on_action(cx.listener(|this: &mut Probe, select: &SelectTab, _, _| this.told.borrow_mut().push(format!("tab {}", select.0 + 1))))
            .on_action(cx.listener(|this: &mut Probe, _: &MoveTabLeft, _, _| this.told.borrow_mut().push("move tab left".into())))
            .on_action(cx.listener(|this: &mut Probe, _: &ShowAllTabs, _, _| this.told.borrow_mut().push("show all tabs".into())))
            .on_action(cx.listener(|this: &mut Probe, _: &AskOnTheSide, _, _| this.told.borrow_mut().push("ask on the side".into())))
            .on_action(cx.listener(|this: &mut Probe, _: &OpenSettings, _, _| this.told.borrow_mut().push("settings".into())))
            .on_action(cx.listener(|this: &mut Probe, _: &IncreaseUiScale, _, _| this.told.borrow_mut().push("zoom in the interface".into())))
    }
}

/// What the eight commands make a real window hear when a person presses, on this layout, the keys named by `(legend of the key on a US keyboard, modifiers held)`, in
/// this order. The window has the keys that Windows binds and the twins of the layout; each press is the keystroke that the layout makes of it (`Layout::delivered`)
/// sent through GPUI's input path, and what the window's actions heard is read after each.
const PRESSED: [&str; 8] = ["next pane", "previous pane", "tab 1", "tab 9", "move tab left", "show all tabs", "settings", "zoom in the interface"];

fn real_window_hears(cx: &mut TestAppContext, who: &str, presses: [(&str, &str); 8]) -> Vec<String> {
    let _guard = crate::probe::lock_window();
    let library = bound(cx);
    let layout = layout(who);
    cx.update(|cx| install(cx, library, Some(&layout)));
    let told: std::rc::Rc<std::cell::RefCell<Vec<String>>> = Default::default();
    let log = told.clone();
    let (handle, _probe) = cx.update(|cx| {
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, move |window, cx| {
            cx.new(|cx| {
                let focus = cx.focus_handle();
                focus.focus(window, cx);
                Probe { told: log, focus }
            })
        })
        .expect("a window")
    });
    cx.update_window(handle, |_, window, cx| {
        let _ = window.draw(cx);
    })
    .expect("the window is open");
    let mut heard = Vec::new();
    for (legend, held_words) in presses {
        let at = POSITIONS.iter().position(|(_, one)| *one == legend).expect("a key of the main block");
        let mods = held_words.split('-').fold(Mods::NONE, |mods, word| match word {
            "ctrl" => Mods { ctrl: true, ..mods },
            "alt" => Mods { alt: true, ..mods },
            "shift" => Mods { shift: true, ..mods },
            other => panic!("{other} is not a modifier"),
        });
        let arrived = keystroke_of(&layout, at, mods);
        cx.simulate_keystrokes(handle, &arrived.unparse(crate::testkit::keys::MAC));
        let mut now = told.borrow_mut();
        heard.push(now.pop().unwrap_or_else(|| format!("nothing for {}", arrived.unparse(crate::testkit::keys::MAC))));
        now.clear();
    }
    heard
}

#[gpui_kit::test]
fn real_window_a_us_layout_runs_the_keys_with_shift_by_the_signs_they_type(cx: &mut TestAppContext) {
    // `ctrl-}`, `ctrl-{`, `ctrl-<`, `ctrl-|` and `alt-+` for the interface: the presses that Shift makes of the keys of the brackets, the comma, the backslash and `=`.
    let presses = [("]", "ctrl-shift"), ("[", "ctrl-shift"), ("1", "ctrl"), ("9", "ctrl"), (",", "ctrl-shift"), ("\\", "ctrl-shift"), (",", "ctrl"), ("=", "alt-shift")];
    assert_eq!(real_window_hears(cx, "US", presses), PRESSED);
}

#[gpui_kit::test]
fn real_window_a_russian_layout_runs_them_by_the_keys_that_sit_where_the_signs_sit(cx: &mut TestAppContext) {
    // `ъ` and `х` with Control and Shift for the panes, `б` for the comma (with and without Shift), the key of the backslash, and `=` as on a US keyboard.
    let presses = [("]", "ctrl-shift"), ("[", "ctrl-shift"), ("1", "ctrl"), ("9", "ctrl"), (",", "ctrl-shift"), ("\\", "ctrl-shift"), (",", "ctrl"), ("=", "alt-shift")];
    assert_eq!(real_window_hears(cx, "Russian", presses), PRESSED);
}

#[gpui_kit::test]
fn real_window_a_french_layout_runs_the_digits_by_the_signs_on_their_keys(cx: &mut TestAppContext) {
    // The key of the digit 1 types `&` and the key of 9 types `ç`; the key of the comma types a semicolon, which under Control is Ask on the side's, so Settings is the key that
    // types the comma (`ctrl-,`, the key of `m` on a US keyboard).
    let presses = [("]", "ctrl-shift"), ("[", "ctrl-shift"), ("1", "ctrl"), ("9", "ctrl"), (",", "ctrl-shift"), ("\\", "ctrl-shift"), ("m", "ctrl"), ("=", "alt-shift")];
    assert_eq!(real_window_hears(cx, "French", presses), PRESSED);
}
