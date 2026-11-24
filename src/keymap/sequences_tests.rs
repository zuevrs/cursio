//! Two or three chords one after another (`edit::Token::Sequence`, `chains::Machine`; k1 of `build184`): how the file's words are read and refused, how
//! the wait moves over a clock that is stepped by hand and never slept on, what is given back when a sequence is not finished, what the hint lists, and
//! that no key the table gives is a sequence, so that a file that says nothing hears every key as it did.

use super::chains::{Armed, Broken, HOLD, Machine, SET, Step};
use super::chord::Chord;
use super::edit::{self, SEQUENCE_MOST, Token};
use super::live;
use super::table::{ROWS, row_of};
use crate::config::KeysConfig;
use std::time::{Duration, Instant};

fn keys(prefix: Option<&str>, rows: &[(&str, &[&str])]) -> KeysConfig {
    KeysConfig {
        prefix: prefix.map(str::to_string),
        rows: rows.iter().map(|(id, list)| (id.to_string(), list.iter().map(|word| word.to_string()).collect())).collect(),
        ..KeysConfig::default()
    }
}

fn chord(word: &str) -> Chord {
    Chord::parse(word).unwrap_or_else(|| panic!("{word} is a key"))
}

fn chords(words: &[&str]) -> Vec<Chord> {
    words.iter().map(|word| chord(word)).collect()
}

fn ms(from: Instant, millis: u64) -> Instant {
    from + Duration::from_millis(millis)
}

fn sequence(word: &str) -> Vec<Chord> {
    match Token::parse(word) {
        Some(Token::Sequence(chords)) => chords,
        other => panic!("{word} is a sequence, not {other:?}"),
    }
}

/// A wait over a table of keys, pressed by hand at the times a test names (milliseconds from the start).
struct Hand {
    armed: Armed,
    machine: Machine,
    t0: Instant,
}

impl Hand {
    fn new(keys: &KeysConfig) -> Hand {
        Hand { armed: Armed::of(keys), machine: Machine::default(), t0: Instant::now() }
    }

    /// A press at `at` ms, in a terminal pane or not: what the wait gave back first, and what the press did.
    fn press_in(&mut self, word: &str, at: u64, terminal: bool) -> (Option<Broken>, Step) {
        self.machine.advance(&chord(word), ms(self.t0, at), &self.armed, terminal, None)
    }

    fn press(&mut self, word: &str, at: u64) -> (Option<Broken>, Step) {
        self.press_in(word, at, false)
    }

    /// The wait settled by a timer at `at` ms.
    fn settle(&mut self, at: u64) -> Option<Broken> {
        self.machine.settle(ms(self.t0, at), &self.armed, None)
    }
}

fn runs(step: Step) -> &'static str {
    match step {
        Step::Run(row) => row.id,
        other => panic!("not a command: {other:?}"),
    }
}

/// Two sequences of the file that start with the same chord, and the one that is the start of a third: the keys of most tests.
fn two() -> KeysConfig {
    keys(None, &[("new-tab", &["ctrl-g>t"]), ("close-pane", &["ctrl-g>x"]), ("zoom-pane", &["ctrl-g>x>z"])])
}

// ---- the words of the file --------------------------------------------------------------------------------------------------------------

#[test]
fn a_word_of_two_or_three_whole_chords_joined_by_a_greater_than_sign_is_a_sequence() {
    for (word, written, drawn, count) in [
        ("ctrl-a>c", "ctrl-a>c", "\u{2303}A C", 2),
        ("cmd-k>cmd-s", "cmd-k>cmd-s", "\u{2318}K \u{2318}S", 2),
        ("cmd-shift-k>cmd-shift-s>t", "cmd-shift-k>cmd-shift-s>t", "\u{21e7}\u{2318}K \u{21e7}\u{2318}S T", 3),
        ("ctrl-a > c", "ctrl-a>c", "\u{2303}A C", 2),
        (" ctrl-a>c ", "ctrl-a>c", "\u{2303}A C", 2),
        ("cmd-alt-k>cmd-alt-s", "alt-cmd-k>alt-cmd-s", "\u{2325}\u{2318}K \u{2325}\u{2318}S", 2),
    ] {
        let token = Token::parse(word).unwrap_or_else(|| panic!("{word} is a key"));
        assert!(token.is_sequence() && !token.is_chain(), "{word}");
        assert_eq!(token.unparse(), written, "{word}");
        assert_eq!(token.glyphs(), drawn, "{word}");
        assert_eq!(sequence(word).len(), count, "{word}");
        assert_eq!(Token::parse(&token.unparse()), Some(token), "{word}: what the file keeps is read back as it was");
    }
    assert_eq!(SEQUENCE_MOST, 3);
}

#[test]
fn a_greater_than_sign_is_a_key_too_and_a_joint_only_where_a_whole_chord_stands_before_it() {
    // One chord: the sign alone, and the sign under Command.
    assert_eq!(Token::parse(">"), Some(Token::Chord(chord(">"))));
    assert_eq!(Token::parse("cmd->"), Some(Token::Chord(chord("cmd->"))));
    // The sign as the key of a chord in a sequence, at the end and at the start.
    assert_eq!(sequence("a>>"), chords(&["a", ">"]));
    assert_eq!(sequence(">>a"), chords(&[">", "a"]));
    assert_eq!(sequence(">>>"), chords(&[">", ">"]));
    assert_eq!(sequence("cmd->>cmd-->x"), chords(&["cmd->", "cmd--", "x"]));
    // Where no whole chord stands before a sign, or none after one, it is no sequence.
    for word in ["a>", ">>", "a>>b", "a> >b", "cmd->b", "a>b>", ">a>b>"] {
        assert_eq!(Token::parse(word), None, "{word}");
    }
}

#[test]
fn every_two_or_three_of_a_hostile_set_of_chords_is_read_back_as_it_was_written() {
    let set = ["a", ">", "-", "cmd->", "cmd--", "ctrl-a", "shift-5", "%", "space", "ctrl-shift->", "escape", "f5"];
    let mut count = 0;
    for first in set {
        for second in set {
            for third in std::iter::once(None).chain(set.iter().map(Some)) {
                let held: Vec<Chord> = [Some(first), Some(second), third.copied()].into_iter().flatten().map(chord).collect();
                let token = Token::Sequence(held.clone());
                let word = token.unparse();
                assert_eq!(Token::parse(&word), Some(token), "{word}");
                assert_eq!(sequence(&word), held, "{word}");
                count += 1;
            }
        }
    }
    assert_eq!(count, set.len() * set.len() * (set.len() + 1));
}

#[test]
fn a_word_that_is_a_prefix_chain_or_a_double_tap_is_not_read_as_a_sequence() {
    assert!(Token::parse("prefix c").is_some_and(|token| token.is_chain()));
    assert_eq!(Token::parse("prefix c>d"), None, "after the prefix there is one key");
    assert!(Token::parse("double-cmd").is_some_and(|token| token.is_double()));
    assert_eq!(Token::parse("double-cmd>c"), None);
}

#[test]
fn a_sequence_of_more_than_three_chords_or_of_words_that_are_no_keys_is_left_out_and_told() {
    for word in ["a>b>c>d", "ctrl-a>b>c>d>e"] {
        assert_eq!(Token::parse(word), None, "{word}");
        assert!(Token::too_long(word).is_some_and(|count| count > SEQUENCE_MOST), "{word}");
    }
    let lines = edit::problems(&keys(None, &[("new-tab", &["ctrl-a>b>c>d", "ctrl-banana>c", "ctrl-a>", "cmd-t"])]));
    assert!(lines.contains(&"keys.new-tab: \"ctrl-a>b>c>d\" is 4 chords one after another and a sequence has at most 3: it is left out".to_string()), "{lines:?}");
    assert!(lines.contains(&"keys.new-tab: \"ctrl-banana>c\" is not a key (they are written like cmd-shift-p): it is left out".to_string()), "{lines:?}");
    assert!(lines.contains(&"keys.new-tab: \"ctrl-a>\" is not a key (they are written like cmd-shift-p): it is left out".to_string()), "{lines:?}");
    assert_eq!(lines.len(), 3, "the key that is right is not told: {lines:?}");
    // The commands and keys that are right still work: the word that is left out is not one of the command's keys.
    let row = row_of("new-tab").unwrap();
    let held = edit::tokens_of(row, &keys(None, &[("new-tab", &["ctrl-a>b>c>d", "ctrl-g>t"])]));
    assert_eq!(held.iter().map(Token::unparse).collect::<Vec<_>>(), ["ctrl-g>t"]);
}

#[test]
fn an_entry_that_types_a_key_takes_single_chords_and_a_sequence_is_told_to_be_more() {
    let lines = edit::problems(&keys(None, &[("send-ctrl-u", &["ctrl-g>u"])]));
    assert!(lines.iter().any(|line| line.contains("\"ctrl-g>u\" is more than one chord")), "{lines:?}");
}

// ---- what the file may hold ----------------------------------------------------------------------------------------------------------------

#[test]
fn a_chord_that_starts_a_longer_key_is_allowed_and_so_is_a_sequence_that_another_goes_on_from() {
    // `ctrl-o` alone and `ctrl-o>t`; `ctrl-o>x` and `ctrl-o>x>z`: nothing in the file is wrong, and the words of the page tell nothing.
    // Mended to the new fact (b3565): this said `ctrl-g`, which Go to line has in the viewer of a file, so Next tab on it was told as a clash.
    let file = keys(None, &[("next-tab", &["ctrl-o"]), ("new-tab", &["ctrl-o>t"]), ("close-pane", &["ctrl-o>x"]), ("zoom-pane", &["ctrl-o>x>z"])]);
    assert_eq!(edit::problems(&file), Vec::<String>::new());
    let armed = Armed::of(&file);
    assert_eq!(armed.sequences.len(), 3);
    assert!(!armed.is_idle());
}

#[test]
fn the_same_sequence_on_two_commands_is_told_and_a_sequence_on_a_chain_is_the_same_path() {
    let lines = edit::problems(&keys(None, &[("new-tab", &["ctrl-g>t"]), ("close-pane", &["ctrl-g>t"])]));
    assert_eq!(lines, ["New tab and Close pane both have \u{2303}G T: only one of them runs"]);
    // The key after the prefix is the prefix and a key: `ctrl-b>c` is `prefix c` as the wait sees them.
    let lines = edit::problems(&keys(Some("ctrl-b"), &[("close-pane", &["cmd-w", "ctrl-b>c"])]));
    assert!(lines.contains(&"New tab and Close pane both have \u{2303}B C: only one of them runs".to_string()), "{lines:?}");
    // The same sequence twice in one command's list is one (as the same chord twice is); two sequences that differ in one chord are two.
    let held = edit::tokens_of(row_of("new-tab").unwrap(), &keys(None, &[("new-tab", &["ctrl-g>t", "ctrl-g > t", "ctrl-g>y"])]));
    assert_eq!(held.len(), 2);
    assert_eq!(edit::problems(&keys(None, &[("new-tab", &["ctrl-g>t", "ctrl-g > t", "ctrl-g>y"])])), Vec::<String>::new());
    // A key that is bound with Shift and the one that is the sign are the same key: `ctrl-g>shift-5` and `ctrl-g>%`.
    let lines = edit::problems(&keys(None, &[("new-tab", &["ctrl-g>shift-5"]), ("close-pane", &["ctrl-g>%"])]));
    assert_eq!(lines, ["New tab and Close pane both have \u{2303}G %: only one of them runs"], "{lines:?}");
}

#[test]
fn a_sequence_that_starts_with_a_key_a_shell_uses_says_what_it_costs_a_program_in_a_pane() {
    let costly = Token::parse("ctrl-a>c").unwrap();
    let said = edit::care(&costly).expect("a shell uses control-A");
    assert!(said.starts_with("\u{2303}A starts a sequence"), "{said}");
    assert!(edit::care(&Token::parse("cmd-k>cmd-s").unwrap()).is_none(), "a Command chord is the window's");
    assert!(edit::care(&Token::parse("g>g").unwrap()).is_some(), "a plain letter would wait on every letter typed");
    assert!(edit::care(&Token::parse("f5>f6").unwrap()).is_none(), "a function key is the window's when it is not the program's");
}

// ---- the wait ----------------------------------------------------------------------------------------------------------------------------

#[test]
fn two_chords_run_the_command_on_the_second_and_both_presses_are_taken() {
    let mut hand = Hand::new(&two());
    assert_eq!(hand.press("ctrl-g", 0), (None, Step::Wait));
    assert!(hand.machine.waiting(ms(hand.t0, 10)));
    assert_eq!(hand.machine.typed(), chords(&["ctrl-g"]));
    let (given, step) = hand.press("t", 300);
    assert_eq!((given, runs(step)), (None, "new-tab"));
    assert!(step.takes() && !hand.machine.waiting(ms(hand.t0, 301)) && hand.machine.typed().is_empty());
    // The next `t` is nobody's.
    assert_eq!(hand.press("t", 400), (None, Step::Pass));
}

#[test]
fn three_chords_wait_twice_and_run_on_the_third() {
    let mut hand = Hand::new(&two());
    assert_eq!(hand.press("ctrl-g", 0), (None, Step::Wait));
    assert_eq!(hand.press("x", 200), (None, Step::Wait), "close-pane has ctrl-g>x whole and zoom-pane goes on from it");
    assert_eq!(hand.machine.typed(), chords(&["ctrl-g", "x"]));
    let (given, step) = hand.press("z", 400);
    assert_eq!((given, runs(step)), (None, "zoom-pane"));
}

#[test]
fn the_next_chord_is_waited_for_one_and_a_half_seconds_after_each_chord_and_not_a_moment_more() {
    assert_eq!(HOLD, Duration::from_millis(1500));
    let mut hand = Hand::new(&two());
    hand.press("ctrl-g", 0);
    assert!(hand.machine.waiting(ms(hand.t0, 1499)) && !hand.machine.waiting(ms(hand.t0, 1500)));
    assert_eq!(hand.machine.ends(), Some(ms(hand.t0, 1500)));
    assert_eq!(hand.settle(1499), None, "still waiting at 1.499 s");
    assert_eq!(runs(hand.press("t", 1499).1), "new-tab");
    // Each chord starts the time again: the second at 1.4 s is waited for until 2.9 s.
    let mut hand = Hand::new(&two());
    hand.press("ctrl-g", 0);
    assert_eq!(hand.press("x", 1400), (None, Step::Wait));
    assert_eq!(hand.settle(2899), None);
    assert_eq!(runs(hand.press("z", 2899).1), "zoom-pane");
}

#[test]
fn when_the_time_is_over_the_first_chord_is_given_back_once_and_the_hint_is_gone() {
    let mut hand = Hand::new(&two());
    hand.press("ctrl-g", 0);
    assert_eq!(hand.settle(1500), Some(Broken::Replay(chords(&["ctrl-g"]))));
    assert_eq!(hand.settle(1501), None, "once");
    assert!(!hand.machine.waiting(ms(hand.t0, 1501)) && hand.machine.typed().is_empty());
    // Two chords of a sequence that goes on from them: both come back, oldest first, when nothing more is pressed.
    let mut hand = Hand::new(&keys(None, &[("zoom-pane", &["ctrl-g>x>z"])]));
    hand.press("ctrl-g", 0);
    hand.press("x", 100);
    assert_eq!(hand.settle(1600), Some(Broken::Replay(chords(&["ctrl-g", "x"]))));
}

#[test]
fn a_chord_that_comes_after_the_time_is_a_fresh_press_and_the_first_is_given_back_before_it() {
    let mut hand = Hand::new(&two());
    hand.press("ctrl-g", 0);
    assert_eq!(hand.press("t", 1500), (Some(Broken::Replay(chords(&["ctrl-g"]))), Step::Pass), "a `t` that came late is the program's");
}

#[test]
fn a_key_that_is_none_of_the_sequences_gives_the_chords_back_and_is_heard_afresh() {
    let mut hand = Hand::new(&two());
    hand.press("ctrl-g", 0);
    assert_eq!(hand.press("q", 100), (Some(Broken::Replay(chords(&["ctrl-g"]))), Step::Pass));
    assert!(hand.machine.typed().is_empty());
    // After two chords of a key of three: both are given back, oldest first, and the key goes on.
    let mut three = Hand::new(&keys(None, &[("zoom-pane", &["ctrl-g>x>z"])]));
    three.press("ctrl-g", 200);
    three.press("x", 300);
    assert_eq!(three.press("q", 400), (Some(Broken::Replay(chords(&["ctrl-g", "x"]))), Step::Pass));
    // A key that starts another sequence is the start of a wait again, after the first is given back.
    let mut other = Hand::new(&keys(None, &[("new-tab", &["ctrl-g>t"]), ("close-pane", &["ctrl-h>x"])]));
    other.press("ctrl-g", 0);
    assert_eq!(other.press("ctrl-h", 100), (Some(Broken::Replay(chords(&["ctrl-g"]))), Step::Wait));
    assert_eq!(other.machine.typed(), chords(&["ctrl-h"]));
    assert_eq!(runs(other.press("x", 200).1), "close-pane");
    // The same chord again is one of the sequence only where the sequence has it: `ctrl-g ctrl-g` is no `ctrl-g>t`.
    let mut twice = Hand::new(&two());
    twice.press("ctrl-g", 0);
    assert_eq!(twice.press("ctrl-g", 100), (Some(Broken::Replay(chords(&["ctrl-g"]))), Step::Wait), "the second begins again");
}

#[test]
fn escape_cancels_a_sequence_and_gives_nothing_back() {
    let mut hand = Hand::new(&two());
    hand.press("ctrl-g", 0);
    assert_eq!(hand.press("escape", 50), (None, Step::Cancel));
    assert!(hand.machine.typed().is_empty());
    assert_eq!(hand.press("escape", 60), (None, Step::Pass), "with no wait on, Esc is the program's");
    hand.press("ctrl-g", 100);
    hand.press("x", 150);
    assert_eq!(hand.press("escape", 200), (None, Step::Cancel), "in the middle of three too");
}

#[test]
fn a_command_that_has_the_chords_whole_while_a_longer_key_goes_on_runs_if_nothing_comes_and_if_something_else_does() {
    let mut hand = Hand::new(&two());
    hand.press("ctrl-g", 0);
    hand.press("x", 100);
    // Nothing came: `ctrl-g>x` is Close pane's, and it runs after the time.
    assert_eq!(hand.settle(1600), Some(Broken::Run(row_of("close-pane").unwrap())));
    // Something else came: Close pane runs, and the key is heard afresh.
    let mut hand = Hand::new(&two());
    hand.press("ctrl-g", 0);
    hand.press("x", 100);
    let (given, step) = hand.press("q", 200);
    assert_eq!((given, step), (Some(Broken::Run(row_of("close-pane").unwrap())), Step::Pass));
    // And one that came late, after the time, gives Close pane first as well.
    let mut hand = Hand::new(&two());
    hand.press("ctrl-g", 0);
    hand.press("x", 100);
    assert_eq!(hand.press("q", 1700), (Some(Broken::Run(row_of("close-pane").unwrap())), Step::Pass));
}

#[test]
fn a_modifier_by_itself_neither_starts_nor_ends_a_sequence() {
    let mut hand = Hand::new(&two());
    for lone in ["shift", "control", "alt", "platform", "function"] {
        assert_eq!(hand.machine.advance(&Chord::new(Default::default(), lone), hand.t0, &hand.armed, true, None), (None, Step::Pass), "{lone}");
    }
    hand.press("ctrl-g", 0);
    assert_eq!(hand.machine.advance(&Chord::new(Default::default(), "shift"), ms(hand.t0, 20), &hand.armed, true, None), (None, Step::Pass));
    assert!(hand.machine.waiting(ms(hand.t0, 21)));
    assert_eq!(runs(hand.press("t", 40).1), "new-tab");
}

#[test]
fn the_first_chord_of_a_sequence_is_heard_wherever_the_keyboard_is_and_the_prefix_in_a_terminal_only() {
    let mut hand = Hand::new(&keys(Some("ctrl-b"), &[("new-tab", &["ctrl-g>t"])]));
    assert_eq!(hand.press_in("ctrl-g", 0, false), (None, Step::Wait), "a Thread's field has no say in it");
    assert_eq!(runs(hand.press_in("t", 10, false).1), "new-tab");
    assert_eq!(hand.press_in("ctrl-b", 20, false), (None, Step::Pass), "the prefix is the terminal's");
    assert_eq!(hand.press_in("ctrl-b", 30, true), (None, Step::Wait));
}

#[test]
fn the_prefix_keeps_its_rules_beside_sequences_and_gives_nothing_back() {
    let mut hand = Hand::new(&keys(Some("ctrl-b"), &[("new-tab", &["cmd-t", "prefix c", "ctrl-g>t"])]));
    assert_eq!(hand.press_in("ctrl-b", 0, true), (None, Step::Wait));
    assert_eq!(hand.press_in("q", 50, true), (None, Step::Cancel), "a mistyped key after the prefix is taken, and nothing of it comes back");
    assert_eq!(hand.press_in("ctrl-b", 100, true), (None, Step::Wait));
    assert_eq!(hand.press_in("ctrl-b", 150, true), (None, Step::Pass), "the prefix twice is the program's");
    assert_eq!(hand.press_in("ctrl-b", 200, true), (None, Step::Wait));
    assert_eq!(hand.settle(1700), None, "the prefix's wait that runs out gives nothing back");
    assert_eq!(hand.press_in("c", 1710, true), (None, Step::Pass), "and the key that comes after it is the program's");
    // The prefix and a key after it still run as before, with a sequence beside them.
    assert_eq!(hand.press_in("ctrl-b", 2000, true), (None, Step::Wait));
    assert_eq!(runs(hand.press_in("c", 2050, true).1), "new-tab");
    assert_eq!(hand.press_in("ctrl-g", 2100, true), (None, Step::Wait));
    assert_eq!(runs(hand.press_in("t", 2150, true).1), "new-tab");
}

#[test]
fn a_sequence_that_starts_with_the_prefix_is_the_key_after_the_prefix() {
    let mut hand = Hand::new(&keys(Some("ctrl-b"), &[("zoom-pane", &["cmd-z", "ctrl-b>w"])]));
    assert_eq!(hand.press_in("ctrl-b", 0, true), (None, Step::Wait));
    assert_eq!(runs(hand.press_in("w", 50, true).1), "zoom-pane");
    assert_eq!(hand.press_in("ctrl-b", 100, false), (None, Step::Pass), "in a Thread's field the prefix is its own");
}

// ---- the hint ----------------------------------------------------------------------------------------------------------------------------

#[test]
fn the_hint_after_the_first_chord_lists_what_goes_on_from_it_and_after_two_what_goes_on_from_both() {
    let armed = Armed::of(&two());
    let after = |typed: &[&str]| {
        let mut lines: Vec<String> = armed.choices_after(&chords(typed), None).into_iter().map(|choice| format!("{} {}", choice.keys, choice.words)).collect();
        lines.sort();
        lines
    };
    assert_eq!(after(&["ctrl-g"]), ["T New tab", "X Close pane", "X Z Zoom pane"]);
    assert_eq!(after(&["ctrl-g", "x"]), ["Z Zoom pane"]);
    assert_eq!(after(&["ctrl-h"]), Vec::<String>::new());
    // The prefix's own choices are what they were, and `choices` is the prefix's.
    let tmux = Armed::of(&keys(Some("ctrl-b"), &[]));
    assert_eq!(tmux.choices().len(), SET.len() - 3);
    assert_eq!(tmux.choices(), tmux.choices_after(&chords(&["ctrl-b"]), None));
    assert!(armed.choices().is_empty(), "no prefix, no choices after one");
}

// ---- no default key changes ---------------------------------------------------------------------------------------------------------------

#[test]
fn no_key_that_the_table_gives_is_a_sequence_and_a_file_that_says_nothing_arms_nothing() {
    for row in ROWS {
        for word in row.default_chords() {
            assert!(matches!(Token::parse(word), Some(Token::Chord(_))), "{}: {word} is one chord", row.id);
            assert!(!word.contains('>') || Chord::parse(word).is_some(), "{}: {word}", row.id);
        }
        let tokens = edit::default_tokens(row, &KeysConfig::default());
        assert!(tokens.iter().all(|token| matches!(token, Token::Chord(_))), "{}", row.id);
    }
    assert!(Armed::of(&KeysConfig::default()).is_idle());
    assert_eq!(edit::problems(&KeysConfig::default()), Vec::<String>::new());
    // With a prefix there are only the keys after it that tmux has, and no sequence.
    let tmux = Armed::of(&keys(Some("ctrl-b"), &[]));
    assert!(tmux.sequences.is_empty() && tmux.chains.len() >= SET.len());
    for (_, words) in SET {
        assert!(words.iter().all(|word| Token::parse(word).is_some_and(|token| token.is_chain())));
    }
}

#[test]
fn a_command_that_the_file_gave_only_a_sequence_is_shown_with_it_in_the_menus_and_the_palette() {
    live::remember(&keys(None, &[("new-tab", &["ctrl-g>t"]), ("close-pane", &["ctrl-g>x", "cmd-alt-w"])]));
    assert_eq!(live::hint("new-tab"), Some("\u{2303}G T"));
    assert_eq!(live::hint("close-pane"), Some("\u{2325}\u{2318}W"), "a chord is shown before a sequence");
    live::remember(&KeysConfig::default());
    assert_eq!(live::hint("new-tab"), Some("\u{2318}T"));
}
