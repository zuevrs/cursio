//! The third pass of the audit `night_wire_hostile_agent` for what a program says to its pane in the Tern Surface Protocol (2026-11-15): the piece that
//! the second pass left without a test (a message split in pieces that go over what they may come to), and the costs that the second pass found and did
//! not mend, each now with the time or the memory it comes to and a bound that the cost is held to.
//!
//! The cells are `Matrix` cells (a run with `--nocapture` prints the table, and the `MEASURE` lines say the figures of the costs). The time is the thread's own
//! CPU, in the test program, where this crate is not optimised: the figures are several times those of the program that is shipped. A cost that is the count of some work (the bytes that
//! a splice asks of the allocator, the rows that a paint lays out) is held to that count (`cell_counted`) and its time is only printed: the same work takes a busy machine two or three times the CPU.

use super::omp_fixtures::*;
use super::*;
use crate::testkit::alloc::asked_by;
use crate::testkit::matrix::Matrix;
use crate::testkit::mutate::thread_cpu_time;
use crate::testkit::slack_for;
use std::time::Duration;

fn need(holds: bool, words: impl FnOnce() -> String) -> Result<(), String> {
    if holds { Ok(()) } else { Err(words()) }
}

/// What a surface may hold in all, as these tests have it: the host's own number is not read here, so that a change of it is seen by a test that says what it
/// must be.
const SURFACE_HOLDS: usize = 128 << 20;

/// The errors that the program was told, as the words of each.
fn errors_told(reply: &[u8]) -> Vec<String> {
    said(reply).into_iter().filter(|event| event["ev"] == "error").filter_map(|event| event["msg"].as_str().map(str::to_string)).collect()
}

/// One piece of a split message, as a program writes it: `c=` names the message, `m=1` says that more follows.
fn piece(verb: char, id: &str, more: bool, body: &[u8]) -> Vec<u8> {
    let mut bytes = format!("\x1b_tsp;{verb};c={id};{}", if more { "m=1;" } else { "" }).into_bytes();
    bytes.extend_from_slice(body);
    bytes.extend_from_slice(b"\x1b\\");
    bytes
}

/// A frame of operations, said in pieces of 200,000 bytes under one name, and the errors that it was told.
fn say_in_pieces(tsp: &mut Tsp, name: &str, frame: &Value) -> Vec<String> {
    let body = frame.to_string();
    let mut told = Vec::new();
    for (at, part) in body.as_bytes().chunks(200_000).enumerate() {
        told.extend(errors_told(&tsp.feed(&piece('f', name, (at + 1) * 200_000 < body.len(), part)).reply));
    }
    told
}

/// What the surface holds, counted by one that does not know what the host keeps: the text of every property of every node and the words of its ids.
fn held_by(tsp: &mut Tsp) -> usize {
    let surface = tsp.doc.surface_mut("s:1").expect("the surface is open");
    surface
        .nodes
        .iter()
        .map(|(id, node)| id.len() + node.kind.len() + serde_json::to_string(&node.props).map_or(0, |text| text.len()))
        .sum()
}

fn cpu_of(work: impl FnOnce()) -> Duration {
    let began = thread_cpu_time();
    work();
    thread_cpu_time().saturating_sub(began)
}

/// What `work` took of the thread's CPU, which is told and not judged, and how many bytes it asked of the allocator, which is what it copied and is the count
/// that a cell holds it to (the same on every machine, where the CPU of the same copies is two or three times as much on a busy one).
fn counted(work: impl FnOnce()) -> (Duration, u64) {
    let began = thread_cpu_time();
    let ((), asked) = asked_by(work);
    (thread_cpu_time().saturating_sub(began), asked)
}

// ---- the pieces of one message

#[test]
fn pieces_that_come_to_more_than_the_limit_are_dropped_once_and_what_follows_still_works() {
    let mut matrix = Matrix::new("tsp joined limit");
    let body = vec![b'a'; 250_000];
    // 104 pieces of 250,000 bytes are 26 million: past the 24 MiB that the pieces of one message may come to.
    let pieces = JOINED_LIMIT / body.len() + 4;
    matrix.cell("one message of 104 pieces, then a frame", (pieces * body.len()) as u64, || {
        let mut tsp = Tsp::new(SIZE, true);
        open_regions(&mut tsp);
        let mut told = Vec::new();
        for at in 0..pieces {
            let fed = tsp.feed(&piece('f', "big", at + 1 < pieces, &body));
            told.extend(errors_told(&fed.reply));
            need(fed.native.is_empty(), || format!("piece {at} of a message that is never whole was taken in as news"))?;
        }
        // The pieces that come after the drop begin a message of their own, which is no JSON and is told so: the drop is told once.
        let dropped = told.iter().filter(|line| line.contains("dropped") && line.contains("over")).count();
        need(dropped == 1, || format!("{dropped} replies that say a message was dropped for its size: {told:?}"))?;
        need(told.iter().all(|line| line.contains("dropped") || line.contains("malformed")), || format!("a reply that is of neither: {told:?}"))?;
        // The program goes on: a frame that is whole is done.
        let fed = add_to(&mut tsp, "main", json!({ "id": "after", "k": "text", "p": { "text": "after" } }), 2);
        need(errors_told(&fed.reply).is_empty() && !fed.native.is_empty(), || "a frame after the dropped message was not done".to_string())
    });
    matrix.cell("a stream of pieces under one name that never ends", 80_000_000, || {
        let mut tsp = Tsp::new(SIZE, true);
        open_regions(&mut tsp);
        let mut told = 0;
        // 320 pieces of 250,000 bytes are three messages that are over the limit, one after the other: each is dropped when it is, and what is held is never more
        // than the limit and a piece.
        for _ in 0..320 {
            told += errors_told(&tsp.feed(&piece('f', "endless", true, &body)).reply).len();
            let held = tsp.joining.as_ref().map_or(0, |open| open.body.len());
            need(held <= JOINED_LIMIT, || format!("{held} bytes of pieces are held"))?;
        }
        need((2..=4).contains(&told), || format!("{told} replies to a stream of 80 million bytes in pieces"))
    });
    matrix.cell("the pieces are exactly the limit, and no JSON", JOINED_LIMIT as u64, || {
        let mut tsp = Tsp::new(SIZE, true);
        open_regions(&mut tsp);
        let whole = vec![b'z'; JOINED_LIMIT];
        let mut told = Vec::new();
        let mut at = 0;
        while at < whole.len() {
            let end = (at + 250_000).min(whole.len());
            told.extend(errors_told(&tsp.feed(&piece('f', "exact", end < whole.len(), &whole[at..end])).reply));
            at = end;
        }
        need(told.len() == 1 && told[0].contains("malformed f body"), || format!("a body of exactly the limit that is no JSON: {told:?}"))
    });
    matrix.end();
}

// ---- the text of a node: `splice`

/// A node that has a text of `size` letters, put in by a frame in pieces (a frame holds what one string holds).
fn with_text(size: usize) -> Tsp {
    let mut tsp = Tsp::new(SIZE, true);
    open_regions(&mut tsp);
    let node = json!({ "id": "t", "k": "text", "p": { "text": "a".repeat(size) } });
    let told = say_in_pieces(&mut tsp, "text", &json!({ "sf": "s:1", "s": 2, "ops": [["add", "t", "main", null, node]] }));
    assert!(told.is_empty(), "{told:?}");
    tsp
}

#[test]
fn a_program_that_edits_a_long_text_a_little_at_a_time_is_not_made_to_copy_all_of_it_for_each_edit() {
    let mut matrix = Matrix::new("tsp splice");
    // A text of six million letters, edited at its end two hundred times: one letter is put in and one is taken out each time. The splice made the text a
    // list of 16-bit units and a list again and a text again, three copies of it for each edit.
    // What the cells hold at most is the text put in (the pieces, the joined body, the value that is read, the node's copy and the copy that tells the window
    // each have it once, and the cell has its own), so the bound of memory is nine times the text: the edits themselves hold nothing, which what they asked of the
    // allocator shows. That count is what the cells are judged by, and not the clock: all the edits of a cell together ask for less than the text once, where
    // three copies for each edit were six hundred of it, and the same walk of six megabytes costs a busy machine two or three times the CPU that it costs a quiet one.
    matrix.cell_counted("200 splices of a text of 6,000,000 letters", 6_000_000, 9, || {
        let mut tsp = with_text(6_000_000);
        let (took, asked) = counted(|| {
            for at in 0..200 {
                let ops = json!([["splice", "t", 5_999_990 + (at % 5), 1, "b"]]);
                let fed = feed(&mut tsp, 'f', json!({ "sf": "s:1", "s": 3 + at, "ops": ops }));
                assert!(errors_told(&fed.reply).is_empty(), "{:?}", errors_told(&fed.reply));
            }
        });
        eprintln!("MEASURE tsp splice | 200 splices of a text of 6,000,000 letters | {} ms of CPU, {asked} bytes asked of the allocator", took.as_millis());
        need(asked < 6_000_000, || format!("200 splices asked the allocator for {asked} bytes, and the text is 6,000,000: they copy it"))?;
        let surface = tsp.doc.surface_mut("s:1").unwrap();
        let text = surface.nodes["t"].props["text"].as_str().unwrap_or_default();
        need(text.len() == 6_000_000 && text.contains('b'), || format!("the text is {} letters", text.len()))
    });
    // The same in ONE frame: a hundred splices said together, which the pane's lock is held for as one piece of work.
    matrix.cell_counted("a frame of 100 splices of a text of 6,000,000 letters", 6_000_000, 9, || {
        let mut tsp = with_text(6_000_000);
        let ops: Vec<Value> = (0..100).map(|at| json!(["splice", "t", 5_999_990 + (at % 5), 1, "b"])).collect();
        let (took, asked) = counted(|| {
            let fed = feed(&mut tsp, 'f', json!({ "sf": "s:1", "s": 3, "ops": ops }));
            assert!(errors_told(&fed.reply).is_empty(), "{:?}", errors_told(&fed.reply));
        });
        eprintln!("MEASURE tsp splice | a frame of 100 splices of a text of 6,000,000 letters | {} ms of CPU, {asked} bytes asked of the allocator", took.as_millis());
        need(asked < 6_000_000, || format!("a frame of 100 splices asked the allocator for {asked} bytes, and the text is 6,000,000: they copy it"))
    });
    // The same with letters of two bytes: the offsets are in 16-bit units and a letter of two bytes is one. The text is walked up to the place of the edit (the
    // first byte of each letter says how long it is) and is never copied: that walk is what is left, 17 to 24 ms for each edit of six megabytes in this program,
    // where this crate is not optimised, against 90 to 100 ms that the copies cost, and on a busy machine two or three times that. It is not timed: what the walk
    // may come to is counted by `a_cut_of_a_text_walks_no_more_of_it_than_lies_before_the_end_of_the_cut`, and that nothing is copied by what the edits ask of the allocator.
    matrix.cell_counted("200 splices of a text of 3,000,000 letters of two bytes", 6_000_000, 9, || {
        let mut tsp = Tsp::new(SIZE, true);
        open_regions(&mut tsp);
        let node = json!({ "id": "t", "k": "text", "p": { "text": "\u{e9}".repeat(3_000_000) } });
        say_in_pieces(&mut tsp, "text", &json!({ "sf": "s:1", "s": 2, "ops": [["add", "t", "main", null, node]] }));
        let (took, asked) = counted(|| {
            for at in 0..200 {
                feed(&mut tsp, 'f', json!({ "sf": "s:1", "s": 3 + at, "ops": [["splice", "t", 2_999_990 + (at % 5), 1, "b"]] }));
            }
        });
        eprintln!("MEASURE tsp splice | 200 splices of a text of 3,000,000 letters of two bytes | {} ms of CPU, {asked} bytes asked of the allocator", took.as_millis());
        need(asked < 6_000_000, || format!("200 splices asked the allocator for {asked} bytes, and the text is 6,000,000: they copy it"))?;
        let surface = tsp.doc.surface_mut("s:1").unwrap();
        let text = surface.nodes["t"].props["text"].as_str().unwrap_or_default();
        need(text.chars().count() == 3_000_000 && text.contains('b'), || format!("the text is {} letters", text.chars().count()))
    });
    // The offsets are in 16-bit units, as the protocol has them: a text with letters of two and of four bytes is edited at the unit and not at the byte, a
    // cut between the halves of a letter of four bytes leaves the half that is not whole as the replacement letter, and an offset past the end is the end.
    matrix.cell("splices of a text that has letters of one, two and four bytes", 64, || {
        let mut tsp = Tsp::new(SIZE, true);
        open_regions(&mut tsp);
        add_to(&mut tsp, "main", json!({ "id": "t", "k": "text", "p": { "text": "a\u{e9}\u{1f600}z" } }), 2);
        // Units: a=0, e-acute=1, the emoji=2..3, z=4. Take out the emoji and put in two letters, then a letter at the end, then past the end.
        for (at, op) in [json!(["splice", "t", 2, 2, "XY"]), json!(["splice", "t", 4, 0, "!"]), json!(["splice", "t", 99, 3, "?"])].into_iter().enumerate() {
            feed(&mut tsp, 'f', json!({ "sf": "s:1", "s": 3 + at, "ops": [op] }));
        }
        let text = tsp.doc.surface_mut("s:1").unwrap().nodes["t"].props["text"].as_str().unwrap_or_default().to_string();
        need(text == "a\u{e9}XY!z?", || format!("the text is {text:?}"))?;
        add_to(&mut tsp, "main", json!({ "id": "u", "k": "text", "p": { "text": "a\u{1f600}b" } }), 9);
        // Units: a=0, the emoji=1..2, b=3. Taking one unit from 2 cuts the emoji in two.
        feed(&mut tsp, 'f', json!({ "sf": "s:1", "s": 10, "ops": [["splice", "u", 2, 1, "-"]] }));
        let cut = tsp.doc.surface_mut("s:1").unwrap().nodes["u"].props["text"].as_str().unwrap_or_default().to_string();
        need(cut == "a\u{fffd}-b", || format!("the text cut between the halves of a letter is {cut:?}"))
    });
    matrix.end();
}

/// The walk that an edit of a long text costs is counted in bytes, and not timed: a cut looks at no more of the text than lies before the end of the cut, a text of
/// letters of one byte is not walked, and an end that falls between the halves of a letter of four bytes is found by the walk and told so.
#[test]
fn a_cut_of_a_text_walks_no_more_of_it_than_lies_before_the_end_of_the_cut() {
    let two = "\u{e9}".repeat(1_000);
    // Ten letters in and one taken out: the walk ends at the end of the eleventh, which is 22 bytes of the 2,000.
    assert_eq!(cut_of(&two, 10, 1), (Some((20, 22)), 22));
    // The same at the end of the text: the walk is all of it, which is what an edit at the end of a text of two-byte letters costs, and all that it costs.
    assert_eq!(cut_of(&two, 999, 1), (Some((1_998, 2_000)), 2_000));
    // And past the end, where the cut is the end.
    assert_eq!(cut_of(&two, 5_000, 3), (Some((2_000, 2_000)), 2_000));
    // A text of letters of one byte is not walked, whichever way the cut lies.
    let one = "a".repeat(1_000);
    assert_eq!(cut_of(&one, 500, 1), (Some((500, 501)), 0));
    assert_eq!(cut_of(&one, 999, 10), (Some((999, 1_000)), 0));
    // A cut between the halves of a letter of four bytes is none, and the walk that found it ended at the end of the cut.
    assert_eq!(cut_of("a\u{1f600}b", 2, 1), (None, 5));
    // A text with a letter of two bytes after a long run of the others is walked to the end of the cut and no further.
    let mixed = format!("{}\u{e9}{}", "a".repeat(500), "b".repeat(500));
    assert_eq!(cut_of(&mixed, 10, 1), (Some((10, 11)), 11));
}

// ---- the children of a node

/// How many operations of the kind that these cells say make a frame that is one string of the parser (a string is 262,144 bytes at most, and an `add` of
/// a row is about 55): a frame of more is refused whole, which an earlier version of these cells did not see, and a cell that built nothing measured nothing.
const FRAME_OF: usize = 2_000;

/// A column of `count` rows under `main`, in frames of `FRAME_OF` (`add` at the end of the list), and as many rows as there should be.
fn with_rows(count: usize) -> Tsp {
    let mut tsp = Tsp::new(SIZE, true);
    open_regions(&mut tsp);
    for from in (0..count).step_by(FRAME_OF) {
        let ops: Vec<Value> = (from..(from + FRAME_OF).min(count)).map(|n| json!(["add", format!("r{n}"), "main", null, { "id": format!("r{n}"), "k": "text" }])).collect();
        let fed = feed(&mut tsp, 'f', json!({ "sf": "s:1", "s": 2 + from, "ops": ops }));
        assert!(errors_told(&fed.reply).is_empty(), "the rows from {from} were refused: {:?}", errors_told(&fed.reply));
    }
    assert_eq!(tsp.doc.surface_mut("s:1").unwrap().nodes["main"].children.len(), count, "the column has the rows that it was given");
    tsp
}

#[test]
fn the_rows_of_a_list_are_taken_out_and_put_in_where_a_program_works_in_the_time_of_their_number() {
    let mut matrix = Matrix::new("tsp children");
    // Each row is taken out from the head of the list, one operation for each: the list was searched for it by comparing every row that was left.
    matrix.cell("20,000 rows taken out one at a time from the head", 20_000, || {
        let mut tsp = with_rows(20_000);
        let took = cpu_of(|| {
            for from in (0..20_000).step_by(FRAME_OF) {
                let ops: Vec<Value> = (from..from + FRAME_OF).map(|n| json!(["del", format!("r{n}")])).collect();
                feed(&mut tsp, 'f', json!({ "sf": "s:1", "s": 100_000 + from, "ops": ops }));
            }
        });
        eprintln!("MEASURE tsp children | 20,000 rows taken out one at a time from the head | {} ms of CPU", took.as_millis());
        need(took < slack_for(Duration::from_millis(1500)), || format!("20,000 deletions from the head took {took:?} of CPU"))?;
        let surface = tsp.doc.surface_mut("s:1").unwrap();
        need(surface.nodes["main"].children.is_empty() && surface.nodes.len() == 4, || format!("{} rows are left", surface.nodes["main"].children.len()))
    });
    // Each row is put in before the last one (a program puts what it says before the composer, which is the last row): the place was looked for from the head.
    matrix.cell("30,000 rows put in before the last one", 30_000, || {
        let mut tsp = with_rows(1);
        let took = cpu_of(|| {
            for from in (1..30_001).step_by(FRAME_OF) {
                let ops: Vec<Value> = (from..from + FRAME_OF).map(|n| json!(["add", format!("r{n}"), "main", "r0", { "id": format!("r{n}"), "k": "text" }])).collect();
                let fed = feed(&mut tsp, 'f', json!({ "sf": "s:1", "s": 100 + from, "ops": ops }));
                assert!(errors_told(&fed.reply).is_empty(), "the rows from {from} were refused: {:?}", errors_told(&fed.reply));
            }
        });
        eprintln!("MEASURE tsp children | 30,000 rows put in before the last one | {} ms of CPU", took.as_millis());
        need(took < slack_for(Duration::from_millis(1500)), || format!("30,000 insertions before the last row took {took:?} of CPU"))?;
        let surface = tsp.doc.surface_mut("s:1").unwrap();
        let children = &surface.nodes["main"].children;
        need(children.len() == 30_001, || format!("{} rows of 30,001", children.len()))?;
        need(children.back().map(String::as_str) == Some("r0"), || format!("the last row is {:?}, and it should be the row that the others were put in before", children.back()))?;
        need(children[0] == "r1" && children[29_999] == "r30000", || format!("the rows are not in the order that they were put in: {:?} first, {:?} before the last", children[0], children[29_999]))
    });
    // The order that the operations give is what the list is: a move before a row, a row that is put in again, a row that is gone and one that never was.
    matrix.cell("the order after moves, a row put in again and a row that is gone", 64, || {
        let mut tsp = with_rows(5);
        let ops = json!([["move", "r4", "main", "r0"], ["add", "r2", "main", "r1", { "id": "r2", "k": "text" }], ["del", "r3"], ["del", "nobody"], ["move", "r0", "main", null]]);
        feed(&mut tsp, 'f', json!({ "sf": "s:1", "s": 90, "ops": ops }));
        let surface = tsp.doc.surface_mut("s:1").unwrap();
        let order: Vec<&str> = surface.nodes["main"].children.iter().map(String::as_str).collect();
        need(order == ["r4", "r2", "r1", "r0"], || format!("the order is {order:?}"))
    });
    // A node with a hundred thousand nodes under it is moved from a place to another many times: the depth that it takes was found by looking at all of them.
    matrix.cell("a node with 100,000 nodes under it is moved 1,000 times", 40_000_000, || {
        let mut tsp = with_rows(0);
        feed(&mut tsp, 'f', json!({ "sf": "s:1", "s": 2, "ops": [["add", "a", "main", null, { "id": "a", "k": "col" }], ["add", "b", "main", null, { "id": "b", "k": "col" }], ["add", "x", "a", null, { "id": "x", "k": "col" }]] }));
        for from in (0..100_000).step_by(FRAME_OF) {
            let ops: Vec<Value> = (from..from + FRAME_OF).map(|n| json!(["add", format!("n{n}"), "x", null, { "id": format!("n{n}"), "k": "text" }])).collect();
            let fed = feed(&mut tsp, 'f', json!({ "sf": "s:1", "s": 10 + from, "ops": ops }));
            assert!(errors_told(&fed.reply).is_empty(), "the nodes from {from} were refused: {:?}", errors_told(&fed.reply));
        }
        assert_eq!(tsp.doc.surface_mut("s:1").unwrap().nodes.len(), 100_000 + 7, "the nodes are all in");
        let took = cpu_of(|| {
            let ops: Vec<Value> = (0..1_000).map(|at| json!(["move", "x", if at % 2 == 0 { "b" } else { "a" }, null])).collect();
            let fed = feed(&mut tsp, 'f', json!({ "sf": "s:1", "s": 500_000, "ops": ops }));
            assert!(errors_told(&fed.reply).is_empty(), "{:?}", errors_told(&fed.reply));
        });
        eprintln!("MEASURE tsp children | a node with 100,000 nodes under it moved 1,000 times | {} ms of CPU", took.as_millis());
        need(took < slack_for(Duration::from_secs(2)), || format!("1,000 moves of a node with 100,000 under it took {took:?} of CPU"))
    });
    matrix.end();
}

// ---- what a surface holds in all

#[test]
fn what_a_surface_holds_in_all_is_bounded_and_not_only_each_part_of_it() {
    let mut matrix = Matrix::new("tsp surface");
    let big = |n: usize| {
        let node = json!({ "id": format!("big{n}"), "k": "text", "p": { "text": "a".repeat(8_000_000) } });
        json!({ "sf": "s:1", "s": 2 + n, "ops": [["add", format!("big{n}"), "main", null, node]] })
    };
    // Twenty nodes with a text of eight million letters each, one frame (in pieces) for each: each is within what a node may hold and the frame is within
    // what a frame may be, and the twenty are a hundred and sixty million bytes in a pane that is one of many.
    matrix.cell("20 nodes of 8,000,000 letters", 160_000_000, || {
        let mut tsp = Tsp::new(SIZE, true);
        open_regions(&mut tsp);
        let refused = (0..20).filter(|n| !say_in_pieces(&mut tsp, &format!("big{n}"), &big(*n)).is_empty()).count();
        let held = held_by(&mut tsp);
        eprintln!("MEASURE tsp surface | 20 nodes of 8,000,000 letters | {held} bytes held, {refused} of 20 frames refused");
        need(held <= SURFACE_HOLDS + (9 << 20), || format!("a surface holds {held} bytes, and {refused} of 20 frames were refused"))?;
        need(refused >= 3, || format!("only {refused} of 20 frames were refused"))
    });
    // What was refused leaves the surface as it was, and what comes after is done: a node that is taken out gives its room back.
    matrix.cell("room is given back by a node that is taken out", 160_000_000, || {
        let mut tsp = Tsp::new(SIZE, true);
        open_regions(&mut tsp);
        let mut first_refused = None;
        for n in 0..20 {
            if !say_in_pieces(&mut tsp, &format!("big{n}"), &big(n)).is_empty() && first_refused.is_none() {
                first_refused = Some(n);
            }
        }
        let Some(first) = first_refused else { return Err("no frame was refused".to_string()) };
        let before = held_by(&mut tsp);
        let again = say_in_pieces(&mut tsp, &format!("big{first}"), &big(first));
        need(!again.is_empty(), || "a frame that was refused is not refused the second time, with nothing taken out".to_string())?;
        need(held_by(&mut tsp) == before, || "a frame that was refused changed what the surface holds".to_string())?;
        feed(&mut tsp, 'f', json!({ "sf": "s:1", "s": 100, "ops": [["del", "big0"], ["del", "big1"]] }));
        let after = say_in_pieces(&mut tsp, &format!("big{first}"), &big(first));
        need(after.is_empty(), || format!("after two nodes were taken out the frame is refused still: {after:?}"))
    });
    // The same with what is said by `text`, which puts more in a node that is there: the sum is held in every way that text gets in. Twenty nodes grow by
    // two appends of four million letters each.
    matrix.cell("the text of a node grows by `text` past the sum", 160_000_000, || {
        let mut tsp = Tsp::new(SIZE, true);
        open_regions(&mut tsp);
        for n in 0..20 {
            add_to(&mut tsp, "main", json!({ "id": format!("g{n}"), "k": "text", "p": { "text": "" } }), 2 + n as u64);
        }
        let chunk = "a".repeat(4_000_000);
        let mut refused = 0;
        for n in 0..20 {
            for step in 0..2 {
                let frame = json!({ "sf": "s:1", "s": 100 + n * 2 + step, "ops": [["text", format!("g{n}"), "append", chunk]] });
                refused += say_in_pieces(&mut tsp, &format!("g{n}-{step}"), &frame).len();
            }
        }
        let held = held_by(&mut tsp);
        eprintln!("MEASURE tsp surface | 20 nodes grown by 8,000,000 letters each by `text` | {held} bytes held, {refused} operations refused");
        need(held <= SURFACE_HOLDS + (9 << 20), || format!("a surface holds {held} bytes after growing by `text`"))?;
        need(refused >= 3, || format!("only {refused} operations were refused"))
    });
    matrix.end();
}

// ---- a frame's cost: the work that the pane's lock is held for

/// The text of a frame of `count` operations that each set one property of the node `main`, written as a program writes it. The cells that measure what the
/// host holds for a frame do not build it as a tree of values: that tree is a hundred times the text and would be counted as the host's.
fn set_frame(count: usize) -> String {
    let mut body = String::from(r#"{"sf":"s:1","s":2,"ops":["#);
    for n in 0..count {
        if n > 0 {
            body.push(',');
        }
        body.push_str(&format!(r#"["set","main",{{"k":{n}}}]"#));
    }
    body.push_str("]}");
    body
}

#[test]
fn what_a_frame_costs_the_host_is_told_in_time_and_memory() {
    let mut matrix = Matrix::new("tsp frame cost");
    // A frame of a quarter of a million operations (about 7 MB, five parts each) has more parts than a frame is read with (`MOST_PARTS`): it is refused whole,
    // before it is read, and the program is told. It was read, to a list of values that held half a gigabyte, and cloned to tell the windows.
    matrix.cell("a frame of 250,000 set operations is refused whole", 5_500_000, || {
        let mut tsp = Tsp::new(SIZE, true);
        open_regions(&mut tsp);
        let body = set_frame(250_000);
        let mut told = Vec::new();
        let mut sent = 0;
        let took = cpu_of(|| {
            for (at, part) in body.as_bytes().chunks(200_000).enumerate() {
                let fed = tsp.feed(&piece('f', "many", (at + 1) * 200_000 < body.len(), part));
                told.extend(errors_told(&fed.reply));
                sent += fed.native.len();
            }
            tsp.paint();
        });
        eprintln!("MEASURE tsp frame | a frame of 250,000 set operations ({} bytes) | {} ms of CPU for feed and paint, {told:?}", body.len(), took.as_millis());
        need(told.len() == 1 && told[0].contains("parts"), || format!("the program was told {told:?}"))?;
        need(sent == 0 && tsp.doc.surface_mut("s:1").is_some_and(|surface| !surface.nodes["main"].props.contains_key("k")), || "a frame that was refused was done in part".to_string())
    });
    // A frame within it is read and done, and the figures are for the report: what it holds while it is read is many times what it has on the wire, which is
    // why the parts are bounded and not only the bytes.
    matrix.cell_costing("a frame of 35,000 set operations", 950_000, 1, 120, || {
        let mut tsp = Tsp::new(SIZE, true);
        open_regions(&mut tsp);
        let body = set_frame(35_000);
        let mut sent = 0;
        let mut told = Vec::new();
        let took = cpu_of(|| {
            for (at, part) in body.as_bytes().chunks(200_000).enumerate() {
                let fed = tsp.feed(&piece('f', "many", (at + 1) * 200_000 < body.len(), part));
                told.extend(errors_told(&fed.reply));
                sent += fed.native.len();
            }
            tsp.paint();
        });
        eprintln!("MEASURE tsp frame | a frame of 35,000 set operations ({} bytes) | {} ms of CPU for feed and paint", body.len(), took.as_millis());
        need(told.is_empty() && sent == 1, || format!("{sent} pieces of news for a frame, and {told:?} told"))
    });
    // The operations of a frame are charged for what they copy and look through, and a frame may cost four gigabytes of that (`FRAME_WORK`: what the host does
    // while it holds the pane's lock). A row from the middle of a hundred thousand rows is moved to the end, which looks through half of the list for it and moves the places of the
    // shorter side of it, half of the list again, two and a half thousand times in one frame: what is left of the frame after the operation that went over is not done, and the
    // program is told. MENDED to the new fact (b2832): the cell moved the FIRST rows, which moved the places of all the rest when a list was a `Vec`; a list that is a `VecDeque`
    // moves the shorter side, and a row at the head moves nothing, so the frame was whole. The rows that still cost what the cell says are the ones that stand in the middle.
    matrix.cell("a frame of 2,500 moves of the rows from the middle of 100,000 rows to the end is cut short and told", 40_000_000, || {
        let mut tsp = with_rows(100_000);
        let ops: Vec<Value> = (0..2_500).map(|at| json!(["move", format!("r{}", 50_000 + at), "main", null])).collect();
        let mut told = Vec::new();
        let took = cpu_of(|| {
            told = errors_told(&feed(&mut tsp, 'f', json!({ "sf": "s:1", "s": 900_000, "ops": ops })).reply);
        });
        eprintln!("MEASURE tsp frame | a frame of 2,500 moves of the rows from the middle of 100,000 rows to the end | {} ms of CPU, told {} lines", took.as_millis(), told.len());
        need(told.iter().any(|line| line.contains("of work")), || format!("the frame was done whole, and the program was told {told:?}"))?;
        let children = &tsp.doc.surface_mut("s:1").unwrap().nodes["main"].children;
        need(children.back().map(String::as_str) != Some("r52499") && children.len() == 100_000, || "the frame was done whole".to_string())
    });
    // A surface of a hundred thousand nodes and frames of one operation each: what the screen is made of is made again for each, and is the pane's lock held for it.
    // This is a cost that is told and not mended here (the paint is the server's, which holds the lock): about 50 ms a frame in this program. What the cell holds is the
    // COUNT of it: each frame lays out each of the rows once and not more (the nodes that are laid out are counted, `LAID`), and no bound is put on the CPU that it prints,
    // which is two or three times as much on a busy machine for the same count. Forty frames say it as well as two hundred did, in a fifth of the time.
    matrix.cell_counted("40 frames of one operation on a surface of 100,000 nodes", 40_000_000, 3, || {
        let mut tsp = with_rows(100_000);
        tsp.paint();
        let laid_at_first = LAID.with(std::cell::Cell::get);
        let took = cpu_of(|| {
            for at in 0..40 {
                feed(&mut tsp, 'f', json!({ "sf": "s:1", "s": 500_000 + at, "ops": [["set", "r5", { "tone": "accent" }]] }));
                tsp.paint();
            }
        });
        let laid = LAID.with(std::cell::Cell::get) - laid_at_first;
        eprintln!("MEASURE tsp frame | 40 frames of one operation on a surface of 100,000 nodes | {} ms of CPU for feed and paint, {laid} rows laid out", took.as_millis());
        need(laid == 40 * 100_000, || format!("{laid} rows were laid out for 40 frames of a surface of 100,000 rows: a frame lays out each row once"))
    });
    matrix.end();
}
