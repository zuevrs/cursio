//! The rules and the keys of an agent's own file that a press on its page changes (`agent_page::allowed`, `agent_page::key_rows`, and the one writer of the settings sheet behind them): Cursor
//! Agent's rules, one line each with `Remove` and, under them, an `Undo` that puts the last one taken back; Cursor Agent's Vim keys and thinking and pi's theme and its hiding of thinking, one
//! row each in the group `Files`. Each window has the files of the agents in a home of the test's own, written in the shape that the agents' documents give, with a sign-in that is nobody's:
//! nothing of this computer's agents is read, written or run, and no rule is told to a script, in a name or in a line of the dump, by what it says.

use super::agent_page::{pick_open, the_page};
use super::keyboard_page::touch;
use super::*;
use std::path::Path;

/// Where Cursor Agent keeps its file, and where pi keeps its, under the home.
const CURSOR_AT: &str = ".cursor/cli-config.json";
const PI_AT: &str = ".pi/agent/settings.json";

/// Cursor Agent's file as its documents shape it: two rules allowed and one denied (each with a word that no name of the page has), its Vim keys off, and the sign-in that it keeps in the same
/// file, which is nobody's.
const CURSOR: &str = "{\n  \"permissions\": {\n    \"allow\": [\n      \"Shell(echo needle)\",\n      \"Read(src/needle/**)\"\n    ],\n    \"deny\": [\n      \"Shell(rm needle)\"\n    ]\n  },\n  \"editor\": {\n    \"vimMode\": false\n  },\n  \"authInfo\": {\n    \"email\": \"a@example.invalid\",\n    \"accessToken\": \"FAKE-SECRET-VALUE-0002\"\n  }\n}\n";

/// pi's file as its documents shape it: a key that no row writes, the theme, the hiding of thinking, and an object that nothing here touches.
const PI: &str = "{\n  \"defaultProvider\": \"anthropic\",\n  \"theme\": \"dark\",\n  \"hideThinkingBlock\": false,\n  \"compaction\": { \"enabled\": true }\n}\n";

fn names(boxes: &Drawn) -> Vec<&String> {
    boxes.0.keys().collect()
}

fn write_in(home: &Path, file: &str, text: &str) {
    let path = home.join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn read_in(home: &Path, file: &str) -> String {
    std::fs::read_to_string(home.join(file)).unwrap_or_default()
}

/// What the file holds, as a value: the keys and what is at them, whatever their order and their layout.
fn value_in(home: &Path, file: &str) -> serde_json::Value {
    serde_json::from_str(&read_in(home, file)).expect("the file is JSON")
}

/// The lines of the dump that begin with these words, without their indent.
fn lines_of(seen: &str, start: &str) -> Vec<String> {
    seen.lines().map(str::trim).filter(|line| line.starts_with(start)).map(str::to_string).collect()
}

fn line_of(seen: &str, start: &str) -> String {
    lines_of(seen, start).into_iter().next().unwrap_or_default()
}

/// A press on the chip of a menu, and on the entry of its list that has this word.
fn choose(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, menu: &str, entry: &str) -> Drawn {
    touch(cx, handle, view, &format!("select-{menu}"));
    click(cx, handle, &format!("{menu}-{entry}"));
    drawn(cx, handle)
}

/// The fold `The rules, one by one` is shut when the page opens: a press on it lists Cursor Agent's rules, each with `Remove`.
fn open_rules(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Drawn {
    touch(cx, handle, view, "settings-advanced-agent-rules");
    drawn(cx, handle)
}

#[gpui_kit::test]
fn cursors_rules_are_a_line_each_by_list_and_place_and_remove_takes_that_one_out_and_undo_puts_it_back_as_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, view, home) = the_page(cx, "agent-page-rules-remove", &[]);
    write_in(&home, CURSOR_AT, CURSOR);
    pick_open(cx, handle, &view, "cursor");
    let boxes = open_rules(cx, handle, &view);
    let seen = said(cx, &view);
    // A line for each rule, in the order of the file with the allowed ones first, by the kind that the rule says and with `Remove`; a script knows a line by its list and its place in the list.
    assert_eq!(lines_of(&seen, "allowed rule:"), ["allowed rule: allow | Shell | remove", "allowed rule: allow | Read | remove", "allowed rule: deny | Shell | remove"], "{seen}");
    for name in ["agent-page-rule-allow-0", "agent-page-rule-allow-1", "agent-page-rule-deny-0"] {
        assert!(boxes.has(name) && boxes.has(&format!("{name}-remove")), "{name}: {:?}", names(&boxes));
    }
    // What a rule says is in no name and in no line of the dump, and the sign-in that the agent keeps in the same file is nowhere on the page.
    assert!(boxes.0.keys().all(|name| !name.contains("needle") && !name.to_lowercase().contains("authinfo")), "{:?}", names(&boxes));
    assert!(!seen.contains("needle") && !seen.contains("FAKE-SECRET") && !seen.contains("a@example.invalid") && !seen.contains("authInfo"), "{seen}");

    // A press on `Remove` takes that rule out of that list, and every other byte of the file stays where it was.
    touch(cx, handle, &view, "agent-page-rule-allow-0-remove");
    assert_eq!(read_in(&home, CURSOR_AT), CURSOR.replacen("      \"Shell(echo needle)\",\n", "", 1), "that rule is gone and nothing else is");
    let after = drawn(cx, handle);
    assert!(after.has("agent-page-rules-done") && after.has("agent-page-rules-undo"), "{:?}", names(&after));
    assert_eq!(lines_of(&said(cx, &view), "allowed rule:"), ["allowed rule: allow | Read | remove", "allowed rule: deny | Shell | remove"], "the page says what the file holds now");

    // `Undo` puts it back where it stood: the file is the file that it was.
    touch(cx, handle, &view, "agent-page-rules-undo");
    assert_eq!(read_in(&home, CURSOR_AT), CURSOR, "the file is as it was before the press");
    let back = drawn(cx, handle);
    assert!(back.has("agent-page-rules-done") && !back.has("agent-page-rules-undo"), "it says it was put back and has no second Undo: {:?}", names(&back));
    assert_eq!(lines_of(&said(cx, &view), "allowed rule:").len(), 3, "{}", said(cx, &view));
}

#[gpui_kit::test]
fn two_rules_taken_out_one_after_the_other_come_back_by_two_presses_on_undo_the_last_taken_first(cx: &mut TestAppContext) {
    let (_guard, handle, view, home) = the_page(cx, "agent-page-rules-two", &[]);
    write_in(&home, CURSOR_AT, CURSOR);
    pick_open(cx, handle, &view, "cursor");
    open_rules(cx, handle, &view);
    // The second press takes the rule that stands first now, and the first rule's way back is still there.
    touch(cx, handle, &view, "agent-page-rule-allow-0-remove");
    touch(cx, handle, &view, "agent-page-rule-allow-0-remove");
    let emptied = value_in(&home, CURSOR_AT);
    assert_eq!(emptied["permissions"]["allow"], serde_json::json!([]), "both are out of the list");
    assert_eq!(emptied["permissions"]["deny"], serde_json::json!(["Shell(rm needle)"]), "the other list is as it was");
    assert!(drawn(cx, handle).has("agent-page-rules-undo"));

    // The first press on Undo puts back the rule that was taken last, and one is still out, so the line still says Undo.
    touch(cx, handle, &view, "agent-page-rules-undo");
    assert_eq!(value_in(&home, CURSOR_AT)["permissions"]["allow"], serde_json::json!(["Read(src/needle/**)"]));
    assert!(drawn(cx, handle).has("agent-page-rules-undo"), "one rule is still out");

    // The second puts the first back, and the file is the file that it was.
    touch(cx, handle, &view, "agent-page-rules-undo");
    assert_eq!(read_in(&home, CURSOR_AT), CURSOR);
    let back = drawn(cx, handle);
    assert!(back.has("agent-page-rules-done") && !back.has("agent-page-rules-undo"), "{:?}", names(&back));
}

#[gpui_kit::test]
fn a_rule_that_stands_in_both_lists_leaves_the_list_that_was_pressed_and_not_the_other(cx: &mut TestAppContext) {
    let (_guard, handle, view, home) = the_page(cx, "agent-page-rules-both", &[]);
    write_in(&home, CURSOR_AT, &CURSOR.replace("\"Shell(rm needle)\"", "\"Shell(echo needle)\""));
    pick_open(cx, handle, &view, "cursor");
    open_rules(cx, handle, &view);
    touch(cx, handle, &view, "agent-page-rule-deny-0-remove");
    let value = value_in(&home, CURSOR_AT);
    assert_eq!(value["permissions"]["deny"], serde_json::json!([]), "it left the list that was pressed");
    assert_eq!(value["permissions"]["allow"], serde_json::json!(["Shell(echo needle)", "Read(src/needle/**)"]), "and stays in the other");
    assert_eq!(lines_of(&said(cx, &view), "allowed rule:"), ["allowed rule: allow | Shell | remove", "allowed rule: allow | Read | remove"], "{}", said(cx, &view));
}

#[gpui_kit::test]
fn a_rule_that_another_program_took_out_meanwhile_is_said_to_be_gone_and_nothing_is_written(cx: &mut TestAppContext) {
    let (_guard, handle, view, home) = the_page(cx, "agent-page-rules-gone", &[]);
    write_in(&home, CURSOR_AT, CURSOR);
    pick_open(cx, handle, &view, "cursor");
    open_rules(cx, handle, &view);
    // The agent writes its file while the page stands: the rule of the first line is not in it any more.
    let meanwhile = CURSOR.replacen("      \"Shell(echo needle)\",\n", "", 1);
    write_in(&home, CURSOR_AT, &meanwhile);
    touch(cx, handle, &view, "agent-page-rule-allow-0-remove");
    assert_eq!(read_in(&home, CURSOR_AT), meanwhile, "what the other program wrote is not touched, and the rule that stands now is not taken in place of the one that was pressed");
    let after = drawn(cx, handle);
    assert!(after.has("agent-page-rules-absent") && !after.has("agent-page-rules-undo") && !after.has("agent-page-rules-done"), "{:?}", names(&after));
    // The page says what the file holds now.
    assert_eq!(lines_of(&said(cx, &view), "allowed rule:"), ["allowed rule: allow | Read | remove", "allowed rule: deny | Shell | remove"], "{}", said(cx, &view));
}

#[gpui_kit::test]
fn a_rule_that_is_long_or_has_a_line_end_in_it_is_taken_out_by_what_it_says_whole(cx: &mut TestAppContext) {
    let (_guard, handle, view, home) = the_page(cx, "agent-page-rules-long", &[]);
    // The first rule is cut where the page draws it, and the second has a line end in it that the page spells out: `Remove` has the whole of each, as the file has it.
    let long = format!("Shell({})", "x".repeat(300));
    let text = format!("{{\n  \"permissions\": {{\n    \"allow\": [\n      \"{long}\",\n      \"Shell(two\\nlines)\"\n    ]\n  }}\n}}\n");
    write_in(&home, CURSOR_AT, &text);
    pick_open(cx, handle, &view, "cursor");
    open_rules(cx, handle, &view);
    assert_eq!(lines_of(&said(cx, &view), "allowed rule:"), ["allowed rule: allow | Shell | remove", "allowed rule: allow | Shell | remove"], "{}", said(cx, &view));
    touch(cx, handle, &view, "agent-page-rule-allow-1-remove");
    assert_eq!(read_in(&home, CURSOR_AT), text.replacen(",\n      \"Shell(two\\nlines)\"", "", 1), "the rule with the line end is the one that went");
    touch(cx, handle, &view, "agent-page-rule-allow-0-remove");
    assert_eq!(value_in(&home, CURSOR_AT)["permissions"]["allow"], serde_json::json!([]), "and the long one");
}

#[gpui_kit::test]
fn a_file_that_another_program_broke_meanwhile_is_not_written_and_the_line_says_why_with_nothing_of_the_file(cx: &mut TestAppContext) {
    let (_guard, handle, view, home) = the_page(cx, "agent-page-rules-refused", &[]);
    write_in(&home, CURSOR_AT, CURSOR);
    pick_open(cx, handle, &view, "cursor");
    open_rules(cx, handle, &view);
    // The file is whole when the page reads it and is not when the person presses: the writer refuses, the file is as the other program left it, and what the line says has no word of it.
    let broken = "{\"permissions\": {\"allow\": [\"Shell(echo needle)\"\n";
    write_in(&home, CURSOR_AT, broken);
    touch(cx, handle, &view, "agent-page-rule-allow-0-remove");
    assert_eq!(read_in(&home, CURSOR_AT), broken, "a file that is not valid is not touched");
    let after = drawn(cx, handle);
    assert!(after.has("agent-page-rules-refused") && !after.has("agent-page-rules-undo") && !after.has("agent-page-rules-done"), "{:?}", names(&after));
    assert!(!said(cx, &view).contains("needle"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn a_folder_with_no_file_gets_the_file_by_the_first_press_and_no_folder_is_made_where_there_is_none(cx: &mut TestAppContext) {
    let (_guard, handle, view, home) = the_page(cx, "agent-page-keys-no-file", &[]);
    // No folder of Cursor Agent here: its keys are said as words, nothing is a switch, and looking at the page makes nothing.
    let boxes = pick_open(cx, handle, &view, "cursor");
    assert!(!boxes.has("agent-page-key-vim") && boxes.has("agent-page-key-vim-value"), "{:?}", names(&boxes));
    assert_eq!(line_of(&said(cx, &view), "key vim:"), "key vim: said Off | Cursor Agent\u{2019}s own default", "{}", said(cx, &view));
    assert!(!home.join(".cursor").exists(), "no folder is made by a look");
    // pi's folder is here and its file is not: the keys are switches, and the first press makes the file with that one key in it.
    std::fs::create_dir_all(home.join(".pi/agent")).unwrap();
    let boxes = pick_open(cx, handle, &view, "pi");
    assert!(boxes.has("agent-page-key-hide-thinking"), "{:?}", names(&boxes));
    assert!(!home.join(PI_AT).exists());
    touch(cx, handle, &view, "agent-page-key-hide-thinking");
    assert_eq!(value_in(&home, PI_AT), serde_json::json!({ "hideThinkingBlock": true }), "the file is made, with the key that was pressed and no other");
    assert!(drawn(cx, handle).has("agent-page-hide-thinking-undo"));
    assert!(!home.join(".cursor").exists(), "and nothing was made for the other agent");
}

#[gpui_kit::test]
fn a_file_with_a_comment_lists_no_rule_and_says_why_and_a_press_on_its_switch_is_refused_and_leaves_it_as_it_is(cx: &mut TestAppContext) {
    let (_guard, handle, view, home) = the_page(cx, "agent-page-rules-comment", &[]);
    let commented = "{\n  // a note\n  \"permissions\": {\"allow\": [\"Shell(echo needle)\"]},\n  \"editor\": {\"vimMode\": false}\n}\n";
    write_in(&home, CURSOR_AT, commented);
    pick_open(cx, handle, &view, "cursor");
    let boxes = open_rules(cx, handle, &view);
    // The agent reads the file and the page says what it has, but it takes no rule out of a file that it would have to rewrite: it says so, and has no line and no `Remove`.
    assert!(said(cx, &view).contains("    allowed rules: not listed\n"), "{}", said(cx, &view));
    assert!(boxes.has("agent-page-rules-not-listed"), "{:?}", names(&boxes));
    assert!(boxes.0.keys().all(|name| !name.starts_with("agent-page-rule-")), "{:?}", names(&boxes));
    // A press on a switch of the same file is refused by the writer: the file is as it was, and the row says why and has no Undo.
    touch(cx, handle, &view, "agent-page-key-vim");
    assert_eq!(read_in(&home, CURSOR_AT), commented, "a file that is not strict JSON is not written over");
    let after = drawn(cx, handle);
    assert!(after.has("agent-page-vim-refused") && !after.has("agent-page-vim-undo") && !after.has("agent-page-vim-done"), "{:?}", names(&after));
}

#[gpui_kit::test]
fn a_file_that_cannot_be_read_lists_no_rule_and_its_keys_are_only_said_and_nothing_is_a_switch(cx: &mut TestAppContext) {
    let (_guard, handle, view, home) = the_page(cx, "agent-page-rules-broken", &[]);
    let broken = "{\n  \"editor\": {\n    \"vimMode\": false\n  \"other\": 1\n}\n";
    write_in(&home, CURSOR_AT, broken);
    let boxes = pick_open(cx, handle, &view, "cursor");
    assert!(boxes.0.keys().all(|name| !name.starts_with("agent-page-rule-") && name != "agent-page-rules-not-listed"), "{:?}", names(&boxes));
    // The value is not known, so it is not said to be the agent's own default: it is said to be unknown, with why, and the switches are not offered.
    assert!(!boxes.has("agent-page-key-vim") && !boxes.has("agent-page-key-thinking"), "{:?}", names(&boxes));
    assert!(boxes.has("agent-page-key-vim-value") && boxes.has("agent-page-key-thinking-value"), "{:?}", names(&boxes));
    let seen = said(cx, &view);
    assert!(line_of(&seen, "key vim:").starts_with("key vim: said Unknown | ~/.cursor/cli-config.json cannot be read"), "{seen}");
    assert_eq!(read_in(&home, CURSOR_AT), broken);
}

#[gpui_kit::test]
fn cursors_vim_keys_and_thinking_are_switches_that_each_write_their_one_key_and_undo_puts_it_back(cx: &mut TestAppContext) {
    let (_guard, handle, view, home) = the_page(cx, "agent-page-keys-cursor", &[]);
    write_in(&home, CURSOR_AT, CURSOR);
    let boxes = pick_open(cx, handle, &view, "cursor");
    let seen = said(cx, &view);
    // Vim keys are off in the file; the thinking is not in it, which is the agent's own default (off): the row says where each value comes from.
    assert_eq!(line_of(&seen, "key vim:"), "key vim: switch off | saved in ~/.cursor/cli-config.json", "{seen}");
    assert_eq!(line_of(&seen, "key thinking:"), "key thinking: switch off | Cursor Agent\u{2019}s own default", "{seen}");
    for name in ["agent-page-key-vim", "agent-page-key-thinking"] {
        assert!(boxes.has(name) && boxes.has(&format!("{name}-row")), "{name}: {:?}", names(&boxes));
    }

    // Vim keys: the one value is changed where it stands.
    touch(cx, handle, &view, "agent-page-key-vim");
    assert_eq!(read_in(&home, CURSOR_AT), CURSOR.replacen("\"vimMode\": false", "\"vimMode\": true", 1), "one value changed, every other byte as it was");
    let after = drawn(cx, handle);
    assert!(after.has("agent-page-vim-done") && after.has("agent-page-vim-undo"), "{:?}", names(&after));
    assert_eq!(line_of(&said(cx, &view), "key vim:"), "key vim: switch on | saved in ~/.cursor/cli-config.json", "the row says what the file holds, read again");

    // Thinking: the key is added, and everything that the file held is where it was, the sign-in with it.
    touch(cx, handle, &view, "agent-page-key-thinking");
    let mut expected: serde_json::Value = serde_json::from_str(CURSOR).unwrap();
    expected["editor"]["vimMode"] = serde_json::json!(true);
    expected["display"] = serde_json::json!({ "showThinkingBlocks": true });
    assert_eq!(value_in(&home, CURSOR_AT), expected);
    assert!(read_in(&home, CURSOR_AT).contains("FAKE-SECRET-VALUE-0002"), "the sign-in is where it was");
    let both = drawn(cx, handle);
    assert!(both.has("agent-page-vim-undo") && both.has("agent-page-thinking-undo"), "each key has its own way back: {:?}", names(&both));

    // The Undo of one key leaves the other as it is.
    touch(cx, handle, &view, "agent-page-vim-undo");
    let value = value_in(&home, CURSOR_AT);
    assert_eq!(value["editor"]["vimMode"], serde_json::json!(false));
    assert_eq!(value["display"]["showThinkingBlocks"], serde_json::json!(true));
    touch(cx, handle, &view, "agent-page-thinking-undo");
    assert_eq!(read_in(&home, CURSOR_AT), CURSOR, "both put back: the file is as it was, and the object that the thinking made is gone with it");
}

#[gpui_kit::test]
fn pis_theme_is_a_menu_that_writes_its_word_or_takes_the_key_out_and_its_hiding_of_thinking_is_a_switch(cx: &mut TestAppContext) {
    let (_guard, handle, view, home) = the_page(cx, "agent-page-keys-pi", &[]);
    write_in(&home, PI_AT, PI);
    let boxes = pick_open(cx, handle, &view, "pi");
    let seen = said(cx, &view);
    assert_eq!(line_of(&seen, "key theme:"), "key theme: menu Dark | saved in ~/.pi/agent/settings.json | Default, System, Dark, Light", "{seen}");
    assert_eq!(line_of(&seen, "key hide_thinking:"), "key hide_thinking: switch off | saved in ~/.pi/agent/settings.json", "{seen}");
    assert!(boxes.has("select-agent-page-key-theme") && boxes.has("agent-page-key-hide-thinking"), "{:?}", names(&boxes));

    // A press on the entry that is lit changes nothing: no write, and no line of what was done.
    choose(cx, handle, &view, "agent-page-key-theme", "dark");
    assert_eq!(read_in(&home, PI_AT), PI);
    assert!(!drawn(cx, handle).has("agent-page-theme-done"));

    // Another word is written where the word stands, and Undo gives the old one back as it was spelled.
    let after = choose(cx, handle, &view, "agent-page-key-theme", "light");
    assert_eq!(read_in(&home, PI_AT), PI.replacen("\"theme\": \"dark\"", "\"theme\": \"light\"", 1), "one word changed, every other byte as it was");
    assert!(after.has("agent-page-theme-done") && after.has("agent-page-theme-undo"), "{:?}", names(&after));
    assert!(line_of(&said(cx, &view), "key theme:").starts_with("key theme: menu Light | saved in ~/.pi/agent/settings.json"), "{}", said(cx, &view));
    touch(cx, handle, &view, "agent-page-theme-undo");
    assert_eq!(read_in(&home, PI_AT), PI);

    // The entry `Default` takes the key out and nothing else; the row says that pi is on its own again.
    choose(cx, handle, &view, "agent-page-key-theme", "default");
    assert_eq!(read_in(&home, PI_AT), PI.replacen("  \"theme\": \"dark\",\n", "", 1));
    assert!(line_of(&said(cx, &view), "key theme:").starts_with("key theme: menu Default | "), "{}", said(cx, &view));
    // Undo writes the word again, so the key comes back, and what every key holds is what it held.
    touch(cx, handle, &view, "agent-page-theme-undo");
    assert_eq!(value_in(&home, PI_AT), serde_json::from_str::<serde_json::Value>(PI).unwrap());

    // The switch writes its one key where it stands, and Undo puts it back.
    touch(cx, handle, &view, "agent-page-key-hide-thinking");
    assert!(read_in(&home, PI_AT).contains("\"hideThinkingBlock\": true"), "{}", read_in(&home, PI_AT));
    assert!(drawn(cx, handle).has("agent-page-hide-thinking-undo"));
    touch(cx, handle, &view, "agent-page-hide-thinking-undo");
    assert_eq!(value_in(&home, PI_AT), serde_json::from_str::<serde_json::Value>(PI).unwrap());
}

#[gpui_kit::test]
fn a_theme_of_a_persons_own_is_said_as_the_file_spells_it_and_stays_until_a_word_is_picked_and_undo_gives_it_back(cx: &mut TestAppContext) {
    let (_guard, handle, view, home) = the_page(cx, "agent-page-keys-pi-own", &[]);
    let own = PI.replacen("\"dark\"", "\"my-theme\"", 1);
    write_in(&home, PI_AT, &own);
    pick_open(cx, handle, &view, "pi");
    let line = line_of(&said(cx, &view), "key theme:");
    assert!(line.starts_with("key theme: menu ") && line.contains("my-theme") && line.ends_with("| Default, System, Dark, Light"), "no entry is lit and the chip says the word as the file has it: {line}");
    assert_eq!(read_in(&home, PI_AT), own, "looking at it changes nothing");
    choose(cx, handle, &view, "agent-page-key-theme", "system");
    assert_eq!(read_in(&home, PI_AT), own.replacen("\"my-theme\"", "\"system\"", 1));
    touch(cx, handle, &view, "agent-page-theme-undo");
    assert_eq!(read_in(&home, PI_AT), own, "the theme of the person's own is back as it was spelled");
}

#[gpui_kit::test]
fn an_agent_whose_card_marks_no_such_key_has_no_row_for_one_and_no_remove_for_a_rule(cx: &mut TestAppContext) {
    let (_guard, handle, view, home) = the_page(cx, "agent-page-keys-others", &[]);
    // Claude Code's rules are counted and never listed; its file is not written by the page, and nor are Codex's and Gemini's beyond the rows of how they start.
    let claude = "{\"permissions\": {\"allow\": [\"Bash(needle)\"], \"deny\": [\"Bash(rm needle)\"]}, \"model\": \"opus-x\"}\n";
    write_in(&home, ".claude/settings.json", claude);
    for agent in ["claude", "codex", "gemini"] {
        let boxes = pick_open(cx, handle, &view, agent);
        assert!(boxes.0.keys().all(|name| !name.starts_with("agent-page-key-") && !name.starts_with("agent-page-rule-") && !name.ends_with("-remove") && !name.contains("needle")), "{agent}: {:?}", names(&boxes));
        let seen = said(cx, &view);
        assert!(!seen.contains("    key ") && !seen.contains("allowed rule:"), "{agent}: {seen}");
    }
    assert_eq!(read_in(&home, ".claude/settings.json"), claude, "nothing was written");
}
