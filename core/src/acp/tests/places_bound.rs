//! A tool call that names a hundred thousand places. The engine kept the whole list of places of a call and copied it, with the call, every time the call was told or asked
//! about, so that one message of a quarter of a million parts was a few hundred megabytes of copies and seconds of work. The places say which file a call is on (the first that
//! names a path) and whether it is on one file at all: nothing that is shown or decided reads a hundred thousand of them. A call keeps its first few places and counts the rest.
//! What the engine asks of the allocator is counted (`testkit::alloc`), which is the same on every machine, where a clock is not. A place here is the object of a path and no
//! more: two parts of a message, so that a hundred thousand of them are a message that is read (`wire::MOST_PARTS`) and not talk.

use super::*;
use crate::testkit::alloc::asked_by;

/// A call that is on `files` files, as the adapter tells it: the first in `rawInput`, every one in `locations`.
fn on_files(files: usize) -> Value {
    let places: Vec<Value> = (0..files).map(|at| json!({"path": format!("/work/project/src/f{at}.rs")})).collect();
    json!({"toolCallId": "r1", "title": "Read files", "kind": "read", "status": "pending", "rawInput": {"file_path": "/work/project/src/f0.rs"}, "locations": places})
}

/// The same call as an update of the session: told before it is asked about.
fn told(call: &Value) -> Value {
    let mut update = call.clone();
    update["sessionUpdate"] = json!("tool_call");
    update
}

/// The three offers of the adapter, in its order.
fn offers() -> Value {
    json!([
        {"optionId": "allow_always", "name": "Always Allow", "kind": "allow_always"},
        {"optionId": "allow", "name": "Allow", "kind": "allow_once"},
        {"optionId": "reject", "name": "Reject", "kind": "reject_once"},
    ])
}

/// How many places the transcript kept of the call `r1`.
fn kept(transcript: &Transcript) -> usize {
    transcript.tools["r1"].locations.as_ref().and_then(|held| held["locations"].as_array()).map_or(0, Vec::len)
}

/// The most that the engine may ask of the allocator to take in a call that names a hundred thousand places: the kept few and the words of the call, and nothing near
/// a copy of the list (a place is a hundred bytes of text and ten times that as a `Value`, so one copy of the list is many megabytes).
const FEW_BYTES: u64 = 2 << 20;

#[test]
fn a_call_that_names_a_hundred_thousand_places_keeps_a_handful_of_them_and_counts_the_rest() {
    let update = told(&on_files(100_000));
    let mut big = Transcript::default();
    let (_, asked) = asked_by(|| big.update(&update));
    eprintln!("MEASURE a call that names 100,000 places | {asked} bytes asked of the allocator to take it in, {} places kept", kept(&big));
    assert!(asked < FEW_BYTES, "{asked} bytes were asked of the allocator to take in a call that names 100,000 places");
    assert_eq!(kept(&big), MOST_PLACES);
    assert_eq!(big.tools["r1"].places_left_out, 100_000 - MOST_PLACES);
    // The file that the call is on is the first place's, as it is for a call that names the one place; a call that names few is kept whole.
    let mut one = Transcript::default();
    one.update(&told(&on_files(1)));
    assert_eq!(big.tools["r1"].named_file(), one.tools["r1"].named_file());
    assert_eq!((kept(&one), one.tools["r1"].places_left_out), (1, 0));
    let mut few = Transcript::default();
    few.update(&told(&on_files(MOST_PLACES)));
    assert_eq!((kept(&few), few.tools["r1"].places_left_out), (MOST_PLACES, 0), "a call at the bound is kept whole");
}

#[test]
fn the_question_about_such_a_call_is_made_without_a_copy_of_its_places() {
    let params = json!({"sessionId": "s1", "toolCall": on_files(100_000), "options": offers()});
    let mut transcript = Transcript::default();
    let ((ask, _), asked) = asked_by(|| Ask::of(&params, &mut transcript));
    eprintln!("MEASURE the question about a call that names 100,000 places | {asked} bytes asked of the allocator to make it, {} places kept", kept(&transcript));
    assert!(asked < FEW_BYTES, "{asked} bytes were asked of the allocator to make the question about a call that names 100,000 places");
    assert_eq!(ask.kind, "read");
    assert_eq!(kept(&transcript), MOST_PLACES);
}

#[test]
fn the_engine_asks_the_person_about_such_a_call_and_copies_nothing_like_its_places() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..chatty() });
    talk.up();
    let call = on_files(100_000);
    let announced = parse(&json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "s1", "update": told(&call)}}).to_string()).expect("a message");
    let request = parse(&json!({"jsonrpc": "2.0", "id": 60, "method": "session/request_permission", "params": {"sessionId": "s1", "toolCall": call, "options": offers()}}).to_string())
        .expect("a message");
    let (_, of_telling) = asked_by(|| talk.ev(Ev::Agent(announced)));
    let (_, of_asking) = asked_by(|| talk.ev(Ev::Agent(request)));
    eprintln!("MEASURE the engine hears a call that names 100,000 places | {of_telling} bytes asked of the allocator to hear it, {of_asking} to hear the request for leave");
    assert!(of_telling < FEW_BYTES, "{of_telling} bytes were asked of the allocator to hear a call that names 100,000 places");
    assert!(of_asking < FEW_BYTES, "{of_asking} bytes were asked of the allocator to hear the request for leave to run it");
    // A read that names a hundred thousand files is no read of one file of Cursio's own: the person is asked.
    assert!(!talk.asks_is_empty(), "the person was not asked");
}
