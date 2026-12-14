//! Rows that stream (b2500, b2501) and a turn that ends under a reader's eyes. The words of an answer come a few at a time, and a paragraph that is half written is not the paragraph that
//! it will be: a link whose `)` has not come yet would be a long line of raw words, and when the `)` comes one short underlined one; the row would be shorter than it was a frame before,
//! the end of the list a line nearer, and everything under it would move up by the difference in one frame. Cursor holds such a row at the tallest height it had
//! (`monotonic-streaming`) and lets a settled answer keep that height (`reservedMinHeight`). What these walks found is that the body of an answer here never gets shorter, written
//! a piece at a time (every mark that Markdown has, and a link whose address is some lines long, cut at every place), nor when the turn ends: `mend_stream` closes what is open and
//! keeps a half-written address out of the words, `blocks_held` keeps a block that is not whole from being drawn, and the room that stands under the end while the turn works is a space
//! of its own, outside the body, which is the end's to give and to take (`rest`; the rows over it stand where they were). So no mechanism holds a height: the walks pin
//! what is true, and a change that makes a streaming body shorter for a frame is red here before it is a jump on his screen.
//!
//! What the walks did find moved a reader, and not by a height: `motion::at_the_end` said that a reader is at the end of the conversation when it is no further below the list than ONE ROW, and the
//! last row is the answer that is written, which is a line taller in each frame. A reader who stood 20 points over the end and let ten lines come in under him was still "within a row" of it (the
//! row was 830 points), so the row that came when the answer was long enough to be cut into rows took him to the end, 300 points in one frame, and he followed the writing from there:
//! `f_ends_*` were red with 55 of 161 frames that moved the rows by more than the hand gave, 68.5 points at the most. The way was cut to the row's and no more than two lines then, and is `RETAKE` now
//! (the measure of the arrow of the way back, `motion::at_the_end`): these walks pin it; their control (`x_ends_one_row_60`) lets the list take every reader for one at the end for a walk and sees the jump.
//!
//! The body is measured by the box that the paint names `chat-said-N` (the answer and not the room under it), the row of a thought or of a call by how tall the list keeps the last row.

use super::*;

/// The address of a link that is written long, so that its raw words are some lines of a pane of `BIG` and its one short word is a part of one.
const ADDRESS: &str = "https://example.com/documentation/of/the/walks/in/a/long/thread/with/many/rows/and/runs/of/work/that/open/and/shut/over/the/view/and/under/it/and/the/address/goes/on/like/this/for/a/while/more/so/that/the/raw/words/are/some/lines/of/the/pane";

/// What the agent says, in the order it says it: a few words, the link with no `)` yet (or plain words), the `)`, and the rest of the sentence.
fn chunks(link: bool) -> [String; 4] {
    let first = "A few words first, as an answer begins, so that the paragraph has a line of its own before the link comes. ".to_string();
    let rest = " and the rest of the sentence goes on after it for a line or two more, as an answer does.".to_string();
    if link {
        [first, format!("The notes that go with it are at [the docs of the walks]({ADDRESS}"), ")".to_string(), rest]
    } else {
        [first, "The notes that go with it are at the docs of the walks".to_string(), ".".to_string(), rest]
    }
}

/// How tall the list keeps each row of the item `item`, as the last frame laid them out (an answer that is long is more than one row).
fn heights_of(opened: &Opened, cx: &mut TestAppContext, item: usize) -> Vec<f32> {
    cx.update(|cx| {
        let view = opened.view.read(cx);
        let Some(rows) = view.list_rows_of(item) else { return Vec::new() };
        let list = view.list.read(cx);
        rows.filter_map(|row| list.row_span(row).map(|(top, bottom)| bottom - top)).collect()
    })
}

/// How tall the body of the answer at `item` is, as the last frame drew it: the box that is named `chat-said-N`, which is the answer and not the room that stands under it.
fn body_of(item: usize) -> Option<f32> {
    crate::probe::drawn_of(&format!("chat-said-{item}")).map(|found| found.3)
}

/// How tall the list keeps the last row, as the last frame laid it out.
fn last_row(opened: &Opened, cx: &mut TestAppContext) -> Option<f32> {
    cx.update(|cx| {
        let list = opened.view.read(cx).list.read(cx);
        let last = list.item_count().checked_sub(1)?;
        list.row_span(last).map(|(top, bottom)| bottom - top)
    })
}

/// One frame of a stream: what was told in the step that it belongs to, how many frames after it, the heights of the rows of the answer and the height of its body.
struct Frame {
    label: String,
    parts: Vec<f32>,
    body: Option<f32>,
}

impl Frame {
    fn height(&self) -> f32 {
        self.parts.iter().sum()
    }
}

/// What is told, and the frames after it (the pace of an answer that is written is the executor's, and goes on by a frame at a time).
fn tell(cx: &mut TestAppContext, opened: &Opened, item: usize, label: &str, events: Vec<Event>, seen: &mut Vec<Frame>) {
    hear(cx, opened.handle, &opened.terminal, &opened.view, events);
    for k in 0..30 {
        opened.frame(cx);
        let parts = heights_of(opened, cx, item);
        if !parts.is_empty() {
            seen.push(Frame { label: format!("{label} +{k}"), parts, body: body_of(item) });
        }
    }
}

/// An answer that is written in the steps that are given: the height of its row in each frame. `first` is what the answer says when the turn begins. `above` is a reader who stands on the
/// answer, so that the list does not follow its end; without it the reader is at the end, and the row is held in the box that glides.
fn run(cx: &mut TestAppContext, first: String, steps: Vec<(&str, Vec<Event>)>, above: bool) -> Vec<Frame> {
    let later = vec![user("Write the notes down"), Event::Started, Event::Working { doing: None, secs: 1 }, said(first, true)];
    let scene = Scene { name: "streams", history: finished(14), later, front: true, find: false };
    let opened = scene.open(cx, BIG);
    let item = cx.update(|cx| opened.view.read(cx).terminal.read(cx).chat().expect("the Thread is a chat").items.len() - 1);
    if above {
        stand_at(&opened, cx, item);
    }
    let mut seen = Vec::new();
    tell(cx, &opened, item, "the words", Vec::new(), &mut seen);
    for (label, events) in steps {
        tell(cx, &opened, item, label, events, &mut seen);
    }
    seen
}

/// An answer that is written in the four chunks. `ends_with_it` is the turn ending in the very frame in which the `)` comes.
fn stream(cx: &mut TestAppContext, link: bool, above: bool, ends_with_it: bool) -> Vec<Frame> {
    let [first, open, close, rest] = chunks(link);
    let steps = if ends_with_it {
        vec![("the link without its end", vec![said(open, false)]), ("the end of the link and of the turn", vec![said(close, false), said(rest, false), done()])]
    } else {
        vec![("the link without its end", vec![said(open, false)]), ("the end of the link", vec![said(close, false)]), ("the rest of it", vec![said(rest, false)])]
    };
    run(cx, first, steps, above)
}

/// The numbers of a stream, as a table: the heights where they changed, the rows of the answer, the body and what the step was.
fn tell_the_heights(name: &str, seen: &[Frame]) {
    eprintln!("stream\t{name}\tframes\t{}", seen.len());
    let mut last = (f32::NEG_INFINITY, f32::NEG_INFINITY);
    for frame in seen {
        let now = (frame.height(), frame.body.unwrap_or(-1.0));
        if (now.0 - last.0).abs() > 0.01 || (now.1 - last.1).abs() > 0.01 {
            eprintln!("stream\t{name}\t{}\trows {:.1}\tbody {:.1}\t{:?}", frame.label, now.0, now.1, frame.parts);
            last = now;
        }
    }
}

/// The frames of `seen` whose body is shorter than the body of the frame before (the frames that have none are left out), as the label and by how much.
fn shrinks(seen: &[Frame]) -> Vec<(String, f32)> {
    let bodies: Vec<(&str, f32)> = seen.iter().filter_map(|frame| frame.body.map(|body| (frame.label.as_str(), body))).collect();
    bodies.windows(2).filter(|pair| pair[1].1 < pair[0].1 - 0.01).map(|pair| (pair[1].0.to_string(), pair[1].1 - pair[0].1)).collect()
}

#[gpui_kit::test]
fn the_row_of_an_answer_that_is_written_is_never_shorter_than_it_was_while_it_is_written(cx: &mut TestAppContext) {
    let seen = stream(cx, true, true, false);
    tell_the_heights("h_streams", &seen);
    assert!(seen.iter().any(|frame| frame.height() > 0.0), "the row of the answer was measured");
    for pair in seen.windows(2) {
        assert!(pair[1].height() >= pair[0].height() - 0.01, "the row got shorter while the answer was written: {} was {:.1}, and {} is {:.1}", pair[0].label, pair[0].height(), pair[1].label, pair[1].height());
    }
    let most = seen.iter().map(Frame::height).fold(0.0, f32::max);
    assert!(most > seen[0].height() + 4.0, "the row grew as the words came: {:.1} then {most:.1}", seen[0].height());
}

#[gpui_kit::test]
fn the_body_of_an_answer_that_has_been_written_is_not_shorter_when_the_turn_ends_than_it_was_while_it_was_written(cx: &mut TestAppContext) {
    for (name, link, above) in [("i_ends_link_above", true, true), ("i_ends_link_tail", true, false), ("i_ends_plain_above", false, true), ("i_ends_plain_tail", false, false)] {
        let seen = stream(cx, link, above, true);
        tell_the_heights(name, &seen);
        let ends = seen.iter().position(|frame| frame.label.starts_with("the end of the link and of the turn")).expect("the end was told");
        let tallest = seen[..ends].iter().filter_map(|frame| frame.body).fold(0.0, f32::max);
        assert!(tallest > 0.0, "{name}: the body of the answer was drawn while it was written");
        for frame in &seen[ends..] {
            if let Some(body) = frame.body {
                assert!(body >= tallest - 0.01, "{name}: the body is shorter at the end of the turn than it was while it was written: {} is {body:.1}, and it was {tallest:.1}", frame.label);
            }
        }
        assert!(shrinks(&seen).is_empty(), "{name}: the body got shorter in some frame: {:?}", shrinks(&seen));
    }
}

/// An answer with every mark that Markdown has and that is read half way while it is written: a heading, bold, code, a link, a list that nests, a quotation, a table, a block of code and a
/// last line. It is short of what cuts an answer into rows, so that it is one row and its body is one box.
const STRESS: &str = "## The plan for the notes\n\nHere is a **bold claim** and some `inline code` and a [link to the docs](https://example.com/docs/page) in a sentence that is long enough to wrap onto a second line of the pane, so that the wrapping matters.\n\n1. First item with **bold** text\n2. Second item with a [link](https://example.com/a/very/long/path/that/goes/on/and/on/and/on/for/a/while/more) in it\n   - nested item one\n   - nested item two with `code`\n3. Third item\n\n> A quotation that says something and is also long enough to wrap onto a second line in the pane of the walks.\n\n| Name | Value |\n|------|-------|\n| a    | 1     |\n| b    | 2     |\n\n```rust\nfn main() {\n    println!(\"hello\");\n}\n```\n\n- a list after the code\n- with two items\n\nThe last paragraph, with *emphasis*, ~~strike~~ and a final [link](https://example.com).\n";

/// The answer `STRESS` written seven bytes at a time (a piece ends inside a mark, a word or an address, and is cut at a character), the heights of its body after each piece, and after the
/// end of the turn. The pieces that made it shorter than it was, and by how much.
fn stress(cx: &mut TestAppContext, above: bool) -> (Vec<f32>, Vec<(usize, f32, String)>) {
    let later = vec![user("Write the notes down"), Event::Started, Event::Working { doing: None, secs: 1 }, said("Here are the notes.\n\n".to_string(), true)];
    let scene = Scene { name: "stress", history: finished(14), later, front: true, find: false };
    let opened = scene.open(cx, BIG);
    let item = cx.update(|cx| opened.view.read(cx).terminal.read(cx).chat().expect("the Thread is a chat").items.len() - 1);
    if above {
        // The reader stands on the answer itself, so that its body is drawn (the box is named only when it is) and the list does not follow the end.
        stand_at(&opened, cx, item);
    }
    let (mut heights, mut shrank) = (Vec::new(), Vec::new());
    let mut told = 0;
    let mut tail = String::new();
    while told < STRESS.len() {
        let mut to = (told + 7).min(STRESS.len());
        while !STRESS.is_char_boundary(to) {
            to += 1;
        }
        let piece = STRESS[told..to].to_string();
        tail.push_str(&piece);
        told = to;
        hear(cx, opened.handle, &opened.terminal, &opened.view, vec![said(piece, false)]);
        for _ in 0..2 {
            opened.frame(cx);
        }
        if let Some(height) = body_of(item) {
            if let Some(before) = heights.last().copied().filter(|before| height < before - 0.5) {
                let from = tail.char_indices().rev().nth(40).map_or(0, |(at, _)| at);
                shrank.push((heights.len(), height - before, tail[from..].replace('\n', "\\n")));
            }
            heights.push(height);
        }
    }
    hear(cx, opened.handle, &opened.terminal, &opened.view, vec![done()]);
    for _ in 0..30 {
        opened.frame(cx);
        if let Some(height) = body_of(item) {
            if let Some(before) = heights.last().copied().filter(|before| height < before - 0.5) {
                shrank.push((heights.len(), height - before, "the turn ended".to_string()));
            }
            heights.push(height);
        }
    }
    (heights, shrank)
}

fn tell_the_stress(name: &str, heights: &[f32], shrank: &[(usize, f32, String)]) {
    let tallest = heights.iter().cloned().fold(0.0, f32::max);
    eprintln!("stress\t{name}\tframes\t{}\tfirst\t{:.1}\ttallest\t{tallest:.1}\tshrank\t{}", heights.len(), heights.first().copied().unwrap_or(0.0), shrank.len());
    for (at, by, text) in shrank {
        eprintln!("stress\t{name}\tshrank at piece {at}\tby {by:.1}\tafter\t{text}");
    }
}

fn stress_is_never_shorter(cx: &mut TestAppContext, name: &str, above: bool) {
    let (heights, shrank) = stress(cx, above);
    tell_the_stress(name, &heights, &shrank);
    assert!(heights.len() > 100, "{name}: the body of the answer was drawn in the frames of the stream: {}", heights.len());
    let (first, tallest) = (heights[0], heights.iter().cloned().fold(0.0, f32::max));
    assert!(tallest > first + 300.0, "{name}: the body grew as the marks came: {first:.1} then {tallest:.1}");
    assert!(shrank.is_empty(), "{name}: the body of the answer got shorter while it was written or when the turn ended: {shrank:?}");
}

#[gpui_kit::test]
fn the_body_of_an_answer_with_every_mark_never_gets_shorter_for_a_reader_on_it(cx: &mut TestAppContext) {
    stress_is_never_shorter(cx, "o_stress_above", true);
}

#[gpui_kit::test]
fn the_body_of_an_answer_with_every_mark_never_gets_shorter_for_a_reader_at_the_end(cx: &mut TestAppContext) {
    stress_is_never_shorter(cx, "p_stress_tail", false);
}

/// A row at the end of the list that is told again and again as it grows (a thought that is written, a call whose line is told longer as more of it is known), at the end of the list where the
/// reader is: how tall the list keeps it after each step, with three frames after each. A row never gets shorter in a step while it is told; what it does when it ends is a change of its state.
fn row_stream(cx: &mut TestAppContext, name: &str, steps: Vec<Vec<Event>>) -> Vec<f32> {
    let later = vec![user("Look it up"), Event::Started, Event::Working { doing: None, secs: 1 }];
    let scene = Scene { name: "row_streams", history: finished(14), later, front: true, find: false };
    let opened = scene.open(cx, BIG);
    let mut heights = Vec::new();
    for events in steps {
        hear(cx, opened.handle, &opened.terminal, &opened.view, events);
        for _ in 0..3 {
            opened.frame(cx);
        }
        heights.extend(last_row(&opened, cx));
    }
    eprintln!("row_stream\t{name}\tsteps\t{}\tfirst\t{:.1}\tlast\t{:.1}\ttallest\t{:.1}", heights.len(), heights.first().copied().unwrap_or(0.0), heights.last().copied().unwrap_or(0.0), heights.iter().cloned().fold(0.0, f32::max));
    heights
}

fn never_shorter(name: &str, heights: &[f32]) {
    assert!(heights.len() >= 10, "{name}: the row was measured after the steps: {}", heights.len());
    for (at, pair) in heights.windows(2).enumerate() {
        assert!(pair[1] >= pair[0] - 0.01, "{name}: the row got shorter in step {}: it was {:.1} and is {:.1}", at + 1, pair[0], pair[1]);
    }
}

#[gpui_kit::test]
fn a_thought_that_is_written_never_gets_shorter_while_it_is_told(cx: &mut TestAppContext) {
    let thought = "I should read [the notes of the walks](https://example.com/notes/of/the/walks/page) first, and then **go through** the rows one by one, so that `nothing` is missed on the way; after that the list of what changed can be written down in a few lines, and the answer can be said.";
    let mut told = 0;
    let mut steps = Vec::new();
    while told < thought.len() {
        let to = (told + 9).min(thought.len());
        steps.push(vec![Event::Thought { text: thought[told..to].to_string() }]);
        told = to;
    }
    let heights = row_stream(cx, "q_thought", steps);
    never_shorter("q_thought", &heights);
}

#[gpui_kit::test]
fn a_call_whose_line_is_told_longer_as_more_of_it_is_known_never_gets_shorter_while_it_is_told(cx: &mut TestAppContext) {
    let steps = (1..=14)
        .map(|n| {
            let title = format!("cargo test --locked --release --features offscreen -- {}", "chat_ui::window_tests::scroll_walks::streams ".repeat(n));
            vec![Event::ToolBegan { id: "c1".into(), title, kind: "execute".into(), parent: None, agent: None, args: None }]
        })
        .collect();
    let heights = row_stream(cx, "r_call", steps);
    never_shorter("r_call", &heights);
}

#[gpui_kit::test]
fn a_call_of_a_tool_whose_arguments_are_told_longer_never_gets_shorter_while_it_is_told(cx: &mut TestAppContext) {
    let steps = (1..=14)
        .map(|n| {
            let args = format!("path=src/chat_ui/window_tests {}", "pattern=scroll_walks ".repeat(n));
            vec![Event::ToolBegan { id: "c2".into(), title: "Search the notes".into(), kind: "other".into(), parent: None, agent: None, args: Some(args) }]
        })
        .collect();
    let heights = row_stream(cx, "s_call_args", steps);
    never_shorter("s_call_args", &heights);
}

/// The answer that a turn at work has at the start of `ends_in_sight`: two paragraphs, which is one row (`split`: false), or five, which is more than `SPLIT_BYTES` and so a row for each block.
fn answer_at_work(split: bool) -> Vec<Event> {
    let said_first = if split { answer(5, 50) } else { answer(2, 40) };
    vec![user("Now go through the rest of the rows"), Event::Started, Event::Working { doing: None, secs: 2 }, said(said_first, true)]
}

/// What the agent says in frame `k` of the walks that follow: a line, and in every sixth frame (the third, the ninth, ...) a new paragraph, which is a row of its own once the answer is cut into
/// rows. The first one comes after three lines, when the reader who stood a few points over the end has three lines of the answer more under him than he had.
fn the_next_piece(k: usize) -> Event {
    let text = if k % 6 == 3 { format!("\n\nParagraph {k}: {}", "word ".repeat(12)) } else { format!(" And {k} more: {}", "word ".repeat(12)) };
    said(text, false)
}

/// The turn ends while the end of its answer is a little under the reader's view: he is `above` points over the end, the answer is written a line at a time (a row comes every sixth line, and in
/// the answer that is one row at the start the cut into rows comes once, when it is long enough) and the turn ends in frame 60. The reader has not touched the list, so nothing in sight moves.
/// The room that stands under the end of the answer while the turn works is a gap of the window's look: a reader who is less than that over the end has the end of the answer in view, and
/// one who is not much more has it so near that the first row that comes (the third line, in the answer that is cut into rows) takes him to the end, as it should (`a_row_comes_...` below).
/// The readers of the answer that is cut are therefore far over the end, 400 points and more (a reader at 250 points, 23 beyond the room of that day, was the walk of the edge itself, and the
/// look of the live line took it from the edge: that walk was a pin of a gap and is deleted, not moved). It gives back the walk and whether the list follows the end when it is over (a reader
/// who has left the end is not taken back to it by what is written under him).
/// What was found (the rule of one row): the reader who stood 20 points over the end and let the answer grow ten lines under him was "within a row" of the end, the row being the answer, and the row
/// that came took him to the end, 300 points in one frame, and he followed the writing from there: 55 of 161 frames moved the rows by more than the hand gave, by 68.5 points at the most.
fn ends_in_sight(cx: &mut TestAppContext, name: &str, split: bool, above: f32) -> (Walk, bool) {
    let opened = open_the_thread(cx, BIG, answer_at_work(split));
    header();
    let gone = opened.put(cx, Start::Above(above));
    eprintln!("{name}: the reader is {gone:.1} points above the end");
    let ends = walk(cx, &opened, name, BIG, 100, PAD_RULES, |k, opened, cx| {
        let told = match k {
            0..60 => vec![the_next_piece(k)],
            60 => vec![done()],
            _ => return (0.0, false),
        };
        hear(cx, opened.handle, &opened.terminal, &opened.view, told);
        (0.0, true)
    });
    report(&ends, &opened, cx);
    let follows = opened.read(cx).follows;
    (ends, follows)
}

#[gpui_kit::test]
fn a_turn_that_ends_with_its_end_under_a_reader_who_has_left_it_moves_nothing_in_sight(cx: &mut TestAppContext) {
    let walks: Vec<Walk> = [
        ("f_ends_one_row_60", false, 60.0),
        ("f_ends_one_row_200", false, 200.0),
        ("f_ends_one_row_400", false, 400.0),
        ("f_ends_in_rows_400", true, 400.0),
        ("f_ends_in_rows_600", true, 600.0),
    ]
    .iter()
    .map(|(name, split, above)| (*name, ends_in_sight(cx, name, *split, *above)))
    .collect::<Vec<_>>()
    .into_iter()
    .map(|(name, (ends, follows))| {
        assert!(!follows, "{name}: the reader did not go back to the end, and the list does not follow it");
        ends
    })
    .collect();
    for done in &walks {
        held(done);
    }
}

/// The control of the walk above: the list that takes every reader for one who is at the end (a reach that nothing is further than, in place of `RETAKE`) carries the reader who has let the answer grow
/// under him to the end by the row that comes, and the walk sees it. If this does not jump, the green of the walk is for want of looking and not for what the list does. (It stood as the list that takes
/// the end to be a row away, which is a rule that the list has not got any more: what it controls is the walk, and the jump that the walk was written for is the same.)
#[gpui_kit::test]
fn a_list_that_takes_every_reader_for_one_at_the_end_is_seen_to_jump_by_the_walk_of_the_turn_that_ends(cx: &mut TestAppContext) {
    let (ends, follows) = {
        let _reach = Reach::of(f32::MAX);
        ends_in_sight(cx, "x_ends_one_row_60", false, 60.0)
    };
    assert!(follows, "the row that came took the reader to the end, and the list went on with the writing");
    assert!(ends.jumps > 0, "and the walk sees it: {} frames of {}", ends.jumps, ends.frames);
    assert!(ends.worst.abs() > 20.0, "by more than a line: {:+.1}", ends.worst);
}

/// A row comes to an answer that is cut into rows, while the end of the list is `wanted` points below its box (`below`, the measure that `motion::at_the_end` and the way back ask): the reader
/// climbs from the end by two points of a pad at a time until it is, and rests his hand for `rest` ms (a list does not take the end for a hand that left it less than a moment ago: only a row can).
/// What comes back: how far the end was below the list, whether the list follows the end after the row came, and where the list stood before and after.
fn a_row_comes(cx: &mut TestAppContext, wanted: std::ops::Range<f32>, rest: u64) -> (f32, bool, (usize, f32), (usize, f32)) {
    let opened = open_the_thread(cx, BIG, answer_at_work(true));
    opened.to_the_end(cx);
    let below = |cx: &mut TestAppContext| cx.update(|cx| opened.view.read(cx).list.read(cx).below());
    for _ in 0..400 {
        if wanted.contains(&below(cx)) {
            break;
        }
        opened.wheel(cx, Wheel::Pixels(2.0));
        opened.frame(cx);
    }
    if rest > 0 {
        opened.settle(cx, rest);
    }
    let at = below(cx);
    assert!(wanted.contains(&at), "the reader climbed to where the end is {wanted:?} below the list, and it is {at}");
    let before = look(&opened, cx);
    hear(cx, opened.handle, &opened.terminal, &opened.view, vec![said("\n\nA new paragraph of the answer.".to_string(), false)]);
    for _ in 0..3 {
        opened.frame(cx);
    }
    let after = look(&opened, cx);
    eprintln!("a_row_comes\tthe end {at:.1} below the list\tfollows {}\tbefore {:?}\tafter {:?}", after.snap.follows, before.anchor, after.anchor);
    (at, after.snap.follows, before.anchor, after.anchor)
}

/// Mended to the new fact (the table of `stays_put.rs` found it): a row that came took a reader who was as far as two lines (48 points) over the end to the end, with the arrow of the way back on his
/// screen, and what he read moved. The list takes the end for a reader who is within `RETAKE` of it and has his hand on the list, which is the way that a hand that comes down is given the end back
/// and the way that the arrow is not shown, and leaves any other where he is: eight points over the end is a reader who has the arrow, and so is one who is sixty.
#[gpui_kit::test]
fn a_row_that_comes_takes_a_reader_who_is_within_four_points_of_the_end_with_it_and_leaves_one_who_is_further_up_where_he_is(cx: &mut TestAppContext) {
    let retake = crate::chat_ui::scroller::RETAKE;
    let (below, follows, ..) = a_row_comes(cx, 1.0..retake - 0.5, 0);
    assert!(below > 0.0 && below <= retake, "the reader is a few points over the end of the answer, within {retake}: {below}");
    assert!(follows, "and the list goes with the row that came, as the arrow was not shown for him");
    for (name, wanted) in [("a few points more", 8.0..40.0), ("a row of the old rule", 60.0..80.0)] {
        let (below, follows, before, after) = a_row_comes(cx, wanted, 600);
        assert!(below > retake, "{name}: the reader is further than {retake} over the end: {below}");
        assert!(!follows, "{name}: the row that came does not take him to the end");
        assert_eq!(before, after, "{name}: and the list stands where it stood: it was at {before:?} and is at {after:?}");
    }
}
