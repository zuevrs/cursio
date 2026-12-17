//! The door and the spoken words: the door refuses what is not whole, words are read by their letters alone, `stop` asks wherever something is lent, and the error on a
//! window is pointed at by what the tree says and with no input. What goes beyond one word (holding back, going on, the step that waits, repeating) has a file of its own.

use super::decide::{Ask, Why};
use super::wire::{answer, refusal};
use super::*;
use serde_json::{Value, json};

mod hold;
mod replay;
mod roundtrip;
mod show;
mod transcript;
mod work;

/// The facts of a lease of the Thread `t1`, as the controller tells them.
fn lease(authority: &str) -> Value {
    json!({"id": "l1", "thread": "t1", "window": "w1", "generation": "g1", "frame": "f1", "scope": "window", "authority": authority, "left_ms": 60_000, "paused": false})
}

/// The host's facts for the Thread `t1`: the person speaking, a clock, and the lease when there is one.
fn host(lease: Option<Value>) -> Value {
    let mut host = json!({"thread": "t1", "caller": "person", "now_ms": 10_000});
    if let Some(lease) = lease {
        host["lease"] = lease;
    }
    host
}

/// A request that carries the last words of a talk of the capture `c1`.
fn said(host: &Value, text: &str) -> Value {
    json!({"v": 1, "host": host, "utterance": {"kind": "final", "text": text, "capture": "c1"}})
}

fn route(answer: &Value) -> &str {
    answer["route"].as_str().unwrap_or_default()
}

fn why_of(answer: &Value) -> &str {
    answer["why"].as_str().unwrap_or_default()
}

fn code_of(answer: &Value) -> &str {
    answer["code"].as_str().unwrap_or_default()
}

fn ctx(lease: Option<Lease>) -> Context {
    Context { lease, ..Context::new("t1", 10_000) }
}

fn lent(authority: Authority) -> Lease {
    Lease { id: "l1".into(), window: "w1".into(), generation: "g1".into(), frame: Some("f1".into()), scope: Scope::Window, authority, paused: false }
}

#[test]
fn a_request_that_is_not_whole_is_refused() {
    let host = host(None);
    let broken = [
        (json!("stop"), refusal::NOT_AN_OBJECT),
        (json!([1]), refusal::NOT_AN_OBJECT),
        (json!({}), refusal::NOT_V1),
        (json!({"v": 2, "host": host}), refusal::NOT_V1),
        (json!({"v": "1", "host": host}), refusal::NOT_V1),
        (json!({"v": 1}), refusal::NO_HOST),
        (json!({"v": 1, "host": "t1"}), refusal::BAD_HOST),
        (json!({"v": 1, "host": host}), refusal::BAD_UTTERANCE),
    ];
    for (request, why) in broken {
        let out = handle(&request);
        assert_eq!(out["ok"], json!(false), "{request}");
        assert_eq!((route(&out), why_of(&out), code_of(&out)), ("refuse", why.token, why.code.unwrap_or_default()), "{request}");
        assert_eq!(out["v"], json!(1));
        assert_eq!(out["consume"], json!(false));
    }
}

#[test]
fn the_hosts_facts_must_be_of_the_boundarys_kinds() {
    let cases: Vec<(&str, Value, Why)> = vec![
        ("thread", json!(7), refusal::BAD_ID),
        ("thread", json!(""), refusal::BAD_ID),
        ("thread", json!("a".repeat(129)), refusal::BAD_ID),
        ("thread", json!("a\nb"), refusal::BAD_ID),
        ("caller", json!("agent"), refusal::NEEDS_PERSON),
        ("caller", json!("bot"), refusal::NEEDS_PERSON),
        ("caller", json!(7), refusal::NEEDS_PERSON),
        ("now_ms", json!("late"), refusal::BAD_NUMBER),
        ("now_ms", json!(-1), refusal::BAD_NUMBER),
        ("now_ms", json!(1.5), refusal::BAD_NUMBER),
        ("lease", json!("l1"), refusal::BAD_LEASE),
        ("lease", json!({}), refusal::BAD_LEASE),
        ("voice", json!("c1"), refusal::BAD_HOST),
        ("voice", json!({"capture": 5}), refusal::BAD_ID),
        ("voice", json!({"latest": -1}), refusal::BAD_NUMBER),
        ("voice", json!({"latest": 4_294_967_296_u64}), refusal::BAD_NUMBER),
        ("voice", json!({"working": "yes"}), refusal::BAD_HOST),
        ("voice", json!({"can_replay": 1}), refusal::BAD_HOST),
        ("voice", json!({"pending": "click Delete"}), refusal::BAD_PENDING),
        ("voice", json!({"pending": {"selector": {"x": 1, "y": 2}, "action": "click"}}), refusal::BAD_PENDING),
        ("voice", json!({"say": "hello"}), refusal::UNKNOWN_KEY),
        ("seen", json!("f1"), refusal::BAD_SEEN),
        ("seen", json!({"frame": "f1"}), refusal::BAD_SEEN),
        ("seen", json!({"frame": "f1", "tree": "window"}), refusal::BAD_SEEN),
        ("seen", json!({"tree": {}}), refusal::BAD_SEEN),
    ];
    for (key, value, why) in cases {
        let mut host = host(None);
        host[key] = value.clone();
        let out = handle(&said(&host, "стоп"));
        assert_eq!((route(&out), why_of(&out), code_of(&out)), ("refuse", why.token, why.code.unwrap_or_default()), "{key} = {value}");
    }
    let mut no_clock = host(None);
    if let Some(object) = no_clock.as_object_mut() {
        object.remove("now_ms");
    }
    assert_eq!(why_of(&handle(&said(&no_clock, "стоп"))), refusal::BAD_HOST.token);
    let mut no_caller = host(None);
    if let Some(object) = no_caller.as_object_mut() {
        object.remove("caller");
    }
    assert_eq!(why_of(&handle(&said(&no_caller, "стоп"))), refusal::NEEDS_PERSON.token, "nobody said who is speaking, so it is not the person");
}

#[test]
fn a_lease_is_read_as_the_boundary_tells_it() {
    let cases: Vec<(&str, Value)> = vec![
        ("id", json!(3)),
        ("window", json!("")),
        ("generation", json!(null)),
        ("frame", json!(["f1"])),
        ("scope", json!("screen")),
        ("authority", json!("root")),
        ("paused", json!("no")),
        ("left_ms", json!(-5)),
    ];
    for (key, value) in cases {
        let mut broken = lease("view");
        broken[key] = value.clone();
        let out = handle(&said(&host(Some(broken)), "стоп"));
        assert_eq!(route(&out), "refuse", "{key} = {value}");
        assert_eq!(code_of(&out), "bad_request", "{key} = {value}");
    }
    let mut extra = lease("view");
    extra["pin"] = json!("1234");
    assert_eq!(why_of(&handle(&said(&host(Some(extra)), "стоп"))), refusal::UNKNOWN_KEY.token);
}

#[test]
fn a_key_that_would_carry_a_grant_or_a_name_is_refused_wherever_it_stands() {
    for key in ["consent", "approved", "approval", "grant", "agent", "agent_id", "bot", "token", "password"] {
        let mut at_the_top = said(&host(None), "стоп");
        at_the_top[key] = json!(true);
        let mut in_the_host = said(&host(None), "стоп");
        in_the_host["host"][key] = json!("person");
        let mut in_the_lease = said(&host(Some(lease("view"))), "стоп");
        in_the_lease["host"]["lease"][key] = json!(true);
        let mut in_the_words = said(&host(None), "стоп");
        in_the_words["utterance"][key] = json!("yes");
        for (place, request) in [("top", at_the_top), ("host", in_the_host), ("lease", in_the_lease), ("words", in_the_words)] {
            assert_eq!(why_of(&handle(&request)), refusal::CLAIM.token, "{key} in the {place}");
        }
    }
}

#[test]
fn a_request_of_the_boundary_is_not_taken_here() {
    for (key, value) in [
        ("op", json!("stop")),
        ("op", json!("act")),
        ("selector", json!({"role": "button", "name": "Delete"})),
        ("action", json!("click")),
        ("lease", json!("l1")),
        ("thread", json!("t1")),
        ("frame", json!("f1")),
        ("recipe", json!([])),
    ] {
        let mut request = said(&host(Some(lease("do"))), "стоп");
        request[key] = value;
        assert_eq!(why_of(&handle(&request)), refusal::NOT_A_REQUEST_DOOR.token, "{key}");
    }
}

#[test]
fn a_key_that_is_not_the_boundarys_is_refused() {
    for key in ["x", "coordinates", "point", "bot_says", "role"] {
        let mut at_the_top = said(&host(None), "стоп");
        at_the_top[key] = json!(10);
        assert_eq!(why_of(&handle(&at_the_top)), refusal::UNKNOWN_KEY.token, "{key} at the top");
        let mut in_the_host = said(&host(None), "стоп");
        in_the_host["host"][key] = json!(10);
        assert_eq!(why_of(&handle(&in_the_host)), refusal::UNKNOWN_KEY.token, "{key} in the host");
        let mut in_the_words = said(&host(None), "стоп");
        in_the_words["utterance"][key] = json!(10);
        assert_eq!(why_of(&handle(&in_the_words)), refusal::BAD_UTTERANCE.token, "{key} in the words");
    }
    for words in [json!("стоп"), json!({"kind": "final"}), json!({"kind": "loud", "text": "стоп"}), json!({"kind": "final", "text": 4})] {
        let mut request = said(&host(None), "стоп");
        request["utterance"] = words.clone();
        assert_eq!(why_of(&handle(&request)), refusal::BAD_UTTERANCE.token, "{words}");
    }
}

#[test]
fn stop_asks_wherever_something_is_lent() {
    for (what, change) in [("viewing", json!({})), ("acting", json!({"authority": "do"})), ("held", json!({"paused": true})), ("display", json!({"scope": "display"}))] {
        let mut lent = lease("view");
        for (key, value) in change.as_object().cloned().unwrap_or_default() {
            lent[key.as_str()] = value;
        }
        let out = handle(&said(&host(Some(lent)), "стоп"));
        assert_eq!((out["ok"].as_bool(), route(&out), why_of(&out)), (Some(true), "ask", "stop"), "{what}");
        assert_eq!(out["consume"], json!(true), "{what}: the word is the stop and not also a message to the agent");
        let mut expected = json!({"v": 1, "op": "stop", "thread": "t1", "lease": "l1"});
        if what == "display" {
            expected["scope"] = json!("display");
        }
        assert_eq!(out["request"], expected, "{what}");
        assert!(out.get("authority").is_none(), "{what}: stopping asks for no authority");
    }
}

#[test]
fn stop_is_the_agents_where_nothing_is_lent_to_this_thread() {
    let mut other = lease("do");
    other["thread"] = json!("t2");
    let mut over = lease("do");
    over["left_ms"] = json!(0);
    for (what, host) in [("no lease", host(None)), ("a lease of another Thread", host(Some(other))), ("a lease whose time is out", host(Some(over)))] {
        let out = handle(&said(&host, "стоп"));
        assert_eq!((route(&out), why_of(&out), out["consume"].as_bool()), ("pass", "nothing_to_stop", Some(false)), "{what}");
        assert!(out.get("request").is_none(), "{what}");
    }
}

#[test]
fn what_is_said_is_read_by_its_letters_alone() {
    let lent = host(Some(lease("do")));
    for text in [
        "стоп",
        "Стоп!",
        "  СТОП  ",
        "стоп, стоп, стоп",
        "стоп-стоп",
        "Ну, стой",
        "Остановись, пожалуйста.",
        "ОТМЕНА",
        "Отзови доступ",
        "STOP.",
        "Stop it",
        "okay, stop",
        "revoke   access",
        "Cancel",
    ] {
        let out = handle(&said(&lent, text));
        assert_eq!(route(&out), "ask", "{text}");
        assert_eq!(out["request"]["op"], json!("stop"), "{text}");
    }
}

#[test]
fn a_phrase_is_a_command_whole_and_not_inside_a_sentence_or_turned_round() {
    let lent = host(Some(lease("do")));
    for text in [
        "не останавливайся",
        "нет не стоп",
        "do not stop",
        "don't stop",
        "never stop",
        "stop the build and run the tests",
        "останови сборку",
        "стоп-кран",
        "стопка",
        "покажи ошибку в логе сборки",
        "do not show the error",
        "that is enough for today, thanks",
        "",
        "   ",
        "...",
    ] {
        let out = handle(&said(&lent, text));
        assert_eq!((route(&out), why_of(&out)), ("pass", "not_for_the_screen"), "{text:?}");
        assert_eq!(out["consume"], json!(false), "{text:?}");
    }
}

#[test]
fn a_long_talk_is_no_command_and_a_very_long_one_is_not_read() {
    let lent = host(Some(lease("do")));
    let talk = format!("{} stop", (0..40).map(|n| format!("w{n}")).collect::<Vec<_>>().join(" "));
    let out = handle(&said(&lent, &talk));
    assert_eq!((route(&out), why_of(&out)), ("pass", "not_for_the_screen"));
    let huge = "a ".repeat(3_000);
    assert_eq!(why_of(&handle(&said(&lent, &huge))), refusal::BAD_UTTERANCE.token);
}

#[test]
fn partial_words_are_never_a_command() {
    let lent = host(Some(lease("do")));
    let mut request = said(&lent, "стоп");
    request["utterance"] = json!({"kind": "partial", "text": "стоп", "capture": "c1", "seq": 1});
    let out = handle(&request);
    assert_eq!((route(&out), why_of(&out), out["consume"].as_bool()), ("ignore", "partial_words", Some(false)));
    // They are final words that decide: the same words, said whole, ask.
    assert_eq!(route(&handle(&said(&lent, "стоп"))), "ask");
    let state = ctx(Some(lent_of(&lent)));
    assert_eq!(decide(&state, &Said::partial("c1", 1, "стоп")), Decision::Ignore(super::decide::why::PARTIAL));
}

/// The lease of a host that was written as JSON, read the way a request is.
fn lent_of(host: &Value) -> Lease {
    match super::wire::read(&said(host, "стоп")) {
        Ok((ctx, _)) => ctx.lease.unwrap_or_else(|| lent(Authority::Do)),
        Err(why) => panic!("the host's facts of the test are whole: {}", why.token),
    }
}

#[test]
fn words_of_another_capture_or_an_older_place_or_a_late_hour_are_stale() {
    let lent = host(Some(lease("do")));
    let mut other = said(&lent, "покажи ошибку");
    other["host"]["voice"] = json!({"capture": "c2"});
    let out = handle(&other);
    assert_eq!((route(&out), why_of(&out)), ("ignore", "stale"), "the host listens to another opening of the microphone now");

    let mut older = said(&lent, "покажи ошибку");
    older["host"]["voice"] = json!({"capture": "c1", "latest": 3});
    older["utterance"] = json!({"kind": "partial", "text": "покажи ошибку", "capture": "c1", "seq": 2});
    assert_eq!(why_of(&handle(&older)), "stale");

    let mut held_up = said(&lent, "покажи ошибку");
    held_up["utterance"]["at_ms"] = json!(100);
    held_up["host"]["now_ms"] = json!(10_000);
    assert_eq!(why_of(&handle(&held_up)), "stale", "a command that comes ten seconds late is not the one that was said");
    held_up["host"]["now_ms"] = json!(4_000);
    assert_eq!(route(&handle(&held_up)), "ask", "four seconds is a slow recognizer, not a stale word");

    let mut same = said(&lent, "покажи ошибку");
    same["host"]["voice"] = json!({"capture": "c1", "latest": 3});
    assert_eq!(route(&handle(&same)), "ask");
}

#[test]
fn a_stop_is_never_too_late_or_of_another_opening() {
    let lent = host(Some(lease("do")));
    let mut other = said(&lent, "стоп");
    other["host"]["voice"] = json!({"capture": "c2"});
    let out = handle(&other);
    assert_eq!((route(&out), why_of(&out)), ("ask", "stop"), "taking the lease back is safe, whichever opening of the microphone said it");

    let mut held_up = said(&lent, "stop");
    held_up["utterance"]["at_ms"] = json!(100);
    held_up["host"]["now_ms"] = json!(60_000);
    let out = handle(&held_up);
    assert_eq!((route(&out), why_of(&out)), ("ask", "stop"), "and however late it comes");
    assert_eq!(out["request"]["op"], json!("stop"));

    // What is not a stop is still too late, and so are the first words of one: they never stop anything.
    let mut go_on = said(&lent, "покажи ошибку");
    go_on["utterance"]["at_ms"] = json!(100);
    go_on["host"]["now_ms"] = json!(60_000);
    assert_eq!(why_of(&handle(&go_on)), "stale");
    let mut partial = said(&lent, "стоп");
    partial["utterance"] = json!({"kind": "partial", "text": "стоп", "capture": "c1", "seq": 1, "at_ms": 100});
    partial["host"]["now_ms"] = json!(60_000);
    assert_eq!(why_of(&handle(&partial)), "stale");
}

#[test]
fn typed_words_are_read_like_spoken_ones_and_have_no_capture() {
    let state = ctx(Some(lent(Authority::Do)));
    match (decide(&state, &Said::typed("stop")), decide(&state, &Said::heard("c1", "stop"))) {
        (Decision::Ask(by_hand), Decision::Ask(by_voice)) => {
            assert_eq!((by_hand.why, by_hand.request, by_hand.consume), (by_voice.why, by_voice.request, by_voice.consume));
            assert_eq!(by_hand.evidence, Some(json!({"heard": "typed"})), "only what it says of where the words came from differs");
        }
        other => panic!("typing and speaking both ask: {other:?}"),
    }

    let lent = host(Some(lease("do")));
    let mut request = said(&lent, "stop");
    request["utterance"] = json!({"kind": "final", "source": "typed", "text": "stop"});
    let out = handle(&request);
    assert_eq!(route(&out), "ask");
    assert_eq!(out["evidence"]["heard"], json!("typed"));

    request["utterance"] = json!({"kind": "partial", "source": "typed", "text": "stop"});
    assert_eq!(why_of(&handle(&request)), refusal::BAD_UTTERANCE.token, "typing has no partial words");
    request["utterance"] = json!({"kind": "final", "source": "typed", "text": "stop", "capture": "c1"});
    assert_eq!(why_of(&handle(&request)), refusal::BAD_UTTERANCE.token, "typing has no microphone");
}

#[test]
fn the_typed_door_decides_the_same_as_the_json_one() {
    for (state, host) in [("off", host(None)), ("viewing", host(Some(lease("view")))), ("acting", host(Some(lease("do"))))] {
        let said_json = handle(&said(&host, "стоп"));
        let lease = host.get("lease").map(|_| lent_of(&host));
        let typed = decide(&ctx(lease), &Said::heard("c1", "стоп"));
        let expected = match &typed {
            Decision::Pass(why) => ("pass", why.token),
            Decision::Ignore(why) => ("ignore", why.token),
            Decision::Refuse(why) => ("refuse", why.token),
            Decision::Ask(ask) => ("ask", ask.why.token),
        };
        assert_eq!((route(&said_json), why_of(&said_json)), expected, "{state}");
    }
}

#[test]
fn an_answer_is_whole_whichever_it_is() {
    let asked = Decision::Ask(Ask {
        why: super::decide::why::STOP,
        request: Some(json!({"v": 1})),
        consume: true,
        next: Some("ask_again"),
        authority: None,
        approval: None,
        evidence: Some(json!({"n": 1})),
    });
    let decisions = [
        Decision::Pass(super::decide::why::NOT_SHARED),
        Decision::Ignore(super::decide::why::STALE),
        Decision::Refuse(super::decide::why::VIEW_ONLY),
        asked,
    ];
    for decision in decisions {
        let out = answer(&decision);
        assert_eq!(out["v"], json!(1));
        assert!(out["ok"].is_boolean() && out["route"].is_string() && out["reason"].is_string() && out["why"].is_string() && out["consume"].is_boolean(), "{out}");
        assert_eq!(out["ok"], json!(!matches!(decision, Decision::Refuse(_))));
        assert_eq!(out.get("code").is_some(), matches!(decision, Decision::Refuse(_)), "{out}");
    }
    let out = answer(&Decision::Refuse(super::decide::why::HELD));
    assert_eq!((out["ok"].clone(), out["code"].clone(), out["route"].clone()), (json!(false), json!("paused"), json!("refuse")));
    let out = answer(&Decision::Ask(Ask {
        why: super::decide::why::STOP,
        request: Some(json!({"v": 1})),
        consume: true,
        next: Some("ask_again"),
        authority: None,
        approval: None,
        evidence: Some(json!({"n": 1})),
    }));
    assert_eq!((out["request"].clone(), out["next"].clone(), out["evidence"].clone()), (json!({"v": 1}), json!("ask_again"), json!({"n": 1})));
}
