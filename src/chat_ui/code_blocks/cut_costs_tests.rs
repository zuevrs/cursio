//! What the cut of a very long answer into blocks costs, part by part, and what the texts are that the tools of the big messages are made of.
//!
//! This is a tool, not a check: nothing is asserted from a time or a count, and nothing is made unless `CURSIO_BIG_TSV` names the file that the rows are added to (a test run does not pay for
//! it). Each part is run on its own, the way `ensure_said` runs them one after the other, and said as the time it took (where to look, and no more) and the requests and bytes that it asked of the
//! allocator (the same on every machine). Run each case by its name, alone:
//! `CURSIO_BIG_TSV=/tmp/cut.tsv cargo test --release --features offscreen cut_costs_markdown -- --nocapture`.

use super::*;
use crate::testkit::alloc::{Asked, asked_in};
use crate::testkit::holds::{Table, asked, ms, size_of};
use std::time::Instant;

// ---- the texts ---------------------------------------------------------------------------------------------------------------------------------

/// A paragraph of prose, no two alike.
pub(in crate::chat_ui) fn prose(n: usize, k: usize) -> String {
    let words = 30 + (n * 7 + k * 3) % 25;
    let said: Vec<String> = (0..words).map(|word| format!("word{}", (n * 11 + k * 5 + word) % 211)).collect();
    format!("step {n} part {k}: {}", said.join(" "))
}

/// Headings, paragraphs, a list with code and a link in it: the shapes of an answer, about `bytes` of them.
pub(in crate::chat_ui) fn markdown(bytes: usize) -> String {
    let mut text = String::with_capacity(bytes + 2048);
    let mut n = 0;
    while text.len() < bytes {
        text.push_str(&format!(
            "## Section {n}\n\n{}\n\n{}\n\n- first point of {n}, with `code_{n}` in it\n- second point of {n}, **bold** and _italic_\n- third point with a [link](https://example.com/{n})\n\n",
            prose(n, 0),
            prose(n, 1)
        ));
        n += 1;
    }
    text
}

/// Fenced blocks of code between a line of words, some of them with blank lines in them, the angle brackets of generic types in them, about `bytes` of them.
pub(in crate::chat_ui) fn code(bytes: usize) -> String {
    let mut text = String::with_capacity(bytes + 4096);
    let mut n = 0;
    while text.len() < bytes {
        text.push_str(&format!("Here is the function number {n}:\n\n```rust\n"));
        for line in 0..40 {
            text.push_str(&format!("    let step_{n}_{line}: Vec<usize> = rows.iter().filter(|row| row.height > {line}.0 && row.id < {n}).map(|row| row.id).collect::<Vec<_>>();\n"));
            if line % 13 == 12 {
                text.push('\n');
            }
        }
        text.push_str("```\n\n");
        n += 1;
    }
    text
}

/// Words of several scripts, an accent written as two letters, a flag, a family of emoji and letters of four bytes, about `bytes` of them, in paragraphs and a list.
pub(in crate::chat_ui) fn unicode(bytes: usize) -> String {
    let lines = [
        "Привет, мир: сегодня мы разбираем, как окно принимает очень длинный ответ агента, слово за словом.",
        "日本語の文章もここにあります。長い返事が一度に届くとき、画面は止まってはいけません。",
        "Cafe\u{301} au lait, a < b, na\u{ef}ve fa\u{e7}ade, \u{1f1f7}\u{1f1fa} \u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466} \u{1d4d0}\u{1d4d1}\u{1d4d2} done \u{2713}",
        "\u{5e9}\u{5dc}\u{5d5}\u{5dd} \u{5e2}\u{5d5}\u{5dc}\u{5dd}, \u{645}\u{631}\u{62d}\u{628}\u{627} \u{628}\u{627}\u{644}\u{639}\u{627}\u{644}\u{645}",
    ];
    let mut text = String::with_capacity(bytes + 1024);
    let mut n = 0;
    while text.len() < bytes {
        text.push_str(&format!("### \u{a7}{n} Раздел\n\n{} ({n})\n\n{}\n\n- {} \u{2022} {n}\n- {}\n\n", lines[n % 4], lines[(n + 1) % 4], lines[(n + 2) % 4], lines[(n + 3) % 4]));
        n += 1;
    }
    text
}

/// What a person's ordinary answer is: a few paragraphs and a block of code.
pub(in crate::chat_ui) fn ordinary(n: usize) -> String {
    format!("Here is the answer to question {n}.\n\n{}\n\n```rust\nfn main() {{ println!(\"{n}\"); }}\n```\n\nThat is all.", prose(n, 0))
}

// ---- the parts -----------------------------------------------------------------------------------------------------------------------------------

/// A cache with nothing in it, for the cut of one answer.
fn fresh() -> RefCell<HashMap<usize, CachedSaid>> {
    RefCell::new(HashMap::new())
}

/// What a part cost: the time, and what it asked of the allocator.
fn timed<T>(work: impl FnOnce() -> T) -> (T, f64, Asked) {
    let began = Instant::now();
    let (out, asked) = asked_in(work);
    (out, ms(began), asked)
}

fn say(table: &Table, what: &str, took: f64, asked: Asked) {
    table.note(what, format!("{took:.1} ms; {} requests, {:.1} MB", asked.requests, asked.bytes as f64 / 1_048_576.0));
}

/// The parts of one cut of `text` as `ensure_said` runs them, each of them on its own, with the words held back (`hold`: the answer is being written) or not.
fn parts_of_one_cut(table: &Table, label: &str, text: &str, hold: bool) {
    let long = text.len() > SPLIT_BYTES;
    let (_, took, cost) = timed(|| might_split_said(text, long));
    say(table, &format!("{label}_might_split"), took, cost);
    let (_, took, cost) = timed(|| words_hash(text, hold, long));
    say(table, &format!("{label}_words_hash"), took, cost);
    let (mended, took, cost) = timed(|| if hold { mend_stream::mend(text) } else { None });
    say(table, &format!("{label}_mend ({})", if mended.is_some() { "mended" } else { "as it is" }), took, cost);
    let input = mended.as_deref().unwrap_or(text);
    if hold {
        let (kept, took, cost) = timed(|| without_half_a_fence(input).len());
        say(table, &format!("{label}_without_half_a_fence (kept {kept} of {})", input.len()), took, cost);
    }
    let angle = input.contains('<');
    if angle {
        let (calls, took, cost) = timed(|| printed_call::parts(input, hold).len());
        say(table, &format!("{label}_printed_call_parts ({calls} parts)"), took, cost);
    }
    let (mended_pipes, took, cost) = timed(|| table_rows::with_leading_pipes(input).len());
    say(table, &format!("{label}_with_leading_pipes ({mended_pipes} bytes)"), took, cost);
    let (_, took, cost) = timed(|| folds::may_hold(input));
    say(table, &format!("{label}_folds_may_hold"), took, cost);
    let (plain, took, cost) = timed(|| plain_words_blocks(input));
    say(table, &format!("{label}_plain_words_blocks ({} blocks)", plain.len()), took, cost);
    drop(plain);
    let (raw, took, cost) = timed(|| blocks_held(input, hold));
    say(table, &format!("{label}_blocks_held_whole ({} blocks)", raw.len()), took, cost);
    let (cut_len, took, cost) = timed(|| row_blocks_count(&raw));
    say(table, &format!("{label}_row_blocks_count ({cut_len} rows)"), took, cost);
    let kept = raw.clone();
    let (rows, took, cost) = timed(|| row_blocks_from(kept));
    say(table, &format!("{label}_row_blocks_from ({} blocks)", rows.len()), took, cost);
    drop(raw);
    let (_, took, cost) = timed(|| rows.iter().map(hash_of).fold(0u64, u64::wrapping_add));
    say(table, &format!("{label}_hash_of_each_block"), took, cost);
    let (_, took, cost) = timed(|| visual::ends_open(text));
    say(table, &format!("{label}_ends_open"), took, cost);
    let made = rows.clone();
    let (shared, took, cost) = timed(|| made.into_iter().map(SharedBlock::from_block).collect::<Vec<_>>());
    say(table, &format!("{label}_shared_blocks"), took, cost);
    drop(shared);
    let (entry, took, cost) = timed(|| ensure_said(&fresh(), 0, text));
    say(table, &format!("{label}_ensure_said_whole_cold ({} blocks)", entry.blocks.len()), took, cost);
    let store = fresh();
    ensure_said(&store, 0, text);
    let (_, took, cost) = timed(|| ensure_said(&store, 0, text));
    say(table, &format!("{label}_ensure_said_again"), took, cost);
}

/// What two mends of the cut spare, each beside the work as it was before it, on the words of this case: the last line read first for half a fence (the lines before it were all read), and the
/// lines of a block of words put together once (they were joined and copied again without the blank ends).
fn spared_work(table: &Table, label: &str, text: &str) {
    let (_, took, cost) = timed(|| without_half_a_fence(text).len());
    say(table, &format!("{label}_half_a_fence_now"), took, cost);
    let (_, took, cost) = timed(|| super::cut_reuse_tests::half_a_fence_before(text).len());
    say(table, &format!("{label}_half_a_fence_before"), took, cost);
    let paragraphs = || text.split("\n\n").map(|paragraph| paragraph.lines().map(std::borrow::Cow::Borrowed).collect::<Vec<_>>()).collect::<Vec<_>>();
    let mut now = paragraphs();
    let mut out = Vec::new();
    let (_, took, cost) = timed(|| {
        for prose in &mut now {
            flush_prose(prose, &mut out);
        }
    });
    say(table, &format!("{label}_prose_blocks_now ({} blocks)", out.len()), took, cost);
    let mut before = paragraphs();
    let mut out = Vec::new();
    let (_, took, cost) = timed(|| {
        for prose in &mut before {
            super::cut_reuse_tests::flushed_before(prose, &mut out);
        }
    });
    say(table, &format!("{label}_prose_blocks_before ({} blocks)", out.len()), took, cost);
}

/// The text of an answer as it grows: `steps` cuts of the first parts of it, the answer being written, then the one cut when it is done (the words are no longer held back), and for a
/// comparison one cut of all of it by itself. What each costs, and what they all cost together.
fn growth(table: &Table, label: &str, text: &str, steps: usize) {
    let cache = SaidCache::default();
    cache.set_writing(Some(0));
    let (mut together, mut asked_all) = (0.0f64, Asked::default());
    let (mut longest, mut first, mut last) = (0.0f64, 0.0f64, 0.0f64);
    for step in 1..=steps {
        let mut end = text.len() * step / steps;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        let (_, took, cost) = timed(|| ensure_split_said(&cache, 0, &text[..end]));
        together += took;
        asked_all = Asked { bytes: asked_all.bytes + cost.bytes, requests: asked_all.requests + cost.requests };
        longest = longest.max(took);
        if step == 1 {
            first = took;
        }
        last = took;
    }
    table.note(
        &format!("{label}_growth_x{steps}_first_last_longest_together_ms"),
        format!("{first:.1} {last:.1} {longest:.1} {together:.1}; {} requests, {:.1} MB", asked_all.requests, asked_all.bytes as f64 / 1_048_576.0),
    );
    cache.set_writing(None);
    let (_, took, cost) = timed(|| ensure_split_said(&cache, 0, text));
    say(table, &format!("{label}_growth_then_done (the words are not held back)"), took, cost);
    let (_, took, cost) = timed(|| ensure_split_said(&SaidCache::default(), 0, text));
    say(table, &format!("{label}_one_cut_of_all_by_itself"), took, cost);
    // The same end of the turn as it was before the words were spared a second cut: they are cut again.
    let again = SaidCache::default();
    again.set_writing(Some(0));
    ensure_split_said(&again, 0, text);
    again.set_writing(None);
    NO_REUSE.with(|flag| flag.set(true));
    let (_, took, cost) = timed(|| ensure_split_said(&again, 0, text));
    NO_REUSE.with(|flag| flag.set(false));
    say(table, &format!("{label}_growth_then_done_cut_again_as_before"), took, cost);
}

fn kb(name: &str, standard: usize) -> usize {
    size_of(name, standard) * 1024
}

fn run(case: &str, text: String) {
    let table = Table::new(&format!("cut_costs_{case}"));
    table.note("message_bytes", text.len());
    parts_of_one_cut(&table, "held", &text, true);
    parts_of_one_cut(&table, "done", &text, false);
    spared_work(&table, case, &text);
    growth(&table, case, &text, size_of("CURSIO_BIG_GROWTH_STEPS", 20));
}

#[test]
fn cut_costs_markdown() {
    if asked() {
        run("markdown", markdown(kb("CURSIO_BIG_MARKDOWN_KB", 5 * 1024)));
    }
}

#[test]
fn cut_costs_code() {
    if asked() {
        run("code", code(kb("CURSIO_BIG_MARKDOWN_KB", 5 * 1024)));
    }
}

#[test]
fn cut_costs_unicode() {
    if asked() {
        run("unicode", unicode(kb("CURSIO_BIG_MARKDOWN_KB", 5 * 1024)));
    }
}

#[test]
fn cut_costs_ordinary_control() {
    if asked() {
        let table = Table::new("cut_costs_ordinary");
        let texts: Vec<String> = (0..200).map(ordinary).collect();
        let (_, took, cost) = timed(|| texts.iter().map(|text| ensure_said(&fresh(), 0, text).blocks.len()).sum::<usize>());
        table.note("two_hundred_ordinary_answers_cut_cold", format!("{took:.1} ms; {} requests, {:.2} MB", cost.requests, cost.bytes as f64 / 1_048_576.0));
    }
}
