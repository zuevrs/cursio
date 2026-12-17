//! The corrected words under words that nobody chose on purpose: any mix of names, marks, hidden characters and blanks goes in, and nothing may panic or break
//! what `dictation::terms` says it keeps. The words come from a seed of their own, so a failure is the same every time and the phrase that did it is in the message.

use super::learn::{self, Scope};
use super::*;
use crate::config::voice_terms::Admitted;
use crate::testkit::mutate::Rng;

/// Names, marks that a path or code has, marks that no prose has, blanks, hidden characters, other scripts and the words that send.
const TOKENS: &[&str] = &[
    "курсио", "Cursio", "cursio", "код", "code", "check", "in", "gpt", "five", "5", "открой", "send", "it", "отправь", "кот", "ё", "é", "e\u{301}", "и\u{306}", "日本語", "مرحبا",
    "שלום", "\u{1f600}", "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}", "\u{1f1f7}\u{1f1fa}", "a", "b", "x1", "x_y", "a.b", "c:d", "e;f", "(g)", "[h]", "{i}", "<j>", "k=l", "m+n", "o|p", "q&r", "s*t", "u^v", "w~x", "y%z",
    "$HOME", "@bob", "#tag", "/usr/bin", "~/code", "C:\\Users", "http://a.b/c", "a@b.co", "--flag", "-f", "`tick`", "``", "`", "\u{200b}", "\u{202e}", "\u{0}", " ", "\t", "\n", "  ",
    "..", "...", "—", "«", "»", "\"", "'", ",", ".", "!", "?", "-", "_", "\u{301}", "\u{200d}", "Node", "js", "node",
];

/// What stands between two of the tokens of a phrase.
const GAPS: &[&str] = &[" ", " ", " ", "  ", "\t", "\n", ", ", ". ", "-", "", " ", " "];

/// The marks that begin a line that a program runs.
const COMMAND_MARKS: [char; 3] = ['/', '!', '#'];

/// The marks that no prose has: a piece of a phrase with one in it is a path, an address, a variable or code.
const NOT_PROSE: [char; 21] = ['`', '$', '%', '@', '#', '\\', '/', '<', '>', '{', '}', '[', ']', '|', '&', '*', '^', '=', '+', '~', '_'];

fn send_words() -> Vec<String> {
    vec!["send it".to_string(), "отправь".to_string()]
}

fn token(rng: &mut Rng) -> &'static str {
    TOKENS[rng.below(TOKENS.len())]
}

fn some_words(rng: &mut Rng, most: usize) -> String {
    (0..1 + rng.below(most)).map(|_| token(rng)).collect::<Vec<_>>().join(" ")
}

/// Words that stand in `phrase` one after the other, now and then, so that an entry is found in it as often as it is not.
fn heard_in(rng: &mut Rng, phrase: &str) -> String {
    let words: Vec<&str> = phrase.split_whitespace().collect();
    if words.is_empty() || rng.below(2) == 0 {
        return some_words(rng, 3);
    }
    let at = rng.below(words.len());
    words[at..(at + 1 + rng.below(3)).min(words.len())].join(" ")
}

fn phrase_of(rng: &mut Rng, most: usize) -> String {
    let mut phrase = String::new();
    for _ in 0..rng.below(most) {
        phrase.push_str(token(rng));
        phrase.push_str(GAPS[rng.below(GAPS.len())]);
    }
    phrase
}

#[test]
fn whatever_is_heard_the_rules_of_the_module_hold() {
    let send_words = send_words();
    let mut rng = Rng::new(0x9e37_79b9);
    let mut changed_some = 0;
    for _ in 0..4000 {
        let phrase = phrase_of(&mut rng, 14);
        let mut terms = Vec::new();
        for _ in 0..rng.below(7) {
            let project = match rng.below(3) {
                0 => Some("/work/app".to_string()),
                1 => Some("/work/other".to_string()),
                _ => None,
            };
            let machine = if project.is_some() && rng.below(5) == 0 { Some("box".to_string()) } else { None };
            terms.push(VoiceTerm { heard: heard_in(&mut rng, &phrase), text: some_words(&mut rng, 3), project, machine });
        }
        let here = Here { machine: if rng.below(6) == 0 { Some("box") } else { None }, project: if rng.below(4) == 0 { None } else { Some("/work/app") }, project_removed: rng.below(8) == 0 };
        let prose = apply(&terms, here, Kind::Prose, &phrase);
        let command = apply(&terms, here, Kind::Command, &phrase);
        assert_eq!(command.text, phrase, "a command is never changed");
        assert!(command.swapped.is_empty());
        if prose.swapped.is_empty() {
            assert_eq!(prose.text, phrase, "no change told, no change made: {phrase:?} {terms:?}");
        } else {
            changed_some += 1;
        }
        // What comes out opens with the mark of a command only if what went in did.
        let first = |text: &str| text.trim_start().chars().next();
        if first(&prose.text).is_some_and(|mark| COMMAND_MARKS.contains(&mark)) {
            assert!(first(&phrase).is_some_and(|mark| COMMAND_MARKS.contains(&mark)), "a correction began a command: {phrase:?} -> {:?}\n{terms:?}", prose.text);
        }
        // A piece of the phrase that holds a mark of a path, an address or code is as it was.
        for piece in phrase.split_whitespace().filter(|piece| piece.chars().any(|mark| NOT_PROSE.contains(&mark))) {
            assert!(prose.text.contains(piece), "a guarded piece {piece:?} was changed: {phrase:?} -> {:?}\n{terms:?}", prose.text);
        }
        // What sends is what the words said, and a Terminal gets the words as they were said.
        let said = crate::dictation::typing(&phrase, false, &send_words);
        let (typing, _) = typed(&phrase, false, &send_words, &terms, here, Kind::Prose);
        assert_eq!(typing.send, said.send, "a correction never moves what sends: {phrase:?}");
        let (terminal, told) = typed(&phrase, false, &send_words, &terms, here, Kind::Command);
        assert_eq!((terminal.text, terminal.send), (said.text, said.send));
        assert!(told.is_empty());
    }
    assert!(changed_some > 100, "the words must reach changes, or nothing above was tried: {changed_some}");
}

#[test]
fn whatever_a_person_types_over_dictated_words_a_correction_is_found_or_not_and_what_is_found_is_kept_by_the_rule() {
    let send_words = send_words();
    let here = Here { project: Some("/work/app"), ..Here::default() };
    let mut rng = Rng::new(0x2545_f491);
    let mut found_some = 0;
    for _ in 0..4000 {
        let phrase = phrase_of(&mut rng, 10);
        let terms: Vec<VoiceTerm> = (0..rng.below(4)).map(|_| VoiceTerm { heard: heard_in(&mut rng, &phrase), text: some_words(&mut rng, 3), project: None, machine: None }).collect();
        let typed = apply(&terms, Here::default(), Kind::Prose, &phrase);
        let mut now = typed.text.clone();
        for _ in 0..1 + rng.below(3) {
            let mut at = if now.is_empty() { 0 } else { rng.below(now.len() + 1) };
            while !now.is_char_boundary(at) {
                at -= 1;
            }
            let mut to = (at + rng.below(12)).min(now.len());
            while !now.is_char_boundary(to) {
                to += 1;
            }
            let put = if rng.below(3) == 0 { String::new() } else { token(&mut rng).to_string() };
            now.replace_range(at..to, &put);
        }
        let Some(one) = learn::found(&phrase, &typed, &now, &send_words) else { continue };
        found_some += 1;
        assert!(!one.heard.is_empty() && !one.text.is_empty());
        let entry = VoiceTerm { heard: one.heard.clone(), text: one.text.clone(), project: None, machine: None };
        assert!(matches!(admit(&[], entry, &send_words), Ok(Admitted::New(_))), "what is found is an entry that the rule keeps: {one:?}");
        for scope in [Scope::Project, Scope::AllProjects] {
            let _ = learn::offer(&one, scope, &terms, here, &send_words).map(|made| made.saving(&terms, here));
        }
    }
    assert!(found_some > 50, "the changes must reach corrections, or nothing above was tried: {found_some}");
}
