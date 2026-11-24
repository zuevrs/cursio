//! The key of `Go to recent folder...`: Command-G in the key context `Prompt`, which a pane has only where its shell waits for a command and no find bar is open
//! (`view::terminal_context`). Find next keeps Command-G everywhere else, so the two commands never both hear it and the table of keys has no clash between them.

use super::bindings::bindings;
use super::edit::clashes;
use super::table::{PROMPT, row_of};
use crate::config::KeysConfig;
use gpui_kit::{KeyBindingContextPredicate, KeyContext};

/// The bindings of an action, as `chord TAB action TAB context` lines. The kit's loader reads the app's key mapper and its host, so it needs an app.
fn lines_of(cx: &gpui_kit::TestAppContext, keys: &KeysConfig, action: &str) -> Vec<String> {
    cx.update(|cx| bindings(keys, cx))
        .iter()
        .filter(|binding| binding.action().name() == action)
        .map(|binding| {
            let chord = binding.keystrokes().iter().map(|stroke| stroke.inner().unparse(crate::testkit::keys::MAC)).collect::<Vec<_>>().join(" ");
            format!("{chord}\t{}\t{}", binding.action().name(), binding.predicate().map(|predicate| predicate.to_string()).unwrap_or_default())
        })
        .collect()
}

/// The stack of contexts from the window's root to a pane's, as the dispatch tree has it: the window's `Workspace` and the pane's own.
fn stack(pane: KeyContext) -> Vec<KeyContext> {
    let mut window = KeyContext::default();
    window.add("Workspace");
    vec![window, pane]
}

#[gpui_kit::test]
fn the_keymap_that_cursio_gives_binds_command_g_to_each_of_the_two_commands_in_its_own_context(cx: &mut gpui_kit::TestAppContext) {
    let keys = KeysConfig::default();
    assert_eq!(lines_of(cx, &keys, "cursio::GoToRecentDirectory"), [format!("cmd-g\tcursio::GoToRecentDirectory\t{PROMPT}")]);
    assert_eq!(lines_of(cx, &keys, "cursio::FindNext"), ["cmd-g\tcursio::FindNext\tWorkspace".to_string()], "Find next keeps its chord where it always had it");
}

#[test]
fn the_two_commands_on_the_one_key_are_no_clash_of_the_table() {
    let pairs: Vec<String> = clashes(&KeysConfig::default())
        .into_iter()
        .filter(|(first, second, _)| [first.id, second.id].iter().any(|id| *id == "go-to-recent-directory" || *id == "find-next"))
        .map(|(first, second, chord)| format!("{} and {} on {chord:?}", first.id, second.id))
        .collect();
    assert!(pairs.is_empty(), "{pairs:?}");
}

#[test]
fn the_pane_has_the_prompt_context_where_a_shell_waits_and_no_find_bar_is_open_and_nowhere_else() {
    let heard = KeyBindingContextPredicate::parse(PROMPT).expect("a context name");
    let terminal = KeyBindingContextPredicate::parse("Terminal").expect("a context name");
    let raw = KeyBindingContextPredicate::parse("Raw").expect("a context name");
    // (a shell waits for a command, a find bar is open) -> (has Prompt, is a Terminal, is Raw)
    for (at_prompt, find_open, prompt, is_raw) in [(true, false, true, false), (true, true, false, false), (false, false, false, true), (false, true, false, true)] {
        let context = stack(crate::view::terminal_context(at_prompt, find_open));
        assert_eq!(heard.eval(&context), prompt, "at a prompt {at_prompt}, find bar open {find_open}");
        assert!(terminal.eval(&context), "it is a Terminal in every case: the keys of a pane are bound there (at a prompt {at_prompt}, find bar open {find_open})");
        assert_eq!(raw.eval(&context), is_raw, "at a prompt {at_prompt}, find bar open {find_open}");
    }
}

#[test]
fn a_person_can_give_it_another_key_or_none_and_the_hint_follows() {
    use super::live::{remember, shown};
    let row = row_of("go-to-recent-directory").expect("it has a row: a key is something a person gives it");
    assert!(row.rebindable);
    assert_eq!(row.default_chords(), ["cmd-g"]);
    remember(&KeysConfig::default());
    assert_eq!(shown("go-to-recent-directory"), "\u{2318}G");
    let own = |chords: &[&str]| KeysConfig { rows: [("go-to-recent-directory".to_string(), chords.iter().map(|chord| chord.to_string()).collect())].into_iter().collect(), ..KeysConfig::default() };
    remember(&own(&["cmd-alt-j"]));
    assert_eq!(shown("go-to-recent-directory"), "\u{2325}\u{2318}J", "the key a person gave, as a Mac writes it");
    remember(&own(&[]));
    assert_eq!(shown("go-to-recent-directory"), "", "a person may take the key off");
    remember(&KeysConfig::default());
}
