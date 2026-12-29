//! The records of a pane: the three examples of the spec, what a report replaces, the cap, `clear`, `app` from above, the lifetime and the order of
//! events, and what a rail is given of them.

use super::records::{MOST_RECORDS, MSG_KEPT, Record, TITLE_KEPT};
use super::*;

fn b64(text: &str) -> String {
    crate::mcp::base64(text.as_bytes())
}

/// What a program's bytes come to: the report that `parse` reads, as the event the pane takes in.
fn heard(body: &str) -> Event {
    match parse(body.as_bytes(), 2) {
        Parsed::Report(report) => Event::Report(report),
        other => panic!("{body:?} was read as {other:?}"),
    }
}

fn id(text: &str) -> Id {
    Id::new(text.as_bytes()).unwrap_or_else(|| panic!("{text:?} is an id"))
}

fn said(records: &mut Records, body: &str) {
    records.apply(heard(body));
}

fn record(state: State, msg: Option<&str>) -> Record {
    Record { state, kind: None, progress: None, app: None, title: None, msg: msg.map(str::to_string) }
}

fn looks(state: State, words: Option<&str>) -> Option<Look> {
    Some(Look { state, kind: None, progress: None, words: words.map(str::to_string) })
}

#[test]
fn the_first_example_of_the_spec_one_program_that_works_asks_and_is_done() {
    let mut records = Records::default();
    assert_eq!(records.look(), None, "no record is no look");
    said(&mut records, "state=working:app=brew:msg=SW5zdGFsbGluZyB1cGRhdGVz");
    assert_eq!(records.look(), looks(State::Working, Some("Installing updates")));
    said(&mut records, "state=blocked:kind=auth:app=brew:msg=UGFzc3dvcmQgcmVxdWlyZWQgdG8gaW5zdGFsbCB1cGRhdGVz");
    let blocked = records.look().expect("a look");
    assert_eq!((blocked.state, blocked.kind), (State::Blocked, Some(Kind::Auth)));
    assert_eq!(blocked.words.as_deref(), Some("Password required to install updates"));
    said(&mut records, "state=done:app=brew:msg=VXBncmFkZWQgMTIgcGFja2FnZXM=");
    assert_eq!(records.look(), looks(State::Done, Some("Upgraded 12 packages")));
    assert_eq!((records.len(), records.app_of(None)), (1, Some("brew")), "one program, one record: each report took the place of the one before");
}

#[test]
fn the_second_example_of_the_spec_a_root_and_two_children_and_a_clear() {
    let mut records = Records::default();
    said(&mut records, "state=working:app=deploy:msg=RGVwbG95aW5nIHYyLjQuMQ==");
    said(&mut records, "state=working:id=us-east:title=VVMgRWFzdA==:progress=40:msg=UHVzaGluZyBpbWFnZQ==");
    assert_eq!(records.len(), 2);
    assert_eq!(records.look(), looks(State::Working, Some("Deploying v2.4.1")), "a child that works is no worse than a root that works");
    said(&mut records, "state=blocked:kind=permission:id=eu-west:title=RVUgV2VzdA==:msg=QXBwcm92ZSBkZXBsb3kgdG8gZXUtd2VzdCAocHJvZHVjdGlvbik/");
    assert_eq!(records.len(), 3);
    // The dot stays the root's. The line of words is the one that asks for the person: it is not hidden behind a root that says it works.
    assert_eq!(records.look(), looks(State::Working, Some("EU West: Approve deploy to eu-west (production)?")));
    let east = records.get(Some(&id("us-east"))).expect("us-east");
    assert_eq!((east.progress, east.title.as_deref(), east.msg.as_deref()), (Some(40), Some("US East"), Some("Pushing image")));
    assert_eq!(records.app_of(Some(&id("eu-west"))), Some("deploy"), "a child with no app of its own is of its root's");
    said(&mut records, "state=clear:id=us-east");
    assert_eq!(records.len(), 2);
    assert!(records.get(Some(&id("us-east"))).is_none());
    assert!(records.get(Some(&id("eu-west"))).is_some());
    assert!(records.get(None).is_some(), "the root was not what was cleared");
}

#[test]
fn the_third_example_of_the_spec_a_shell_function_that_says_the_state_and_a_message() {
    // `printf '\e]7501;state=%s:msg=%s\e\\' "$1" "$(printf '%s' "$2" | base64 | tr -d '\n')"`
    let mut records = Records::default();
    said(&mut records, &format!("state=working:msg={}", b64("Compiling")));
    assert_eq!(records.look(), looks(State::Working, Some("Compiling")));
    said(&mut records, &format!("state=done:msg={}", b64("Built in 12 s")));
    assert_eq!(records.look(), looks(State::Done, Some("Built in 12 s")));
    assert_eq!(records.app_of(None), None);
}

#[test]
fn a_report_replaces_its_record_whole_so_what_it_does_not_say_is_gone() {
    let mut records = Records::default();
    said(&mut records, &format!("state=blocked:kind=question:progress=50:app=tool:title={}:msg={}", b64("Build"), b64("Which one?")));
    let first = records.get(None).cloned().expect("the root");
    assert_eq!(
        first,
        Record {
            state: State::Blocked,
            kind: Some(Kind::Question),
            progress: Some(50),
            app: Some("tool".into()),
            title: Some("Build".into()),
            msg: Some("Which one?".into()),
        }
    );
    said(&mut records, "state=working");
    assert_eq!(records.get(None), Some(&record(State::Working, None)), "no kind, no progress, no app, no title and no message are left");
    assert_eq!(records.len(), 1);
}

#[test]
fn an_app_comes_from_the_nearest_record_above_that_has_one_and_a_parent_that_was_never_said_is_passed_over() {
    let mut records = Records::default();
    said(&mut records, "state=working:id=a/b/c");
    assert_eq!(records.app_of(Some(&id("a/b/c"))), None, "no one above has an app");
    said(&mut records, "state=working:app=root-app");
    assert_eq!(records.app_of(Some(&id("a/b/c"))), Some("root-app"), "the root is the last of the ones above");
    said(&mut records, "state=working:id=a:app=outer");
    assert_eq!(records.app_of(Some(&id("a/b/c"))), Some("outer"), "`a/b` was never said and is passed over");
    said(&mut records, "state=working:id=a/b:app=middle");
    assert_eq!(records.app_of(Some(&id("a/b/c"))), Some("middle"), "the nearest one wins");
    said(&mut records, "state=working:id=a/b/c:app=own");
    assert_eq!(records.app_of(Some(&id("a/b/c"))), Some("own"), "and its own before any");
    assert_eq!(records.app_of(Some(&id("a/b"))), Some("middle"));
    assert_eq!(records.app_of(Some(&id("ab/c"))), Some("root-app"), "`ab` is not a parent that `a` is");
    said(&mut records, "state=clear:id=a/b/c");
    assert_eq!(records.app_of(Some(&id("a/b/c"))), Some("middle"), "a record that is gone takes the app of what it stood under");
}

#[test]
fn clear_with_an_id_takes_that_record_and_what_stands_beneath_it_by_whole_segments_and_nothing_else() {
    let mut records = Records::default();
    for body in ["state=working", "state=working:id=a", "state=working:id=a/b", "state=working:id=a/b/c", "state=working:id=ab", "state=working:id=a-b/c", "state=working:id=b/a"] {
        said(&mut records, body);
    }
    assert_eq!(records.len(), 7);
    said(&mut records, "state=clear:id=a");
    let left: Vec<bool> = ["a", "a/b", "a/b/c", "ab", "a-b/c", "b/a"].iter().map(|text| records.get(Some(&id(text))).is_some()).collect();
    assert_eq!(left, [false, false, false, true, true, true], "`a` and what is beneath it: not `ab`, not `a-b/c`, not `b/a`");
    assert!(records.get(None).is_some(), "the root is above every id and is not beneath one");
    // A parent that was never said still takes its children.
    said(&mut records, "state=working:id=x/y/z");
    said(&mut records, "state=clear:id=x");
    assert!(records.get(Some(&id("x/y/z"))).is_none());
    // An id that no record has, and has no one beneath it, takes nothing.
    let before = records.len();
    said(&mut records, "state=clear:id=never");
    assert_eq!(records.len(), before);
}

#[test]
fn clear_with_no_id_takes_every_record_of_the_pane_the_root_too() {
    let mut records = Records::default();
    said(&mut records, "state=working");
    said(&mut records, "state=blocked:id=a");
    said(&mut records, "state=done:id=a/b");
    assert_eq!(records.len(), 3);
    said(&mut records, "state=clear");
    assert!(records.is_empty());
    assert_eq!(records.look(), None);
}

#[test]
fn a_pane_holds_at_most_256_records_and_the_least_recently_updated_one_goes_when_one_more_would_come() {
    let mut records = Records::default();
    for number in 0..MOST_RECORDS {
        said(&mut records, &format!("state=working:id=r{number}"));
    }
    assert_eq!(records.len(), MOST_RECORDS);
    // A report that replaces a record makes it the most recent, and takes nothing away.
    said(&mut records, "state=done:id=r0");
    assert_eq!(records.len(), MOST_RECORDS);
    assert!(records.get(Some(&id("r1"))).is_some());
    // One more comes: the oldest, which is now `r1` and not `r0`, goes.
    said(&mut records, "state=working:id=r256");
    assert_eq!(records.len(), MOST_RECORDS);
    assert!(records.get(Some(&id("r1"))).is_none(), "the least recently updated is the one that went");
    assert!(records.get(Some(&id("r0"))).is_some(), "an update is as new as a first word");
    assert!(records.get(Some(&id("r256"))).is_some());
    assert!(records.get(Some(&id("r2"))).is_some());
}

#[test]
fn a_flood_of_reports_with_ids_of_its_own_keeps_the_cap_and_the_newest_records() {
    let mut records = Records::default();
    for number in 0..10_000u32 {
        said(&mut records, &format!("state=working:id=flood/n{number}"));
    }
    assert_eq!(records.len(), MOST_RECORDS);
    for number in 10_000 - MOST_RECORDS as u32..10_000 {
        assert!(records.get(Some(&id(&format!("flood/n{number}")))).is_some(), "n{number} is one of the newest");
    }
    assert!(records.get(Some(&id("flood/n0"))).is_none());
}

#[test]
fn the_end_of_the_process_and_a_new_prompt_take_what_is_true_only_while_a_program_runs_and_keep_done_and_error() {
    for event in [Event::Exit, Event::Prompt] {
        let mut records = Records::default();
        for (state, name) in [("idle", "i"), ("working", "w"), ("blocked", "b"), ("done", "d"), ("error", "e")] {
            said(&mut records, &format!("state={state}:id={name}"));
        }
        assert_eq!(records.len(), 5);
        records.apply(event.clone());
        let left: Vec<&str> = ["i", "w", "b", "d", "e"].into_iter().filter(|name| records.get(Some(&id(name))).is_some()).collect();
        assert_eq!(left, ["d", "e"], "{event:?}: `done` and `error` outlive the program, `idle` goes with what it rested from");
    }
}

#[test]
fn a_root_that_is_done_survives_a_prompt_and_is_what_the_rail_is_given() {
    let mut records = Records::default();
    said(&mut records, &format!("state=working:app=brew:msg={}", b64("Upgrading")));
    said(&mut records, &format!("state=done:app=brew:msg={}", b64("Upgraded 12 packages")));
    records.apply(Event::Prompt);
    assert_eq!(records.look(), looks(State::Done, Some("Upgraded 12 packages")));
    // The shell's next prompt does not take it a second time, and a program that comes next says its own.
    records.apply(Event::Prompt);
    assert_eq!(records.look(), looks(State::Done, Some("Upgraded 12 packages")));
    said(&mut records, "state=working");
    assert_eq!(records.look(), looks(State::Working, None));
}

#[test]
fn the_order_of_events_decides_what_is_left() {
    // Working, then the prompt that proves the program was killed, then a Done that a program says after it: Done is what stands.
    let mut records = Records::default();
    said(&mut records, "state=working");
    records.apply(Event::Prompt);
    assert_eq!(records.look(), None, "the one record was `working` and the program is over");
    said(&mut records, "state=done");
    assert_eq!(records.look(), looks(State::Done, None));
    // The same bytes in the other order: the prompt comes first and the work after it is not taken away by it.
    let mut records = Records::default();
    records.apply(Event::Prompt);
    said(&mut records, "state=working");
    assert_eq!(records.look(), looks(State::Working, None));
    // A reset takes all, whatever it was; a report after it begins again.
    records.apply(Event::Reset);
    assert!(records.is_empty());
    said(&mut records, "state=blocked:kind=permission");
    assert_eq!(records.look().map(|look| (look.state, look.kind)), Some((State::Blocked, Some(Kind::Permission))));
}

#[test]
fn a_full_reset_takes_every_record_of_every_state() {
    let mut records = Records::default();
    for (state, name) in [("idle", "i"), ("working", "w"), ("blocked", "b"), ("done", "d"), ("error", "e")] {
        said(&mut records, &format!("state={state}:id={name}"));
    }
    said(&mut records, "state=done");
    assert_eq!(records.len(), 6, "five records with ids of their own and the root");
    records.apply(Event::Reset);
    assert!(records.is_empty());
}

#[test]
fn a_text_in_a_record_is_the_one_that_was_made_fit_to_be_shown_and_cut_to_what_a_rail_can_hold() {
    let mut records = Records::default();
    let hostile = format!("a\u{202e}b\u{200b}c\u{e0041}d {}", "x".repeat(400));
    said(&mut records, &format!("state=blocked:kind=question:title={}:msg={}", b64(&hostile[..40]), b64(&hostile)));
    let root = records.get(None).expect("the root");
    let msg = root.msg.as_deref().expect("a message");
    assert!(msg.starts_with("abcd xxxx"), "what turns a line round, what shows nothing and the tag characters are gone: {msg:?}");
    assert_eq!(msg.chars().count(), MSG_KEPT, "cut to what the rest of the server keeps of a message, with an ellipsis");
    assert!(msg.ends_with('\u{2026}'));
    let title = root.title.as_deref().expect("a title");
    assert!(title.chars().count() <= TITLE_KEPT && !title.contains('\u{202e}'), "{title:?}");
    // A text of nothing that shows is no text.
    said(&mut records, &format!("state=working:msg={}:title={}", b64("\u{200b}\u{202e} \u{2060}"), b64("\u{e0001}")));
    let root = records.get(None).expect("the root");
    assert_eq!((root.msg.as_deref(), root.title.as_deref()), (None, None));
}

#[test]
fn the_rail_is_given_the_state_of_the_root_and_the_words_of_the_worst_record_only_when_it_is_worse() {
    use State::*;
    // (root, child) -> whose words the line has.
    let cases = [
        (Idle, Blocked, true),
        (Done, Error, true),
        (Working, Blocked, true),
        (Working, Error, true),
        (Done, Working, true),
        (Idle, Done, true),
        (Blocked, Blocked, false),
        (Blocked, Error, false),
        (Error, Blocked, true),
        (Working, Working, false),
        (Working, Done, false),
        (Working, Idle, false),
        (Done, Idle, false),
    ];
    for (root, child, the_childs) in cases {
        let mut records = Records::default();
        let word = |state: State| match state {
            Idle => "idle",
            Working => "working",
            Done => "done",
            Blocked => "blocked",
            Error => "error",
            Clear => "clear",
        };
        said(&mut records, &format!("state={}:msg={}", word(root), b64("the root")));
        said(&mut records, &format!("state={}:id=kid:msg={}", word(child), b64("the child")));
        let look = records.look().expect("a root, a look");
        assert_eq!(look.state, root, "the dot is the root's: a child never makes one ({root:?} over {child:?})");
        let expected = if the_childs { "the child" } else { "the root" };
        assert_eq!(look.words.as_deref(), Some(expected), "{root:?} with a child that is {child:?}");
    }
}

#[test]
fn the_worst_child_is_the_one_the_line_speaks_of_and_of_equals_the_one_updated_last() {
    let mut records = Records::default();
    said(&mut records, "state=idle");
    said(&mut records, &format!("state=working:id=w:msg={}", b64("still going")));
    said(&mut records, &format!("state=error:id=e:msg={}", b64("failed once")));
    assert_eq!(records.look().and_then(|look| look.words).as_deref(), Some("failed once"), "error is over working");
    said(&mut records, &format!("state=blocked:id=b1:msg={}", b64("asks one")));
    said(&mut records, &format!("state=blocked:id=b2:msg={}", b64("asks two")));
    assert_eq!(records.look().and_then(|look| look.words).as_deref(), Some("asks two"), "of two that ask, the one that said last");
    said(&mut records, &format!("state=blocked:id=b1:msg={}", b64("asks one again")));
    assert_eq!(records.look().and_then(|look| look.words).as_deref(), Some("asks one again"), "an update is as new as a first word");
    said(&mut records, "state=clear:id=b1");
    said(&mut records, "state=clear:id=b2");
    assert_eq!(records.look().and_then(|look| look.words).as_deref(), Some("failed once"));
    // A child with a title and no message is spoken of by its title, and one with both by the two.
    said(&mut records, "state=clear:id=e");
    said(&mut records, &format!("state=blocked:id=t:title={}", b64("EU West")));
    assert_eq!(records.look().and_then(|look| look.words).as_deref(), Some("EU West"));
    said(&mut records, &format!("state=blocked:id=t:title={}:msg={}", b64("EU West"), b64("Approve deploy?")));
    assert_eq!(records.look().and_then(|look| look.words).as_deref(), Some("EU West: Approve deploy?"));
}

#[test]
fn children_with_no_root_give_no_look_and_a_root_that_is_gone_takes_the_look_with_it() {
    let mut records = Records::default();
    said(&mut records, "state=blocked:kind=permission:id=only/child");
    assert_eq!(records.len(), 1);
    assert_eq!(records.look(), None, "the rail has no place for a child, and a pane whose program says only children has no dot of it");
    said(&mut records, "state=working");
    assert!(records.look().is_some());
    records.apply(Event::Exit);
    assert_eq!(records.look(), None, "the root was `working`, and it is gone with the program");
}
