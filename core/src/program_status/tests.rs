//! Every rule of the tables of the spec, one test each, with the limits taken exactly at and one over.

use super::*;

fn b64(text: &str) -> String {
    crate::mcp::base64(text.as_bytes())
}

fn read(body: &str) -> Parsed {
    parse(body.as_bytes(), 2)
}

fn report(body: &str) -> Report {
    match read(body) {
        Parsed::Report(report) => report,
        other => panic!("{body:?} was read as {other:?}"),
    }
}

fn ignored(body: &str) {
    assert_eq!(read(body), Parsed::Ignore, "{body:?}");
}

fn id(text: &str) -> Id {
    Id::new(text.as_bytes()).unwrap_or_else(|| panic!("{text:?} is an id"))
}

#[test]
fn the_examples_of_the_spec_are_read_as_it_says() {
    assert_eq!(b64("Installing updates"), "SW5zdGFsbGluZyB1cGRhdGVz");
    let working = report("state=working:app=brew:msg=SW5zdGFsbGluZyB1cGRhdGVz");
    assert_eq!(
        working,
        Report { state: State::Working, id: None, kind: None, progress: None, app: Some("brew".into()), title: None, msg: Some("Installing updates".into()) }
    );
    let auth = report("state=blocked:kind=auth:app=brew:msg=UGFzc3dvcmQgcmVxdWlyZWQgdG8gaW5zdGFsbCB1cGRhdGVz");
    assert_eq!((auth.state, auth.kind), (State::Blocked, Some(Kind::Auth)));
    assert_eq!(auth.msg.as_deref(), Some("Password required to install updates"));
    let done = report("state=done:app=brew:msg=VXBncmFkZWQgMTIgcGFja2FnZXM=");
    assert_eq!((done.state, done.msg.as_deref()), (State::Done, Some("Upgraded 12 packages")));

    // Several records: the root, a child that works with a progress, a child that asks, and the clearing of the first child.
    let root = report("state=working:app=deploy:msg=RGVwbG95aW5nIHYyLjQuMQ==");
    assert_eq!((root.id, root.msg.as_deref()), (None, Some("Deploying v2.4.1")));
    let east = report("state=working:id=us-east:title=VVMgRWFzdA==:progress=40:msg=UHVzaGluZyBpbWFnZQ==");
    assert_eq!(east.id, Some(id("us-east")));
    assert_eq!((east.title.as_deref(), east.progress, east.msg.as_deref()), (Some("US East"), Some(40), Some("Pushing image")));
    let west = report("state=blocked:kind=permission:id=eu-west:title=RVUgV2VzdA==:msg=QXBwcm92ZSBkZXBsb3kgdG8gZXUtd2VzdCAocHJvZHVjdGlvbik/");
    assert_eq!((west.kind, west.msg.as_deref()), (Some(Kind::Permission), Some("Approve deploy to eu-west (production)?")));
    let clear = report("state=clear:id=us-east");
    assert_eq!((clear.state, clear.id), (State::Clear, Some(id("us-east"))));

    // The shell function of the spec: the base64 has no line end in it.
    assert_eq!(report(&format!("state=done:msg={}", b64("Built it"))).msg.as_deref(), Some("Built it"));
}

#[test]
fn pairs_are_split_by_a_colon_and_blanks_around_keys_and_values_are_removed() {
    let spaced = report("  state = working : app = cargo  :  msg = SGk=  ");
    assert_eq!((spaced.state, spaced.app.as_deref(), spaced.msg.as_deref()), (State::Working, Some("cargo"), Some("Hi")));
    // A tab is a blank too; a blank inside a value is none of the value set, so the pair is skipped.
    assert_eq!(report("\tstate\t=\tidle\t").state, State::Idle);
    assert_eq!(report("state=idle:app=a b").app, None);
}

#[test]
fn a_malformed_pair_is_skipped_and_the_rest_of_the_report_is_used() {
    let msg = b64("kept");
    for bad in ["no equals sign", "=empty", " = ", "Key=Upper", "k3y=digit", "app=caf\u{e9}", "msg=a;b", "msg=a b", "", "x=y z", "::", "a=b\nc"] {
        let said = report(&format!("state=working:{bad}:msg={msg}:app=cargo"));
        assert_eq!(said.state, State::Working, "{bad:?}");
        assert_eq!(said.msg.as_deref(), Some("kept"), "{bad:?}");
        assert_eq!(said.app.as_deref(), Some("cargo"), "{bad:?}");
    }
    // A malformed pair that stands where a good one of its key would stand takes nothing away from the good one before it.
    assert_eq!(report("state=done:state=wor king").state, State::Done);
}

#[test]
fn unknown_keys_are_ignored_and_the_last_of_a_repeated_key_wins() {
    let said = report("state=idle:future=x:more=1:state=working:app=a:app=b");
    assert_eq!((said.state, said.app.as_deref()), (State::Working, Some("b")));
    // A key that is none of the protocol's does not turn the report into anything else.
    assert_eq!(report("state=done:colour=red"), report("state=done"));
    // A message said twice: the last, and each of them is checked.
    let (one, two) = (b64("one"), b64("two"));
    assert_eq!(report(&format!("state=done:msg={one}:msg={two}")).msg.as_deref(), Some("two"));
    ignored(&format!("state=done:msg=-bad-:msg={two}"));
}

#[test]
fn a_key_is_lower_case_letters_and_at_most_sixteen_bytes() {
    // Sixteen are an unknown key and no more; seventeen break a limit and the whole report is discarded.
    assert_eq!(report(&format!("state=idle:{}=1", "a".repeat(16))).state, State::Idle);
    ignored(&format!("state=idle:{}=1", "a".repeat(17)));
    ignored(&format!("{}=1:state=idle", "a".repeat(17)));
    // Whatever stands in a key that is too long, it is one.
    ignored(&format!("state=idle:{}=1", "A".repeat(17)));
    ignored(&format!("state=idle:{}=1", "3".repeat(40)));
    // A shorter key that is not of the letters is skipped, as an unknown one.
    assert_eq!(report("state=idle:AB=1").state, State::Idle);
}

#[test]
fn a_value_holds_only_the_bytes_of_the_value_set() {
    // The set is the letters, the digits and `_ . , + / = -`: a byte outside it makes the pair malformed, so the key is as if it was not said.
    for ok in ["a", "Z", "0", "_", ".", ",", "+", "/", "=", "-"] {
        assert_eq!(report(&format!("state=idle:future={ok}")).state, State::Idle, "{ok:?}");
    }
    for bad in ["\u{e9}", "!", "#", "$", "%", "(", "*", "@", "~", "|", "\\", "'", "\"", "\x01", "\x7f", "\u{85}", "\u{2028}", "\0"] {
        assert_eq!(report(&format!("state=working:app=cargo{bad}:msg=SGk=")).app, None, "{bad:?}");
    }
    // A bad byte in the STATE's pair is a state that was not said at all.
    ignored("state=working\x01");
    ignored("state=wor\u{e9}king");
}

#[test]
fn a_state_is_required_and_must_be_one_that_is_known() {
    for (word, state) in [
        ("idle", State::Idle),
        ("working", State::Working),
        ("done", State::Done),
        ("blocked", State::Blocked),
        ("error", State::Error),
        ("clear", State::Clear),
    ] {
        assert_eq!(report(&format!("state={word}")).state, state, "{word}");
    }
    for bad in ["", "Working", "IDLE", "waiting", "paused", "done ok", "idle,working", "1", "idl"] {
        ignored(&format!("state={bad}"));
        ignored(&format!("app=cargo:state={bad}"));
    }
    // None said: a state that comes later never turns into `idle` on a terminal that does not know it.
    ignored("app=cargo:msg=SGk=");
    ignored("");
    ignored("   ");
}

#[test]
fn a_kind_counts_only_with_blocked_and_one_that_is_not_known_is_absent() {
    for (word, kind) in [("permission", Kind::Permission), ("question", Kind::Question), ("auth", Kind::Auth)] {
        assert_eq!(report(&format!("state=blocked:kind={word}")).kind, Some(kind));
        for other in ["idle", "working", "done", "error"] {
            assert_eq!(report(&format!("state={other}:kind={word}")).kind, None, "{other} with {word}");
        }
    }
    for bad in ["", "Permission", "login", "perm", "permission,question"] {
        let said = report(&format!("state=blocked:kind={bad}"));
        assert_eq!((said.state, said.kind), (State::Blocked, None), "{bad:?}");
    }
}

#[test]
fn a_progress_counts_only_with_working_or_blocked_and_only_from_nought_to_a_hundred() {
    for (word, number) in [("0", 0), ("1", 1), ("40", 40), ("100", 100), ("007", 7), ("050", 50)] {
        for state in ["working", "blocked"] {
            assert_eq!(report(&format!("state={state}:progress={word}")).progress, Some(number), "{state} {word}");
        }
        for state in ["idle", "done", "error"] {
            assert_eq!(report(&format!("state={state}:progress={word}")).progress, None, "{state} {word}");
        }
    }
    for bad in ["101", "255", "256", "1000", "-1", "+5", "4.5", "", "ten", "99999999999999999999", "5%", "0x10"] {
        let said = report(&format!("state=working:progress={bad}"));
        assert_eq!((said.state, said.progress), (State::Working, None), "{bad:?}");
    }
}

#[test]
fn an_app_is_a_name_of_up_to_thirty_two_bytes_and_one_outside_the_set_is_absent() {
    assert_eq!(report(&format!("state=idle:app={}", "a".repeat(32))).app, Some("a".repeat(32)));
    // One over is a limit broken, and the whole report goes.
    ignored(&format!("state=idle:app={}", "a".repeat(33)));
    for ok in ["claude-code", "a.b", "a_b", "a+b", "A1"] {
        assert_eq!(report(&format!("state=idle:app={ok}")).app.as_deref(), Some(ok));
    }
    // Outside the set of an app (but in the value set): absent, the report stands.
    for bad in ["a/b", "a,b", "a=b", ""] {
        let said = report(&format!("state=idle:app={bad}"));
        assert_eq!((said.state, said.app), (State::Idle, None), "{bad:?}");
    }
}

#[test]
fn an_id_is_segments_of_the_set_to_the_limits_and_one_that_is_not_is_never_the_root() {
    for ok in ["a", "us-east", "build/test", "a.b/c_d/e+f/G-9", "1/2/3/4/5/6/7/8", "x/y"] {
        assert_eq!(report(&format!("state=idle:id={ok}")).id, Some(id(ok)), "{ok}");
    }
    // 32 to a segment, and one over.
    let segment = "s".repeat(32);
    assert!(report(&format!("state=idle:id={segment}")).id.is_some());
    ignored(&format!("state=idle:id={}", "s".repeat(33)));
    // Eight levels, and nine.
    ignored("state=idle:id=1/2/3/4/5/6/7/8/9");
    // 128 bytes in all (three segments of 32, one of 29 and the three slashes between them), and one over.
    let long = format!("{}/{}/{}/{}", "a".repeat(32), "b".repeat(32), "c".repeat(32), "d".repeat(29));
    assert_eq!(long.len(), 128);
    assert!(report(&format!("state=idle:id={long}")).id.is_some());
    ignored(&format!("state=idle:id={long}d"));
    // The grammar: no empty segment, nothing outside the set, no empty id; and the report is gone, not read as the root's. That holds for an id
    // with a byte in it that no value has, too: the pair is not skipped, or the record of a child would be written over the root's.
    for bad in ["", "/", "a//b", "/a", "a/", "a b", "a,b", "a=b", "a\\b", "\u{e9}", "a;b", "a\x01", "a\u{85}"] {
        ignored(&format!("state=idle:id={bad}"));
        ignored(&format!("id={bad}:state=working:msg=SGk="));
    }
    // Dots are in the set of a segment, as the spec has it: these are ids. A colon ends the pair, so `a:b` is the id `a` and a pair that is skipped.
    for ok in ["..", "a/../b", "."] {
        assert_eq!(report(&format!("state=idle:id={ok}")).id, Some(id(ok)), "{ok}");
    }
    assert_eq!(report("state=idle:id=a:b").id, Some(id("a")));
    // An id that is bad anywhere in the report takes the report away, even where a good one is said after it.
    ignored("state=idle:id=a//b:id=ok");
}

#[test]
fn an_id_knows_the_ids_above_it_and_whether_it_is_beneath_one() {
    let leaf = id("a/b/c");
    assert_eq!(leaf.ancestors().collect::<Vec<_>>(), ["a/b", "a"]);
    assert_eq!(id("a").ancestors().count(), 0);
    assert!(leaf.is_at_or_under(&id("a")) && leaf.is_at_or_under(&id("a/b")) && leaf.is_at_or_under(&leaf));
    // `ab` is not beneath `a`: a segment is whole.
    assert!(!id("ab/c").is_at_or_under(&id("a")) && !id("a").is_at_or_under(&id("a/b")));
}

#[test]
fn a_message_is_base64_whose_padding_may_be_left_out_and_is_checked_before_it_is_decoded() {
    let (padded, bare) = (b64("ab"), b64("ab").trim_end_matches('=').to_string());
    assert_eq!((padded.as_str(), bare.as_str()), ("YWI=", "YWI"));
    for wire in [&padded, &bare] {
        assert_eq!(report(&format!("state=done:msg={wire}")).msg.as_deref(), Some("ab"));
    }
    for (text, wire) in [("a", "YQ=="), ("a", "YQ"), ("abc", "YWJj"), ("", "")] {
        assert_eq!(report(&format!("state=done:msg={wire}")).msg.as_deref(), Some(text).filter(|text| !text.is_empty()), "{wire:?}");
    }
    // The largest: 2048 bytes decoded, 2732 as written (and 2731 with the padding left out); one byte more is 2736 and is not decoded at all.
    let most = "m".repeat(2048);
    assert_eq!((b64(&most).len(), b64(&most).trim_end_matches('=').len()), (2732, 2731));
    for wire in [b64(&most), b64(&most).trim_end_matches('=').to_string()] {
        assert_eq!(report(&format!("state=done:msg={wire}")).msg, Some(most.clone()));
    }
    // 2049 bytes are still 2732 as written, so it is the size decoded that is over; 2050 are 2736 as written, over before they are decoded.
    assert_eq!((b64(&"m".repeat(2049)).len(), b64(&"m".repeat(2050)).len()), (2732, 2736));
    ignored(&format!("state=done:msg={}", b64(&"m".repeat(2049))));
    ignored(&format!("state=done:msg={}", b64(&"m".repeat(2050))));
    // Written at 2733 bytes the message is over its limit whatever it would decode to (here, it would not decode).
    ignored(&format!("state=done:msg={}", "-".repeat(2733)));
    ignored(&format!("state=done:msg={}", "A".repeat(2733)));
    // The title: 192 decoded is 256 written; one more byte is 260.
    let title = "t".repeat(192);
    assert_eq!(b64(&title).len(), 256);
    assert_eq!(report(&format!("state=idle:title={}", b64(&title))).title, Some(title));
    ignored(&format!("state=idle:title={}", b64(&"t".repeat(193))));
    ignored(&format!("state=idle:title={}", "A".repeat(257)));
}

#[test]
fn base64_that_does_not_decode_takes_the_whole_report_away() {
    for wire in ["-_", "YQ=", "YQ===", "Y", "YWJjZ", "=YQ", "YQ=a", "Y=Q=", "YQ==YQ==", "a.b", "a,b", "AAAAA", "===="] {
        ignored(&format!("state=done:app=cargo:msg={wire}"));
        ignored(&format!("state=done:title={wire}"));
    }
    // Bits left over in the last digit are not looked at.
    assert_eq!(report("state=done:msg=YR==").msg.as_deref(), Some("a"));
}

#[test]
fn decoded_text_that_is_not_utf_eight_takes_the_whole_report_away() {
    for bytes in [vec![0xff], vec![0xc3], vec![0xe2, 0x82], vec![b'a', 0x80, b'b'], vec![0xed, 0xa0, 0x80], vec![0xc0, 0xaf], vec![0xf4, 0x90, 0x80, 0x80]] {
        let wire = crate::mcp::base64(&bytes);
        ignored(&format!("state=done:msg={wire}"));
        ignored(&format!("state=idle:title={wire}"));
    }
}

#[test]
fn a_control_character_in_decoded_text_takes_the_whole_report_away() {
    // Each kind: a C0 control, the end of a line, a tab, an escape, the delete character, and the C1 controls.
    let controls = ["\u{0}", "\u{1}", "\t", "\n", "\r", "\u{b}", "\u{c}", "\u{1b}", "\u{1f}", "\u{7f}", "\u{80}", "\u{85}", "\u{9b}", "\u{9f}"];
    for control in controls {
        for text in [format!("a{control}b"), control.to_string(), format!("{control}end"), format!("start{control}")] {
            ignored(&format!("state=blocked:kind=permission:msg={}", b64(&text)));
            ignored(&format!("state=idle:title={}", b64(&text)));
        }
    }
    // What is next to the controls is text: a no-break space, an inverted exclamation mark, the line and paragraph separators, a mark that
    // shows nothing. `shown` deals with those; the reader's rule is the spec's.
    for text in ["a\u{a0}b", "\u{a1}", "a\u{2028}b", "a\u{2029}b", "a\u{200b}b", "\u{202e}rtl"] {
        assert_eq!(report(&format!("state=done:msg={}", b64(text))).msg.as_deref(), Some(text));
    }
}

#[test]
fn the_whole_sequence_is_at_most_four_thousand_and_ninety_six_bytes() {
    // `ESC ] 7501 ;` is seven bytes and the terminator is one (a bell) or two (`ESC \`): the body is padded with keys that no one knows.
    let body = |len: usize| {
        let mut body = String::from("state=working");
        while body.len() + 4 <= len {
            body.push_str(":x=1");
        }
        while body.len() < len {
            body.push(':');
        }
        body
    };
    for terminator in [1, 2] {
        let most = 4096 - 7 - terminator;
        assert!(matches!(parse(body(most).as_bytes(), terminator), Parsed::Report(_)), "terminator of {terminator}");
        assert_eq!(parse(body(most + 1).as_bytes(), terminator), Parsed::Ignore, "terminator of {terminator}, one over");
    }
    // The same report that fits with a bell is one byte too long with an escape and a backslash.
    let at_the_edge = body(4096 - 7 - 1);
    assert!(matches!(parse(at_the_edge.as_bytes(), 1), Parsed::Report(_)));
    assert_eq!(parse(at_the_edge.as_bytes(), 2), Parsed::Ignore);
    // And it is dropped whole: not cut, not half read.
    assert_eq!(parse(&[b"state=working".as_slice(), &vec![b'x'; 5000]].concat(), 1), Parsed::Ignore);
}

#[test]
fn the_largest_legal_report_is_under_thirty_three_hundred_bytes_and_is_read_with_all_it_says() {
    let id = ["a".repeat(32), "b".repeat(32), "c".repeat(32), "d".repeat(29)].join("/");
    let (msg, title) = ("m".repeat(2048), "t".repeat(192));
    let body = format!("state=blocked:kind=question:progress=100:app={}:id={id}:title={}:msg={}", "p".repeat(32), b64(&title), b64(&msg));
    assert!(7 + body.len() + 2 < 3300, "{} bytes", 7 + body.len() + 2);
    let said = report(&body);
    assert_eq!((said.state, said.kind, said.progress), (State::Blocked, Some(Kind::Question), Some(100)));
    assert_eq!((said.app.as_deref(), said.title, said.msg), (Some("p".repeat(32).as_str()), Some(title), Some(msg)));
    assert_eq!(said.id.map(|id| id.as_str().len()), Some(128));
}

#[test]
fn an_empty_report_and_one_of_unknown_keys_alone_say_nothing() {
    for body in ["", ":", "::::", "a=1", "future=1:more=2", "msg=SGk=", "app=x", "id=a", "kind=auth", "progress=5", "state"] {
        ignored(body);
    }
    // An empty message or title is no message: the report stands without it.
    let said = report("state=done:msg=:title=");
    assert_eq!((said.msg, said.title), (None, None));
}

#[test]
fn the_probe_is_a_question_and_no_report() {
    for body in ["?", " ? ", "\t?"] {
        assert_eq!(parse(body.as_bytes(), 2), Parsed::Probe, "{body:?}");
        assert!(is_probe(body.as_bytes()));
    }
    // A question with more in it is not the question the spec has.
    for body in ["", "??", "?x", "?:states=idle", "? ?", "state=?"] {
        assert!(!is_probe(body.as_bytes()), "{body:?}");
        assert_ne!(parse(body.as_bytes(), 2), Parsed::Probe, "{body:?}");
    }
}

#[test]
fn a_clear_names_a_record_or_none_and_carries_nothing_else() {
    let all = report("state=clear");
    assert_eq!(all, Report { state: State::Clear, id: None, kind: None, progress: None, app: None, title: None, msg: None });
    let one = report(&format!("state=clear:id=build/test:kind=auth:progress=4:app=x:msg={}", b64("gone")));
    assert_eq!(one, Report { state: State::Clear, id: Some(id("build/test")), kind: None, progress: None, app: None, title: None, msg: None });
    // A clear is a report like any other: one that breaks a limit is discarded whole.
    ignored(&format!("state=clear:msg={}", "A".repeat(2733)));
    ignored("state=clear:id=a//b");
}

#[test]
fn what_a_report_leaves_out_is_left_out_and_nothing_is_taken_from_another() {
    // A report stands for itself: the parser holds nothing of the one before.
    let first = report(&format!("state=working:app=cargo:title={}:msg={}", b64("Build"), b64("Compiling")));
    let second = report("state=working");
    assert_eq!((first.app.as_deref(), first.msg.as_deref()), (Some("cargo"), Some("Compiling")));
    assert_eq!((second.app, second.title, second.msg), (None, None, None));
}

#[test]
fn the_reply_to_the_probe_is_the_one_the_spec_gives_and_holds_nothing_of_any_report() {
    assert_eq!(PROBE_REPLY, "\x1b]7501;?:states=idle,working,done,blocked,error:kinds=permission,question,auth\x1b\\");
    // The reply is read by the same rules as a report: it begins with `?`, and its pairs are the lists that the spec names.
    let inside = PROBE_REPLY.strip_prefix("\x1b]7501;").and_then(|rest| rest.strip_suffix("\x1b\\")).unwrap();
    let mut pairs = inside.split(':');
    assert_eq!(pairs.next(), Some("?"));
    assert_eq!(pairs.next(), Some("states=idle,working,done,blocked,error"));
    assert_eq!(pairs.next(), Some("kinds=permission,question,auth"));
    assert_eq!(pairs.next(), None);
    // `clear` is not counted among the states, as the spec says.
    assert!(!PROBE_REPLY.contains("clear"));
}

#[test]
fn a_text_is_shown_as_one_line_without_what_turns_it_round_or_shows_nothing() {
    assert_eq!(shown("Approve deploy to eu-west (production)?", 160), "Approve deploy to eu-west (production)?");
    // The nine that turn a line round, the marks of direction, the zero-width ones, the byte order mark, the soft hyphen, the tags.
    for hidden in [
        "\u{202a}", "\u{202b}", "\u{202c}", "\u{202d}", "\u{202e}", "\u{2066}", "\u{2067}", "\u{2068}", "\u{2069}", "\u{200e}", "\u{200f}", "\u{61c}", "\u{200b}",
        "\u{200c}", "\u{200d}", "\u{2060}", "\u{2064}", "\u{feff}", "\u{ad}", "\u{34f}", "\u{e0041}", "\u{e007f}", "\u{180e}", "\u{3164}", "\u{206a}",
    ] {
        assert_eq!(shown(&format!("rm{hidden} -rf{hidden}"), 160), "rm -rf", "{hidden:?}");
    }
    // Blanks of every kind are one space, and a control character is a space.
    assert_eq!(shown("  a \u{a0}\u{2003} b\u{2028}c\td\u{85}e  ", 160), "a b c d e");
    assert_eq!(shown("a\nb\r\nc\x1b[31md", 160), "a b c [31md");
    // What says nothing is empty.
    for empty in ["", "   ", "\u{200b}\u{202e}", "\u{e0041}\u{e0042}"] {
        assert_eq!(shown(empty, 160), "", "{empty:?}");
    }
    // Letters that are not ASCII stay, with their marks and their emoji.
    assert_eq!(shown("Разрешить запуск cargo test? \u{1f44d}\u{1f3fd} e\u{301}", 160), "Разрешить запуск cargo test? \u{1f44d}\u{1f3fd} e\u{301}");
}

#[test]
fn a_text_is_cut_between_whole_clusters_with_an_ellipsis_and_never_longer_than_asked() {
    assert_eq!(shown("abcdef", 6), "abcdef");
    assert_eq!(shown("abcdefg", 6), "abcde\u{2026}");
    assert_eq!(shown("abc defg", 5), "abc\u{2026}", "the blank before the cut goes with it");
    assert_eq!(shown("abc", 0), "");
    assert_eq!(shown("abc", 1), "\u{2026}");
    // A family is seven characters joined: the joiners are not shown, so it is three emoji and is kept whole or not at all.
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
    assert_eq!(shown(&format!("{family}{family}"), 160).chars().count(), 6);
    // A letter with its accents is not torn from them: the cut that would leave the `e` its accent in the middle leaves the whole of it out.
    assert_eq!(shown("ae\u{301}\u{302}bcd", 5), "ae\u{301}\u{302}\u{2026}");
    assert_eq!(shown("ae\u{301}\u{302}bcd", 4), "a\u{2026}");
    // A flag is two characters and is kept whole or left.
    assert_eq!(shown("\u{1f1f7}\u{1f1fa}\u{1f1fa}\u{1f1f8}", 3), "\u{1f1f7}\u{1f1fa}\u{2026}");
    assert_eq!(shown("\u{1f1f7}\u{1f1fa}\u{1f1fa}\u{1f1f8}", 2), "\u{2026}");
}
