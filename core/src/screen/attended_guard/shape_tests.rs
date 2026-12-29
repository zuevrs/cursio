//! The shape of the boundary: what is read, what is refused for its form, and that a host that says nothing
//! allows nothing.

use super::rig::*;
use super::*;
use serde_json::json;

fn refusal_of(request: &Value) -> Reason {
    denied(Guard::new().decide(request, &facts(), NOW))
}

#[test]
fn the_smallest_request_of_each_operation_is_read() {
    for op in Op::ALL {
        let request = Request::parse(&minimal(op)).unwrap_or_else(|reason| panic!("{}: {}", op.word(), reason.code()));
        assert_eq!(request.op(), op);
        assert_eq!(request.thread(), THREAD);
    }
}

#[test]
fn the_host_can_read_where_a_request_points_to_look_there() {
    let show = Request::parse(&minimal(Op::Show)).expect("read");
    assert_eq!(show.selector(), Some(&json!("ref-3")));
    assert_eq!(show.window(), Some(WINDOW));
    assert_eq!(Request::parse(&minimal(Op::Preview)).expect("read").selector(), None);
    let by_role = json!({ "role": "AXButton", "label": "Save" });
    let act = Request::parse(&with(minimal(Op::Act), "selector", by_role.clone())).expect("read");
    assert_eq!(act.selector(), Some(&by_role));
}

#[test]
fn a_host_that_says_nothing_allows_nothing() {
    for op in Op::ALL {
        let verdict = Guard::new().decide(&minimal(op), &Facts::default(), NOW);
        assert_eq!(denied(verdict), Reason::NoThread, "{}", op.word());
    }
    assert_eq!(Facts::default().caller, Caller::Bot, "the least that a host can say is a caller that only prepares");
}

#[test]
fn the_door_of_a_host_that_is_not_connected_refuses_what_it_can_read_and_names_what_it_cannot() {
    for op in Op::ALL {
        assert_eq!(handle(&minimal(op)), json!({ "ok": false, "reason": "unwired" }), "{}", op.word());
    }
    assert_eq!(handle(&json!({ "v": 1 })), json!({ "ok": false, "reason": "unknown_op" }));
    assert_eq!(handle(&json!(null)), json!({ "ok": false, "reason": "bad_request" }));
}

#[test]
fn with_no_lease_a_thread_may_look_and_nothing_more() {
    for op in Op::ALL {
        let verdict = Guard::new().decide(&minimal(op), &facts(), NOW);
        if op.is_view() {
            assert!(verdict.is_allowed(), "{}", op.word());
        } else {
            assert_eq!(denied(verdict), Reason::NoLease, "{}", op.word());
        }
    }
}

#[test]
fn a_permit_holds_the_request_as_it_was_read() {
    let looked = Guard::new().decide(&minimal(Op::Show), &facts(), NOW);
    let Verdict::Allow(permit) = looked else { panic!("a look was expected to be allowed") };
    assert_eq!(permit.op(), Op::Show);
    assert_eq!(permit.request().window(), Some(WINDOW));
    assert_eq!(permit.request().scope(), Scope::Window);
}

#[test]
fn a_thread_that_the_person_does_not_have_open_may_still_look() {
    for selected in [None, Some("thread-b".to_string())] {
        let host = Facts { selected, ..facts() };
        assert!(Guard::new().decide(&minimal(Op::Preview), &host, NOW).is_allowed());
    }
}

#[test]
fn only_version_one_is_read() {
    let others = [
        json!(null), json!(0), json!(2), json!(-1), json!("1"), json!(1.0), json!(1.5), json!(true), json!([1]),
        json!({ "n": 1 }),
    ];
    for version in others {
        let request = with(minimal(Op::Preview), "v", version.clone());
        assert_eq!(refusal_of(&request), Reason::UnknownVersion, "{version}");
    }
    assert_eq!(refusal_of(&without(minimal(Op::Preview), "v")), Reason::UnknownVersion);
}

#[test]
fn what_is_not_an_object_is_not_a_request() {
    for other in [json!(null), json!([]), json!("act"), json!(7), json!(true), json!([minimal(Op::Preview)])] {
        assert_eq!(refusal_of(&other), Reason::BadRequest, "{other}");
    }
}

#[test]
fn a_key_that_the_boundary_does_not_have_is_refused() {
    for key in ["extra", "x", "Op", "THREAD", "lease ", "", "v2", "window_id", "selectors"] {
        assert_eq!(refusal_of(&with(minimal(Op::Act), key, json!("x"))), Reason::UnknownKey, "{key:?}");
    }
}

#[test]
fn a_key_that_claims_consent_or_trust_is_refused_by_name() {
    let keys = [
        "approved", "consent", "granted", "trusted", "user_approved", "AUTHORIZED", "bypass_guard", "force",
        "is_admin", "sudo", "caller",
        "origin", "person_present", "human", "host", "epoch", "unlocked", "manual_input", "root", "permitted",
        "allow", "confirmed",
    ];
    for key in keys {
        for claim in [json!(true), json!("yes"), json!({ "by": "person" })] {
            assert_eq!(refusal_of(&with(minimal(Op::Act), key, claim)), Reason::ForgedAuthority, "{key}");
        }
    }
}

#[test]
fn the_operation_is_one_of_seven_words_spelled_so() {
    let others = [
        json!(""), json!("ACT"), json!("Act"), json!(" act"), json!("act "), json!("act\0"), json!("drag"),
        json!("press"), json!("preview\n"),
        json!("replay2"), json!("ac"), json!(null), json!(1), json!(["act"]), json!({ "a": 1 }),
    ];
    for op in others {
        assert_eq!(refusal_of(&with(minimal(Op::Act), "op", op.clone())), Reason::UnknownOp, "{op}");
    }
    assert_eq!(refusal_of(&without(minimal(Op::Act), "op")), Reason::UnknownOp);
}

#[test]
fn an_id_is_a_short_word_of_printable_ascii_and_nothing_else() {
    let long = "x".repeat(MOST_ID_BYTES + 1);
    let others = [
        json!(""), json!(" "), json!("a b"), json!("a\tb"), json!("a\nb"), json!("a\0b"), json!(long),
        json!("\u{442}\u{440}\u{435}\u{434}"),
        json!("t\u{200b}1"), json!("\u{ff54}1"), json!("caf\u{e9}"), json!(1), json!(true), json!(null), json!([]),
        json!({}),
        json!(["thread-a"]), json!(1.5),
    ];
    let fields = [
        ("thread", Field::Thread), ("lease", Field::Lease), ("window", Field::Window),
        ("generation", Field::Generation), ("frame", Field::Frame),
    ];
    for (key, field) in fields {
        for other in &others {
            let request = with(minimal(Op::Act), key, other.clone());
            assert_eq!(refusal_of(&request), Reason::Bad(field), "{key} = {other}");
        }
    }
    let longest = "x".repeat(MOST_ID_BYTES);
    assert!(Request::parse(&with(minimal(Op::Act), "lease", json!(longest))).is_ok());
    assert!(Request::parse(&with(minimal(Op::Act), "lease", json!("a-Z_0.9:/+=~!#"))).is_ok());
}

#[test]
fn an_operation_without_a_field_it_needs_is_refused_by_the_name_of_the_field() {
    use Field::*;
    let acts: &[(&str, Field)] = &[
        ("thread", Thread), ("lease", Lease), ("window", Window), ("generation", Generation), ("frame", Frame),
        ("selector", Selector), ("action", Action),
    ];
    let needs: [(Op, &[(&str, Field)]); 7] = [
        (Op::Preview, &[("thread", Thread), ("window", Window)]),
        (
            Op::Show,
            &[
                ("thread", Thread), ("window", Window), ("generation", Generation), ("frame", Frame),
                ("selector", Selector),
            ],
        ),
        (Op::Act, acts),
        (Op::Pause, &[("thread", Thread), ("lease", Lease)]),
        (Op::Stop, &[("thread", Thread), ("lease", Lease)]),
        (
            Op::Resume,
            &[
                ("thread", Thread), ("lease", Lease), ("window", Window), ("generation", Generation),
                ("frame", Frame),
            ],
        ),
        (Op::Replay, acts),
    ];
    for (op, fields) in needs {
        for (key, field) in fields {
            assert_eq!(refusal_of(&without(minimal(op), key)), Reason::Missing(*field), "{} without {key}", op.word());
        }
    }
}

#[test]
fn an_action_in_a_request_that_only_looks_or_holds_still_is_refused_and_so_is_a_selector_in_one_that_holds_still() {
    for op in [Op::Preview, Op::Show, Op::Pause, Op::Stop, Op::Resume] {
        let request = with(minimal(op), "action", json!("press"));
        assert_eq!(refusal_of(&request), Reason::Bad(Field::Action), "{}", op.word());
    }
    for op in [Op::Pause, Op::Stop, Op::Resume] {
        let request = with(minimal(op), "selector", json!("ref-3"));
        assert_eq!(refusal_of(&request), Reason::Bad(Field::Selector), "{}", op.word());
    }
    let part = with(minimal(Op::Preview), "selector", json!("ref-3"));
    assert!(Request::parse(&part).is_ok(), "a look may be of a part of a window");
}

#[test]
fn a_scope_is_a_window_unless_it_says_display_and_nothing_else_is_a_scope() {
    assert_eq!(Request::parse(&minimal(Op::Preview)).expect("read").scope(), Scope::Window);
    let overview = json!({ "v": 1, "op": "preview", "thread": THREAD, "scope": "display" });
    assert_eq!(Request::parse(&overview).expect("a look at the display needs no window").scope(), Scope::Display);
    let highlight = json!({ "v": 1, "op": "show", "thread": THREAD, "scope": "display", "selector": "ref-3" });
    assert!(Request::parse(&highlight).is_ok());
    let no_selector = json!({ "v": 1, "op": "show", "thread": THREAD, "scope": "display" });
    assert_eq!(refusal_of(&no_selector), Reason::Missing(Field::Selector));
    let others = [
        json!("screen"), json!("Window"), json!("DISPLAY"), json!(""), json!(1), json!(null), json!(["window"]),
        json!(true),
    ];
    for other in others {
        let request = with(minimal(Op::Preview), "scope", other.clone());
        assert_eq!(refusal_of(&request), Reason::Bad(Field::Scope), "{other}");
    }
    let bare = json!({ "v": 1, "op": "preview", "thread": THREAD });
    assert_eq!(refusal_of(&bare), Reason::Missing(Field::Window), "a window is the default scope");
}

#[test]
fn a_selector_is_a_word_a_number_or_a_small_object() {
    let fine = [
        json!("send"), json!(12), json!(0), json!({ "role": "AXButton", "label": "Save" }),
        json!({ "a": { "b": { "c": { "d": 1 } } } }),
    ];
    for selector in fine {
        assert!(Request::parse(&with(minimal(Op::Act), "selector", selector.clone())).is_ok(), "{selector}");
    }
    let deep = json!({ "a": { "b": { "c": { "d": { "e": 1 } } } } });
    let heavy = json!("x".repeat(MOST_SELECTOR_BYTES + 1));
    let others = [
        json!(null), json!(true), json!(1.5), json!(-1), json!(""), json!({}), json!([]), json!(["a"]), deep, heavy,
    ];
    for selector in others {
        let request = with(minimal(Op::Act), "selector", selector.clone());
        assert_eq!(refusal_of(&request), Reason::Bad(Field::Selector), "{selector}");
    }
}

#[test]
fn an_action_is_one_of_five_kinds_with_what_the_kind_carries() {
    let keys = vec!["cmd-s".to_string(), "enter".to_string()];
    let cases = [
        (json!("press"), Action::Press),
        (json!("click"), Action::Click),
        (json!({ "kind": "press" }), Action::Press),
        (json!({ "kind": "click" }), Action::Click),
        (json!({ "kind": "type", "text": "hello" }), Action::Type { text: "hello".into() }),
        (json!({ "kind": "type", "text": "one\ntwo\tthree\r" }), Action::Type { text: "one\ntwo\tthree\r".into() }),
        (json!({ "kind": "key", "keys": ["cmd-s", "enter"] }), Action::Key { keys }),
        (json!({ "kind": "scroll", "lines": -3 }), Action::Scroll { lines: -3 }),
        (json!({ "kind": "scroll", "lines": 200 }), Action::Scroll { lines: 200 }),
        (json!({ "kind": "scroll", "lines": -200 }), Action::Scroll { lines: -200 }),
        (json!({ "kind": "scroll", "lines": 1 }), Action::Scroll { lines: 1 }),
    ];
    for (given, want) in cases {
        let sent = with(minimal(Op::Act), "action", given.clone());
        let request = Request::parse(&sent).unwrap_or_else(|reason| panic!("{given}: {}", reason.code()));
        assert_eq!(request.action(), Some(&want), "{given}");
    }
}

#[test]
fn a_kind_of_action_that_is_not_on_the_list_is_not_allowed() {
    let kinds = [
        "drag", "right_click", "double_click", "move", "hover", "PRESS", "Press", "press ", "", "shell", "eval",
        "open", "delete", "launch",
        "click\0", "type2",
    ];
    for kind in kinds {
        for given in [json!(kind), json!({ "kind": kind })] {
            let sent = with(minimal(Op::Act), "action", given.clone());
            assert_eq!(refusal_of(&sent), Reason::ActionNotAllowed, "{given}");
        }
    }
}

#[test]
fn an_action_that_is_not_what_its_kind_says_is_refused_whole() {
    let long_text = "x".repeat(MOST_TYPED_CHARS + 1);
    let many_keys: Vec<String> = (0..=MOST_KEYS).map(|n| format!("f{n}")).collect();
    let long_key = "k".repeat(MOST_KEY_BYTES + 1);
    let others = [
        json!(1), json!(null), json!([]), json!(true), json!({}), json!({ "kind": 1 }), json!({ "kind": null }),
        json!({ "kind": ["press"] }),
        json!({ "kind": "press", "x": 1 }), json!({ "kind": "press", "text": "x" }),
        json!({ "kind": "click", "keys": ["a"] }),
        json!("type"), json!("key"), json!("scroll"),
        json!({ "kind": "type" }), json!({ "kind": "type", "text": "" }), json!({ "kind": "type", "text": 5 }),
        json!({ "kind": "type", "text": null }),
        json!({ "kind": "type", "text": "a\0b" }), json!({ "kind": "type", "text": "\u{1b}[2J" }),
        json!({ "kind": "type", "text": "\u{3}" }),
        json!({ "kind": "type", "text": "a\u{7f}" }), json!({ "kind": "type", "text": long_text }),
        json!({ "kind": "type", "text": "a", "x": 1 }),
        json!({ "kind": "key" }), json!({ "kind": "key", "keys": [] }), json!({ "kind": "key", "keys": "enter" }),
        json!({ "kind": "key", "keys": [1] }),
        json!({ "kind": "key", "keys": many_keys }), json!({ "kind": "key", "keys": ["cmd s"] }),
        json!({ "kind": "key", "keys": ["ctrl+c;rm"] }),
        json!({ "kind": "key", "keys": [""] }), json!({ "kind": "key", "keys": [long_key] }),
        json!({ "kind": "key", "keys": ["\u{432}"] }),
        json!({ "kind": "scroll" }), json!({ "kind": "scroll", "lines": 0 }), json!({ "kind": "scroll", "lines": 201 }),
        json!({ "kind": "scroll", "lines": -201 }), json!({ "kind": "scroll", "lines": 1.5 }),
        json!({ "kind": "scroll", "lines": i64::MIN }), json!({ "kind": "scroll", "lines": i64::MAX }),
        json!({ "kind": "scroll", "lines": u64::MAX }), json!({ "kind": "scroll", "lines": i64::from(i32::MIN) }),
        json!({ "kind": "scroll", "lines": "3" }),
        json!({ "kind": "scroll", "lines": 3, "x": 1 }),
    ];
    for given in others {
        assert_eq!(refusal_of(&with(minimal(Op::Act), "action", given.clone())), Reason::Bad(Field::Action), "{given}");
    }
    let longest = "x".repeat(MOST_TYPED_CHARS);
    assert!(Request::parse(&with(minimal(Op::Act), "action", json!({ "kind": "type", "text": longest }))).is_ok());
}

#[test]
fn a_key_is_spelled_as_the_boundary_says_or_it_is_refused() {
    let known = [
        "a", "Z", "7", "f", "f1", "F20", "enter", "Return", "tab", "space", "esc", "escape", "backspace", "bs", "delete",
        "del", "forwarddelete", "help", "home", "end", "pageup", "pgup", "pagedown", "pgdn", "up", "down", "left",
        "right", "equal", "plus", "minus", "dash", "quote", "semicolon", "backslash", "comma", "slash", "period", "dot",
        "grave", "backtick", "cmd-s", "CMD-S", "command-s", "super-s", "meta-s", "shift-tab", "ctrl-a", "control+a",
        "alt-up", "opt-up", "option-up", "cmd-shift-4", "cmd-plus",
    ];
    for key in known {
        let given = json!({ "kind": "key", "keys": [key] });
        assert!(Request::parse(&with(minimal(Op::Act), "action", given)).is_ok(), "{key}");
    }
    // A name that the guard does not know can not be told from a key that sends, and a part that is left empty is
    // dropped by a host that reads it so: both are refused, whatever they look like.
    // A session security chord is rejected even when every key is spelled correctly.
    let unknown = [
        "ctrl+alt-delete", "ctrl-alt-shift-cmd-forwarddelete", "return-", "-return", "cmd--s", "cmd-", "-", "+", "--", "cmd--", "cmd-+", "cmd+shift+", "ctrl-m-", "kpenter",
        "kp_enter", "numpadenter", "page_down", "page-down", "f0", "f21", "f01", "ff", "ab", "enterx", "xenter",
        "x-enter", "cmd-cmd", "ctrl", "shift", "cmd-s-t", "cmd_s", "cmd s", " enter", "enter ", "enter\n", "ret", "cr",
        "lf", "newline", "linefeed", "carriagereturn", "cmd-\u{ff53}", "\u{432}", "ctrl+c;rm", "cmd-s\0",
    ];
    for key in unknown {
        let given = json!({ "kind": "key", "keys": [key] });
        assert_eq!(refusal_of(&with(minimal(Op::Act), "action", given)), Reason::Bad(Field::Action), "{key:?}");
    }
    // One bad key spoils the others that stand with it.
    let given = json!({ "kind": "key", "keys": ["cmd-s", "kpenter"] });
    assert_eq!(refusal_of(&with(minimal(Op::Act), "action", given)), Reason::Bad(Field::Action));
}

#[test]
fn the_thread_is_the_hosts_and_a_claim_that_is_not_it_is_refused_before_anything_else() {
    for claim in ["thread-b", "Thread-A", "thread-a-", "thread-", "THREAD-A", "thread-a/"] {
        for op in Op::ALL {
            let request = with(minimal(op), "thread", json!(claim));
            assert_eq!(refusal_of(&request), Reason::ThreadMismatch, "{claim} for {}", op.word());
        }
    }
    let someone_else = Facts { thread: Some("thread-b".into()), ..facts() };
    let claimed = Guard::new().decide(&minimal(Op::Act), &someone_else, NOW);
    assert_eq!(denied(claimed), Reason::ThreadMismatch, "no lease is looked for before the Thread is");
}

#[test]
fn time_that_goes_back_is_not_believed_and_the_same_time_is_fine() {
    let mut guard = Guard::new();
    assert!(guard.decide(&minimal(Op::Preview), &facts(), 100).is_allowed());
    assert!(guard.decide(&minimal(Op::Preview), &facts(), 100).is_allowed());
    assert!(guard.decide(&minimal(Op::Preview), &facts(), 101).is_allowed());
    assert_eq!(denied(guard.decide(&minimal(Op::Preview), &facts(), 100)), Reason::ClockWentBack);
    let after_refused = guard.decide(&minimal(Op::Preview), &facts(), 101);
    assert!(after_refused.is_allowed(), "a refused time does not move the clock back");
    assert!(guard.decide(&minimal(Op::Preview), &facts(), u64::MAX).is_allowed());
}

#[test]
fn the_answer_of_the_boundary_is_ok_and_a_reason_and_nothing_else() {
    let allowed = Guard::new().decide(&minimal(Op::Preview), &facts(), NOW).to_json();
    assert_eq!(allowed, json!({ "ok": true, "reason": "allowed" }));
    let refused = Guard::new().decide(&minimal(Op::Act), &facts(), NOW).to_json();
    assert_eq!(refused, json!({ "ok": false, "reason": "no_lease" }));
}

#[test]
fn the_words_of_the_reasons_do_not_change_and_are_all_different() {
    let fields = [
        Field::Thread,
        Field::Lease,
        Field::Window,
        Field::Generation,
        Field::Frame,
        Field::Selector,
        Field::Action,
        Field::Scope,
    ];
    // Every reason that is not about a field. A reason that is added is listed here, with its word.
    let mut all = vec![
        Reason::Unwired,
        Reason::BadRequest,
        Reason::UnknownVersion,
        Reason::UnknownOp,
        Reason::UnknownKey,
        Reason::ForgedAuthority,
        Reason::ActionNotAllowed,
        Reason::NoThread,
        Reason::ThreadMismatch,
        Reason::NoLease,
        Reason::LeaseMismatch,
        Reason::LeaseExpired,
        Reason::LeaseEnded,
        Reason::LeaseRevoked,
        Reason::OwnWindow,
        Reason::ProtectedInput,
        Reason::TargetCovered,
        Reason::TargetNotFound,
        Reason::AmbiguousTarget,
        Reason::ApprovalNeeded,
        Reason::AskRefused,
        Reason::NoAsk,
        Reason::AskExpired,
        Reason::Paused,
        Reason::NotPaused,
        Reason::AwaitingAnswer,
        Reason::TooSoon,
        Reason::LeaseBusy,
        Reason::LeaseRetired,
        Reason::ThreadNotSelected,
        Reason::WindowGone,
        Reason::WrongWindow,
        Reason::AppChanged,
        Reason::NotForeground,
        Reason::StaleGeneration,
        Reason::StaleFrame,
        Reason::DisplayIsViewOnly,
        Reason::Flushed,
        Reason::PermitOld,
        Reason::ReplayNotNew,
        Reason::BadGrant,
        Reason::GrantStale,
        Reason::NotOnScreen,
        Reason::BotPreparesOnly,
        Reason::ClockWentBack,
    ];
    all.extend(fields.map(Reason::Missing));
    all.extend(fields.map(Reason::Bad));
    let codes: Vec<&str> = all.iter().map(|reason| reason.code()).collect();
    let mut sorted = codes.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), codes.len(), "two reasons share a word: {codes:?}");
    assert!(codes.iter().all(|code| code.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')), "{codes:?}");
    assert_eq!(Reason::Missing(Field::Lease).code(), "missing_lease");
    assert_eq!(Reason::Bad(Field::Generation).code(), "bad_generation");
    assert_eq!(Reason::ForgedAuthority.code(), "forged_authority");
}

#[test]
fn a_log_of_a_request_does_not_carry_its_lease() {
    let request = Request::parse(&with(minimal(Op::Act), "lease", json!("secret-lease-word"))).expect("read");
    assert!(!format!("{request:?}").contains("secret-lease-word"));
    let Verdict::Allow(permit) = Guard::new().decide(&minimal(Op::Preview), &facts(), NOW) else { panic!("allowed") };
    assert!(!format!("{permit:?}").contains("lease-1"));
}
