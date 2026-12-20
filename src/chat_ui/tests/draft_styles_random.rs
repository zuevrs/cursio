//! Drafts of marks, letters and chips put together at random, against what every user of a reading (`draft_styles`) relies on: the characters that are not drawn are whole, apart and on
//! the edges of characters, the offsets that stand at one place are a class both ways, a selection settles to the same selection again, a key that takes a letter takes one, and a
//! walk by letters over what is seen ends. The words are made by a counter of their own, so a red run is the same run again.

use super::draft_styles_map::press;
use crate::chat_ui::draft_styles::{Look, Styled};
use crate::whole_letters::{edge_after, edge_before};
use std::ops::Range;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

const PIECES: &[&str] = &[
    "*", "**", "***", "_", "__", "~~", "~", "`", "``", "```", "```rust\n", "\n", "\n\n", " ", "  ", "a", "b", "word", "é", "e\u{301}", "👍", "👨\u{200d}👩\u{200d}👧",
    "🇷🇺", "[", "]", "(", ")", "](", "http://x.y/z", "> ", ">", "- ", "* ", "1. ", "# ", "<u>", "</u>", "\t", "\\*", "\u{200d}", "\u{301}", "жирный", "\r\n",
];

fn text_of(rng: &mut Rng) -> String {
    let count = rng.below(26);
    (0..count).map(|_| PIECES[rng.below(PIECES.len())]).collect()
}

fn boundaries(text: &str) -> Vec<usize> {
    (0..=text.len()).filter(|at| text.is_char_boundary(*at)).collect()
}

fn check(text: &str, tokens: &[Range<usize>]) {
    let styled = Styled::of(text, Look::Formatted, tokens);
    let len = text.len();
    let ok = |at: usize| at <= len && text.is_char_boundary(at);
    let why = |what: &str| format!("{what}: {text:?} tokens {tokens:?} -> {styled:?}");
    // hidden
    let mut last_end: Option<usize> = None;
    for range in &styled.hidden {
        assert!(range.start < range.end && ok(range.start) && ok(range.end), "{}", why("a hidden range"));
        assert!(!text[range.clone()].contains('\n'), "{}", why("a hidden range holds a break"));
        if let Some(end) = last_end {
            assert!(range.start > end, "{}", why("hidden ranges touch or overlap"));
        }
        last_end = Some(range.end);
    }
    // runs
    let mut before: Option<&crate::chat_ui::draft_styles::Run> = None;
    for run in &styled.runs {
        assert!(run.range.start < run.range.end && ok(run.range.start) && ok(run.range.end), "{}", why("a run"));
        if let Some(prev) = before {
            assert!(prev.range.end <= run.range.start, "{}", why("runs overlap"));
            assert!(prev.range.end != run.range.start || prev.ink != run.ink, "{}", why("equal runs side by side"));
        }
        before = Some(run);
    }
    for band in &styled.bands {
        assert!(band.range.start <= band.range.end && ok(band.range.start) && ok(band.range.end), "{}", why("a band"));
    }
    for group in &styled.groups {
        for part in [&group.open, &group.inner, &group.close] {
            assert!(part.start <= part.end && ok(part.start) && ok(part.end), "{}", why("a group"));
        }
        assert!(group.open.end <= group.inner.start && group.inner.end <= group.close.start, "{}", why("a group is out of order"));
    }
    let places = boundaries(text);
    // class, inside, out_of
    for &at in &places {
        let class = styled.class(at);
        assert!(class.start <= at && at <= class.end && ok(class.start) && ok(class.end), "{}", why(&format!("class({at}) = {class:?}")));
        for &other in &places {
            if class.start <= other && other <= class.end {
                assert_eq!(styled.class(other), class, "{}", why(&format!("class({other}) is not class({at}) = {class:?}")));
            }
        }
        let out = styled.out_of(at);
        assert!(styled.inside(out).is_none() && ok(out), "{}", why(&format!("out_of({at}) = {out}")));
        if let Some(range) = styled.inside(at) {
            assert!(range.start <= out && out <= range.end, "{}", why("out_of leaves the range"));
            assert!(range.start < at && at < range.end);
        }
    }
    // settled
    assert_eq!(styled.settled(0..len), 0..len, "{}", why("everything selected is not the whole text"));
    for &a in &places {
        for &b in &places {
            if a > b {
                continue;
            }
            let once = styled.settled(a..b);
            assert!(once.start <= once.end && ok(once.start) && ok(once.end), "{}", why(&format!("settled({a}..{b}) = {once:?}")));
            if once.start < once.end {
                // An end may stand inside a run of hidden characters only where the characters of two marks touch, and it is the edge of one of them.
                let edge = |at: usize| styled.groups.iter().any(|g| [g.open.start, g.open.end, g.close.start, g.close.end].contains(&at));
                for end in [once.start, once.end] {
                    assert!(styled.inside(end).is_none() || edge(end), "{}", why(&format!("settled({a}..{b}) = {once:?} ends inside")));
                }
            }
            let twice = styled.settled(once.clone());
            assert_eq!(once, twice, "{}", why(&format!("settled({a}..{b}) is not idempotent")));
            if a < b && !once.is_empty() {
                // it never lets go of what is seen in the selection's words... only grows by whole groups, or shrinks by hidden edges
                assert!(once.start <= b && once.end >= a, "{}", why("settled left the selection"));
            }
        }
    }
    // cut
    for &at in &places {
        for back in [true, false] {
            let cut = styled.cut(text, at, back);
            assert!(cut.start <= cut.end && ok(cut.start) && ok(cut.end), "{}", why(&format!("cut({at}, {back}) = {cut:?}")));
            let place = styled.class(at);
            if back {
                if place.start == 0 {
                    assert!(cut.is_empty(), "{}", why("cut at the start"));
                } else {
                    assert!(!cut.is_empty(), "{}", why(&format!("cut({at}, back) took nothing")));
                    assert!(cut.start < place.start, "{}", why(&format!("cut({at}, back) = {cut:?} is not before {place:?}")));
                }
            } else if place.end >= len {
                assert!(cut.is_empty(), "{}", why("cut at the end"));
            } else {
                assert!(!cut.is_empty(), "{}", why(&format!("cut({at}, forward) took nothing")));
                assert!(cut.end > place.end, "{}", why(&format!("cut({at}, forward) = {cut:?} is not after {place:?}")));
            }
            // What is left, read again, is still a text with whole edges everywhere.
            let mut rest = String::with_capacity(len);
            rest.push_str(&text[..cut.start]);
            rest.push_str(&text[cut.end..]);
            let left = Styled::of(&rest, Look::Formatted, &[]);
            for range in &left.hidden {
                assert!(rest.is_char_boundary(range.start) && rest.is_char_boundary(range.end));
            }
        }
    }
    // The place of the screen that an offset is at, and back.
    for &at in &places {
        if styled.inside(at).is_some() {
            continue;
        }
        let seen = seen_before(&styled, at);
        assert_eq!(styled.class(at), offset_after(&styled, seen, false)..offset_after(&styled, seen, true), "{}", why(&format!("the place of {at}")));
    }
    // Walking right by what is seen reaches the end, and left reaches the start, each step moving on the screen.
    let mut at = styled.class(0).start;
    let mut seen = seen_before(&styled, at);
    loop {
        let end = styled.class(at).end;
        if end >= len {
            break;
        }
        let next = edge_after(text, end);
        let new = styled.class(next).start;
        let now = seen_before(&styled, new);
        assert!(now > seen, "{}", why(&format!("walking right from {at} ({seen}) to {new} ({now}) does not move on the screen")));
        at = new;
        seen = now;
    }
    let mut at = styled.class(len).end;
    let mut seen = seen_before(&styled, at);
    loop {
        let start = styled.class(at).start;
        if start == 0 {
            break;
        }
        let prev = edge_before(text, start);
        let new = styled.class(prev).end;
        let now = seen_before(&styled, new);
        assert!(now < seen, "{}", why(&format!("walking left from {at} ({seen}) to {new} ({now}) does not move on the screen")));
        at = new;
        seen = now;
    }
}

/// How many bytes that are drawn stand before `at`.
fn seen_before(drawn: &Styled, at: usize) -> usize {
    let hidden: usize = drawn.hidden.iter().map(|range| range.end.min(at).saturating_sub(range.start.min(at))).sum();
    at - hidden
}

/// The offset where `seen` bytes that are drawn have gone by: the first of the offsets at that place, or the last.
fn offset_after(drawn: &Styled, seen: usize, after: bool) -> usize {
    let mut at = seen;
    for range in &drawn.hidden {
        if range.start < at || (after && range.start == at) {
            at += range.len();
        } else {
            break;
        }
    }
    at
}

#[test]
fn random_drafts_hold_what_the_users_of_a_reading_rely_on() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let rounds = 6_000;
    let mut with_marks = 0;
    for _ in 0..rounds {
        let text = text_of(&mut rng);
        let places = boundaries(&text);
        let mut tokens = Vec::new();
        if rng.below(4) == 0 && places.len() > 2 {
            let a = places[rng.below(places.len())];
            let b = places[rng.below(places.len())];
            if a < b {
                tokens.push(a..b);
            }
        }
        check(&text, &tokens);
        if !Styled::of(&text, Look::Formatted, &tokens).hidden.is_empty() {
            with_marks += 1;
        }
    }
    assert!(with_marks > rounds / 10, "the pieces make marks often enough to mean something: {with_marks} of {rounds}");
}

#[test]
fn a_walk_by_the_key_over_any_draft_is_never_left_inside_what_is_not_drawn_and_reaches_both_ends() {
    let mut rng = Rng(0x5EED_1234_ABCD_0001);
    for _ in 0..3000 {
        let text = text_of(&mut rng);
        let styled = Styled::of(&text, Look::Formatted, &[]);
        for right in [true, false] {
            let (mut at, end) = if right { (0, text.len()) } else { (text.len(), 0) };
            for _ in 0..=text.len() {
                let next = press(&text, &styled, at, right);
                assert!(styled.inside(next).is_none() && text.is_char_boundary(next), "{text:?}: a press went to {next}, inside what is not drawn");
                if next == at {
                    break;
                }
                at = next;
            }
            assert_eq!(at, end, "{text:?}: the walk {} did not reach the end of the words", if right { "to the right" } else { "to the left" });
        }
    }
}
