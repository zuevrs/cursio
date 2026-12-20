//! What the exchange of the strip is made of (`lines::exchange_of`) and when it stands aside, as plain values: who said each row, the mark of the agent's that is lit only while the voice reads it, that the
//! reply that is read is in one place and never two, that newer words in the line under the head put the exchange away and bring it back when they are gone, and where the pause stands among the ways.
//! No window is drawn here: the window tests hold what is drawn and pressed.

use super::*;
use crate::voice::turns::{Agent, Binding, Call, CutIn, End, Kept, KeptWhy, Last, Pause};

const ASKED: &str = "Click Add one and tell me the count.";
const REPLY: &str = "The count is now one.";

fn snapshot(phase: Phase, last: Option<Last>) -> Snapshot {
    Snapshot {
        call: Call(1),
        binding: Binding { thread: 1, host: String::new(), agent: Agent::Codex, account: String::new(), generation: 0 },
        phase,
        mode: Mode::HandsFree,
        armed: false,
        muted: false,
        listening: false,
        words: String::new(),
        saying: None,
        grace_left: None,
        levels: Vec::new(),
        notice: None,
        kept: None,
        ask_waits: false,
        reply_held: false,
        cut_in: CutIn::Off,
        kept_ways: Default::default(),
        message: None,
        message_caret: 0,
        message_blocked: None,
        last,
    }
}

fn model(snapshot: Snapshot) -> Model {
    Model { agent: "Codex".into(), thread: "fix-parser".into(), computer: String::new(), key: String::new(), toggles: false, what: What::Call { snapshot: Box::new(snapshot) }, elapsed: None }
}

fn exchange(reply: Option<&str>, voicing: bool) -> Option<Last> {
    Some(Last { said: ASKED.into(), reply: reply.map(str::to_string), voicing })
}

fn probes(plan: &Plan) -> Vec<&'static str> {
    plan.ways.iter().map(|way| way.probe).collect()
}

fn rows(plan: &Plan) -> Vec<(&str, &str, Option<bool>)> {
    plan.lines.iter().map(|line| (line.label.as_str(), line.text.as_str(), line.voice)).collect()
}

#[test]
fn what_was_said_and_what_the_agent_answered_are_two_rows_and_the_reply_is_marked_as_read_while_the_voice_reads_it() {
    let mut speaking = snapshot(Phase::Speaking, exchange(Some(REPLY), true));
    speaking.saying = Some(REPLY.into());
    let shown = plan(&model(speaking), 780.0);
    assert_eq!(rows(&shown), [("You", ASKED, None), ("Codex", REPLY, Some(true))], "who said each, and the mark of the reply is lit while it is read");
    assert!(!shown.said.contains(REPLY), "the reply that is read is in its row and is not said twice: {:?}", shown.said);
}

#[test]
fn the_reply_stays_in_sight_with_its_mark_quiet_once_it_is_read_and_while_the_call_listens_again() {
    let mut listening = snapshot(Phase::Listening, exchange(Some(REPLY), false));
    listening.listening = true;
    assert_eq!(rows(&plan(&model(listening), 780.0)), [("You", ASKED, None), ("Codex", REPLY, Some(false))]);
    assert_eq!(rows(&plan(&model(snapshot(Phase::Idle, exchange(Some(REPLY), false))), 780.0)), [("You", ASKED, None), ("Codex", REPLY, Some(false))]);
}

#[test]
fn words_that_the_thread_took_stand_alone_until_the_agent_has_answered() {
    for phase in [Phase::Waiting, Phase::Idle] {
        assert_eq!(rows(&plan(&model(snapshot(phase, exchange(None, false))), 780.0)), [("You", ASKED, None)], "{phase:?}");
    }
}

#[test]
fn a_reply_that_nothing_reads_has_no_row_of_its_own_and_no_mark() {
    let shown = plan(&model(snapshot(Phase::Idle, exchange(Some("  "), false))), 780.0);
    assert_eq!(rows(&shown), [("You", ASKED, None)]);
}

#[test]
fn newer_words_in_the_line_under_the_head_put_the_exchange_away_so_that_an_old_answer_never_stands_beside_them() {
    for phase in [Phase::Listening, Phase::Finalizing, Phase::Pending, Phase::Sending] {
        let mut heard = snapshot(phase, exchange(Some(REPLY), false));
        heard.words = "open the settings".into();
        heard.listening = matches!(phase, Phase::Listening);
        let shown = plan(&model(heard), 780.0);
        assert!(shown.lines.is_empty(), "{phase:?}: the exchange stands aside for the words that are heard");
        assert!(shown.said.contains("open the settings"), "{phase:?}: and they are what the line says: {:?}", shown.said);
    }
}

#[test]
fn words_that_did_not_go_keep_the_place_and_the_exchange_comes_back_when_they_are_gone() {
    let mut waiting = snapshot(Phase::Idle, exchange(Some(REPLY), false));
    waiting.kept = Some(Kept { text: "run the tests".into(), why: KeptWhy::Partial });
    let shown = plan(&model(waiting.clone()), 780.0);
    assert!(shown.lines.is_empty() && shown.said.contains("run the tests"), "{:?}", shown.said);
    waiting.kept = None;
    assert_eq!(plan(&model(waiting), 780.0).lines.len(), 2, "they are discarded or sent: the exchange is back");
}

#[test]
fn a_message_that_is_put_together_and_a_call_that_is_over_have_no_exchange() {
    let mut editing = snapshot(Phase::Editing, exchange(Some(REPLY), false));
    editing.message = Some("and then".into());
    assert!(plan(&model(editing), 780.0).lines.is_empty(), "the field is the place of the words then");
    let ended = snapshot(Phase::Ended(End::Person), exchange(Some(REPLY), false));
    assert!(plan(&model(ended), 780.0).lines.is_empty());
}

#[test]
fn a_conversation_that_stands_still_says_why_and_keeps_what_was_said_and_answered_in_sight_with_the_way_to_go_on() {
    for why in [Pause::Person, Pause::Inactive, Pause::Link] {
        let shown = plan(&model(snapshot(Phase::Paused(why), exchange(Some(REPLY), false))), 780.0);
        assert_eq!(shown.said, call_panel::pause_words(why, "Codex"), "{why:?}: the reason");
        assert_eq!(rows(&shown), [("You", ASKED, None), ("Codex", REPLY, Some(false))], "{why:?}: what was said and answered stays");
        let go_on = shown.ways.iter().find(|way| way.probe == "call-main").map(|way| (way.event.clone(), way.main));
        assert_eq!(go_on, Some((Some(CallPanelEvent::Resume), true)), "{why:?}: the way to go on");
    }
}

#[test]
fn what_the_voice_says_that_is_no_reply_stays_under_the_head_and_the_exchange_does_not_claim_it() {
    // A sentence that the person asked to hear the voice by, or what a helper had to tell, is said while the last turn stands: the line under the head says it and the mark of the reply is quiet.
    let mut news = snapshot(Phase::Speaking, exchange(Some(REPLY), false));
    news.saying = Some("tester needs you: Run it?".into());
    let shown = plan(&model(news), 780.0);
    assert_eq!(shown.said, "tester needs you: Run it?");
    assert_eq!(rows(&shown), [("You", ASKED, None), ("Codex", REPLY, Some(false))]);
}

#[test]
fn how_a_reply_can_be_cut_in_on_stays_under_the_head_when_the_reply_is_in_its_row() {
    let mut speaking = snapshot(Phase::Speaking, exchange(Some(REPLY), true));
    speaking.saying = Some(REPLY.into());
    speaking.cut_in = CutIn::Held(crate::voice::turns::Limit::NotHandsFree);
    let shown = plan(&model(speaking), 780.0);
    assert_eq!(shown.said, call_panel::cut_in_words(&CutIn::Held(crate::voice::turns::Limit::NotHandsFree)).unwrap_or_default());
    assert_eq!(shown.lines.len(), 2);
}

#[test]
fn a_long_turn_is_cut_to_what_its_row_holds_and_a_wider_strip_holds_more() {
    let long = "and then after that run all of the checks again and tell me which of them failed and why ".repeat(6);
    let mut speaking = snapshot(Phase::Speaking, Some(Last { said: long.clone(), reply: Some(long.clone()), voicing: true }));
    speaking.saying = Some(long.clone());
    let narrow = plan(&model(speaking.clone()), 360.0);
    let wide = plan(&model(speaking), 780.0);
    for shown in [&narrow, &wide] {
        assert!(shown.lines.iter().all(|line| line.text.ends_with('\u{2026}') && long.starts_with(line.text.trim_end_matches('\u{2026}'))), "the voice begins at the start, and what is left out is said so");
    }
    assert!(wide.lines[1].text.chars().count() > narrow.lines[1].text.chars().count(), "a wider strip holds more");
}

#[test]
fn the_name_of_a_long_agent_is_cut_in_its_row() {
    let mut named = model(snapshot(Phase::Idle, exchange(Some(REPLY), false)));
    named.agent = "A Very Long Name Of An Agent".into();
    let shown = plan(&named, 780.0);
    assert!(shown.lines[1].label.chars().count() <= 12, "{:?}", shown.lines[1].label);
}

#[test]
fn nothing_of_the_exchange_stands_before_a_conversation_or_where_none_has_been_taken() {
    assert!(plan(&model(snapshot(Phase::Idle, None)), 780.0).lines.is_empty(), "no turn has been taken yet");
    let intro = Model { agent: "Codex".into(), thread: String::new(), computer: String::new(), key: String::new(), toggles: false, what: What::Intro { place: Where::OnThisMac, input: None, language: String::new(), hands_free: true, lack: None }, elapsed: None };
    assert!(plan(&intro, 780.0).lines.is_empty());
}

#[test]
fn the_pause_is_drawn_beside_the_end_and_the_other_ways_keep_their_order() {
    let at_rest = plan(&model(snapshot(Phase::Idle, None)), 780.0);
    assert_eq!(probes(&at_rest), ["call-pause", "call-main", "call-end"], "the stage gives the pause first");
    let drawn: Vec<&str> = drawn_order(at_rest.ways).iter().map(|way| way.probe).collect();
    assert_eq!(drawn, ["call-main", "call-pause", "call-end"], "the picture of the microphone, then the pause, then the end");
    let mut by_key = snapshot(Phase::Idle, None);
    by_key.mode = Mode::PushToTalk;
    let held = plan(&model(by_key), 780.0);
    let drawn: Vec<&str> = drawn_order(held.ways).iter().map(|way| way.probe).collect();
    assert_eq!(drawn, ["call-main", "call-end"], "where there is no pause, nothing is moved");
}
