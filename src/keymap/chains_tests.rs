//! The prefix and the key after it (`chains.rs`): what each press does to the wait, with a clock that is stepped by hand and never slept on, what the
//! file says of a key after the prefix, and what the hint lists.

use super::chains::{self, Armed, HOLD, Machine, SET, Step};
use super::chord::Chord;
use super::edit::{self, Token};
use super::table::row_of;
use crate::config::KeysConfig;
use std::time::{Duration, Instant};

fn with_prefix(prefix: &str) -> KeysConfig {
    KeysConfig { prefix: Some(prefix.to_string()), ..KeysConfig::default() }
}

fn keys(prefix: Option<&str>, rows: &[(&str, &[&str])]) -> KeysConfig {
    KeysConfig {
        prefix: prefix.map(str::to_string),
        rows: rows.iter().map(|(id, list)| (id.to_string(), list.iter().map(|word| word.to_string()).collect())).collect(),
        ..KeysConfig::default()
    }
}

fn armed() -> Armed {
    Armed::of(&with_prefix("ctrl-b"))
}

fn chord(word: &str) -> Chord {
    Chord::parse(word).unwrap_or_else(|| panic!("{word} is a key"))
}

fn ms(from: Instant, millis: u64) -> Instant {
    from + Duration::from_millis(millis)
}

fn run(step: Step) -> &'static str {
    match step {
        Step::Run(row) => row.id,
        other => panic!("not a command: {other:?}"),
    }
}

#[test]
fn with_no_prefix_nothing_is_heard_and_every_press_goes_on() {
    let armed = Armed::of(&KeysConfig::default());
    assert!(armed.prefix.is_none() && armed.chains.is_empty());
    let mut machine = Machine::default();
    let t0 = Instant::now();
    for word in ["ctrl-b", "c", "escape", "%"] {
        assert_eq!(machine.press(&chord(word), t0, &armed, true, None), Step::Pass, "{word}");
        assert!(!machine.waiting(t0));
    }
}

#[test]
fn the_prefix_waits_and_the_key_after_it_runs_the_command_and_both_presses_are_taken() {
    let (armed, t0) = (armed(), Instant::now());
    let mut machine = Machine::default();
    assert_eq!(machine.press(&chord("ctrl-b"), t0, &armed, true, None), Step::Wait);
    assert!(Step::Wait.takes() && machine.waiting(ms(t0, 10)));
    let step = machine.press(&chord("c"), ms(t0, 300), &armed, true, None);
    assert_eq!(run(step), "new-tab");
    assert!(step.takes(), "the second key is not typed into the program");
    assert!(!machine.waiting(ms(t0, 301)), "the wait is over once a command ran");
    // And the next `c` is the program's.
    assert_eq!(machine.press(&chord("c"), ms(t0, 400), &armed, true, None), Step::Pass);
}

#[test]
fn the_second_key_is_waited_for_one_and_a_half_seconds_and_not_a_moment_more() {
    let armed = armed();
    assert_eq!(HOLD, Duration::from_millis(1500));
    let t0 = Instant::now();
    let mut machine = Machine::default();
    machine.press(&chord("ctrl-b"), t0, &armed, true, None);
    assert!(machine.waiting(ms(t0, 1499)) && !machine.waiting(ms(t0, 1500)));
    assert_eq!(machine.ends(), Some(ms(t0, 1500)));
    assert_eq!(run(machine.press(&chord("n"), ms(t0, 1499), &armed, true, None)), "next-tab");
    // One that came late goes to the program as any key does.
    let mut late = Machine::default();
    late.press(&chord("ctrl-b"), t0, &armed, true, None);
    assert_eq!(late.press(&chord("n"), ms(t0, 1500), &armed, true, None), Step::Pass);
    assert_eq!(late.press(&chord("n"), ms(t0, 1600), &armed, true, None), Step::Pass);
}

#[test]
fn the_prefix_twice_gives_the_second_press_to_the_program_as_tmux_sends_its_prefix() {
    let (armed, t0) = (armed(), Instant::now());
    let mut machine = Machine::default();
    assert_eq!(machine.press(&chord("ctrl-b"), t0, &armed, true, None), Step::Wait);
    assert_eq!(machine.press(&chord("ctrl-b"), ms(t0, 100), &armed, true, None), Step::Pass, "the second one is the program's");
    assert!(!machine.waiting(ms(t0, 101)));
    // The third starts the wait again.
    assert_eq!(machine.press(&chord("ctrl-b"), ms(t0, 200), &armed, true, None), Step::Wait);
}

#[test]
fn escape_and_any_key_that_is_no_choice_end_the_wait_and_are_not_typed() {
    let (armed, t0) = (armed(), Instant::now());
    for word in ["escape", "q", "a", "ctrl-c", "enter", "cmd-t"] {
        let mut machine = Machine::default();
        machine.press(&chord("ctrl-b"), t0, &armed, true, None);
        let step = machine.press(&chord(word), ms(t0, 50), &armed, true, None);
        assert_eq!(step, Step::Cancel, "{word}");
        assert!(step.takes(), "{word} is not sent to the program");
        assert!(!machine.waiting(ms(t0, 51)));
        assert_eq!(machine.press(&chord("c"), ms(t0, 60), &armed, true, None), Step::Pass, "{word}: after it the keys are the program's again");
    }
}

#[test]
fn a_modifier_alone_neither_starts_nor_ends_the_wait() {
    let (armed, t0) = (armed(), Instant::now());
    let mut machine = Machine::default();
    for lone in ["shift", "control", "alt", "platform", "function"] {
        assert_eq!(machine.press(&Chord::new(Default::default(), lone), t0, &armed, true, None), Step::Pass, "{lone} before the prefix");
    }
    machine.press(&chord("ctrl-b"), t0, &armed, true, None);
    assert_eq!(machine.press(&Chord::new(Default::default(), "shift"), ms(t0, 20), &armed, true, None), Step::Pass);
    assert!(machine.waiting(ms(t0, 21)), "Shift on the way to a percent sign leaves the wait on");
    assert_eq!(run(machine.press(&chord("%"), ms(t0, 40), &armed, true, None)), "split-right");
}

#[test]
fn the_prefix_is_heard_in_a_terminal_only_and_the_second_key_wherever_the_wait_is_on() {
    let (armed, t0) = (armed(), Instant::now());
    let mut machine = Machine::default();
    assert_eq!(machine.press(&chord("ctrl-b"), t0, &armed, false, None), Step::Pass, "a Thread's field keeps its own control-B");
    assert!(!machine.waiting(ms(t0, 1)));
    machine.press(&chord("ctrl-b"), t0, &armed, true, None);
    assert_eq!(run(machine.press(&chord("c"), ms(t0, 10), &armed, false, None)), "new-tab");
}

#[test]
fn every_key_of_the_tmux_set_runs_its_command_by_the_key_that_arrives() {
    let armed = armed();
    let t0 = Instant::now();
    assert_eq!(SET.len(), 14);
    for (id, words) in SET {
        for word in *words {
            let key = word.strip_prefix("prefix ").expect("a key after the prefix");
            let mut machine = Machine::default();
            machine.press(&chord("ctrl-b"), t0, &armed, true, None);
            assert_eq!(run(machine.press(&chord(key), ms(t0, 5), &armed, true, None)), *id, "{id} by {key}");
        }
    }
    // A percent sign and a quotation mark arrive as the sign with no Shift, and by the Shift and the key under it as well.
    for (arrived, id) in [("shift-5", "split-right"), ("shift-'", "split-down"), ("%", "split-right"), ("\"", "split-down")] {
        let mut machine = Machine::default();
        machine.press(&chord("ctrl-b"), t0, &armed, true, None);
        assert_eq!(run(machine.press(&chord(arrived), ms(t0, 5), &armed, true, None)), id, "{arrived}");
    }
}

#[test]
fn a_key_a_person_gave_is_heard_in_place_of_the_one_the_table_gives_and_two_keys_for_one_command_both_run() {
    let armed = Armed::of(&keys(Some("ctrl-b"), &[("new-tab", &["cmd-t", "prefix t", "prefix w"])]));
    let t0 = Instant::now();
    for (key, ran) in [("t", Some("new-tab")), ("w", Some("new-tab")), ("c", None)] {
        let mut machine = Machine::default();
        machine.press(&chord("ctrl-b"), t0, &armed, true, None);
        let step = machine.press(&chord(key), ms(t0, 5), &armed, true, None);
        match ran {
            Some(id) => assert_eq!(run(step), id, "{key}"),
            None => assert_eq!(step, Step::Cancel, "{key}: the table's own `c` is replaced"),
        }
    }
}

#[test]
fn a_prefix_of_another_key_is_heard_as_that_key() {
    let armed = Armed::of(&with_prefix("ctrl-space"));
    let t0 = Instant::now();
    let mut machine = Machine::default();
    assert_eq!(machine.press(&chord("ctrl-b"), t0, &armed, true, None), Step::Pass);
    assert_eq!(machine.press(&chord("ctrl-space"), t0, &armed, true, None), Step::Wait);
    assert_eq!(run(machine.press(&chord("c"), ms(t0, 5), &armed, true, None)), "new-tab");
}

#[test]
fn the_hint_lists_each_command_once_with_its_key_and_the_arrows_are_one_line() {
    let choices = armed().choices();
    assert_eq!(choices.len(), SET.len() - 3, "the four ways of moving to a pane are one line: {choices:?}");
    let has = |keys: &str, words: &str| choices.iter().any(|choice| choice.keys == keys && choice.words == words);
    assert!(has("C", "New tab") && has("N", "Next tab") && has("P", "Previous tab") && has("%", "Split right") && has("\"", "Split down"));
    assert!(has("X", "Close pane") && has("Z", "Zoom pane") && has("O", "Next pane") && has(",", "Rename tab") && has("&", "Close tab"));
    assert!(has("\u{2191}\u{2193}\u{2190}\u{2192}", "Focus pane"), "{choices:?}");
    // Two keys for one command are listed on its line, and a prefix that is off lists nothing.
    let two = Armed::of(&keys(Some("ctrl-b"), &[("new-tab", &["prefix c", "prefix t"])]));
    assert!(two.choices().iter().any(|choice| choice.words == "New tab" && choice.keys == "C T"), "{:?}", two.choices());
    assert!(Armed::of(&KeysConfig::default()).choices().is_empty());
}

#[test]
fn a_key_after_the_prefix_is_a_word_of_the_file_and_the_prefix_is_not_in_it() {
    let token = Token::parse("prefix c").expect("a key after the prefix");
    assert!(token.is_chain() && token.unparse() == "prefix c");
    assert_eq!(Token::parse("  prefix   c").map(|token| token.unparse()), Some("prefix c".to_string()), "spaces round the words are not read");
    assert_eq!(Token::parse("prefix cmd-shift-c").map(|token| token.unparse()), Some("prefix cmd-shift-c".to_string()));
    assert_eq!(Token::parse("prefix"), None, "no key after it");
    assert_eq!(Token::parse("prefix ctrl-banana"), None);
    assert_eq!(Token::parse("prefix c d"), None, "two keys are no chain of two");
    assert_eq!(token.glyphs(), "Prefix C");
    assert_eq!(token.glyphs_after(Some(&chord("ctrl-b"))), "\u{2303}B C");
    assert_eq!(Token::parse("cmd-t").map(|token| token.glyphs_after(Some(&chord("ctrl-b")))), Some("\u{2318}T".to_string()));
}

#[test]
fn the_table_gives_a_command_its_key_after_the_prefix_only_while_a_prefix_is_set() {
    let new_tab = row_of("new-tab").expect("a command");
    let words = |keys: &KeysConfig| edit::tokens_of(new_tab, keys).iter().map(Token::unparse).collect::<Vec<_>>();
    assert_eq!(words(&KeysConfig::default()), ["cmd-t"], "no prefix: today's keys exactly");
    assert_eq!(words(&with_prefix("ctrl-b")), ["cmd-t", "prefix c"]);
    assert_eq!(words(&with_prefix("ctrl-a")), ["cmd-t", "prefix c"], "the keys after a prefix do not depend on which key it is");
    // A command the file names has what the file says, and no default key after the prefix.
    assert_eq!(words(&keys(Some("ctrl-b"), &[("new-tab", &["cmd-t"])])), ["cmd-t"]);
    // What the file keeps: a list that is the table's own, with the prefix on, leaves no line.
    let on = with_prefix("ctrl-b");
    let list = edit::tokens_of(new_tab, &on);
    assert_eq!(edit::stored(new_tab, &on, &list), None);
    assert!(edit::stored(new_tab, &KeysConfig::default(), &list).is_some(), "with no prefix the same list is a change");
    // A command that cannot be changed gets none, and one that tmux has no key for gets none.
    assert_eq!(edit::tokens_of(row_of("emoji-and-symbols").unwrap(), &on).len(), 1);
    assert_eq!(edit::tokens_of(row_of("copy").unwrap(), &on).len(), edit::tokens_of(row_of("copy").unwrap(), &KeysConfig::default()).len());
}

#[test]
fn a_prefix_that_is_no_key_turns_chains_off_and_is_told() {
    let bad = with_prefix("ctrl-banana");
    assert_eq!(chains::prefix_of(&bad), None);
    assert!(Armed::of(&bad).chains.is_empty());
    assert!(edit::problems(&bad).iter().any(|line| line.starts_with("keymap_prefix: \"ctrl-banana\" is not a key")));
}

#[test]
fn a_key_after_the_prefix_with_no_prefix_does_nothing_and_the_file_is_told_so() {
    let file = keys(None, &[("new-tab", &["cmd-t", "prefix c"])]);
    assert!(Armed::of(&file).chains.is_empty());
    let lines = edit::problems(&file);
    assert!(lines.iter().any(|line| line == "keys.new-tab: a key after the prefix, and keymap_prefix is not set: it does nothing"), "{lines:?}");
    // With the prefix set the same file is right.
    assert!(edit::problems(&keys(Some("ctrl-b"), &[("new-tab", &["cmd-t", "prefix c"])])).is_empty());
}

#[test]
fn two_commands_on_one_key_after_the_prefix_are_told_and_the_page_can_ask_who_has_it() {
    let file = keys(Some("ctrl-b"), &[("close-pane", &["cmd-w", "prefix c"])]);
    let lines = edit::problems(&file);
    assert!(lines.iter().any(|line| line == "New tab and Close pane both have C after the prefix: only one of them runs"), "{lines:?}");
    let owner = edit::chain_taken_by(&file, row_of("zoom-pane").unwrap(), &chord("c")).map(|row| row.id);
    assert!(matches!(owner, Some("new-tab") | Some("close-pane")), "{owner:?}");
    assert_eq!(edit::chain_taken_by(&file, row_of("new-tab").unwrap(), &chord("q")), None);
    assert_eq!(edit::chain_taken_by(&with_prefix("ctrl-b"), row_of("new-tab").unwrap(), &chord("c")), None, "a command is not its own other");
}

#[test]
fn a_prefix_that_is_also_a_key_of_a_command_is_told() {
    let lines = edit::problems(&with_prefix("cmd-t"));
    assert!(lines.iter().any(|line| line == "\u{2318}T is the prefix and also a key of New tab: in a terminal pane the prefix is heard first"), "{lines:?}");
    assert!(edit::problems(&with_prefix("ctrl-b")).is_empty());
}

#[test]
fn a_press_is_the_prefix_by_its_key_and_by_its_twin_where_a_layout_is_known() {
    let prefix = chord("ctrl-b");
    assert!(chains::is_prefix(&prefix, &chord("ctrl-b"), None));
    assert!(!chains::is_prefix(&prefix, &chord("ctrl-a"), None) && !chains::is_prefix(&prefix, &chord("b"), None) && !chains::is_prefix(&prefix, &chord("cmd-b"), None));
    for (who, layout) in super::layout_fixtures_tests::nine() {
        assert!(chains::is_prefix(&prefix, &chord("ctrl-b"), Some(&layout)), "{who}");
        assert!(!chains::is_prefix(&prefix, &chord("ctrl-c"), Some(&layout)), "{who}");
    }
}
