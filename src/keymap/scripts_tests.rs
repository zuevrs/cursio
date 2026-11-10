//! Keys that run a program of the person's own (`scripts.rs`, `config/key_runs.rs`; k3 of `build184`): how a command line is split whole and never given
//! to a shell, which keys the entries are bound to, and what is told about the entries and the keys that are not right. The window's side (the first
//! question, the run) is `workspace::key_run_tests`, and the run itself is `scripts_run_tests`.

use super::edit;
use super::modes;
use super::scripts::{Scripts, bindings, expand_home, in_words, problems, words_of};
use super::table::ROWS;
use crate::actions::RunKeyScript;
use crate::config::KeysConfig;
use crate::config::key_modes::KeyModes;
use crate::config::key_runs::{KeyRuns, Place};
use std::path::Path;

/// The keys of a file that says `text` (the TOML of the whole file) about `[keys]`, modes and scripts.
fn file(text: &str) -> KeysConfig {
    let table: toml::Table = toml::from_str(text).expect("a file that is TOML");
    let mut keys: KeysConfig = table.get("keys").cloned().map_or_else(KeysConfig::default, |keys| keys.try_into().expect("keys"));
    keys.modes = KeyModes::read(table.get("key_mode"));
    keys.runs = KeyRuns::read(table.get("key_run"));
    keys
}

fn words(line: &str) -> Vec<String> {
    words_of(line).unwrap_or_else(|why| panic!("{line:?} is a line: {why}"))
}

// ---- the line --------------------------------------------------------------------------------------------------------------------------

#[test]
fn a_line_is_split_at_blanks_and_a_pair_of_quotes_makes_one_word_of_what_is_between_them() {
    for (line, expected) in [
        ("thing", vec!["thing"]),
        ("  ~/bin/thing   --flag  x ", vec!["~/bin/thing", "--flag", "x"]),
        ("sh -c 'a | b; c'", vec!["sh", "-c", "a | b; c"]),
        (r#"say "hello world" now"#, vec!["say", "hello world", "now"]),
        (r#"say "a \"b\" \\c""#, vec!["say", r#"a "b" \c"#]),
        (r#"say "a\nb""#, vec!["say", r"a\nb"]),
        ("say '' x", vec!["say", "", "x"]),
        (r#"a"b c"d"#, vec!["ab cd"]),
        // Nothing else is special: the line is never given to a shell, so none of these is what a shell would make of it.
        ("echo $HOME *.txt | wc ; id > out", vec!["echo", "$HOME", "*.txt", "|", "wc", ";", "id", ">", "out"]),
    ] {
        assert_eq!(words(line), expected, "{line:?}");
    }
}

#[test]
fn a_quote_that_is_not_closed_and_a_line_with_no_program_are_refused_in_words() {
    for (line, why) in [
        ("a 'b", "a ' is never closed"),
        ("a \"b", "a \" is never closed"),
        ("a \"b\\", "a \" is never closed"),
        ("", "the line has no program in it"),
        ("   ", "the line has no program in it"),
        ("'' x", "the line has no program in it"),
    ] {
        assert_eq!(words_of(line), Err(why.to_string()), "{line:?}");
    }
}

#[test]
fn a_word_that_is_a_tilde_or_begins_with_one_and_a_slash_is_the_home_folder_and_no_other_word_is_touched() {
    let home = Some(Path::new("/Users/me"));
    assert_eq!(expand_home("~", home), "/Users/me");
    assert_eq!(expand_home("~/bin/x", home), "/Users/me/bin/x");
    assert_eq!(expand_home("~/bin/x", Some(Path::new("/Users/me/"))), "/Users/me/bin/x", "a slash at the end of the home folder is not doubled");
    for word in ["~me/x", "a~/b", "--dir=~/x", "x~", "~~", "$HOME/x", "/abs/~"] {
        assert_eq!(expand_home(word, home), word, "{word}");
    }
    assert_eq!(expand_home("~/x", None), "~/x", "where the home folder is not known the word stays as it is");
}

#[test]
fn the_place_is_said_after_a_verb() {
    assert_eq!(in_words(Place::Background), "in the background");
    assert_eq!(in_words(Place::Pane), "in a new pane beside this one");
    assert_eq!(in_words(Place::NewTerminal), "in a new Terminal tab");
}

// ---- the entries -----------------------------------------------------------------------------------------------------------------------

#[test]
fn an_entry_becomes_a_script_with_its_name_its_words_its_place_and_its_keys() {
    let keys = file(
        "[[key_run]]\nkeys = [\"cmd-shift-u\", \"ctrl-alt-u\"]\nrun = \"~/bin/thing --flag 'a b'\"\nin = \"new-terminal\"\ncwd = \"~/work\"\n\n\
         [[key_run]]\nname = \"Build\"\nkeys = \"f5\"\nrun = \"make\"\n",
    );
    assert_eq!(keys.runs.problems, Vec::<String>::new());
    let scripts = Scripts::of(&keys);
    let [thing, build] = &scripts.iter().collect::<Vec<_>>()[..] else { panic!("two scripts: {scripts:?}") };
    let home = crate::procinfo::home();
    let in_home = |rest: &str| match &home {
        Some(home) => format!("{}/{rest}", home.to_string_lossy().trim_end_matches('/')),
        None => format!("~/{rest}"),
    };
    assert_eq!((thing.at, thing.name.as_str(), thing.place), (0, "thing", Place::NewTerminal), "the program's own name where the entry has none");
    assert_eq!(thing.line, "~/bin/thing --flag 'a b'", "the line as the file has it: what the question names and what a yes is kept for");
    assert_eq!(thing.argv, [in_home("bin/thing"), "--flag".to_string(), "a b".to_string()]);
    assert_eq!(thing.cwd, Some(in_home("work")));
    assert_eq!(thing.keys.iter().map(|chord| chord.unparse()).collect::<Vec<_>>(), ["cmd-shift-u", "ctrl-alt-u"]);
    assert_eq!(thing.says(), "Runs ~/bin/thing --flag 'a b' in a new Terminal tab");
    assert_eq!((build.at, build.name.as_str(), build.place, build.cwd.as_deref()), (1, "Build", Place::Background, None));
    assert_eq!(scripts.get(1).map(|script| script.line.as_str()), Some("make"));
    assert!(scripts.get(2).is_none());
}

#[gpui_kit::test]
fn no_entry_is_no_scripts_no_bindings_and_nothing_to_tell(cx: &mut gpui_kit::TestAppContext) {
    let keys = KeysConfig::default();
    assert!(Scripts::of(&keys).is_empty());
    assert!(cx.update(|cx| bindings(&keys, cx)).is_empty());
    assert!(problems(&keys).is_empty());
    assert!(edit::problems(&keys).is_empty());
    assert!(ROWS.iter().all(|row| !row.id.contains("key-run") && !row.id.contains("script")), "a script is no row of the table");
}

#[gpui_kit::test]
fn each_key_of_each_script_is_bound_to_the_action_that_names_the_script_in_the_window(cx: &mut gpui_kit::TestAppContext) {
    let keys = file("[[key_run]]\nkeys = [\"cmd-shift-u\", \"ctrl-alt-u\"]\nrun = \"a\"\n\n[[key_run]]\nkeys = \"f5\"\nrun = \"b\"\n");
    let made = cx.update(|cx| bindings(&keys, cx));
    let seen: Vec<(String, usize, String)> = made
        .iter()
        .map(|binding| {
            let at = binding.action().as_any().downcast_ref::<RunKeyScript>().expect("the action runs a script").0;
            let chord = binding.keystrokes().iter().map(|stroke| stroke.inner().unparse(crate::testkit::keys::MAC)).collect::<Vec<_>>().join(" ");
            (chord, at, binding.predicate().map(|predicate| predicate.to_string()).unwrap_or_default())
        })
        .collect();
    let expect = |chord: &str, at: usize| {
        let chord = crate::testkit::keys::parse(chord).expect("a chord").unparse(crate::testkit::keys::MAC);
        (chord, at, "Workspace".to_string())
    };
    assert_eq!(seen, [expect("cmd-shift-u", 0), expect("ctrl-alt-u", 0), expect("f5", 1)]);
    // And the table's own bindings carry them: the keymap that the window binds has the scripts in it.
    let all = cx.update(|cx| super::bindings::bindings(&keys, cx));
    assert!(all.iter().any(|binding| binding.action().as_any().downcast_ref::<RunKeyScript>().is_some_and(|run| run.0 == 1)));
}

// ---- what is not right ---------------------------------------------------------------------------------------------------------------------

#[test]
fn an_entry_whose_line_is_not_whole_or_whose_keys_do_not_work_is_not_a_script_and_is_told() {
    let keys = file(
        "[[key_run]]\nkeys = \"cmd-u\"\nrun = \"say 'open\"\n\n\
         [[key_run]]\nname = \"seq\"\nkeys = [\"cmd-j>cmd-k\"]\nrun = \"ok\"\n\n\
         [[key_run]]\nname = \"typed\"\nkeys = [\"x\", \"shift-q\", \"up\"]\nrun = \"ok\"\n\n\
         [[key_run]]\nname = \"nonsense\"\nkeys = [\"hyper-banana\"]\nrun = \"ok\"\n",
    );
    assert!(Scripts::of(&keys).is_empty(), "none of the four can be run: {:?}", Scripts::of(&keys));
    let told = problems(&keys);
    let has = |piece: &str| told.iter().any(|line| line.contains(piece));
    assert!(has("a ' is never closed: it is left out"), "{told:?}");
    assert!(has("cmd-j>cmd-k is not one key: a key that runs a program is one chord, like cmd-shift-u"), "{told:?}");
    assert!(has("hyper-banana is not a key (they are written like cmd-shift-u): it is left out"), "{told:?}");
    for typed in ["x", "shift-q", "up"] {
        assert!(has(&format!("key_run \"typed\": {typed} is a key that is typed with: a key that runs a program holds Command, Control or Option, or is a function key")), "{typed}: {told:?}");
    }
    for name in ["seq", "typed", "nonsense"] {
        assert!(has(&format!("key_run \"{name}\" has no key that works: it is left out")), "{name}: {told:?}");
    }
    assert!(!has("key_run \"seq\": a ' is never closed"), "the line of an entry whose line is whole says nothing of quotes");
}

#[test]
fn a_function_key_and_a_key_that_holds_command_control_or_option_may_run_a_program_and_a_typed_one_may_not() {
    // `shift-f10` is left out on purpose: it is the context menu's own key, and a script on it is a clash (the test of the clashes).
    for key in ["cmd-u", "ctrl-u", "alt-u", "cmd-shift-u", "f1", "f12", "shift-f9", "ctrl-alt-cmd-x"] {
        let keys = file(&format!("[[key_run]]\nkeys = \"{key}\"\nrun = \"x\"\n"));
        assert_eq!(Scripts::of(&keys).iter().count(), 1, "{key}");
        assert_eq!(problems(&keys), Vec::<String>::new(), "{key}");
    }
    for key in ["u", "shift-u", "up", "tab", "enter", "space", "shift-/", "1"] {
        let keys = file(&format!("[[key_run]]\nkeys = \"{key}\"\nrun = \"x\"\n"));
        assert!(Scripts::of(&keys).is_empty(), "{key} is what is typed");
        assert!(problems(&keys).iter().any(|line| line.contains("is a key that is typed with")), "{key}: {:?}", problems(&keys));
    }
}

#[gpui_kit::test]
fn the_same_key_twice_in_one_entry_is_told_once_is_enough_and_is_bound_once(cx: &mut gpui_kit::TestAppContext) {
    let keys = file("[[key_run]]\nkeys = [\"cmd-u\", \"cmd-u\", \"cmd-shift-j\"]\nrun = \"x\"\n");
    assert_eq!(cx.update(|cx| bindings(&keys, cx)).len(), 2);
    assert_eq!(problems(&keys), ["key_run \"x\": cmd-u is there twice: once is enough"]);
}

#[test]
fn a_key_that_a_command_a_mode_or_another_script_has_too_is_told_under_both_names_and_a_different_key_is_not() {
    let keys = file(
        "[keys]\n\"key-mode:panes\" = \"ctrl-g\"\n\n[[key_mode]]\nname = \"panes\"\n[key_mode.keys]\nh = \"focus-pane-left\"\n\n\
         [[key_run]]\nname = \"a\"\nkeys = \"cmd-t\"\nrun = \"a\"\n\n\
         [[key_run]]\nname = \"b\"\nkeys = \"ctrl-g\"\nrun = \"b\"\n\n\
         [[key_run]]\nname = \"c\"\nkeys = \"f8\"\nrun = \"c\"\n\n\
         [[key_run]]\nname = \"d\"\nkeys = \"f8\"\nrun = \"d\"\n\n\
         [[key_run]]\nname = \"e\"\nkeys = \"f9\"\nrun = \"e\"\n",
    );
    let told = problems(&keys);
    assert!(told.iter().any(|line| line.starts_with("key_run \"a\" and ") && line.contains(" both have ") && line.ends_with("only one of them runs")), "{told:?}");
    assert!(told.iter().any(|line| line.starts_with("key_run \"b\" and keys.key-mode:panes both have ")), "{told:?}");
    assert!(told.iter().any(|line| line.starts_with("key_run \"c\" and \"d\" both have ")), "{told:?}");
    assert!(told.iter().all(|line| !line.contains("\"e\"")), "a key that nothing else has is told of nothing: {told:?}");
    // The lines are in the Keyboard page's list as well (`edit::problems`).
    assert!(edit::problems(&keys).iter().any(|line| line.starts_with("key_run \"c\" and \"d\" both have ")));
    // `modes::entries` is what a script's key is looked for against.
    assert!(modes::entries(&keys).any(|(id, _, words)| id.starts_with("key-mode:") && words.iter().any(|word| word == "ctrl-g")));
}
