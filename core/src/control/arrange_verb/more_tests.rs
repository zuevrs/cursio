//! The arranging verbs that came after the first seven (`pane equalize|park|float`, `pane focus` with a way, `tab move|pin|unpin|reopen`) as the command line holds them: what a line asks, which panes it means, what is refused
//! before any server is asked, and the short document that `--json` of every verb but a split prints, held to its shape file. No server and no window are asked.

use super::*;
use crate::testkit::shapes::conforms;
use crate::wire::pane_info_for_test;

macro_rules! shape {
    ($name:literal) => {
        serde_json::from_str::<Value>(include_str!(concat!("../../../../src/cli_contract_tests/shapes/", $name, ".json"))).expect($name)
    };
}

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_string).collect()
}

fn asked(sub: &str, line: &str) -> Asked {
    read(sub, &words(line)).unwrap_or_else(|why| panic!("{sub} {line}: {why}"))
}

fn refused_with(sub: &str, line: &str) -> String {
    read(sub, &words(line)).expect_err(line)
}

/// The panes of a server: 1 and 2 are plain, 3 is called `build`, 4 is called `tests`.
fn panes() -> Vec<PaneInfo> {
    let called = |id: u32, name: &str| PaneInfo { name: Some(name.to_string()), ..pane_info_for_test(id) };
    vec![pane_info_for_test(1), pane_info_for_test(2), called(3, "build"), called(4, "tests")]
}

fn meant(sub: &str, line: &str, own: Option<u32>) -> Result<Arrange, String> {
    resolve(&asked(sub, line), &panes(), own)
}

fn arranged(windows: u32, pane: Option<u32>, said: Option<&str>) -> Reply {
    Reply::Arranged { windows, pane, said: said.map(str::to_string) }
}

#[test]
fn each_new_verb_asks_for_what_it_says_of_the_pane_it_names_or_of_the_one_the_command_runs_in() {
    // The verb, the line after it, the pane that the command runs in, and what the windows are asked.
    let table: Vec<(&str, &str, Option<u32>, Arrange)> = vec![
        ("equalize", "3", None, Arrange::Equalize { pane: 3 }),
        ("equalize", "", Some(2), Arrange::Equalize { pane: 2 }),
        ("park", "build", None, Arrange::Park { pane: 3 }),
        ("float", "tests", None, Arrange::Float { pane: 4, on: None }),
        ("float", "3 --on", None, Arrange::Float { pane: 3, on: Some(true) }),
        ("float", "--off", Some(1), Arrange::Float { pane: 1, on: Some(false) }),
        ("focus", "3", None, Arrange::Focus { pane: 3 }),
        ("focus", "3 --next", None, Arrange::FocusToward { pane: 3, toward: Toward::Next }),
        ("focus", "--previous", Some(2), Arrange::FocusToward { pane: 2, toward: Toward::Previous }),
        ("focus", "build --left", None, Arrange::FocusToward { pane: 3, toward: Toward::Side(Edge::Left) }),
        ("focus", "build --right", None, Arrange::FocusToward { pane: 3, toward: Toward::Side(Edge::Right) }),
        ("focus", "build --up", None, Arrange::FocusToward { pane: 3, toward: Toward::Side(Edge::Up) }),
        ("focus", "build --down", None, Arrange::FocusToward { pane: 3, toward: Toward::Side(Edge::Down) }),
        ("tab move", "--pane 3 --left", None, Arrange::MoveTab { pane: 3, edge: Edge::Left }),
        ("tab move", "--down", Some(4), Arrange::MoveTab { pane: 4, edge: Edge::Down }),
        ("tab pin", "--pane tests", None, Arrange::PinTab { pane: 4, on: true }),
        ("tab unpin", "", Some(1), Arrange::PinTab { pane: 1, on: false }),
        ("tab reopen", "", None, Arrange::ReopenTab),
    ];
    for (sub, line, own, expected) in table {
        assert_eq!(meant(sub, line, own), Ok(expected), "{sub} {line}");
    }
}

#[test]
fn a_line_that_says_two_ways_or_none_or_words_that_are_no_pane_is_refused_before_a_server_is_asked() {
    for (sub, line, why) in [
        ("focus", "--next --left", "focus goes one way"),
        ("focus", "3 4 --next", "takes one pane"),
        ("float", "--on --off", "not both"),
        ("float", "1 2", "takes one pane"),
        ("equalize", "--on", "is not an option of this command"),
        ("park", "build tests", "takes one pane"),
        ("tab move", "", "wants a way"),
        ("tab move", "--left --up", "moves one way"),
        ("tab move", "--pane 3 sideways --left", "no words"),
        ("tab pin", "extra", "no words"),
        ("tab unpin", "--on", "is not an option of this command"),
        ("tab reopen", "--pane 3", "is not an option of this command"),
        ("tab reopen", "now", "no words"),
    ] {
        let said = refused_with(sub, line);
        assert!(said.contains(why), "{sub} {line}: {said}");
    }
    // A pane that is not there, and a line that names none where the command runs in none, are told before any window is asked.
    assert_eq!(meant("park", "9", None), Err("there is no pane 9 (`cursio ps` lists them)".into()));
    assert!(meant("tab move", "--left", None).expect_err("no pane at all").starts_with("which pane? name it: cursio tab move --pane PANE --left"));
    // The tab that comes back is about no pane, so it needs none.
    assert_eq!(meant("tab reopen", "", None), Ok(Arrange::ReopenTab));
}

#[test]
fn every_arranging_verb_prints_one_short_document_with_the_same_keys_whatever_happened_and_holds_its_shape_file() {
    let verbs: Vec<(Arrange, Value)> = vec![
        (Arrange::Focus { pane: 3 }, shape!("pane-focus")),
        (Arrange::Zoom { pane: 3, to: ZoomTo::Toggle }, shape!("pane-zoom")),
        (Arrange::Move { pane: 3, goes: Goes::Alone }, shape!("pane-move")),
        (Arrange::Swap { pane: 3, with: 4 }, shape!("pane-swap")),
        (Arrange::Resize { pane: 3, size: Resizing::Share { wide: true, percent: 40 } }, shape!("pane-resize")),
        (Arrange::RenameTab { pane: 3, name: None }, shape!("tab-rename")),
        (Arrange::Equalize { pane: 3 }, shape!("pane-equalize")),
        (Arrange::Park { pane: 3 }, shape!("pane-park")),
        (Arrange::Float { pane: 3, on: None }, shape!("pane-float")),
        (Arrange::FocusToward { pane: 3, toward: Toward::Next }, shape!("pane-focus")),
        (Arrange::MoveTab { pane: 3, edge: Edge::Left }, shape!("tab-move")),
        (Arrange::PinTab { pane: 3, on: true }, shape!("tab-pin")),
        (Arrange::PinTab { pane: 3, on: false }, shape!("tab-unpin")),
        (Arrange::ReopenTab, shape!("tab-reopen")),
    ];
    for (what, shape) in &verbs {
        // Done with words, done with none, and no window open: the keys are the same.
        for (reply, windows) in [(arranged(1, None, Some("done in words")), 1), (arranged(2, None, None), 2), (arranged(0, None, None), 0)] {
            let said = told(what, reply, true, None).expect("an answer");
            let document: Value = serde_json::from_str(&said.out.expect("a document")).expect("it is JSON");
            let faults = conforms(shape, &document);
            assert!(faults.is_empty(), "{what:?}: {faults:#?}\nthe document: {document:#}");
            assert_eq!(document["verb"], what.verb(), "{what:?}");
            assert_eq!(document["windows"], windows, "{what:?}");
            assert_eq!(said.code, if windows == 0 { 3 } else { 0 }, "{what:?}");
        }
    }
    // What the keys say: the first pane that the verb names (none for the tab that comes back), and the window's own words.
    let said = told(&Arrange::Equalize { pane: 3 }, arranged(2, None, Some("the panes have even shares")), true, None).expect("an answer");
    let document: Value = serde_json::from_str(&said.out.expect("a document")).expect("JSON");
    assert_eq!(document, json!({ "verb": "equalize", "pane": 3, "windows": 2, "said": "the panes have even shares" }));
    let back = told(&Arrange::ReopenTab, arranged(1, None, None), true, None).expect("an answer");
    let document: Value = serde_json::from_str(&back.out.expect("a document")).expect("JSON");
    assert_eq!(document, json!({ "verb": "tab reopen", "pane": null, "windows": 1, "said": null }));
}

#[test]
fn in_words_a_verb_prints_what_the_window_said_else_its_verb_and_the_pane_else_its_verb_alone() {
    let line = |what: &Arrange, said: Option<&str>| told(what, arranged(1, None, said), false, None).expect("done").out;
    assert_eq!(line(&Arrange::Park { pane: 3 }, None).as_deref(), Some("pane 3: park done"));
    assert_eq!(line(&Arrange::PinTab { pane: 3, on: false }, Some("the pin is off")).as_deref(), Some("the pin is off"));
    assert_eq!(line(&Arrange::ReopenTab, None).as_deref(), Some("tab reopen done"));
}

#[test]
fn a_server_that_does_not_know_the_new_verbs_is_told_so_in_words_and_the_first_seven_never_need_the_word() {
    assert!(OLDER_SERVER_FOR_ARRANGE_MORE.contains("Quit and End All Panes") && !OLDER_SERVER_FOR_ARRANGE_MORE.contains('{'), "{OLDER_SERVER_FOR_ARRANGE_MORE}");
    assert_ne!(OLDER_SERVER_FOR_ARRANGE_MORE, OLDER_SERVER_FOR_ARRANGE, "the two refusals say which way the server cannot do");
    for what in [Arrange::Focus { pane: 1 }, Arrange::Zoom { pane: 1, to: ZoomTo::On }, Arrange::RenameTab { pane: 1, name: None }, Arrange::Swap { pane: 1, with: 2 }] {
        assert!(!what.is_more(), "{what:?} was read by the first server that arranged");
    }
    for what in [Arrange::Equalize { pane: 1 }, Arrange::Park { pane: 1 }, Arrange::ReopenTab, Arrange::FocusToward { pane: 1, toward: Toward::Next }] {
        assert!(what.is_more(), "{what:?} needs a server that says arrange_more");
    }
}

#[test]
fn the_new_verbs_have_lines_in_the_usage_words_in_the_skill_and_rows_in_the_completions_and_the_two_that_are_a_persons_say_so() {
    for line in ["pane equalize ", "pane park ", "pane float ", "tab move ", "tab pin ", "tab unpin ", "tab reopen "] {
        assert!(USAGE.contains(&format!("       cursio {line}")), "the usage has no line for `{line}`");
    }
    let skill = SKILL_MARKDOWN.split_whitespace().collect::<Vec<_>>().join(" ");
    for part in ["`pane equalize [<pane>]`", "`pane park [<pane>]`", "`pane float [<pane>] [--on|--off]`", "`tab move [--pane <pane>] --left|--right|--up|--down`", "`tab pin [--pane <pane>]`", "`tab unpin [--pane <pane>]`"] {
        assert!(skill.contains(part), "the skill does not say {part}");
    }
    assert!(skill.contains("`cursio tab reopen` are the person's own commands"), "the skill does not say whose the two verbs are");
    let pane = crate::completions::VERBS.iter().find(|verb| verb.name == "pane").expect("pane");
    for word in ["equalize", "park", "float"] {
        assert!(pane.then.contains(&word), "the completions of `pane` do not offer {word}");
    }
    for flag in ["--next", "--previous"] {
        assert!(pane.flags.contains(&flag), "the completions of `pane` do not offer {flag}");
    }
    let tab_row = crate::completions::VERBS.iter().find(|verb| verb.name == "tab").expect("tab");
    for word in ["move", "pin", "unpin", "reopen"] {
        assert!(tab_row.then.contains(&word), "the completions of `tab` do not offer {word}");
    }
    for flag in ["--left", "--right", "--up", "--down"] {
        assert!(tab_row.flags.contains(&flag), "the completions of `tab` do not offer {flag}");
    }
    // A word of `tab` that is read before any server is asked: a way is wanted, and `nope` is told what the words of `tab` are.
    assert!(tab(&words("move")).expect_err("a way is wanted").contains("wants a way"));
    assert!(tab(&words("nope")).expect_err("a word that tab has not").contains("cursio tab move|pin|unpin|reopen"));
}
