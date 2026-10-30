//! A Mermaid diagram of two hundred labels in Chinese (b466; Tern's class "wide-and-combining-text"): what such a block may hold in memory and what it may
//! cost, read where the window reads it (`visual::preview`, which the card asks and keeps in `MADE`). What the text can make is bounded by `mermaid.rs`
//! (`MOST_SOURCE` 64 KiB, `MOST_NODES` 80, `MOST_EDGES` 160, `MOST_LABEL` 160 characters in `MOST_LINES` 7 lines) and what is made by `visual.rs`
//! (`MOST_SVG` 256 KiB, `MOST_SIDE` 1200 points): so the held bytes of a picture are those of an SVG of at most 256 KiB and its bitmap is made at the
//! card's size, and a diagram of more than the most nodes is no picture at all. A resident-memory reading of the whole test binary cannot say this (every
//! test of the binary shares the process), so the bounds are read where they are made: a picture is a `Figure` only when the SVG that came out of the
//! layout passed `normalise_svg`, which refuses more than `MOST_SVG`.

use super::*;
use crate::chat_ui::visual::{Preview, Visual, preview};
use crate::testkit::mutate::{LIMIT, thread_cpu_time};

/// A flowchart of `nodes` boxes, each with a label of `chars` Chinese characters, joined in a ring with a chord from every second box.
fn flow_in_chinese(nodes: usize, chars: usize) -> String {
    let words: Vec<char> = "\u{5904}\u{7406}\u{8bf7}\u{6c42}\u{5e76}\u{8fd4}\u{56de}\u{7ed3}\u{679c}\u{68c0}\u{67e5}\u{914d}\u{7f6e}\u{5199}\u{5165}\u{6587}\u{4ef6}\u{8bfb}\u{53d6}\u{7f13}\u{5b58}".chars().collect();
    let mut source = String::from("flowchart LR\n");
    for i in 0..nodes {
        let label: String = (0..chars).map(|k| words[(i * 7 + k) % words.len()]).collect();
        source.push_str(&format!("  N{i}[\"{i}{label}\"]\n"));
    }
    for i in 0..nodes {
        source.push_str(&format!("  N{i} --> N{}\n", (i + 1) % nodes));
        if i % 2 == 0 {
            source.push_str(&format!("  N{i} --> N{}\n", (i * 7 + 3) % nodes));
        }
    }
    source
}

#[test]
fn a_diagram_of_two_hundred_labels_in_chinese_is_refused_in_words_and_holds_no_picture() {
    let source = flow_in_chinese(200, 12);
    assert!(source.len() < 64 * 1024, "the source is within what is read: {} bytes", source.len());
    let began = thread_cpu_time();
    let made = preview(Visual::Mermaid, &source, Theme::new(Appearance::Dark));
    let took = thread_cpu_time() - began;
    match made {
        Preview::Off(why) => assert_eq!(why, "Too big to draw", "the card says why there is no picture"),
        Preview::Figure(_) => panic!("two hundred boxes were drawn as a picture"),
        _ => panic!("a diagram is a figure or nothing"),
    }
    assert!(took < LIMIT, "the refusal costs no layout: {took:?} of thread CPU time");
}

#[test]
fn a_diagram_of_the_most_boxes_in_the_longest_labels_in_chinese_is_a_picture_within_the_bounds_or_is_refused_in_words() {
    // 80 boxes and 120 lines, each box with 150 characters of Chinese (the label is cut at 160 and set in at most seven lines).
    let source = flow_in_chinese(80, 150);
    assert!(source.len() < 64 * 1024, "the source is within what is read: {} bytes", source.len());
    let began = thread_cpu_time();
    let made = preview(Visual::Mermaid, &source, Theme::new(Appearance::Dark));
    let took = thread_cpu_time() - began;
    match made {
        // A figure passed `normalise_svg`: the SVG is at most `MOST_SVG` bytes and the picture at most `MOST_SIDE` points on a side.
        Preview::Figure(_) => {}
        Preview::Off(why) => assert!(!why.is_empty(), "a diagram that is not drawn says why"),
        _ => panic!("a diagram is a figure or nothing"),
    }
    assert!(took < LIMIT, "the layout of the most that is drawn takes a bounded time: {took:?} of thread CPU time");
}
