//! What memory keeps: that a question is found by what it says and not by the number it comes to, that what is kept stays within its bounds whatever is asked and however
//! often, and that over a long course of mixed questions memory says what the engine says. The engine that they are asked of is in `synthetic_tests`.

use super::synthetic_tests::*;
use super::*;
use gpui_kit::px;

/// A number for a question that is the same for every question: all of them meet.
fn all_meet(_: &str, _: u32, _: &[FontRun]) -> u64 {
    7
}

/// One of five numbers, so that very many questions meet, in different texts, sizes and runs.
fn five_numbers(text: &str, size: u32, runs: &[FontRun]) -> u64 {
    hash_of(text, size, runs) % 5
}

/// The same number for the questions about a text that begins with `meet`, and the question's own number for any other.
fn some_meet(text: &str, size: u32, runs: &[FontRun]) -> u64 {
    if text.starts_with("meet") { 7 } else { hash_of(text, size, runs) }
}

/// Whether the weight that is kept is the weight of the answers of the newer generation, and neither generation stands for more than the budget.
fn consistent(memory: &Remembering) -> bool {
    let held = memory.lock();
    let weighed = |answers: &HashMap<u64, Answer>| answers.values().map(Answer::weight).sum::<usize>();
    weighed(&held.recent) == held.weight && held.weight <= BUDGET && weighed(&held.older) <= BUDGET
}

/// What is kept and what it weighs, to see that something was left as it was.
fn state(memory: &Remembering) -> (usize, usize, usize) {
    let held = memory.lock();
    (held.recent.len(), held.older.len(), held.weight)
}

/// A run of numbers that is the same every time (a xorshift), so that a failure can be asked again.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    /// A number below `n`.
    fn below(&mut self, n: usize) -> usize {
        (self.next() >> 16) as usize % n
    }
}

#[test]
fn a_question_is_found_by_what_it_says_and_not_by_the_number_it_comes_to() {
    let engine = Synthetic::new();
    let answer = |text: &str, size: f32, runs: &[FontRun]| Answer {
        text: text.into(),
        size: size.to_bits(),
        runs: runs.iter().map(|run| (run.len, run.font_id.0)).collect(),
        layout: engine.truth(text, px(size), runs),
    };
    let runs = [run(1, FACE), run(1, OTHER_FACE)];
    let mut held = Kept::default();
    held.keep(5, answer("ab", 14.0, &runs));
    let before = (held.recent.len(), held.older.len(), held.weight);
    // The same number, and each of the parts of the question another.
    let others: Vec<(&str, f32, Vec<FontRun>)> = vec![
        ("ac", 14.0, runs.to_vec()),
        ("ba", 14.0, runs.to_vec()),
        ("a", 14.0, vec![run(1, FACE)]),
        ("abc", 14.0, vec![run(1, FACE), run(2, OTHER_FACE)]),
        ("", 14.0, vec![]),
        ("ab", 14.5, runs.to_vec()),
        ("ab", next_up(14.0), runs.to_vec()),
        ("ab", 14.0, vec![run(1, OTHER_FACE), run(1, FACE)]),
        ("ab", 14.0, vec![run(1, FACE), run(1, FACE)]),
        ("ab", 14.0, vec![run(2, FACE), run(0, OTHER_FACE)]),
        ("ab", 14.0, vec![run(0, FACE), run(2, OTHER_FACE)]),
        ("ab", 14.0, vec![run(1, FACE)]),
        ("ab", 14.0, vec![run(1, FACE), run(1, OTHER_FACE), run(0, FACE)]),
        ("ab", 14.0, vec![]),
    ];
    for (text, size, runs) in &others {
        assert!(held.answer(5, text, size.to_bits(), runs).is_none(), "{text:?} at {size} in {runs:?} is not the question that was kept");
    }
    assert_eq!((held.recent.len(), held.older.len(), held.weight), before, "asking what is not kept changes nothing");
    assert!(held.answer(5, "ab", 14.0f32.to_bits(), &runs).is_some(), "the question that was kept is found");
    assert!(held.answer(6, "ab", 14.0f32.to_bits(), &runs).is_none(), "and only under its number");
}

#[test]
fn questions_that_all_come_to_one_number_still_get_the_engines_answer() {
    let bench = Bench::with_keys(all_meet);
    let questions: Vec<(&str, f32, Vec<FontRun>)> = vec![
        ("first words", 14.0, vec![run(11, FACE)]),
        ("other words", 14.0, vec![run(11, FACE)]),
        ("first words", 15.0, vec![run(11, FACE)]),
        ("first words", 14.0, vec![run(11, OTHER_FACE)]),
        ("first words", 14.0, vec![run(5, FACE), run(6, FACE)]),
        ("", 14.0, vec![]),
    ];
    // One answer is kept for a number, so a question that comes after another is put to the engine, and the same one again is answered from memory.
    let order = [0, 1, 0, 1, 2, 2, 3, 0, 3, 3, 2, 4, 5, 5, 4, 0, 1, 2, 3, 4, 5, 5, 0, 0];
    let (mut expected, mut last) = (0, None);
    for &nth in &order {
        if last != Some(nth) {
            expected += 1;
        }
        last = Some(nth);
        let (text, size, runs) = &questions[nth];
        bench.ask(text, *size, runs);
        assert_eq!(bench.asked(), expected, "after question {nth}");
        assert!(consistent(&bench.memory));
    }
    assert_eq!(kept(&bench.memory), 1, "one answer for the one number");
}

#[test]
fn a_question_that_meets_another_in_the_older_generation_is_still_told_apart() {
    let bench = Bench::with_keys(some_meet);
    let (first, second) = ("meet the first", "meet the other");
    let runs = [run(14, FACE)];
    bench.ask(first, 14.0, &runs);
    // Enough other questions that the first is the older generation's.
    for n in 0..300 {
        let filler = format!("{n:04}{}", "f".repeat(900));
        bench.ask(&filler, 14.0, &[run(filler.len(), FACE)]);
    }
    {
        let held = bench.memory.lock();
        assert!(held.older.contains_key(&7) && !held.recent.contains_key(&7), "the first is in the older generation");
    }
    // The second comes to the same number, and is kept in the newer generation beside it.
    bench.ask(second, 14.0, &runs);
    {
        let held = bench.memory.lock();
        assert!(held.older.contains_key(&7) && held.recent.contains_key(&7));
    }
    assert!(consistent(&bench.memory));
    let asked = bench.asked();
    // The first is found in the older generation by what it says, though the newer one holds another under its number, and takes that one's place.
    bench.ask(first, 14.0, &runs);
    assert_eq!(bench.asked(), asked, "the first was answered from memory");
    assert!(consistent(&bench.memory));
    assert!(!bench.memory.lock().older.contains_key(&7), "it left the older generation");
    // The second was let go for the first's sake: one answer for a number in a generation.
    bench.ask(second, 14.0, &runs);
    assert_eq!(bench.asked(), asked + 1);
    bench.ask(second, 14.0, &runs);
    assert_eq!(bench.asked(), asked + 1);
    assert!(consistent(&bench.memory));
}

#[test]
fn asking_the_same_questions_again_and_again_keeps_nothing_more() {
    let bench = Bench::new();
    let questions: Vec<(String, f32, Vec<FontRun>)> = (0..100)
        .map(|n| {
            let text = format!("question number {n}");
            let runs = vec![run(text.len() / 2, FACE), run(text.len() - text.len() / 2, OTHER_FACE)];
            (text, 14.0 + (n % 3) as f32 * 0.5, runs)
        })
        .collect();
    for (text, size, runs) in &questions {
        bench.ask(text, *size, runs);
    }
    let before = state(&bench.memory);
    assert_eq!(before.0, 100);
    for round in 0..40 {
        for (text, size, runs) in &questions {
            bench.memory.layout_line(text, px(*size), runs);
        }
        assert_eq!(state(&bench.memory), before, "after round {round}");
    }
    assert_eq!(bench.asked(), 100, "the engine was asked each question once");
    for (text, size, runs) in questions.iter().step_by(7) {
        bench.ask(text, *size, runs);
    }
    assert_eq!(bench.asked(), 100);
}

#[test]
fn a_text_at_the_longest_is_kept_and_one_byte_more_is_not_whatever_the_letters_are() {
    for letter in ["a", "\u{e9}", "\u{20ac}", "\u{1f600}"] {
        for (bytes, is_kept) in [(LONGEST - 1, true), (LONGEST, true), (LONGEST + 1, false), (LONGEST + 4, false), (2 * LONGEST, false)] {
            let bench = Bench::new();
            // As many of the letter as fit, and as many plain letters as it takes to be exactly that many bytes.
            let text = format!("{}{}", letter.repeat(bytes / letter.len()), "a".repeat(bytes % letter.len()));
            assert_eq!(text.len(), bytes);
            let runs = [run(bytes, FACE)];
            bench.ask(&text, 14.0, &runs);
            bench.ask(&text, 14.0, &runs);
            let what = format!("{bytes} bytes of {letter:?}");
            assert_eq!(kept(&bench.memory), usize::from(is_kept), "{what}");
            assert_eq!(bench.asked(), if is_kept { 1 } else { 2 }, "{what}");
        }
    }
}

#[test]
fn an_oversized_text_is_never_kept_and_does_not_disturb_what_is() {
    let bench = Bench::new();
    for n in 0..30 {
        let text = format!("{n:02} ordinary words");
        bench.ask(&text, 14.0, &[run(text.len(), FACE)]);
    }
    let before = state(&bench.memory);
    let asked = bench.asked();
    let extras = [1, 2, 3, 4, 100, 1023, 1024, 5000, 100_000];
    for extra in extras {
        let text = "w".repeat(LONGEST + extra);
        let runs = [run(text.len(), FACE)];
        bench.ask(&text, 14.0, &runs);
        bench.ask(&text, 14.0, &runs);
    }
    assert_eq!(bench.asked(), asked + 2 * extras.len(), "each oversized question was put to the engine each time");
    assert_eq!(state(&bench.memory), before);
}

#[test]
fn a_flood_of_different_questions_is_held_to_two_generations() {
    let bench = Bench::new();
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    let (mut first, mut last) = (None, Vec::new());
    for n in 0..2500u32 {
        // Texts from none to the longest that is kept; each question has a size of its own, so that none is asked twice.
        let len = if n % 50 == 0 { LONGEST } else { rng.below(LONGEST + 1) };
        let text = "x".repeat(len);
        let size = 10.0 + n as f32 * 0.01;
        let runs = [run(len, FACE)];
        bench.memory.layout_line(&text, px(size), &runs);
        assert!(consistent(&bench.memory), "after {n} questions");
        if n == 0 {
            first = Some((text, size, runs));
        } else if n >= 2450 {
            last.push((text, size, runs));
        }
    }
    let held = kept(&bench.memory);
    assert!(held <= 2 * BUDGET / OVERHEAD, "{held} answers are kept");
    assert!(bench.memory.lock().weight > 0 && !bench.memory.lock().older.is_empty(), "both generations hold answers");
    let asked = bench.asked();
    assert_eq!(asked, 2500);
    for (text, size, runs) in &last {
        bench.ask(text, *size, runs);
    }
    assert_eq!(bench.asked(), asked, "what was asked last is still kept");
    let (text, size, runs) = first.expect("the first question was kept for later");
    bench.ask(&text, size, &runs);
    assert_eq!(bench.asked(), asked + 1, "and what was asked first is not");
}

#[test]
fn a_flood_of_empty_questions_is_held_to_two_generations() {
    let bench = Bench::new();
    for n in 0..12_000u32 {
        bench.memory.layout_line("", px(1.0 + n as f32 * 0.001), &[]);
        if n % 97 == 0 {
            assert!(consistent(&bench.memory), "after {n} questions");
        }
    }
    assert!(consistent(&bench.memory));
    let held = kept(&bench.memory);
    assert!(held <= 2 * BUDGET / OVERHEAD, "{held} answers are kept");
    assert!(held >= BUDGET / OVERHEAD, "an empty answer weighs what it takes to keep it, and a generation holds many");
    assert_eq!(bench.asked(), 12_000);
}

#[test]
fn what_is_asked_often_is_never_let_go_while_other_questions_come_between() {
    let bench = Bench::new();
    let hot = ("the one that is asked often", [run(27, FACE)]);
    bench.ask(hot.0, 14.0, &hot.1);
    let mut others = 0;
    for n in 0..1500 {
        let filler = format!("{n:04}{}", "f".repeat(900));
        bench.memory.layout_line(&filler, px(14.0), &[run(filler.len(), FACE)]);
        others += 1;
        if n % 7 == 0 {
            // One that is too long to be kept: it is not in the way of the one that is.
            let oversized = format!("{n:04}{}", "o".repeat(LONGEST));
            bench.memory.layout_line(&oversized, px(14.0), &[run(oversized.len(), FACE)]);
            others += 1;
        }
        if n % 40 == 0 {
            bench.ask(hot.0, 14.0, &hot.1);
        }
        assert!(consistent(&bench.memory), "after {n} fillers");
    }
    assert_eq!(bench.asked(), 1 + others, "the one that is asked often was put to the engine once");
}

/// Texts for a course of questions: the first dozen are asked most, so that questions come again; then more short ones that are alike or that need a fallback face; texts of
/// the most that is kept, and a little less; and texts of a byte more than that, and of far more.
fn pool() -> Vec<String> {
    let mut texts: Vec<String> = [
        "", "a", "ab", "ba", "\u{e9}", "\u{f1}", "e\u{301}", "go \u{e0b0} now", "plain words", "plain words!", "plain wordz", "meet one", "meet two", "meet one ",
        "\u{65e5}\u{672c}", "\u{1f600}\u{1f601}", "\u{e0a0}", "x",
    ]
    .iter()
    .map(|text| text.to_string())
    .collect();
    for n in 0..48usize {
        texts.push(format!("{n:03}{}", "f".repeat(LONGEST - 3 - n % 3)));
    }
    texts.push("g".repeat(LONGEST + 1));
    texts.push(format!("{}\u{e9}", "g".repeat(LONGEST - 1)));
    texts.push(format!("{}\u{e9}", "g".repeat(LONGEST - 2)));
    texts.push("h".repeat(3 * LONGEST));
    texts
}

/// One of seven ways to put the runs on a text, each cut of two runs at a letter's edge: the same faces are cut in the middle and a third of the way in, so that questions
/// differ by the length of a run alone.
fn runs_for(text: &str, pick: usize) -> Vec<FontRun> {
    let all = text.len();
    let boundary = |near: usize| (near..=all).find(|&at| text.is_char_boundary(at)).unwrap_or(all);
    let (cut, third) = (boundary(all / 2), boundary(all / 3));
    match pick {
        0 => vec![run(all, FACE)],
        1 => vec![run(all, OTHER_FACE)],
        2 => vec![run(cut, FACE), run(all - cut, OTHER_FACE)],
        3 => vec![run(cut, FACE), run(all - cut, FACE)],
        4 => vec![run(third, FACE), run(all - third, OTHER_FACE)],
        5 => vec![run(third, FACE), run(all - third, FACE)],
        _ => Vec::new(),
    }
}

/// Asks a long course of questions, which come again and again, with fonts added twice and answers spoiled after they are given, and sees at each step that what memory says
/// is what the engine says and that what is kept stays in its bounds. Where so few numbers are used that a generation never fills (`turns` is false), nothing is let go for its
/// size and the generations never turn.
fn course(key_of: fn(&str, u32, &[FontRun]) -> u64, seed: u64, turns: bool) {
    let bench = Bench::with_keys(key_of);
    let mut rng = Rng(seed);
    let texts = pool();
    let sizes = [0.0, 13.0, 14.0, next_up(14.0), 14.5];
    let (mut asks, mut spoiled, mut forgot, mut with_older) = (0, 0, 0, 0);
    for step in 1..=6000 {
        if step == 2000 || step == 4000 {
            bench.memory.add_fonts(Vec::new()).unwrap();
            assert_eq!(kept(&bench.memory), 0, "at step {step}");
            forgot += 1;
            continue;
        }
        let text = &texts[if rng.below(2) == 0 { rng.below(12) } else { rng.below(texts.len()) }];
        let size = sizes[rng.below(sizes.len())];
        let runs = runs_for(text, rng.below(7));
        let mut said = bench.ask(text, size, &runs);
        asks += 1;
        if rng.below(8) == 0 {
            said.runs.clear();
            said.len = 0;
            said.width = px(-3.0);
            spoiled += 1;
        }
        assert!(consistent(&bench.memory), "at step {step}");
        if !bench.memory.lock().older.is_empty() {
            with_older += 1;
        }
    }
    assert!(spoiled > 400 && forgot == 2, "the course went through what it was made to go through");
    if turns {
        assert!(with_older > 1000, "the generations turned, and the older one held answers for {with_older} steps");
        assert!(bench.asked() < asks && bench.asked() > asks / 20, "some questions were answered from memory, and many were not: {} of {asks}", bench.asked());
    } else {
        assert_eq!(with_older, 0, "a generation that never fills never turns");
    }
}

#[test]
fn a_long_course_of_questions_is_answered_as_the_engine_does() {
    course(hash_of, 0x1234_5678_9abc_def1, true);
    course(hash_of, 0x0fed_cba9_8765_4321, true);
}

#[test]
fn a_long_course_of_questions_that_meet_in_a_few_numbers_is_answered_as_the_engine_does() {
    course(some_meet, 0x0fed_cba9_8765_4321, true);
    course(five_numbers, 0x1234_5678_9abc_def1, false);
    course(all_meet, 0x2468_ace0_1357_9bdf, false);
}
