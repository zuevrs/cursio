//! Tests only: what the readers of an agent's session files are given by a file that is not what its agent writes (see
//! `testkit::mutate`): lines that are cut, long, deep or not text, numbers that are too big, and files that end in the middle.

use super::*;
use crate::testkit::mutate::{self, INPUTS, Rng, within, within_cpu};
use std::io::{BufReader, Cursor};

fn corpus() -> Vec<Vec<u8>> {
    let lines = [
        r#"{"type":"user","message":{"role":"user","content":"rename it"},"uuid":"u1"}"#,
        r#"{"type":"assistant","message":{"id":"m1","content":[{"type":"text","text":"Done: renamed."}],"usage":{"input_tokens":10,"output_tokens":5,"cache_read_input_tokens":3,"cache_creation_input_tokens":2}},"requestId":"r1","uuid":"a1"}"#,
        r#"{"type":"assistant","isSidechain":true,"message":{"id":"m2","content":[{"type":"text","text":"helper"}],"usage":{"input_tokens":1,"output_tokens":1}},"uuid":"a2"}"#,
        r#"{"type":"session","id":"o1","cwd":"/w/app"}"#,
        r#"{"type":"message","message":{"role":"assistant","content":[{"type":"text","text":"Finished the rename in all the files."}],"usage":{"input":100,"output":50,"cacheRead":0,"cacheWrite":0}}}"#,
        r#"{"type":"event_msg","payload":{"type":"agent_message","message":"all done"}}"#,
        r#"{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":1000,"cached_input_tokens":100,"output_tokens":20,"total_tokens":1020}}}}"#,
    ];
    let mut items: Vec<Vec<u8>> = lines.iter().map(|line| format!("{line}\n").into_bytes()).collect();
    items.push(lines.join("\n").into_bytes());
    items
}

const PRODUCTS: [Product; 3] = [Product::Claude, Product::Codex, Product::Omp];

/// What the lines are, as `next_line` should say it: how each ends, and what is in the buffer, by what a person would do.
fn expected_lines(input: &[u8], most: usize) -> Vec<(&'static str, Vec<u8>)> {
    input
        .split_inclusive(|byte| *byte == b'\n')
        .map(|line| {
            let ends = line.last() == Some(&b'\n');
            let body = line.len() - usize::from(ends);
            match (body > most, ends) {
                (true, _) => ("long", Vec::new()),
                (false, true) => ("whole", line.to_vec()),
                (false, false) => ("cut", line.to_vec()),
            }
        })
        .collect()
}

fn read_lines(mut reader: impl BufRead, most: usize) -> Vec<(&'static str, Vec<u8>)> {
    let (mut line, mut out) = (Vec::new(), Vec::new());
    loop {
        let how = match next_line(&mut reader, &mut line, most).unwrap() {
            Next::End => return out,
            Next::Whole => "whole",
            Next::Cut => "cut",
            Next::Long => "long",
        };
        out.push((how, line.clone()));
    }
}

#[test]
fn the_lines_of_a_file_are_what_a_person_would_split_it_into_with_any_buffer_and_any_bound() {
    let mut rng = Rng::new(0x5e55);
    mutate::run("session lines", &corpus(), INPUTS, 0x5e5, |input| {
        for most in [8, 100, MOST_LINE] {
            let expected = expected_lines(input, most);
            let capacity = 1 + rng.below(40);
            assert_eq!(read_lines(BufReader::with_capacity(capacity, Cursor::new(input)), most), expected, "most {most}, buffer {capacity}");
        }
    });
}

#[test]
fn what_the_lines_of_a_file_add_up_to_is_read_as_far_as_the_file_goes_and_never_more_than_it_says() {
    let mut rng = Rng::new(0x5e56);
    mutate::run("session digests", &corpus(), INPUTS, 0x5e6, |input| {
        for product in PRODUCTS {
            let most = [64, 4096, MOST_LINE][rng.below(3)];
            let capacity = 1 + rng.below(300);
            let (digest, let_go) = digest_lines(product, BufReader::with_capacity(capacity, Cursor::new(input)), most).expect("a file that is read");
            assert!(let_go <= input.len() / (most + 1) + 1, "{let_go} lines let go of");
            // The same whatever the buffer was.
            let again = digest_lines(product, Cursor::new(input), most).unwrap();
            assert_eq!(again, (digest.clone(), let_go), "{product:?}, buffer {capacity}");
            if let Some(recap) = &digest.recap {
                assert!(recap.chars().count() <= 400, "a recap of {} characters", recap.chars().count());
            }
        }
        // And what is said of a title and a recap by a string that is anything at all.
        let text = String::from_utf8_lossy(input);
        let _ = title_of(&text);
        let _ = recap_of(&text);
    });
}

#[test]
fn a_file_cut_in_the_middle_of_a_line_is_the_file_without_that_line() {
    // What is being written is not read: the lines before it are what the file says, whatever product it is.
    let file = corpus().pop().unwrap();
    for product in PRODUCTS {
        let whole = digest_lines(product, Cursor::new(&file), MOST_LINE).unwrap().0;
        for cut in 0..file.len() {
            let ends = file[..cut].iter().rposition(|byte| *byte == b'\n').map_or(0, |end| end + 1);
            let by_lines = digest_lines(product, Cursor::new(&file[..ends]), MOST_LINE).unwrap();
            assert_eq!(digest_lines(product, Cursor::new(&file[..cut]), MOST_LINE).unwrap(), by_lines, "{product:?} cut at {cut}");
        }
        let _ = whole;
    }
}

#[test]
fn a_session_file_that_is_deep_long_or_huge_in_its_numbers_is_read_and_does_not_end_the_program() {
    let big = "18446744073709551615";
    let usage = |n: &str| format!(r#"{{"type":"assistant","message":{{"id":"m","usage":{{"input_tokens":{n},"output_tokens":{n},"cache_read_input_tokens":{n},"cache_creation_input_tokens":{n}}}}}}}"#);
    let omp = |n: &str| format!(r#"{{"type":"message","message":{{"role":"assistant","usage":{{"input":{n},"output":{n},"cacheRead":{n},"cacheWrite":{n}}}}}}}"#);
    for (product, text) in [
        (Product::Claude, format!("{}\n{}\n", usage(big), usage(big).replace("\"m\"", "\"n\""))),
        (Product::Omp, format!("{}\n{}\n", omp(big), omp(big))),
        (Product::Claude, format!("{}\n", usage("1e999"))),
        (Product::Claude, format!("{}\n", "[".repeat(2_000_000))),
        (Product::Omp, format!("{}\n", "{\"usage\":".repeat(500_000))),
    ] {
        within("a file of what is too big", 2, || {
            let (digest, _) = digest_lines(product, Cursor::new(text.as_bytes()), MOST_LINE).unwrap();
            let _ = digest.usage.map(|usage| usage.total());
        });
    }
    // Lines of 10 MB with no end, and 100,000 lines of nothing at all.
    let endless = vec![b'x'; 10 << 20];
    let (_, let_go) = within("10 MB of one line", 2, || digest_lines(Product::Claude, Cursor::new(&endless), MOST_LINE).unwrap());
    assert_eq!(let_go, 1, "the line is longer than the bound, and is read to its end and let go of");
    let nothing = vec![b'\n'; 1 << 20];
    within("a million empty lines", 2, || digest_lines(Product::Omp, Cursor::new(&nothing), MOST_LINE).unwrap());
}

#[test]
fn an_agent_that_says_it_used_something_in_every_line_of_a_big_file_costs_what_the_lines_say() {
    // 400,000 messages that each have an id of their own: what is kept for them is a number each, and is told.
    let mut text = String::new();
    for n in 0..400_000 {
        text.push_str(&format!("{{\"type\":\"assistant\",\"message\":{{\"id\":\"m{n}\",\"usage\":{{\"input_tokens\":1,\"output_tokens\":1}}}}}}\n"));
    }
    // All of it is work on bytes in memory, so what is bounded is its CPU time: its wall time, at a load of 100, is the scheduler's (5 s of CPU come to
    // most of the minute of `WALL_LIMIT` then).
    let (digest, _) = within_cpu("400,000 messages", 2, || digest_lines(Product::Claude, Cursor::new(text.as_bytes()), MOST_LINE).unwrap());
    assert_eq!(digest.usage.map(|usage| (usage.fresh, usage.out)), Some((400_000, 400_000)));
}
