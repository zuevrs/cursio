//! A long answer that comes in a wall, read frame by frame at the end of the Thread: how far the end goes up in each frame while the words of a paragraph of some thousand bytes come into
//! view (an answer of more than 1,200 bytes is in a row for each block from its second block on, whatever is in view of it, so no frame of the way is the frame of a cut), and at the end of
//! the turn while the last words still wait. The numbers are the same in every run (the motion clock and the executor's are moved by the test), and the rows of the list are read as
//! `end_of_reply_steps` reads them.
//!
//! What the tests hold to is a relation, never a size: a frame of a long paragraph is not much more than the usual frame of the same paragraph, and the end of a turn goes one way.

use super::end_of_reply_steps::{Stepped, done, said, table};
use super::strip_narrow::{boxes, size_to};
use super::*;
use crate::chat::How;

/// Words with a number each, so that no two lines of the wall are alike: one paragraph of about `bytes` bytes.
fn wall(bytes: usize) -> String {
    let mut text = String::new();
    let mut at = 0;
    while text.len() < bytes {
        text.push_str(&format!("word{at} "));
        at += 1;
    }
    text.trim_end().to_string()
}

/// `count` paragraphs that are `bytes` bytes together, each beginning with its number.
fn blocks_of(count: usize, bytes: usize) -> String {
    (0..count).map(|at| format!("Paragraph {at} says {}", wall(bytes / count - 20))).collect::<Vec<_>>().join("\n\n")
}

/// What one thing did to the end, in a line: the way in all, the biggest frame, and the frames that moved it.
fn line(one: &Stepped) -> String {
    let total: f32 = one.moves.iter().sum();
    let worst = one.moves.iter().map(|by| by.abs()).fold(0.0_f32, f32::max);
    let last = one.moves.iter().rposition(|by| by.abs() >= 0.5).map_or(0, |at| at + 1);
    let seen: Vec<String> = one.moves[..last].iter().map(|by| format!("{by:.0}")).collect();
    format!("{}: {total:.0} in all, {worst:.0} in the biggest frame, {last} frames: {}", one.what, seen.join(" "))
}

fn first_words() -> Vec<(Vec<Event>, usize)> {
    vec![(vec![said("The loader reads the whole file at once.", true)], 30)]
}

/// The middle of the frames that moved the end by more than a hair: what a usual frame of this answer does.
fn usual(moves: &[f32]) -> f32 {
    let mut moved: Vec<f32> = moves.iter().map(|by| by.abs()).filter(|by| *by > 1.0).collect();
    moved.sort_by(f32::total_cmp);
    moved.get(moved.len() / 2).copied().unwrap_or(0.0)
}

#[gpui_kit::test]
fn a_paragraph_that_comes_whole_moves_the_end_by_what_the_pace_lets_in_in_every_frame_also_where_it_is_first_cut_into_rows(cx: &mut TestAppContext) {
    // 1,000 and 1,150 bytes stay one row for the whole of the way; 1,250, 2,000, 4,000 and 8,000 are in a row for each block from the second block on. The frame of the cut used to be the one
    // that took the page by the box's lag and one step of the pace in one piece (30, 39 and 48 points where the usual frame was 10, 10 and 14). At 8,000 bytes a step of the pace is
    // itself some seventy points, which no box takes in, so the longest is printed and not held to the relation.
    let mut worse = Vec::new();
    for bytes in [1_000, 1_150, 1_250, 2_000, 4_000, 8_000] {
        let rows = table(cx, first_words(), vec![("a paragraph comes whole", vec![said(&format!("\n\n{}", wall(bytes)), false)], 200)]);
        let worst = rows[0].moves.iter().map(|by| by.abs()).fold(0.0_f32, f32::max);
        let usual = usual(&rows[0].moves);
        eprintln!("PARAGRAPH {bytes}: usual {usual:.0}, biggest {worst:.0}; {}\n{}", line(&rows[0]), rows[0].trace);
        if bytes <= 4_000 && worst > 3.0 * usual {
            worse.push(format!("{bytes} bytes: a frame took {worst:.1} where the usual frame takes {usual:.1}"));
        }
    }
    assert!(worse.is_empty(), "no frame of a long paragraph takes more than three times the usual one: {worse:?}");
}

#[gpui_kit::test]
fn an_answer_that_grows_over_the_line_while_the_blocks_in_view_stay_as_they_were_is_cut_into_rows_where_it_stands(cx: &mut TestAppContext) {
    // Three short blocks are in view and a paragraph of 2,000 bytes comes after them: the whole answer is more than a row holds now, and the three blocks that were one row are the first three
    // of its rows. The cut takes the page by nothing, with the box of the third block settled and with it still on its way.
    let mut worse = Vec::new();
    for settled in [60, 4] {
        let setup = vec![
            (vec![said("The loader reads the whole file at once.", true)], 30),
            (vec![said("\n\nThe parser gets the text and the path, so that its messages can name the file.", false)], 30),
            (vec![said("\n\nThe printer writes it back.", false)], settled),
        ];
        let rows = table(cx, setup, vec![("a long paragraph comes", vec![said(&format!("\n\n{}", wall(2_000)), false)], 200)]);
        let worst = rows[0].moves.iter().map(|by| by.abs()).fold(0.0_f32, f32::max);
        let usual = usual(&rows[0].moves);
        eprintln!("GROWS OVER THE LINE, the third block {settled} frames old: usual {usual:.0}, biggest {worst:.0}; {}\n{}", line(&rows[0]), rows[0].trace);
        if worst > 3.0 * usual {
            worse.push(format!("{settled} frames: a frame took {worst:.1} where the usual frame takes {usual:.1}"));
        }
    }
    assert!(worse.is_empty(), "the cut of an answer into rows takes the page by no more than three times the usual frame: {worse:?}");
}

/// A run of moves that goes down by `at_least` or more and comes back up by as much in the frames that follow.
fn dips(moves: &[f32], at_least: f32) -> Vec<String> {
    let mut found = Vec::new();
    for (at, down) in moves.iter().enumerate() {
        if *down <= -at_least {
            let up: f32 = moves[at + 1..moves.len().min(at + 8)].iter().copied().filter(|by| *by > 0.0).sum();
            if up >= at_least {
                found.push(format!("frame {at}: down {down:.0}, up {up:.0} in the 7 frames after"));
            }
        }
    }
    found
}

#[gpui_kit::test]
fn the_end_of_a_turn_goes_one_way_while_the_last_words_of_a_wall_come_into_view(cx: &mut TestAppContext) {
    // The room of the line of work goes when the turn ends (38 points over 200 ms); the last words of a wall are let into view in the quarter of a second after it. A page that goes down
    // with the first and up with the second is a page that goes down 13 points and up 17 in the frames of one end: the room now stays until the last words are in view and goes after them.
    // (Smaller dips are printed: a frame of six points down at the end of some of these turns is in the frames of the base too.)
    let mut found = Vec::new();
    for frames_before in (20..=110).step_by(5) {
        let setup = vec![(vec![said("The loader reads the whole file at once.", true)], 30), (vec![said(&format!("\n\n{}", blocks_of(7, 4_096)), false)], frames_before)];
        let rows = table(cx, setup, vec![("the turn ends", vec![done()], 80)]);
        let small = dips(&rows[0].moves, 3.0);
        eprintln!("END AFTER {frames_before} FRAMES: {}\n  dips: {small:?}", line(&rows[0]));
        if !small.is_empty() {
            eprintln!("{}", rows[0].trace.lines().take(10).collect::<Vec<_>>().join("\n"));
        }
        let dips = dips(&rows[0].moves, 10.0);
        if !dips.is_empty() {
            found.push(format!("the turn ended after {frames_before} frames: {}", dips.join("; ")));
        }
    }
    assert!(found.is_empty(), "the page goes down and up again at the end of a turn: {found:#?}");
}

#[gpui_kit::test]
fn a_wall_that_comes_with_the_end_of_the_turn_is_let_in_over_frames_and_the_end_of_it_goes_one_way(cx: &mut TestAppContext) {
    // The words of a wall of blocks and the end of the turn come in one frame: the pace lets the blocks in by the some hundreds of characters of a step of the flush, and the rows that come glide in.
    // The room of the line stays until the last of them is in view. The end went down by 13 and 8 points and up by 336 and 369 in the frame of the cut of the answer into rows, which was in
    // the middle of the wall (printed with the frames of the cut); now the answer is in rows from its second block on, and the wall comes as the blocks of an answer in rows do.
    let mut found = Vec::new();
    let mut steps = Vec::new();
    for blocks in [7, 11] {
        let rows = table(
            cx,
            first_words(),
            vec![("the turn ends with a wall that comes with it", vec![said(&format!("\n\n{}", blocks_of(blocks, 4_096)), false), done()], 300)],
        );
        eprintln!("WALL AND END TOGETHER {blocks}: {}\n{}", line(&rows[0]), rows[0].trace);
        let dips = dips(&rows[0].moves, 6.0);
        if !dips.is_empty() {
            found.push(format!("{blocks} blocks: the page goes down and up again: {dips:?}"));
        }
        let worst = rows[0].moves.iter().map(|by| by.abs()).fold(0.0_f32, f32::max);
        let usual = usual(&rows[0].moves);
        if worst > 3.0 * usual {
            steps.push(format!("{blocks} blocks: a frame took {worst:.1} where the usual frame takes {usual:.1}"));
        }
    }
    assert!(found.is_empty(), "a wall that comes with the end of a turn: {found:#?}");
    assert!(steps.is_empty(), "no frame of a wall that comes with the end of a turn takes more than three times the usual one: {steps:#?}");
}

/// `count` paragraphs of exactly `each` bytes (without the blank line between them), each beginning with its number and made of numbered words, so that two texts of different sizes
/// break their lines in the same number of lines.
fn sized_paragraphs(count: usize, each: usize) -> String {
    (0..count)
        .map(|at| {
            let mut text = format!("Paragraph {at} says");
            let mut word = 0;
            while text.len() + 7 <= each {
                text.push_str(&format!(" w{word:03}x"));
                word += 1;
            }
            while text.len() < each {
                text.push('x');
            }
            text
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn at_rest(text: &str) -> Vec<Event> {
    vec![
        Event::User { text: "what does it do".into(), queued: false, files: Vec::new() },
        Event::Said { text: text.into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
    ]
}

/// How tall an answer of `count` paragraphs of `each` bytes is at rest, the same number of lines in each, from the top of its first block to the foot of its copy line, and how far the copy
/// line stands under the foot of the last block: where the number of blocks and bytes is under the cut into rows (1,200 bytes) it is one row, and over it a row for each block.
fn at_rest_heights(cx: &mut TestAppContext, count: usize, each: usize) -> (usize, f32, f32) {
    let text = sized_paragraphs(count, each);
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, at_rest(&text));
    size_to(cx, handle, 860.0, 1400.0);
    let found = boxes(cx, handle);
    let mut proses: Vec<_> = found.iter().filter(|(name, _)| name.starts_with("chat-prose-")).collect();
    proses.sort_by(|a, b| a.1.1.total_cmp(&b.1.1));
    let first = proses.first().map_or(0.0, |(_, b)| b.1);
    let strip = found.iter().find(|(name, _)| name.starts_with("msg-strip-")).map(|(_, b)| *b).expect("the copy line of the answer is drawn");
    let said = found.iter().find(|(name, _)| name.starts_with("chat-said-") && !name.contains("fade")).map(|(_, b)| *b).expect("the answer is drawn");
    eprintln!("REST {count} x {each} = {} bytes, {} blocks: from {first:.0} to {:.0}, the copy line at {:.0}+{:.0}, the answer at {:.0}+{:.0}", text.len(), proses.len(), strip.1 + strip.3, strip.1, strip.3, said.1, said.3);
    (proses.len(), strip.1 + strip.3 - first, strip.1 - first)
}

#[gpui_kit::test]
fn an_answer_is_as_tall_at_rest_in_one_row_as_in_a_row_for_each_block_so_the_cut_moves_nothing_by_its_layout(cx: &mut TestAppContext) {
    // 8 paragraphs of 140 and of 152 bytes break in the same number of lines, and the second is over the cut (1,200 bytes), the first under it.
    for (count, under, over) in [(8, 140, 152), (10, 112, 124)] {
        let (one, one_height, one_strip) = at_rest_heights(cx, count, under);
        let (many, many_height, many_strip) = at_rest_heights(cx, count, over);
        assert!(one < many, "{count} blocks of {under} bytes are fewer rows than of {over}: {one} against {many}");
        assert!((one_height - many_height).abs() <= 0.5, "{count} blocks: {one_height} in one row against {many_height} in rows of their own");
        assert!((one_strip - many_strip).abs() <= 0.5, "{count} blocks: the copy line stands {one_strip} from the top in one row and {many_strip} in rows of their own");
    }
}
