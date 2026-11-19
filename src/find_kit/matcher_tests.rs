//! What the three switches make of a text, and the keys that turn them (b2692): the rule of a whole word, the pattern that a regular expression is made
//! into, and the `Matcher` that both find bars ask of each text. What a bar does with the answer is pinned where the bar is drawn.

use super::*;

const CASE: Options = Options { case: true, word: false, regex: false };
const WORD: Options = Options { case: false, word: true, regex: false };
const PATTERN: Options = Options { case: false, word: false, regex: true };

fn says(query: &str, options: Options, text: &str) -> bool {
    Matcher::new(query, options).says(text)
}

#[test]
fn a_match_stands_by_itself_when_no_letter_of_a_word_is_beside_it() {
    // (before, first, last, after, stands by itself)
    let table = [
        (None, 'f', 'o', None, true),
        (Some(' '), 'f', 'o', Some(','), true),
        (Some('a'), 'f', 'o', None, false),
        (None, 'f', 'o', Some('x'), false),
        (Some('_'), 'f', 'o', None, false),
        (None, 'f', 'o', Some('_'), false),
        (Some('7'), 'f', 'o', None, false),
        (Some('é'), 'f', 'o', None, false),
        (Some('я'), 'f', 'o', None, false),
        (Some('-'), 'f', 'o', Some('-'), true),
        // A match that begins with what is no part of a word has its own edge there: `.foo` is a whole word in `a.foo`, `foo.` in `foo.bar`.
        (Some('a'), '.', 'o', None, true),
        (None, 'f', '.', Some('b'), true),
        (Some('a'), '.', '.', Some('b'), true),
        (Some('a'), '.', 'o', Some('b'), false),
    ];
    for (before, first, last, after, want) in table {
        assert_eq!(stands_alone(before, first, last, after), want, "{before:?} {first:?}..{last:?} {after:?}");
    }
}

#[test]
fn the_words_are_found_as_a_whole_word_only_where_they_stand_by_themselves() {
    assert!(says("foo", WORD, "a foo b"));
    assert!(says("foo", WORD, "foo"));
    assert!(says("foo", WORD, "(foo)"));
    assert!(says("foo", WORD, "foo-bar"));
    assert!(says("foo", WORD, "x foo"));
    assert!(!says("foo", WORD, "foobar"));
    assert!(!says("foo", WORD, "a foobar b"));
    assert!(!says("foo", WORD, "barfoo"));
    assert!(!says("foo", WORD, "foo_bar"));
    assert!(!says("foo", WORD, "foo9"));
    assert!(says("foo", WORD, "foobar foo"), "the second one stands by itself");
    assert!(says("foo", WORD, "foofoo foo"), "the first is not one and the last is");
    assert!(!says("foo", WORD, "foofoo"));
    // Capitals do not count unless that switch is on, with this one or without it.
    assert!(says("FOO", WORD, "a foo b"));
    assert!(!says("FOO", Options { case: true, ..WORD }, "a foo b"));
    assert!(says("FOO", Options { case: true, ..WORD }, "a FOO b"));
    // Other alphabets: a word is made of the letters of any of them.
    assert!(says("привет", WORD, "Привет, мир"));
    assert!(!says("привет", WORD, "приветствие"));
    assert!(says("日本", WORD, "a 日本 b"));
    assert!(!says("日本", WORD, "a 日本語 b"));
    // What begins or ends with what is no part of a word has its own edge.
    assert!(says("foo.", WORD, "foo.bar"));
    assert!(says(".foo", WORD, "a.foo"));
    assert!(!says("foo.b", WORD, "foo.bar"));
}

#[test]
fn each_switch_alone_and_together_makes_the_words_what_it_says() {
    let both = Options { case: true, word: true, regex: false };
    // None on: letter for letter, a capital and its small letter alike, anywhere.
    assert!(says("PARSER", Options::default(), "the parser fails"));
    assert!(says("pars", Options::default(), "the Parser fails"));
    // Capitals count.
    assert!(!says("parser", CASE, "the Parser fails"));
    assert!(says("Parser", CASE, "the Parser fails"));
    assert!(says("rser", CASE, "the Parser fails"), "inside a word, as it was");
    // A whole word.
    assert!(!says("pars", WORD, "the parser fails"));
    assert!(says("parser", WORD, "the Parser fails"));
    assert!(!says("parser", both, "the Parser fails"));
    assert!(says("Parser", both, "the Parser fails"));
    // A pattern, with capitals not counting unless asked.
    assert!(says("p.rser", PATTERN, "the parser fails"));
    assert!(says("PARS+ER", PATTERN, "the parser fails"));
    assert!(!says("PARS+ER", Options { case: true, ..PATTERN }, "the parser fails"));
    assert!(says("fa.ls", PATTERN, "the parser fails"));
    assert!(!says("^parser", PATTERN, "the parser fails"));
    assert!(says("^the", PATTERN, "the parser fails"));
    // A pattern and a whole word: the pattern is held between word edges where it begins and ends with a letter.
    let both_ways = Options { word: true, ..PATTERN };
    assert!(!says("pars", both_ways, "the parser fails"));
    assert!(says("pars.", both_ways, "a parse fails"), "its last letter is not one of a word, so it has its own edge: `pars.` is `parse`");
    assert!(says("parser", both_ways, "the parser fails"));
    assert!(says("pars.*", both_ways, "the parser fails"), "it ends with a mark, so no edge is asked of it at the end");
    assert!(says("fo+|ba+r", both_ways, "x foo y"));
    assert!(!says("fo+|ba+r", both_ways, "x fooy z"));
    // A pattern that has no letter at its edges (`\d+`, `do.`) has no edge to hold: what it matched is read where it matched.
    assert!(!says(r"\d+", both_ways, "abc123def"), "the digits are inside a word");
    assert!(says(r"\d+", both_ways, "abc 123 def"));
    assert!(says(r"\d+", both_ways, "abc123def 4"), "the one after it stands by itself");
    assert!(!says("do.", both_ways, "dogs"), "`dog` is not the whole of `dogs`");
    assert!(says("do.", both_ways, "a dog barks"));
}

#[test]
fn the_words_of_a_pattern_that_does_not_parse_say_nothing_and_say_so() {
    for options in [PATTERN, Options { word: true, ..PATTERN }, Options { case: true, ..PATTERN }] {
        for query in ["(", "[a", "a)(b", "*", "\\"] {
            let matcher = Matcher::new(query, options);
            assert!(matcher.is_invalid(), "{query:?} under {options:?} does not parse");
            assert!(!matcher.says(query) && !matcher.says("a (b) [a] * \\"), "and says nothing: {query:?}");
        }
    }
    // The same letters are only letters under the other switches.
    assert!(!Matcher::new("(", Options::default()).is_invalid());
    assert!(says("(", Options::default(), "f(x)"));
    assert!(says("(", WORD, "f (x)"), "a match that begins with a mark has its own edge");
    assert!(says("(", CASE, "f(x)"));
}

#[test]
fn nothing_asked_is_not_a_pattern_that_fails_and_says_nothing_under_any_switch() {
    for options in [Options::default(), CASE, WORD, PATTERN, Options { case: true, word: true, regex: true }] {
        let matcher = Matcher::new("", options);
        assert!(!matcher.is_invalid() && !matcher.says("") && !matcher.says("anything"), "{options:?}");
    }
    assert!(!Matcher::default().says("anything"));
}

#[test]
fn a_pattern_that_only_matches_the_empty_text_is_no_match() {
    assert!(!says("x*", PATTERN, "abc"));
    assert!(!says("^", PATTERN, "abc"));
    assert!(!says("\\b", PATTERN, "abc def"));
    assert!(says("x*", PATTERN, "axc"), "a match with a letter in it is one");
    assert!(says("b|x*", PATTERN, "abc"), "and so is the one after an empty one");
}

#[test]
fn a_text_that_is_exactly_the_words_is_found_under_every_switch() {
    for text in ["İ", "İstanbul", "AİB", "привет", "a b", "Foo"] {
        for options in [Options::default(), CASE, WORD, Options { case: true, word: true, regex: false }] {
            assert!(says(text, options, text), "{text:?} under {options:?}");
        }
    }
}

#[test]
fn a_switch_turns_the_other_way_and_leaves_the_others_as_they_are() {
    let all = Options { case: true, word: true, regex: true };
    for switch in Switch::ALL {
        let off = switch.flipped(all);
        assert!(!switch.is_on(off), "{switch:?} is off");
        for other in Switch::ALL.into_iter().filter(|other| *other != switch) {
            assert!(other.is_on(off), "{other:?} stays on when {switch:?} goes off");
        }
        assert_eq!(switch.flipped(off), all, "and on again");
        assert!(switch.is_on(switch.flipped(Options::default())));
    }
    assert_eq!(Switch::Word.flipped(Options::default()), WORD);
}

#[test]
fn option_with_c_w_or_r_turns_a_switch_and_no_other_press_does() {
    let key = |text: &'static str| switch_for(&Keystroke::parse(text).expect("a key"));
    assert_eq!(key("alt-c"), Some(Switch::Case));
    assert_eq!(key("alt-w"), Some(Switch::Word));
    assert_eq!(key("alt-r"), Some(Switch::Regex));
    for text in ["c", "w", "r", "shift-c", "alt-shift-c", "cmd-alt-c", "ctrl-alt-w", "ctrl-r", "cmd-w", "alt-x", "alt-enter", "alt-up", "alt-1"] {
        assert_eq!(key(text), None, "{text}");
    }
}

#[test]
fn the_tip_of_a_switch_says_its_keys_in_the_words_of_the_system() {
    for (switch, letter) in [(Switch::Case, 'C'), (Switch::Word, 'W'), (Switch::Regex, 'R')] {
        let keys = switch.key();
        assert!(keys.ends_with(letter), "{keys:?} ends with the letter of the switch");
        assert!(keys.len() > 1, "{keys:?} names Option too");
        assert!(!switch.says().is_empty() && !switch.face().is_empty());
    }
    let faces: Vec<_> = Switch::ALL.iter().map(|switch| switch.face()).collect();
    assert_eq!(faces.len(), 3);
    assert!(faces[0] != faces[1] && faces[1] != faces[2] && faces[0] != faces[2], "{faces:?}");
}
