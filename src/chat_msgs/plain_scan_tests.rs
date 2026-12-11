//! The plain text of a line with runs of backticks in it is made in a time that grows with the line (b312, fix98 p5). The arm of the backtick in
//! `inline_into` looked for the run that shuts a piece of code one place at a time to the end of the line, and each place counted the ticks that
//! follow it: when no later run had as many ticks as the one that opened the code, as in a line whose runs FALL in length, every run cost the rest
//! of the line, and a run of n ticks followed by one of n - 1 cost the square of n. Only a made-up text does it, but the Thread's find, copy and
//! quote read the plain text of every item (the measurement at the end of this file says what the old scan and the new one take). `Ticks` finds the
//! runs once, and with them the first run that is long enough, in a step. The text that comes out is the same for every line: the function as it was
//! is kept here, word for word, as the oracle that the new one is held to.

use super::*;
use std::time::Duration;

/// `inline_into` as it was before b312, word for word: the arm of the backtick looks at every place after the run for the one that shuts
/// it, and counts the ticks after each place.
fn inline_into_before_b312(out: &mut String, text: &str) {
    if !text.bytes().any(|b| matches!(b, b'\\' | b'`' | b'!' | b'[' | b'*' | b'_' | b'~')) {
        out.push_str(text);
        return;
    }
    let chars: Vec<char> = text.chars().collect();
    // The emphasis marks that were taken off and are waited for: the mark and how long its run is.
    let mut open: Vec<(char, usize)> = Vec::new();
    // What is looked for ahead is found once for as many marks as come before it, so that a long line is read in a time that grows
    // with it: the next `]` and `)` (`Ahead`), and where the last run that could shut an emphasis is (`last_closing`).
    let (mut brackets, mut parens) = (Ahead::new(']'), Ahead::new(')'));
    // MENDED with the function that it is the reference of: one place for each kind of mark that is taken (a strike through is one tilde or two, each its own), as that function has.
    let mut closings: [Option<Option<usize>>; 9] = [None; 9];
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        match c {
            '\\' if chars.get(at + 1).is_some_and(|next| next.is_ascii_punctuation()) => {
                out.push(chars[at + 1]);
                at += 2;
            }
            '`' => {
                let run = run_of(&chars, at);
                // Code is its own words, up to the next run of as many ticks.
                match (at + run..chars.len()).find(|&from| chars[from] == '`' && chars[from..].iter().take_while(|next| **next == '`').count() == run) {
                    Some(close) => {
                        out.extend(&chars[at + run..close]);
                        at = close + run;
                    }
                    None => {
                        out.extend(&chars[at..at + run]);
                        at += run;
                    }
                }
            }
            '!' | '[' => {
                let label_from = if c == '!' && chars.get(at + 1) == Some(&'[') { at + 2 } else if c == '[' { at + 1 } else { 0 };
                let link = (label_from > 0)
                    .then(|| {
                        let close = brackets.find(&chars, label_from)?;
                        (chars.get(close + 1) == Some(&'(')).then_some(())?;
                        let end = parens.find(&chars, close + 2)?;
                        Some((label_from..close, close + 2..end, end))
                    })
                    .flatten();
                match link {
                    Some((label, url, end)) => {
                        let label: String = chars[label].iter().collect();
                        // MENDED with the function that it is the reference of: the address is read as `destination` reads it (spaces round it and a title after it are not part of it).
                        let url: String = destination(&chars[url].iter().collect::<String>()).to_string();
                        let label = inline_before_b312(&label);
                        if url.is_empty() || url == label {
                            out.push_str(&label);
                        } else {
                            out.push_str(&label);
                            out.push_str(" (");
                            out.push_str(&url);
                            out.push(')');
                        }
                        at = end + 1;
                    }
                    None => {
                        out.push(c);
                        at += 1;
                    }
                }
            }
            '*' | '_' | '~' => {
                let run = run_of(&chars, at);
                // MENDED with the function that it is the reference of: a strike through is one tilde or two, as the window draws it (it was two only).
                let wanted = if c == '~' { run <= 2 } else { run <= 3 };
                let before = at.checked_sub(1).map(|i| chars[i]);
                let after = chars.get(at + run).copied();
                if wanted && open.last() == Some(&(c, run)) && before.is_some_and(|b| !b.is_whitespace()) {
                    // It shuts what was opened.
                    open.pop();
                    at += run;
                } else if wanted
                    && after.is_some_and(|a| !a.is_whitespace())
                    // An underscore inside a word is part of the word.
                    && !(c == '_' && before.is_some_and(|b| b.is_alphanumeric()))
                    && {
                        let slot = match (c, run) {
                            ('*', 1) => 0,
                            ('*', 2) => 1,
                            ('*', 3) => 2,
                            ('_', 1) => 3,
                            ('_', 2) => 4,
                            ('_', 3) => 5,
                            ('~', 1) => 6,
                            ('~', 2) => 7,
                            _ => 8,
                        };
                        closings[slot].get_or_insert_with(|| last_closing(&chars, c, run)).is_some_and(|last| last > at + run)
                    }
                {
                    open.push((c, run));
                    at += run;
                } else {
                    out.extend(&chars[at..at + run]);
                    at += run;
                }
            }
            _ => {
                out.push(c);
                at += 1;
            }
        }
    }
}

/// One line of Markdown as its words, by the function as it was.
fn inline_before_b312(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    inline_into_before_b312(&mut out, text);
    out
}

/// The answer of `work` and the CPU time that its thread took for it, if it comes within `limit` of the wall clock: a scan that is quadratic is
/// found out then, and not after the minute that it takes (the thread that is left is let go of when the test ends). What it costs is the CPU clock
/// of its thread and not the wall's, which moves for nothing when the process is not run for seconds.
fn within<T: Send + 'static>(limit: Duration, work: impl FnOnce() -> T + Send + 'static) -> Option<(T, Duration)> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let began = crate::testkit::mutate::thread_cpu_time();
        let answer = work();
        let _ = tx.send((answer, crate::testkit::mutate::thread_cpu_time().saturating_sub(began)));
    });
    rx.recv_timeout(limit).ok()
}

/// Runs of backticks that FALL in length, with a letter after each: `most` ticks, then `most - 1`, down to one. No run has a later run with as many
/// ticks, so none of them shuts, and each of them was a look at the rest of the line (`most` of 630 is a line of about 200,000 characters).
fn runs_that_fall(most: usize) -> String {
    (1..=most).rev().map(|n| format!("{}a ", "`".repeat(n))).collect()
}

/// A run of `n` ticks and, after a letter, one of `n - 1`: the second has no place that has `n` ticks after it, and the old scan counted the ticks
/// after each of its places.
fn a_run_and_one_tick_fewer(n: usize) -> String {
    format!("{}a{}", "`".repeat(n), "`".repeat(n - 1))
}

#[test]
fn runs_of_backticks_that_nothing_shuts_cost_a_line_its_length_and_not_its_square() {
    // Each of them has no code in it, so what comes back is the line as it is. The bound is a second of the CPU of the thread, a long way over
    // what a line of this length costs now; the measurement at the end of this file says what the old scan took.
    for (what, line) in [
        ("runs that fall", runs_that_fall(630)),
        ("a run and one tick fewer", a_run_and_one_tick_fewer(30_000)),
        ("one run of a million ticks", "`".repeat(1_000_000)),
    ] {
        let text = line.clone();
        let (plain, took) = within(Duration::from_secs(30), move || inline(&text)).unwrap_or_else(|| panic!("{what}: not made plain within 30 s"));
        assert!(took < Duration::from_secs(1), "{what}: {took:?} of CPU time");
        assert_eq!(plain, line, "{what}");
    }
}

#[test]
fn a_line_that_is_read_through_the_plain_text_of_an_item_is_as_quick() {
    // The same through `plain_of`, which is what find, copy and quote ask: a word first, for a line that begins with three ticks is a fence.
    let line = format!("x {}", runs_that_fall(630));
    let text = line.clone();
    let (plain, took) = within(Duration::from_secs(30), move || plain_of(&text)).unwrap_or_else(|| panic!("not made plain within 30 s"));
    assert!(took < Duration::from_secs(1), "{took:?} of CPU time");
    assert_eq!(plain, line.trim());
}

#[test]
fn code_that_is_shut_far_off_or_by_the_run_that_follows_is_still_code() {
    // The runs that shut are found by the same step as the runs that do not: the first run after the opening one that is long enough, and its last
    // ticks (a longer run shuts it with the ticks at its end, and what is before them in that run is part of the code).
    for (line, said) in [
        ("`a` b", "a b"),
        ("`` a ` b `` c", " a ` b  c"),
        ("```a``` b ``c`` d", "a b c d"),
        ("`a``b`c", "a`b`c"),
        ("`a```b`", "a``b`"),
        ("`a ``` b `` c", "a `` b `` c"),
    ] {
        assert_eq!(inline(line), said, "{line:?}");
        assert_eq!(inline(line), inline_before_b312(line), "{line:?}");
    }
    let far = format!("`{}`", "a ".repeat(100_000));
    let (plain, took) = within(Duration::from_secs(30), move || inline(&far)).expect("a shut piece of code is made plain within 30 s");
    assert_eq!(plain, "a ".repeat(100_000));
    assert!(took < Duration::from_secs(1), "{took:?} of CPU time");
    // A line of runs that fall and then one that is long enough to shut the first: the first run takes everything up to the end of that one.
    let fall_then_long = format!("{}{}", runs_that_fall(50), "`".repeat(60));
    assert_eq!(inline(&fall_then_long), inline_before_b312(&fall_then_long));
}

#[test]
fn what_a_line_is_made_into_is_what_it_was_for_every_short_line_of_ticks_and_letters() {
    // Every line of up to 16 ticks and letters, so every way that runs rise, fall and meet; then every line of up to four of the twelve characters that
    // mean something to the function, a link's label with ticks in it among them; then lines made up by a generator that is the same every time,
    // with ticks in half of the places, so that runs are long and many.
    fn each_line(alphabet: &[char], most: usize, line: &mut String, each: &mut impl FnMut(&str)) {
        each(line);
        if line.len() < most {
            for &c in alphabet {
                line.push(c);
                each_line(alphabet, most, line, each);
                line.pop();
            }
        }
    }
    let mut checked = 0usize;
    each_line(&['`', 'a'], 16, &mut String::new(), &mut |line| {
        assert_eq!(inline(line), inline_before_b312(line), "{line:?}");
        checked += 1;
    });
    assert_eq!(checked, (1 << 17) - 1);
    let alphabet = ['a', ' ', '*', '_', '~', '`', '[', ']', '(', ')', '!', '\\'];
    each_line(&alphabet, 4, &mut String::new(), &mut |line| {
        assert_eq!(inline(line), inline_before_b312(line), "{line:?}");
        checked += 1;
    });
    let mut seed = 0x2545_F491_4F6C_DD1Du64;
    let mut next = move || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize
    };
    for _ in 0..40_000 {
        let mut line = String::new();
        for _ in 0..(next() % 48) {
            line.push(if next() % 2 == 0 { '`' } else { alphabet[next() % alphabet.len()] });
        }
        assert_eq!(inline(&line), inline_before_b312(&line), "{line:?}");
        checked += 1;
    }
    for line in [
        "`` a ` b `` and ``` c `` and ````` d ```",
        "[`a``](u) and [`b`](`c`) and ![``](```x```)",
        "**`bold code`** and `*not em*` and `` ` `` and `a` `b` `c`",
        "`a`\\``b` and \\`a` and `a\\` and ``a\\``",
        "```rust\nnot a fence here: ``` but `x` is code",
    ] {
        assert_eq!(inline(line), inline_before_b312(line), "{line:?}");
        checked += 1;
    }
    assert!(checked > 190_000, "{checked}");
}

/// The numbers of the report: `cargo test --release --features offscreen plain_scan_tests::measure -- --ignored --nocapture`. It prints the CPU time of
/// the thread, in the test profile, that the old scan and the new one take for lines that made the old one quadratic. The old scan, as it was measured
/// on 2026-10-27 (b312): runs that fall, 5,250 characters 52 ms, 20,500 characters 797 ms, 45,750 characters 3,963 ms, 81,000 characters 13,416 ms (four
/// times the line, about sixteen times the time); a run and one tick fewer, 10,000 characters 156 ms, 20,000 characters 645 ms, 40,000 characters 2,692 ms.
/// The same lines, the old scan and the new one in one binary while other builds ran on the machine (the numbers of one machine move with its load, the
/// shape does not): old 72, 1,625, 11,468 and 35,964 ms against new 0, 2, 5 and 9 ms; old 413, 1,630 and 6,509 ms against new 1, 1 and 4 ms.
#[test]
#[ignore = "a measurement, not a check: it prints the CPU time of the old scan and of the new one"]
fn measure_the_old_scan_and_the_new_one_on_the_lines_that_made_the_old_one_quadratic() {
    fn cpu(work: impl FnOnce() -> String) -> (String, Duration) {
        let began = crate::testkit::mutate::thread_cpu_time();
        let answer = work();
        (answer, crate::testkit::mutate::thread_cpu_time().saturating_sub(began))
    }
    for most in [100, 200, 300, 400] {
        let line = runs_that_fall(most);
        let (old, took_old) = cpu(|| inline_before_b312(&line));
        let (new, took_new) = cpu(|| inline(&line));
        assert_eq!(old, new);
        eprintln!("runs that fall, {} characters: the old scan {} ms, the new one {} ms", line.len(), took_old.as_millis(), took_new.as_millis());
    }
    for n in [5_000, 10_000, 20_000] {
        let line = a_run_and_one_tick_fewer(n);
        let (old, took_old) = cpu(|| inline_before_b312(&line));
        let (new, took_new) = cpu(|| inline(&line));
        assert_eq!(old, new);
        eprintln!("a run and one tick fewer, {} characters: the old scan {} ms, the new one {} ms", line.len(), took_old.as_millis(), took_new.as_millis());
    }
}
