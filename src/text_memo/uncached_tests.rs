//! What memory says of a line is what the engine says when it is asked without memory in between: the same glyphs, to the last bit, for questions that look alike, for
//! fonts that change, and for answers that were spoiled after they were given. The engine they are asked of is in `synthetic_tests`.

use super::synthetic_tests::*;
use super::*;
use gpui_kit::{ShapedRun, point, px};

/// The text of `letter` put into the middle of two stretches of other letters, always a thousand bytes whatever the letter's own size in bytes is.
fn amid_letters(letter: &str) -> String {
    format!("{}{letter}{}", "x".repeat(500), "y".repeat(500 - letter.len()))
}

#[test]
fn letters_of_the_same_size_in_bytes_are_other_questions() {
    let bench = Bench::new();
    let pool = [
        "a", "b", "z", "0", " ", "ab", "ba", "aa", "\u{e9}", "\u{f1}", "\u{fc}", "\u{df}", "\u{3bb}", "\u{436}", "abc", "\u{e9}b", "b\u{e9}", "\u{e9}a", "e\u{301}", "a\u{e9}",
        "\u{20ac}", "\u{65e5}", "\u{672c}", "\u{2603}", "\u{2126}", "\u{e000}", "\u{fffd}", "abcd", "\u{e9}\u{e9}", "\u{e9}\u{f1}", "\u{f1}\u{e9}", "\u{65e5}a", "a\u{65e5}",
        "\u{1f600}", "\u{1f601}", "\u{1d54a}", "\u{10348}", "a\u{e9}b", "\u{e9}ab", "ab\u{e9}", "\u{fe0f}\u{e9}", "\u{e9}\u{e9}a", "\u{e9}a\u{e9}",
    ];
    assert_eq!(pool.iter().collect::<std::collections::HashSet<_>>().len(), pool.len(), "no text is in the pool twice");
    let (mut groups, mut put) = (0, 0);
    for bytes in 1..=6 {
        let group: Vec<&str> = pool.iter().copied().filter(|text| text.len() == bytes).collect();
        if group.len() < 2 {
            continue;
        }
        groups += 1;
        put += group.len();
        let runs = [run(bytes, FACE)];
        // Forward, backward and forward again: the first time each is a question for the engine, and afterwards an answer of memory is given for it, and for no other.
        for text in group.iter().chain(group.iter().rev()).chain(group.iter()) {
            bench.ask(text, 14.0, &runs);
        }
        assert_eq!(bench.asked(), put, "each text of {bytes} bytes was put to the engine once");
    }
    assert!(groups >= 4, "the pool has several sizes with more than one text in them");
}

#[test]
fn one_letter_changed_among_a_thousand_bytes_is_another_question() {
    let bench = Bench::new();
    let letters = ["\u{e9}", "\u{f1}", "\u{20ac}", "\u{65e5}", "\u{1f600}", "\u{1f601}", "q", "\u{e9}\u{f1}", "\u{f1}\u{e9}", "\u{e000}"];
    let texts: Vec<String> = letters.iter().map(|letter| amid_letters(letter)).collect();
    assert!(texts.iter().all(|text| text.len() == 1000));
    let runs = [run(1000, FACE)];
    for text in texts.iter().chain(texts.iter().rev()) {
        bench.ask(text, 14.0, &runs);
    }
    assert_eq!(bench.asked(), texts.len());
    // The first and the last letter of a text of that size are told apart as well.
    let (first, last) = (format!("\u{e9}{}", "x".repeat(998)), format!("{}\u{e9}", "x".repeat(998)));
    let (other_first, other_last) = (format!("\u{f1}{}", "x".repeat(998)), format!("{}\u{f1}", "x".repeat(998)));
    for text in [&first, &last, &other_first, &other_last, &first, &last] {
        bench.ask(text, 14.0, &runs);
    }
    assert_eq!(bench.asked(), texts.len() + 4);
}

#[test]
fn the_same_words_in_other_runs_are_other_questions() {
    let bench = Bench::new();
    let words = "identical words";
    assert_eq!(words.len(), 15);
    let layouts: Vec<Vec<FontRun>> = vec![
        vec![run(15, FACE)],
        vec![run(15, OTHER_FACE)],
        vec![run(5, FACE), run(10, FACE)],
        vec![run(10, FACE), run(5, FACE)],
        vec![run(7, FACE), run(8, FACE)],
        vec![run(5, FACE), run(10, OTHER_FACE)],
        vec![run(5, OTHER_FACE), run(10, FACE)],
        vec![run(5, OTHER_FACE), run(10, OTHER_FACE)],
        vec![run(0, FACE), run(15, FACE)],
        vec![run(15, FACE), run(0, FACE)],
        vec![run(5, FACE), run(5, FACE), run(5, FACE)],
        vec![run(5, FACE), run(5, OTHER_FACE), run(5, FACE)],
        vec![run(5, FACE), run(10, OTHER_FACE), run(0, 3)],
        vec![run(14, FACE)],
        vec![run(16, FACE)],
        vec![],
    ];
    let mut truths: Vec<String> = layouts.iter().map(|runs| format!("{:?}", bench.engine.truth(words, px(14.0), runs))).collect();
    truths.sort();
    truths.dedup();
    assert!(truths.len() >= 10, "the engine says something else for most of these ways of cutting the words");
    for runs in layouts.iter().chain(layouts.iter().rev()).chain(layouts.iter()) {
        bench.ask(words, 14.0, runs);
    }
    let asked = bench.asked();
    assert!(asked >= truths.len() && asked <= layouts.len(), "each way of cutting the words into runs was put to the engine once, {asked} times in all");
    // The same cuts of a text with a letter of several bytes, cut inside that letter as well: memory never looks into the text by the runs.
    let word = "caf\u{e9} au lait";
    let all = word.len();
    let cuts = [[3, all - 3], [4, all - 4], [5, all - 5], [all, 0], [0, all]];
    let before = bench.asked();
    for _ in 0..2 {
        for cut in cuts {
            bench.ask(word, 14.0, &[run(cut[0], FACE), run(cut[1], OTHER_FACE)]);
        }
    }
    assert!(bench.asked() - before <= cuts.len());
}

#[test]
fn text_that_is_empty_is_answered_whatever_the_runs_are() {
    let bench = Bench::new();
    let layouts: Vec<Vec<FontRun>> = vec![vec![], vec![run(0, FACE)], vec![run(0, OTHER_FACE)], vec![run(0, FACE), run(0, FACE)], vec![run(3, FACE)]];
    for runs in layouts.iter().chain(layouts.iter()) {
        let line = bench.ask("", 14.0, runs);
        assert!(line.runs.is_empty() && line.len == 0);
    }
    assert!(bench.asked() <= layouts.len());
}

#[test]
fn sizes_a_hair_apart_are_other_questions() {
    let bench = Bench::new();
    let sizes = [
        1.0e-7,
        0.5,
        12.0,
        13.0,
        13.5,
        13.999_999,
        next_down(14.0),
        14.0,
        next_up(14.0),
        next_up(next_up(14.0)),
        14.1,
        14.25,
        14.5,
        14.75,
        next_down(15.0),
        15.0,
        next_up(15.0),
        0.3,
        16.0,
        17.333_334,
    ];
    let mut distinct = sizes.to_vec();
    distinct.sort_by(f32::total_cmp);
    distinct.dedup_by(|a, b| a.to_bits() == b.to_bits());
    let runs = [run(11, FACE)];
    for size in sizes.iter().chain(sizes.iter().rev()).chain(sizes.iter()) {
        let line = bench.ask("some words!", *size, &runs);
        assert_eq!(f32::from(line.font_size).to_bits(), size.to_bits(), "what is said of a size is said for that very size");
    }
    assert_eq!(bench.asked(), distinct.len(), "each size, down to the last bit, was put to the engine once");
}

#[test]
fn sizes_that_are_equal_as_numbers_are_told_apart_by_their_bits() {
    let bench = Bench::new();
    let runs = [run(3, FACE)];
    let (zero, below_zero) = (bench.ask("abc", 0.0, &runs), bench.ask("abc", -0.0, &runs));
    assert!(zero.font_size == below_zero.font_size, "a zero and a zero below zero are equal as numbers");
    assert!(!same(&zero, &below_zero), "and still each has the line of its own size");
    assert_eq!(bench.asked(), 2);
    bench.ask("abc", 0.0, &runs);
    bench.ask("abc", -0.0, &runs);
    assert_eq!(bench.asked(), 2);
}

#[test]
fn an_ordinary_run_of_questions_is_answered_from_memory_and_is_the_engines() {
    // What wrapping puts: the width of one letter at a time, in the face of the field, again at each key.
    let bench = Bench::new();
    let letters: Vec<String> = ('!'..='~').chain(['\u{e9}', '\u{f1}', '\u{65e5}']).map(String::from).collect();
    for key in 0..5 {
        for letter in &letters {
            bench.ask(letter, 14.0, &[run(letter.len(), FACE)]);
        }
        assert_eq!(bench.asked(), letters.len(), "at key {key} the engine was asked only what it was not asked before");
    }
}

#[test]
fn spoiling_an_answer_that_was_given_changes_nothing_that_is_kept() {
    let bench = Bench::new();
    let (text, runs) = ("some words and \u{e9}\u{65e5} more", [run(15, FACE), run(10, OTHER_FACE)]);
    assert_eq!(text.len(), 25);
    let spoil = |line: &mut LineLayout| {
        for shaped in &mut line.runs {
            shaped.font_id = FontId(77);
            for glyph in &mut shaped.glyphs {
                glyph.id = GlyphId(7);
                glyph.position = point(px(-1.0), px(-1.0));
                glyph.index += 1000;
                glyph.is_emoji = !glyph.is_emoji;
            }
            shaped.glyphs.truncate(1);
            shaped.glyphs.push(shaped.glyphs[0].clone());
        }
        line.runs.push(ShapedRun { font_id: FontId(78), glyphs: Vec::new() });
        line.font_size = px(1.0);
        line.width = px(2.0);
        line.ascent = px(3.0);
        line.descent = px(4.0);
        line.len = 5;
    };
    // The answer that the engine gave when memory had none, and the answers that memory gave afterwards, each spoiled as it is given.
    let mut from_the_engine = bench.ask(text, 14.0, &runs);
    spoil(&mut from_the_engine);
    for _ in 0..3 {
        let mut from_memory = bench.ask(text, 14.0, &runs);
        spoil(&mut from_memory);
    }
    assert_eq!(bench.asked(), 1);
    // What was spoiled is not what another question is told, whichever of its parts differs.
    let neighbours: [(&str, f32, Vec<FontRun>); 3] = [
        (text, 14.5, runs.to_vec()),
        (text, 14.0, vec![run(25, OTHER_FACE)]),
        ("some words and \u{e9}\u{65e5} mord", 14.0, runs.to_vec()),
    ];
    for (words, size, others) in &neighbours {
        let mut said = bench.ask(words, *size, others);
        spoil(&mut said);
    }
    for (words, size, others) in &neighbours {
        bench.ask(words, *size, others);
    }
    bench.ask(text, 14.0, &runs);
    assert_eq!(bench.asked(), 4);
}

#[test]
fn an_answer_that_memory_moves_from_the_older_to_the_newer_is_still_a_copy() {
    let bench = Bench::new();
    let favourite = ("the one that is asked again", [run(27, FACE)]);
    bench.ask(favourite.0, 14.0, &favourite.1);
    // Enough other questions that what was asked first is the older generation's.
    for n in 0..300 {
        let filler = format!("{n:04}{}", "f".repeat(900));
        bench.ask(&filler, 14.0, &[run(filler.len(), FACE)]);
    }
    assert!(!bench.memory.lock().older.is_empty(), "there is an older generation");
    let mut moved = bench.ask(favourite.0, 14.0, &favourite.1);
    moved.runs.clear();
    moved.len = 0;
    for _ in 0..2 {
        bench.ask(favourite.0, 14.0, &favourite.1);
    }
}

#[test]
fn what_memory_says_after_fonts_were_added_is_what_the_engine_says_now() {
    let bench = Bench::new();
    let runs = [run(10, FACE)];
    // A line with a letter that no face draws, and one with none of the kind: both are kept.
    let (symbol, plain) = ("go \u{e0b0} now", "go on now!");
    assert_eq!((symbol.len(), plain.len()), (10, 10));
    let (box_before, plain_before) = (bench.ask(symbol, 14.0, &runs), bench.ask(plain, 14.0, &runs));
    assert!(box_before.runs.iter().flat_map(|shaped| &shaped.glyphs).any(|glyph| glyph.id == GlyphId(0)), "until a font is added the symbol is an empty box");
    assert_eq!(bench.asked(), 2);
    bench.memory.add_fonts(vec![Cow::Borrowed(&b"a font"[..])]).unwrap();
    let symbol_after = bench.ask(symbol, 14.0, &runs);
    let plain_after = bench.ask(plain, 14.0, &runs);
    assert!(!same(&box_before, &symbol_after));
    assert!(symbol_after.runs.iter().all(|shaped| shaped.glyphs.iter().all(|glyph| glyph.id != GlyphId(0))), "the symbol has a glyph of the fonts that were added");
    assert!(symbol_after.runs.iter().any(|shaped| shaped.font_id == FontId(FALLBACK + 1)), "and is drawn by the face that was added");
    assert!(same(&plain_after, &plain_before), "a line that no font changes is what it was");
    // Both were put to the engine again, and then both are kept again.
    assert_eq!(bench.asked(), 4);
    bench.ask(symbol, 14.0, &runs);
    bench.ask(plain, 14.0, &runs);
    assert_eq!(bench.asked(), 4);
}

#[test]
fn each_time_that_fonts_are_added_what_was_kept_is_forgotten() {
    let bench = Bench::new();
    let runs = [run(7, FACE)];
    let mut seen = Vec::new();
    for round in 1..=4 {
        // Asked twice: the second is memory's. A font added again makes another face the one that draws the symbol.
        let first = bench.ask("\u{e0a0}abcd", 14.0, &runs);
        let second = bench.ask("\u{e0a0}abcd", 14.0, &runs);
        assert!(same(&first, &second));
        assert_eq!(bench.asked(), round, "one question to the engine in each round");
        seen.push(format!("{first:?}"));
        bench.memory.add_fonts(Vec::new()).unwrap();
    }
    seen.dedup();
    assert_eq!(seen.len(), 4, "the engine said something else after each addition");
}

#[test]
fn what_was_kept_is_forgotten_by_both_generations_when_fonts_are_added() {
    let bench = Bench::new();
    let runs = |text: &str| [run(text.len(), FACE)];
    let early = format!("\u{e0b1}{}", "e".repeat(900));
    bench.ask(&early, 14.0, &runs(&early));
    for n in 0..300 {
        let filler = format!("{n:04}{}", "f".repeat(900));
        bench.ask(&filler, 14.0, &runs(&filler));
    }
    let late = format!("\u{e0b1}{}", "l".repeat(900));
    bench.ask(&late, 14.0, &runs(&late));
    {
        let held = bench.memory.lock();
        assert!(!held.older.is_empty() && !held.recent.is_empty(), "both generations hold answers");
    }
    bench.memory.add_fonts(Vec::new()).unwrap();
    assert_eq!(kept(&bench.memory), 0);
    let before = bench.asked();
    for text in [&early, &late] {
        bench.ask(text, 14.0, &runs(text));
    }
    assert_eq!(bench.asked(), before + 2, "what each generation held was put to the engine again");
}

#[test]
fn fonts_that_the_engine_refuses_still_make_memory_forget() {
    let bench = Bench::new();
    let runs = [run(6, FACE)];
    bench.ask("\u{e0b2}abc", 14.0, &runs);
    bench.engine.refuses.store(true, Ordering::SeqCst);
    assert!(bench.memory.add_fonts(vec![Cow::Borrowed(&b"half a font"[..])]).is_err(), "the engine's refusal is given back");
    assert_eq!(kept(&bench.memory), 0, "the engine took some of the font before it refused, so what it says may have changed");
    bench.ask("\u{e0b2}abc", 14.0, &runs);
    assert_eq!(bench.asked(), 2);
}

#[test]
fn a_line_that_was_being_laid_out_when_fonts_were_added_is_not_kept() {
    let bench = Bench::new();
    let runs = [run(7, FACE)];
    // Another thread adds fonts while the engine lays out the line: the engine had laid it out before, with the fonts it had.
    let memory = Arc::downgrade(&bench.memory);
    *bench.engine.midway.lock().unwrap() = Some(Box::new(move || {
        memory.upgrade().expect("memory is there").add_fonts(Vec::new()).unwrap();
    }));
    let stale = bench.memory.layout_line("\u{e0b3}abcd", px(14.0), &runs);
    assert!(stale.runs.iter().flat_map(|shaped| &shaped.glyphs).any(|glyph| glyph.id == GlyphId(0)), "what was given to the one who asked is what the engine said then");
    assert_eq!(bench.engine.added.load(Ordering::SeqCst), 1);
    assert_eq!(kept(&bench.memory), 0, "an answer that came from the fonts before the addition is not kept after it");
    let again = bench.ask("\u{e0b3}abcd", 14.0, &runs);
    assert!(again.runs.iter().flat_map(|shaped| &shaped.glyphs).all(|glyph| glyph.id != GlyphId(0)), "the next asking has the fonts that were added");
    assert_eq!(bench.asked(), 2);
    bench.ask("\u{e0b3}abcd", 14.0, &runs);
    assert_eq!(bench.asked(), 2, "and that answer is kept");
}

#[test]
fn a_line_that_is_laid_out_while_fonts_are_on_their_way_is_not_kept() {
    let bench = Bench::new();
    let runs = [run(7, FACE)];
    // Another thread lays out a line after memory has been told of the fonts and before the engine has taken them: the engine answers with the fonts that it has.
    let memory = Arc::downgrade(&bench.memory);
    *bench.engine.inside_add.lock().unwrap() = Some(Box::new(move || {
        let stale = memory.upgrade().expect("memory is there").layout_line("\u{e0b4}abcd", px(14.0), &[run(7, FACE)]);
        assert!(stale.runs.iter().flat_map(|shaped| &shaped.glyphs).any(|glyph| glyph.id == GlyphId(0)), "the engine had not taken the fonts yet");
    }));
    bench.memory.add_fonts(Vec::new()).unwrap();
    assert_eq!(kept(&bench.memory), 0, "what the engine said before it had the fonts is not kept once it has them");
    bench.ask("\u{e0b4}abcd", 14.0, &runs);
    assert_eq!(bench.asked(), 2);
}

#[test]
fn the_comparison_that_the_meters_use_sees_every_field_of_a_line() {
    let engine = Synthetic::new();
    let runs = [run(4, FACE), run(4, OTHER_FACE)];
    let line = engine.truth("ab\u{e9}dwxy", px(14.0), &runs);
    assert_eq!(line.runs.len(), 2);
    assert!(line.runs.iter().all(|shaped| shaped.glyphs.len() >= 2), "there is something to change in each run");
    let copy = copy_of(&line);
    assert!(same(&line, &copy) && same_line(&line, &copy), "a copy is the same line");
    let changes: Vec<(&str, Box<dyn Fn(&mut LineLayout)>)> = vec![
        ("the size", Box::new(|line| line.font_size = px(14.5))),
        ("the width", Box::new(|line| line.width = line.width + px(0.5))),
        ("the ascent", Box::new(|line| line.ascent = line.ascent + px(0.5))),
        ("the descent", Box::new(|line| line.descent = line.descent + px(0.5))),
        ("the length", Box::new(|line| line.len += 1)),
        ("the face of a run", Box::new(|line| line.runs[1].font_id = FontId(9))),
        ("a run less", Box::new(|line| drop(line.runs.pop()))),
        ("a run more", Box::new(|line| line.runs.push(ShapedRun { font_id: FontId(FACE), glyphs: Vec::new() }))),
        ("the runs turned about", Box::new(|line| line.runs.reverse())),
        ("the glyph of a letter", Box::new(|line| line.runs[1].glyphs[1].id = GlyphId(1))),
        ("where a glyph is across", Box::new(|line| line.runs[0].glyphs[1].position.x = line.runs[0].glyphs[1].position.x + px(0.25))),
        ("where a glyph is down", Box::new(|line| line.runs[0].glyphs[0].position.y = px(1.0))),
        ("the byte of a glyph", Box::new(|line| line.runs[0].glyphs[1].index += 1)),
        ("whether a glyph is a picture", Box::new(|line| line.runs[1].glyphs[0].is_emoji = !line.runs[1].glyphs[0].is_emoji)),
        ("a glyph less", Box::new(|line| drop(line.runs[0].glyphs.pop()))),
        (
            "a glyph more",
            Box::new(|line| {
                let again = line.runs[0].glyphs[0].clone();
                line.runs[0].glyphs.push(again);
            }),
        ),
        ("two glyphs turned about", Box::new(|line| line.runs[1].glyphs.swap(0, 1))),
    ];
    for (what, change) in &changes {
        let mut other = copy_of(&line);
        change(&mut other);
        assert!(!same(&line, &other), "{what}: the test's own comparison sees it");
        assert!(!same_line(&line, &other), "{what} is a change of the line that the comparison of the meters has to see");
        assert!(!same_line(&other, &line), "{what}, the other way about");
    }
}
