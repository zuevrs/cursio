//! `Explain a shortcut` over the real keymap of the app (`keymap::explain`): what a press would do in the place the keyboard is in, in the order it would do it, and who is given it where no
//! command has it, on a Latin keyboard and on a Cyrillic one. What is asked is the structure of the answer (which commands, in which order, in which place, who gets the rest); the words that say it
//! are the window's and are not pinned here. Nothing is dispatched: the keymap is only asked.

use super::layout_keys::{self, install};
use super::layout_keys_tests::{bound, keystroke_of, layout, stack_of};
use super::*;
use crate::config::KeysConfig;
use crate::keymap::chains::Armed;
use crate::keymap::chord::{Chord, Mods};
use crate::keymap::explain::{self, Place, Said, Starts, Where};
use crate::keymap::layout::{Layout, POSITIONS};
use crate::keymap::table::row_of;
use gpui_kit::{Keystroke, TestAppContext};

fn press(text: &str) -> Keystroke {
    crate::testkit::keys::parse(text).unwrap_or_else(|error| panic!("{text}: {error}"))
}

fn chord(text: &str) -> Chord {
    Chord::parse(text).unwrap_or_else(|| panic!("{text} is not a chord"))
}

fn given(rows: &[(&str, &[&str])]) -> KeysConfig {
    KeysConfig { rows: rows.iter().map(|(id, words)| (id.to_string(), words.iter().map(|word| word.to_string()).collect())).collect(), ..KeysConfig::default() }
}

/// What the app's keymap says of `press` where the keyboard is in `context`, over a pane of the kind `here`.
fn said_in(cx: &mut TestAppContext, press: &Keystroke, context: &str, here: Where, armed: &Armed, layout: Option<&Layout>) -> Said {
    cx.update(|cx| {
        let keymap = cx.key_bindings();
        explain::said(press, &stack_of(context), &keymap.borrow(), &crate::keymap::live::keys(), layout, armed, here)
    })
}

fn title(id: &str) -> &'static str {
    row_of(id).unwrap_or_else(|| panic!("{id} is no row of the table")).title()
}

fn first(said: &Said) -> Option<(&str, Option<Place>)> {
    said.holders.first().map(|held| (held.title.as_str(), held.place))
}

#[gpui_kit::test]
fn a_press_is_said_by_the_commands_that_have_it_in_the_place_where_the_keyboard_is(cx: &mut TestAppContext) {
    bound(cx);
    let none = Armed::default();
    let in_terminal = said_in(cx, &press("cmd-k"), "Terminal", Where::Terminal, &none, None);
    assert_eq!(first(&in_terminal), Some((title("clear-screen"), Some(Place::Terminal))), "{in_terminal:?}");
    assert_eq!(in_terminal.goes_to, None, "a command has the press, so nobody is given it instead");
    assert_eq!(in_terminal.received, chord("cmd-k").glyphs());

    // The same key is the palette's in a Thread: the answer follows the place and not the key.
    let in_thread = said_in(cx, &press("cmd-k"), "Chat", Where::Thread, &none, None);
    assert_eq!(first(&in_thread), Some((title("command-palette"), Some(Place::Thread))), "{in_thread:?}");
    assert_ne!(in_thread.words(), in_terminal.words());

    // A key of the whole window is the window's wherever the keyboard is.
    for (context, here) in [("Terminal", Where::Terminal), ("Chat", Where::Thread)] {
        let said = said_in(cx, &press("cmd-t"), context, here, &none, None);
        assert_eq!(first(&said), Some((title("new-tab"), Some(Place::Window))), "{context}: {said:?}");
    }
}

#[gpui_kit::test]
fn a_press_that_no_command_has_goes_to_what_has_the_keyboard_and_the_answer_says_which(cx: &mut TestAppContext) {
    bound(cx);
    let none = Armed::default();
    let terminal = said_in(cx, &press("k"), "Terminal", Where::Terminal, &none, None);
    let thread = said_in(cx, &press("k"), "Chat", Where::Thread, &none, None);
    let other = said_in(cx, &press("k"), "Workspace", Where::Other, &none, None);
    for (said, whose) in [(&terminal, Where::Terminal), (&thread, Where::Thread), (&other, Where::Other)] {
        assert!(said.holders.is_empty() && said.starts.is_none(), "{said:?}");
        assert_eq!(said.goes_to, Some(whose));
        assert!(said.words().contains(&said.received), "the line names the key it is about: {}", said.words());
    }
    let words = [terminal.words(), thread.words(), other.words()];
    assert!(words[0] != words[1] && words[1] != words[2] && words[0] != words[2], "each says who is given the key: {words:?}");
}

#[gpui_kit::test]
fn a_key_that_two_places_have_names_the_deeper_one_first_and_the_one_behind_it_after(cx: &mut TestAppContext) {
    let library = bound(cx);
    cx.update(|cx| layout_keys::follow(cx, library));
    // Command-L is Quote the selection's in the bar over a Thread's selection, and Split right is given it by a hand in the file for the whole window.
    cx.update(|cx| rebind_keys(cx, &given(&[("split-right", &["cmd-l"])])));
    let none = Armed::default();
    let in_bar = said_in(cx, &press("cmd-l"), crate::chat_ui::BAR_CONTEXT, Where::Thread, &none, None);
    let held: Vec<&str> = in_bar.holders.iter().map(|held| held.title.as_str()).collect();
    assert_eq!(held, [title("quote-selection"), title("split-right")], "the place that is deeper runs first, and the window's command stands behind it: {in_bar:?}");
    assert_eq!(in_bar.holders[1].place, Some(Place::Window));
    assert_eq!(in_bar.goes_to, None);

    // Where the bar is not, the window's command is the only one.
    let in_terminal = said_in(cx, &press("cmd-l"), "Terminal", Where::Terminal, &none, None);
    let held: Vec<&str> = in_terminal.holders.iter().map(|held| held.title.as_str()).collect();
    assert_eq!(held, [title("split-right")], "{in_terminal:?}");
}

#[gpui_kit::test]
fn a_key_that_a_program_in_a_terminal_uses_too_says_what_taking_it_costs_and_only_there(cx: &mut TestAppContext) {
    let library = bound(cx);
    cx.update(|cx| layout_keys::follow(cx, library));
    cx.update(|cx| rebind_keys(cx, &given(&[("split-right", &["ctrl-j"])])));
    let none = Armed::default();
    let terminal = said_in(cx, &press("ctrl-j"), "Terminal", Where::Terminal, &none, None);
    assert_eq!(first(&terminal), Some((title("split-right"), Some(Place::Window))), "{terminal:?}");
    assert!(terminal.cost.is_some(), "a shell is given Control and a letter, and the window takes it: {terminal:?}");
    let thread = said_in(cx, &press("ctrl-j"), "Chat", Where::Thread, &none, None);
    assert_eq!(thread.cost, None, "the field of a Thread is no program that uses the key");
}

#[gpui_kit::test]
fn the_key_of_k_under_command_on_a_russian_keyboard_is_the_press_of_a_latin_one_and_the_bare_cyrillic_letter_is_the_panes(cx: &mut TestAppContext) {
    let library = bound(cx);
    let russian = layout("Russian");
    cx.update(|cx| install(cx, library, Some(&russian)));
    let none = Armed::default();
    let at = POSITIONS.iter().position(|(_, legend)| *legend == "k").expect("the key of k");

    // Under Command the key types Latin, so the press arrives as `cmd-k` and is the same press that a Latin keyboard makes.
    let under_command = keystroke_of(&russian, at, Mods { cmd: true, ..Mods::NONE });
    let latin = said_in(cx, &press("cmd-k"), "Terminal", Where::Terminal, &none, None);
    let cyrillic = said_in(cx, &under_command, "Terminal", Where::Terminal, &none, Some(&russian));
    assert_eq!(cyrillic.holders, latin.holders, "{cyrillic:?}");
    assert_eq!(cyrillic.received, latin.received);

    // Bare, the same key types a Cyrillic letter, which no command has: the program in the pane is given the letter that was typed. MENDED to the new fact about the arrival (the model's `delivered`, GPUI's
    // `parse_keystroke`): on such a layout the key of EVERY press, a bare one too, is read from the Command row, so it is the Latin letter of the place, and the letter that was typed comes beside it as
    // `key_char`. The test had taken the typed letter for the key. What it asks is the same: the line names the letter that arrived, not a Latin one.
    let letter = crate::keymap::layout_fixtures_tests::RUSSIAN[at].1[0];
    let bare = Keystroke { key_char: Some(letter.to_string()), ..keystroke_of(&russian, at, Mods::NONE) };
    assert!(bare.key.is_ascii() && !letter.is_ascii(), "the key of a bare press is Latin and the letter typed is Cyrillic: {bare:?}");
    let typed = said_in(cx, &bare, "Terminal", Where::Terminal, &none, Some(&russian));
    assert!(typed.holders.is_empty(), "{typed:?}");
    assert_eq!(typed.goes_to, Some(Where::Terminal));
    assert_eq!(typed.received, letter.to_uppercase(), "the line names the letter that arrived, not a Latin one");
    assert!(typed.words().contains(&typed.received));

    // Shift is the press's own, and the letter is the capital that came with it; a chord of Command or Control is its key as before, whatever else the press carries.
    let shifted = Keystroke { key_char: Some(crate::keymap::layout_fixtures_tests::RUSSIAN[at].1[1].to_string()), ..keystroke_of(&russian, at, Mods::NONE.with_shift(true)) };
    let said = said_in(cx, &shifted, "Terminal", Where::Terminal, &none, Some(&russian));
    assert_eq!(said.received, Chord::new(Mods::NONE.with_shift(true), letter).glyphs(), "{said:?}");
    let command = Keystroke { key_char: Some(letter.to_string()), ..under_command.clone() };
    assert_eq!(said_in(cx, &command, "Terminal", Where::Terminal, &none, Some(&russian)).received, latin.received, "a press with Command held is named by its key");
}

#[gpui_kit::test]
fn a_press_that_arrives_as_the_twin_of_a_key_runs_that_command_and_the_answer_says_which_key_it_stands_for(cx: &mut TestAppContext) {
    let library = bound(cx);
    let french = layout("French AZERTY");
    cx.update(|cx| install(cx, library, Some(&french)));
    let written = chord("cmd-shift-]");
    let twin = french.twin_of(&written).expect("a French keyboard types no `]` under Command: the chord has a twin");
    let none = Armed::default();
    let said = said_in(cx, &press(&twin.unparse()), "Workspace", Where::Terminal, &none, Some(&french));
    assert_eq!(first(&said), Some((title("next-tab"), Some(Place::Window))), "{said:?}");
    assert_eq!(said.received, twin.glyphs());
    assert_eq!(said.holders[0].bound, Some(written.glyphs()), "the command is written under its own key, which is not the one pressed");
    assert!(said.words().contains(&written.glyphs()), "the line says which key the press stands for: {}", said.words());

    // The key as the table writes it is not a twin of anything.
    let own = said_in(cx, &press("cmd-shift-]"), "Workspace", Where::Terminal, &none, Some(&french));
    assert!(own.holders.iter().all(|held| held.bound.is_none()), "{own:?}");
}

#[gpui_kit::test]
fn the_prefix_and_the_first_key_of_a_sequence_are_said_before_the_keymap_is_asked_about_them(cx: &mut TestAppContext) {
    bound(cx);
    let prefix = Armed { prefix: Some(chord("ctrl-a")), ..Armed::default() };
    let said = said_in(cx, &press("ctrl-a"), "Terminal", Where::Terminal, &prefix, None);
    assert_eq!(said.starts, Some(Starts::Prefix), "{said:?}");
    assert_eq!(said.goes_to, None, "the pane is not given the prefix");

    let row = row_of("split-right").expect("a command of the table");
    let sequence = Armed { sequences: vec![(row, vec![chord("cmd-k"), chord("cmd-s")])], ..Armed::default() };
    let said = said_in(cx, &press("cmd-k"), "Terminal", Where::Terminal, &sequence, None);
    assert_eq!(said.starts, Some(Starts::Sequence(row.title())), "{said:?}");
    assert_eq!(first(&said), Some((title("clear-screen"), Some(Place::Terminal))), "the command that has the key runs when no next key comes");

    // A sequence that begins with a plain letter is heard in a pane and never in a field of text.
    let plain = Armed { sequences: vec![(row, vec![chord("g"), chord("g")])], ..Armed::default() };
    let in_terminal = said_in(cx, &press("g"), "Terminal", Where::Terminal, &plain, None);
    let in_thread = said_in(cx, &press("g"), "Chat", Where::Thread, &plain, None);
    assert_eq!(in_terminal.starts, Some(Starts::Sequence(row.title())), "{in_terminal:?}");
    assert_eq!(in_thread.starts, None, "{in_thread:?}");
    assert_eq!(in_thread.goes_to, Some(Where::Thread));
}

#[gpui_kit::test]
fn a_key_of_a_key_mode_that_is_on_is_said_to_be_the_modes_before_the_prefix_and_the_keymap_and_the_pane_is_given_nothing(cx: &mut TestAppContext) {
    bound(cx);
    let none = Armed::default();
    let plain = said_in(cx, &press("cmd-shift-p"), "Terminal", Where::Terminal, &none, None);
    assert!(!plain.holders.is_empty(), "{plain:?}");
    let in_mode = plain.clone().in_key_mode("panes", "Focus pane left");
    assert_eq!(in_mode.starts, Some(Starts::Mode("panes".to_string(), "Focus pane left".to_string())), "{in_mode:?}");
    assert_eq!(in_mode.goes_to, None, "the pane is not given it");
    assert_eq!(in_mode.holders, plain.holders, "what the keymap has stays told: it is what runs when no mode is on");
    let words = in_mode.words();
    assert!(words.contains("panes") && words.contains("Focus pane left"), "the line names the mode and what its key does: {words}");

    // The mode hears before the prefix does: a key that is both is the mode's.
    let prefix = Armed { prefix: Some(chord("ctrl-a")), ..Armed::default() };
    let both = said_in(cx, &press("ctrl-a"), "Terminal", Where::Terminal, &prefix, None).in_key_mode("panes", "Zoom pane");
    assert!(matches!(both.starts, Some(Starts::Mode(..))), "{both:?}");
}

#[gpui_kit::test]
fn a_key_that_the_pane_reads_by_itself_is_the_last_place_of_the_press_and_not_the_field(cx: &mut TestAppContext) {
    bound(cx);
    let none = Armed::default();
    // No command has the key: what the pane reads is the answer, and the field gets nothing of it.
    let bare = said_in(cx, &press("f3"), "Chat", Where::Thread, &none, None);
    assert_eq!(bare.goes_to, Some(Where::Thread), "{bare:?}");
    let read = bare.read_by_the_pane("Find next", Place::Thread);
    assert_eq!(read.goes_to, None, "{read:?}");
    assert_eq!(first(&read), Some(("Find next", Some(Place::Thread))));

    // A command has the key: the pane's reading stands behind it, as a press that is passed on reaches it.
    let held = said_in(cx, &press("cmd-g"), "Chat", Where::Thread, &none, None).read_by_the_pane("Stop the Agent", Place::Thread);
    assert!(held.holders.len() >= 2, "{held:?}");
    assert_eq!(held.holders.last().map(|last| last.title.as_str()), Some("Stop the Agent"), "the pane has the press last");
    let again = held.clone().read_by_the_pane("Stop the Agent", Place::Thread);
    assert_eq!(again.holders, held.holders, "the same reading is told once");

    // A key that the window's own listener takes first never gets to the pane.
    let prefix = Armed { prefix: Some(chord("ctrl-a")), ..Armed::default() };
    let taken = said_in(cx, &press("ctrl-a"), "Chat", Where::Thread, &prefix, None).read_by_the_pane("Stop the Agent", Place::Thread);
    assert_eq!(taken.starts, Some(Starts::Prefix), "{taken:?}");
    assert!(taken.holders.iter().all(|held| held.title != "Stop the Agent"), "{taken:?}");
}
