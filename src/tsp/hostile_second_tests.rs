//! The second pass of the audit `night_wire_hostile_agent` for what a program says to its pane in the Tern Surface Protocol (2026-11-14).
//!
//! The first pass fuzzed the BYTES (`testkit/fuzz.rs`: the filter and the engine, which hold to no panic, a reply that is made of messages, no more than 32 times
//! the input in reply, and the same text when the bytes come in pieces). What a change of bytes does not make is a message that is whole, is good JSON and has one
//! part of the wrong kind; a message that this host takes in and that cannot be read where it is sent on; and a frame whose cost is not in its size. These are those.
//!
//! The cells are `Matrix` cells (a run with `--nocapture` prints the table), each of which runs one in `STRIDE` of the variants of a message; `CURSIO_HOSTILE_ALL=1`
//! in the environment of a run runs them all.

use super::omp_fixtures::*;
use super::*;
use crate::testkit::confuse::{confusions, judged};
use crate::testkit::matrix::Matrix;
use crate::testkit::mutate::within;
use crate::wire::{self, Reply};

/// What a window does with a message that the server sends it: it is read, and when one is not read the conversation is over (`listen_until_broken`), for
/// every pane of that window and not only the one that the message is of.
fn read_back(news: &Native) -> Result<(), String> {
    let bytes = wire::control(&Reply::Surface { pane: 1, news: news.clone() });
    wire::read_raw(&mut &bytes[..]).and_then(|raw| raw.into_outgoing()).map(|_| ()).map_err(|error| error.to_string())
}

/// The messages in what the host wrote to the program, or why a part of it is none.
fn told(bytes: &[u8]) -> Result<Vec<Value>, String> {
    let text = String::from_utf8_lossy(bytes);
    let mut all = Vec::new();
    for part in text.split("\x1b\\").filter(|part| !part.is_empty()) {
        let body = part.strip_prefix("\x1b_tsp;").ok_or_else(|| format!("a reply that is no message: {:.60}", part))?;
        let json = body.get(2..).ok_or_else(|| format!("a reply with no body: {:.60}", part))?;
        all.push(serde_json::from_str(json).map_err(|error| format!("a reply that is no JSON: {error}"))?);
    }
    Ok(all)
}

fn errors_in(reply: &[u8]) -> Vec<Value> {
    told(reply).expect("replies that are messages").into_iter().filter(|event| event["ev"] == "error").collect()
}

fn need(holds: bool, words: impl FnOnce() -> String) -> Result<(), String> {
    if holds { Ok(()) } else { Err(words()) }
}

/// A message as a program sends what is more than one string holds: in pieces that are joined (`c=` names them, `m=1` says that more follows).
fn feed_in_pieces(tsp: &mut Tsp, verb: char, body: &str) -> (Vec<u8>, Vec<Native>) {
    let pieces: Vec<&[u8]> = body.as_bytes().chunks(100_000).collect();
    let (mut reply, mut native) = (Vec::new(), Vec::new());
    for (at, piece) in pieces.iter().enumerate() {
        let more = if at + 1 < pieces.len() { "m=1;" } else { "" };
        let mut bytes = format!("\x1b_tsp;{verb};c=hostile;{more}").into_bytes();
        bytes.extend_from_slice(piece);
        bytes.extend_from_slice(b"\x1b\\");
        let fed = tsp.feed(&bytes);
        reply.extend(fed.reply);
        native.extend(fed.native);
    }
    (reply, native)
}

fn text_of(tsp: &mut Tsp, id: &str) -> Option<String> {
    let surface = tsp.doc.surface_mut("s:1")?;
    surface.nodes.get(id)?.props.get("text")?.as_str().map(str::to_string)
}

// ---- what is taken in is what can be sent on

fn nested(levels: usize) -> Value {
    let mut value = json!("x");
    for _ in 0..levels {
        value = json!([value]);
    }
    value
}

/// Frames that put a value of `levels` levels where a frame may put one: a property of a node that is added, one that is set, one of the root, and a tree
/// that is nested in one add (an object and a list for each level of it).
fn deep_frames(levels: usize) -> Vec<(&'static str, Value)> {
    let mut tree = json!({ "id": "n0", "k": "col" });
    for level in 1..levels / 2 {
        tree = json!({ "id": format!("n{level}"), "k": "col", "c": [tree] });
    }
    let frame = |op: Value| json!({ "sf": "s:1", "s": 9, "ops": [op] });
    vec![
        ("an added node's property", frame(json!(["add", "d1", "main", null, { "id": "d1", "k": "text", "p": { "deep": nested(levels) } }]))),
        ("a property that is set", frame(json!(["set", "l", { "deep": nested(levels) }]))),
        ("a property of the root", frame(json!(["set", "s:1", { "deep": nested(levels) }]))),
        ("a tree in one add", frame(json!(["add", "tree", "main", null, tree]))),
    ]
}

#[test]
fn what_the_host_takes_in_is_what_a_window_can_read_back_when_it_is_sent_on() {
    let mut unread = Vec::new();
    let mut most = 0;
    for levels in 60..=126 {
        for (what, body) in deep_frames(levels) {
            let mut tsp = Tsp::new(SIZE, true);
            open_regions(&mut tsp);
            add_to(&mut tsp, "main", json!({ "id": "l", "k": "text", "p": { "text": "hi" } }), 2);
            let fed = feed(&mut tsp, 'f', body);
            // What is refused is not sent on, and the program is told.
            if !errors_in(&fed.reply).is_empty() || fed.native.is_empty() {
                continue;
            }
            most = most.max(levels);
            let snapshot = tsp.snapshot();
            for (name, news) in fed.native.iter().map(|news| ("the frame", news)).chain(std::iter::once(("the snapshot", &snapshot))) {
                if let Err(why) = read_back(news) {
                    unread.push(format!("{what}, {levels} levels: {name} is not read back: {why}"));
                    break;
                }
            }
        }
    }
    assert!(unread.is_empty(), "{} frames were taken in and cannot be read where they are sent on, the first: {:?}", unread.len(), unread.first());
    assert!(most >= 50, "a body that nests {most} levels is taken in, as any real document is");
}

// ---- what a frame costs

#[test]
fn a_frame_of_operations_that_all_fail_is_told_in_a_few_replies_and_not_one_for_each() {
    let mut tsp = Tsp::new(SIZE, true);
    open_regions(&mut tsp);
    // A hundred thousand operations that are no lists: two bytes each in the frame, and a reply of ninety bytes each, when each is told.
    let mut ops = vec![json!(0); 100_000];
    ops.push(json!(["add", "after", "main", null, { "id": "after", "k": "text", "p": { "text": "after" } }]));
    let body = json!({ "sf": "s:1", "s": 2, "ops": ops }).to_string();
    assert!(body.len() < STRING_LIMIT, "the frame is one string: {} bytes", body.len());
    let fed = tsp.feed(format!("\x1b_tsp;f;{body}\x1b\\").as_bytes());
    let errors = errors_in(&fed.reply);
    assert!(errors.len() <= 51, "{} error replies to one frame", errors.len());
    assert!(fed.reply.len() < 32 * 1024, "{} bytes of reply to {} bytes of frame", fed.reply.len(), body.len());
    assert_eq!(errors[0]["op"], json!(0), "the first is told where it was");
    let last = errors.last().and_then(|event| event["msg"].as_str()).unwrap_or_default();
    assert!(last.contains("99950 more"), "the rest are counted in one: {last}");
    // The operation behind the bad ones is done, as it is when few are bad.
    assert_eq!(text_of(&mut tsp, "after").as_deref(), Some("after"));
}

#[test]
fn a_program_that_appends_a_little_at_a_time_to_a_long_text_does_not_make_the_host_copy_it_each_time() {
    let mut tsp = Tsp::new(SIZE, true);
    open_regions(&mut tsp);
    add_to(&mut tsp, "main", json!({ "id": "t", "k": "text", "p": { "text": "" } }), 2);
    // A text of 6 MiB, put in pieces, and ten thousand appends of a word to it (a long answer that is streamed is such a thing, a little less of it).
    let big = json!({ "sf": "s:1", "s": 3, "ops": [["text", "t", "set", "x".repeat(6 << 20)]] }).to_string();
    feed_in_pieces(&mut tsp, 'f', &big);
    let appends: Vec<Value> = (0..10_000).map(|_| json!(["text", "t", "append", "word "])).collect();
    let frame = json!({ "sf": "s:1", "s": 4, "ops": appends }).to_string();
    let (reply, _) = within("10,000 appends of a word to a text of 6 MiB", 1, || feed_in_pieces(&mut tsp, 'f', &frame));
    assert!(errors_in(&reply).is_empty(), "{:?}", errors_in(&reply).first());
    assert_eq!(text_of(&mut tsp, "t").map(|text| text.len()), Some((6 << 20) + 5 * 10_000));
}

// ---- a message of every kind, valid, with each part of it of the wrong kind

/// The surface that the messages are given to: omp's query and open, its three regions, a text, a list with two items and the Ask dialog in the layer.
fn world() -> (Tsp, Vec<Native>) {
    let mut tsp = Tsp::new(SIZE, true);
    let mut news = omp_query(&mut tsp).native;
    news.extend(feed(&mut tsp, 'o', json!({ "id": "s:1", "mode": "inline", "title": "omp", "role": "omp.session" })).native);
    let regions = json!([
        ["add", "main", "s:1", null, { "id": "main", "k": "col" }],
        ["add", "dock", "s:1", null, { "id": "dock", "k": "col" }],
        ["add", "layer", "s:1", null, { "id": "layer", "k": "col" }]
    ]);
    news.extend(feed(&mut tsp, 'f', json!({ "sf": "s:1", "s": 1, "ops": regions })).native);
    let nodes = [
        ("main", json!({ "id": "t", "k": "text", "p": { "text": "hello" } })),
        ("main", json!({ "id": "l", "k": "list", "p": { "selected": "i1" }, "c": [
            { "id": "i1", "k": "item", "p": { "label": "One" } }, { "id": "i2", "k": "item", "p": { "label": "Two" } }] })),
        ("layer", ask_in_dock("0", "option:0")),
    ];
    for (at, (region, node)) in nodes.into_iter().enumerate() {
        news.extend(add_to(&mut tsp, region, node, 2 + at as u64).native);
    }
    (tsp, news)
}

/// One message of the wrong kind to the surface, and what the host and a window hold to afterwards.
fn one(verb: char, body: &Value) -> Result<(), String> {
    let (mut tsp, mut news) = world();
    let input = format!("\x1b_tsp;{verb};{body}\x1b\\");
    let fed = tsp.feed(input.as_bytes());
    told(&fed.reply)?;
    need(fed.reply.len() <= 32 * input.len() + 4096, || format!("{} bytes of reply to {} bytes", fed.reply.len(), input.len()))?;
    need(fed.clean.len() <= input.len(), || format!("{} bytes for the emulator out of {}", fed.clean.len(), input.len()))?;
    news.extend(fed.native);
    // What it kept can be drawn, asked about and drawn again at another size.
    let _ = tsp.paint();
    let _ = tsp.ask();
    let _ = tsp.resize(Size { cols: 20, rows: 5, ..SIZE });
    let _ = tsp.paint();
    #[cfg(feature = "gui")]
    if let Some(surface) = tsp.doc.live() {
        let _ = crate::tsp_view::transcript(surface);
    }
    // Everything that a window is told can be read where it is sent on, the snapshot that a window that comes later is given too.
    let snapshot = tsp.snapshot();
    for one in news.iter().chain(std::iter::once(&snapshot)) {
        read_back(one).map_err(|why| format!("a message to a window is not read back: {why}"))?;
    }
    // A window that was told it all holds what the host holds.
    need(window_of(&news).snapshot() == tsp.doc.snapshot(), || "a window that was told it all holds something else than the host".to_string())?;
    // What comes after is taken as it would have been: one message of the wrong kind does not throw away the good ones behind it.
    if tsp.doc.surface_mut("s:1").is_some_and(|surface| surface.nodes.contains_key("main")) {
        let fed = add_to(&mut tsp, "main", json!({ "id": "after", "k": "text", "p": { "text": "after" } }), 99);
        need(errors_in(&fed.reply).is_empty(), || format!("the next frame was not taken: {:?}", errors_in(&fed.reply).first()))?;
        need(text_of(&mut tsp, "after").as_deref() == Some("after"), || "the next frame did not make its node".to_string())?;
    }
    Ok(())
}

fn corpus() -> Vec<(char, &'static str, Value)> {
    let frame = |ops: Value| json!({ "sf": "s:1", "s": 7, "ops": ops });
    vec![
        ('q', "hello", json!({ "q": "hello", "v": [1], "features": ["edit", "undo", "send", NATIVE] })),
        ('q', "blobs", json!({ "q": "blobs", "ids": ["ab12"] })),
        ('o', "open", json!({ "id": "s:2", "mode": "flow", "title": "omp", "role": "omp.session", "listen": true })),
        ('o', "adopt", json!({ "id": "s:1", "mode": "inline", "adopt": true })),
        ('f', "add", frame(json!([["add", "t2", "main", null, { "id": "t2", "k": "text", "p": { "text": "a", "spans": [{ "t": "b", "s": "strong" }] },
            "c": [{ "id": "t3", "k": "badge", "p": { "text": "c" } }] }]]))),
        ('f', "add the dialog again", frame(json!([["add", "ask", "layer", null, ask_in_dock("1", "option:2")]]))),
        ('f', "set", frame(json!([["set", "t", { "text": "new", "tone": "info", "hidden": null }]]))),
        ('f', "text set", frame(json!([["text", "t", "set", "hello"]]))),
        ('f', "text append", frame(json!([["text", "t", "append", " more"]]))),
        ('f', "splice", frame(json!([["splice", "t", 1, 2, "ab"]]))),
        ('f', "move", frame(json!([["move", "i2", "l", "i1"]]))),
        ('f', "del", frame(json!([["del", "i1"]]))),
        ('f', "the verbs that are let go", frame(json!([["focus", "t"], ["scroll", "t", "end"], ["settle"], ["pause", 100]]))),
        ('x', "close", json!({ "id": "s:1" })),
    ]
}

#[test]
fn every_part_of_every_message_of_the_wrong_kind_leaves_a_surface_that_is_drawn_read_back_and_taken_on() {
    let mut matrix = Matrix::new("tsp messages");
    for (verb, label, body) in corpus() {
        let variants = confusions(label, &body, 30);
        let size = variants.iter().map(|(_, variant)| variant.to_string().len() as u64).max().unwrap_or(0);
        matrix.cell(&format!("{verb} {label}, {} variants", variants.len()), size, || judged(&variants, |variant| one(verb, variant)));
    }
    matrix.end();
}
