//! What a stranger might print as a status report, and what is made of its words: nothing panics, nothing is read past what the limits allow,
//! a flood of reports costs no more than its bytes, and a text that is not plain English comes out as one line cut between clusters.

use super::*;
use crate::testkit::hostile;
use crate::testkit::mutate::{self, INPUTS, Rng, within_cpu};

fn b64(text: &str) -> String {
    crate::mcp::base64(text.as_bytes())
}

/// What a program says, and as a stranger would say it with a mistake in it: the reports of the spec, the largest, and the usual breakages.
fn corpus() -> Vec<Vec<u8>> {
    let id = ["a".repeat(32), "b".repeat(32), "c".repeat(32), "d".repeat(29)].join("/");
    let largest = format!("state=blocked:kind=question:progress=100:app={}:id={id}:title={}:msg={}", "p".repeat(32), b64(&"t".repeat(192)), b64(&"m".repeat(2048)));
    [
        "state=working:app=brew:msg=SW5zdGFsbGluZyB1cGRhdGVz".to_string(),
        "state=blocked:kind=auth:app=brew:msg=UGFzc3dvcmQgcmVxdWlyZWQgdG8gaW5zdGFsbCB1cGRhdGVz".to_string(),
        "state=done:app=brew:msg=VXBncmFkZWQgMTIgcGFja2FnZXM=".to_string(),
        "state=working:id=us-east:title=VVMgRWFzdA==:progress=40:msg=UHVzaGluZyBpbWFnZQ==".to_string(),
        "state=clear:id=us-east".to_string(),
        "state=clear".to_string(),
        "?".to_string(),
        largest,
        format!("state=done:msg={}", b64("Разрешить запуск? \u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467} \u{202e}rtl")),
        "state=working:state=idle:a=1:::=:x:msg=:title=:id=a/b/c:kind=auth:progress=7".to_string(),
        format!("state=done:msg={}", b64("a\u{1b}[31mred")),
        "state=done:msg=YR==:msg=-_:title=A".to_string(),
    ]
    .into_iter()
    .map(String::into_bytes)
    .collect()
}

#[test]
fn the_reader_is_given_what_a_stranger_might_print() {
    let mut rng = Rng::new(0x7501);
    mutate::run("program status", &corpus(), INPUTS, 0x750, |input| {
        for terminator in [1, 2] {
            let parsed = within_cpu("one report", 1, || parse(input, terminator));
            // What is read is a function of the bytes alone: the reader keeps nothing of the report before.
            assert_eq!(parse(&input.to_vec(), terminator), parsed);
            let Parsed::Report(report) = parsed else {
                continue;
            };
            assert!(FRAME + input.len() + terminator <= MAX_SEQUENCE, "a sequence of {} bytes was read", FRAME + input.len() + terminator);
            for (text, most) in [(&report.msg, MAX_MSG), (&report.title, MAX_TITLE)] {
                if let Some(text) = text {
                    assert!(text.len() <= most && !text.is_empty() && !text.chars().any(char::is_control), "{text:?}");
                }
            }
            if let Some(app) = &report.app {
                assert!(app.len() <= MAX_APP && is_app(app.as_bytes()), "{app:?}");
            }
            if let Some(id) = &report.id {
                assert!(Id::new(id.as_str().as_bytes()).as_ref() == Some(id), "{id:?}");
            }
            assert!(report.kind.is_none() || report.state == State::Blocked, "{report:?}");
            assert!(report.progress.is_none_or(|percent| percent <= 100) && (report.progress.is_none() || matches!(report.state, State::Working | State::Blocked)), "{report:?}");
            // What a person is shown of its words is made of them and is within the cut.
            if let Some(msg) = &report.msg {
                let line = shown(msg, 40);
                assert!(line.chars().count() <= 40 && !line.contains(['\n', '\t']), "{line:?}");
            }
        }
        // A prefix of what was said is read, or ignored, and never panics: the bytes arrive cut anywhere and are read when the end comes.
        let _ = parse(&input[..rng.below(input.len() + 1)], 2);
    });
}

#[test]
fn a_flood_of_reports_is_read_one_by_one_and_costs_no_more_than_its_bytes() {
    let small = b"state=working:app=brew:msg=SW5zdGFsbGluZyB1cGRhdGVz";
    let reports = within_cpu("10,000 reports", 1, || (0..10_000).filter(|_| matches!(parse(small, 2), Parsed::Report(_))).count());
    assert_eq!(reports, 10_000);
    // The largest legal one a thousand times, and a report that is a megabyte of nothing, and a million colons, once each.
    let id = ["a".repeat(32), "b".repeat(32), "c".repeat(32), "d".repeat(29)].join("/");
    let largest = format!("state=blocked:kind=question:progress=100:app={}:id={id}:title={}:msg={}", "p".repeat(32), b64(&"t".repeat(192)), b64(&"m".repeat(2048)));
    let largest_ones = within_cpu("1,000 of the largest", 1, || (0..1_000).filter(|_| matches!(parse(largest.as_bytes(), 2), Parsed::Report(_))).count());
    assert_eq!(largest_ones, 1_000);
    for (what, body) in [("a megabyte of x", vec![b'x'; 1 << 20]), ("a million colons", vec![b':'; 1_000_000]), ("a million equals signs", vec![b'='; 1_000_000])] {
        assert_eq!(within_cpu(what, 1, || parse(&body, 2)), Parsed::Ignore, "{what}");
    }
    // A report as long as the limit allows, of nothing but pairs that are skipped: it is read, and says nothing.
    let skipped = format!("state=idle{}", ":=".repeat((4096 - 7 - 2 - 10) / 2));
    assert!(matches!(within_cpu("a report of skipped pairs", 1, || parse(skipped.as_bytes(), 2)), Parsed::Report(_)));
}

#[test]
fn a_text_that_is_not_plain_english_is_shown_whole_or_cut_between_clusters() {
    hostile::each_cut(12, |text, most| {
        let whole = shown(text, usize::MAX);
        let out = shown(text, most);
        assert!(!out.contains(['\n', '\t', '\r']), "{out:?} is not a line");
        assert!(!out.chars().any(|ch| is_invisible(ch) || ch.is_control()), "{out:?} holds what shows nothing");
        hostile::assert_cut_whole(&whole, most, &out);
        // What is shown is the same when it is shown again: nothing is left in it for a second pass to take.
        assert_eq!(shown(&whole, usize::MAX), whole);
    });
}

#[test]
fn what_is_shown_of_a_hostile_text_never_holds_a_control_a_turning_mark_or_a_tag() {
    for (name, text) in hostile::texts() {
        let line = shown(&text, 160);
        for ch in line.chars() {
            assert!(!ch.is_control() && !is_invisible(ch) && !crate::wire::is_turning(ch) && !crate::wire::is_unseen(ch), "`{name}` shows {ch:?}");
        }
        // Whatever it is made of, it is a line that has no blank at either end and no two blanks in a row.
        assert!(line == line.trim() && !line.contains("  "), "`{name}`: {line:?}");
    }
}
