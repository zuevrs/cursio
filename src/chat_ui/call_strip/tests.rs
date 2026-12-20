//! What the strip of a spoken conversation is made of at each stage (`call_strip::plan`), as plain values: which ways a person has at each stage, that none of them answers what waits on
//! the screen, that the words heard and the words read are shown from their own ends, and what the explanation of a first conversation holds. No window is drawn here: the window
//! tests (`window_tests/voice_strip.rs`) hold what is drawn and pressed.

use super::*;
use crate::voice::turns::{Agent, Binding, Call, CutIn, End, Kept, KeptWays, KeptWhy, Notice, Pause, Refusal};

fn snapshot(phase: Phase) -> Snapshot {
    Snapshot {
        call: Call(1),
        binding: Binding { thread: 1, host: String::new(), agent: Agent::Codex, account: String::new(), generation: 0 },
        phase,
        mode: Mode::PushToTalk,
        armed: false,
        muted: false,
        listening: false,
        words: String::new(),
        saying: None,
        grace_left: None,
        levels: Vec::new(),
        notice: None::<Notice>,
        kept: None,
        ask_waits: false,
        reply_held: false,
        cut_in: CutIn::Off,
        kept_ways: Default::default(),
        message: None,
        message_caret: 0,
        message_blocked: None,
        last: None,
    }
}

fn model(snapshot: Snapshot) -> Model {
    Model { agent: "Codex".into(), thread: "fix-parser".into(), computer: String::new(), key: "\u{2303}\u{2325}V".into(), toggles: false, what: What::Call { snapshot: Box::new(snapshot) }, elapsed: None }
}

fn probes(plan: &Plan) -> Vec<&'static str> {
    plan.ways.iter().map(|way| way.probe).collect()
}

fn way<'a>(plan: &'a Plan, probe: &str) -> &'a Pressing {
    plan.ways.iter().find(|way| way.probe == probe).unwrap_or_else(|| panic!("no way called {probe}: {:?}", probes(plan)))
}

// MENDED TO THE NEW FACT: the strip had a switch of hands-free of its own beside the button that is held, and the way that a call is talked to is now chosen in the gear's list of modes and nowhere else
// (`call_gear::plan`), so a conversation at rest has the button that is held and the end.
#[test]
fn a_push_to_talk_conversation_at_rest_has_the_button_that_is_held_and_the_end() {
    let plan = plan(&model(snapshot(Phase::Idle)), 780.0);
    assert_eq!(probes(&plan), ["call-main", "call-end"]);
    assert_eq!(way(&plan, "call-main").event, None, "the button that talks is held, and a press of it asks nothing of its own");
    assert!(way(&plan, "call-main").main && way(&plan, "call-end").danger, "the end is the one that throws away");
    assert_eq!(plan.ways.last().map(|way| way.probe), Some("call-end"), "the end is the last");
}

#[test]
fn the_button_that_talks_stays_while_it_is_held_and_there_is_no_pause_for_a_key_that_is_held() {
    let mut listening = snapshot(Phase::Listening);
    listening.listening = true;
    let plan = plan(&model(listening), 780.0);
    assert_eq!(probes(&plan), ["call-main", "call-end"], "nothing else is offered while the key is held: letting go of it is the end of the turn");
    assert_eq!(plan.sign, Sign::WaveLive, "the microphone is open, and the wave says so");
    assert!(plan.live);
}

#[test]
fn a_hands_free_conversation_can_be_paused_dropped_or_ended_and_asks_to_listen_when_it_does_not() {
    let mut idle = snapshot(Phase::Idle);
    idle.mode = Mode::HandsFree;
    let at_rest = plan(&model(idle.clone()), 780.0);
    // MENDED TO THE NEW FACT: no second switch for the way of talking stands in the strip (the gear's list of modes is the one place), and the pause is a row of the gear and no picture here
    // (`call_gear::plan`; the strip holds the microphone and the end, and the pictures that are added), so the ways are the microphone and the end, and the conversation can still be paused.
    assert_eq!(probes(&at_rest), ["call-main", "call-end"]);
    assert!(pausable(&idle), "the pause is there to be asked, in the gear");
    assert_eq!(way(&at_rest, "call-main").event, Some(CallPanelEvent::Listen));
    let mut pending = snapshot(Phase::Pending);
    pending.mode = Mode::HandsFree;
    pending.words = "run the tests".into();
    let waiting_to_go = plan(&model(pending), 780.0);
    assert_eq!(way(&waiting_to_go, "call-main").event, Some(CallPanelEvent::CancelPhrase), "the phrase that is about to go can be dropped");
    assert!(waiting_to_go.said.contains("run the tests"), "and it is shown: {:?}", waiting_to_go.said);
}

#[test]
fn stopping_the_task_is_a_way_of_its_own_and_is_there_only_while_the_agent_has_words_of_the_conversation() {
    for phase in [Phase::Sending, Phase::Waiting] {
        let plan = plan(&model(snapshot(phase)), 780.0);
        assert_eq!(way(&plan, "call-stop-task").event, Some(CallPanelEvent::StopTask), "{phase:?}");
        assert!(plan.ways.iter().all(|way| way.event != Some(CallPanelEvent::StopSpeaking)), "{phase:?}: the voice's stop is not the task's");
    }
    let mut speaking = snapshot(Phase::Speaking);
    speaking.saying = Some("The suite is green.".into());
    let plan = plan(&model(speaking), 780.0);
    assert_eq!(way(&plan, "call-main").event, Some(CallPanelEvent::StopSpeaking));
    assert!(plan.ways.iter().all(|way| way.event != Some(CallPanelEvent::StopTask)), "stopping the voice offers no way to stop the task");
    for phase in [Phase::Idle, Phase::Paused(Pause::Person), Phase::Ended(End::Person)] {
        assert!(plan_without_way(phase, "call-stop-task"), "{phase:?}");
    }
}

fn plan_without_way(phase: Phase, probe: &str) -> bool {
    let plan = plan(&model(snapshot(phase)), 780.0);
    plan.ways.iter().all(|way| way.probe != probe)
}

#[test]
fn a_paused_conversation_says_why_in_a_warning_and_goes_on_by_a_press_and_never_by_itself() {
    let paused = snapshot(Phase::Paused(Pause::Inactive));
    let plan = plan(&model(paused.clone()), 780.0);
    assert!(plan.warn, "the reason is a warning, not a hint");
    assert_eq!(plan.said, call_panel::pause_words(Pause::Inactive, "Codex"));
    assert_eq!(way(&plan, "call-main").event, Some(CallPanelEvent::Resume));
    // MENDED TO THE NEW FACT: the pause is no way of the strip now but a row of the gear, so that what stands still is not paused again is held where the gear asks (`pausable`).
    assert!(!pausable(&paused), "what stands still is not paused again");
}

#[test]
fn a_conversation_that_is_over_offers_the_one_thing_left_which_is_to_put_the_strip_away() {
    for end in [End::Person, End::ThreadClosed, End::Quit] {
        let plan = plan(&model(snapshot(Phase::Ended(end))), 780.0);
        assert_eq!(probes(&plan), ["call-end"], "{end:?}");
        assert_eq!(plan.ways[0].event, Some(CallPanelEvent::Close), "{end:?}");
    }
}

#[test]
fn words_that_did_not_go_are_offered_back_before_anything_else_and_are_shown() {
    let mut paused = snapshot(Phase::Paused(Pause::Uncertain));
    paused.kept = Some(Kept { text: "run the tests".into(), why: KeptWhy::Uncertain });
    paused.kept_ways = KeptWays { resend: true, ..Default::default() };
    let offered = plan(&model(paused), 780.0);
    assert_eq!(&probes(&offered)[..2], ["call-discard", "call-resend"]);
    assert_eq!(way(&offered, "call-edit").event, Some(CallPanelEvent::Edit), "the words that may have gone can be written over, and nothing is sent by that");
    assert!(offered.ways.iter().all(|way| way.probe != "call-main"), "nothing but the two, the edit and the end can be asked while it is not known whether they went");
    let mut idle = snapshot(Phase::Idle);
    idle.kept = Some(Kept { text: "run the tests".into(), why: KeptWhy::NotSent(Refusal::Busy) });
    idle.kept_ways = KeptWays { resend: true, ..Default::default() };
    let waiting = plan(&model(idle), 780.0);
    assert!(waiting.said.contains("run the tests"), "the words that wait are the ones shown: {:?}", waiting.said);
}

/// Words that were kept for the turn that is at work, as the strip is given them by a conversation that waits for the agent's reply.
fn kept_at_work(places: KeptWays, words: &str) -> Snapshot {
    let mut waiting = snapshot(Phase::Waiting);
    waiting.kept = Some(Kept { text: words.into(), why: KeptWhy::NotSent(Refusal::Busy) });
    waiting.notice = Some(Notice::NotSent(Refusal::Busy));
    waiting.kept_ways = places;
    waiting
}

#[test]
fn words_kept_for_a_turn_at_work_are_offered_only_the_places_that_the_engine_says_and_never_sent_again() {
    let first = |plan: &Plan, count: usize| probes(plan)[..count].to_vec();
    let none = plan(&model(kept_at_work(KeptWays::default(), "also check the logs")), 780.0);
    assert_eq!(first(&none, 1), ["call-discard"], "letting them go is always there");
    for gone in ["call-queue", "call-steer", "call-resend"] {
        assert!(none.ways.iter().all(|way| way.probe != gone), "{gone}: the engine did not say it, so the strip offers nothing of the kind: {:?}", probes(&none));
    }
    let queue = plan(&model(kept_at_work(KeptWays { queue: true, ..Default::default() }, "also check the logs")), 780.0);
    assert_eq!(first(&queue, 2), ["call-discard", "call-queue"]);
    assert!(queue.ways.iter().all(|way| way.probe != "call-steer" && way.probe != "call-resend"), "{:?}", probes(&queue));
    let both = plan(&model(kept_at_work(KeptWays { queue: true, steer: true, ..Default::default() }, "also check the logs")), 780.0);
    assert_eq!(first(&both, 3), ["call-discard", "call-queue", "call-steer"]);
    assert_eq!(way(&both, "call-queue").event, Some(CallPanelEvent::Queue));
    assert_eq!(way(&both, "call-steer").event, Some(CallPanelEvent::Steer));
    assert!(both.ways.iter().all(|way| !way.main || way.probe == "call-main" || way.probe == "call-end"), "no place is the main button");
    assert_eq!(both.ways.last().map(|way| way.probe), Some("call-end"), "the end is still the last");
}

#[test]
fn words_that_did_not_go_are_shown_under_the_reason_on_a_line_of_their_own_from_their_newest_end() {
    let phrase = "also check the logs of the build and then the lint output of the whole workspace and the last one";
    for (width, who) in [(780.0, "wide"), (300.0, "narrow")] {
        let shown = plan(&model(kept_at_work(KeptWays::default(), phrase)), width);
        assert!(shown.warn, "{who}");
        let lines: Vec<&str> = shown.said.lines().collect();
        assert_eq!(lines.len(), 2, "{who}: the reason and the words, and nothing more: {:?}", shown.said);
        assert_eq!(lines[0], call_panel::notice_words(&Notice::NotSent(Refusal::Busy), "Codex"), "{who}");
        assert!(lines[1].ends_with("the last one"), "{who}: the end of what was said is what shows: {:?}", lines[1]);
    }
    // A short phrase shows whole, and so does the doubt about words that went beside the turn.
    let mut doubtful = kept_at_work(KeptWays::default(), "run it");
    doubtful.kept = Some(Kept { text: "run it".into(), why: KeptWhy::Uncertain });
    doubtful.notice = Some(Notice::Uncertain);
    let shown = plan(&model(doubtful), 780.0);
    assert_eq!(shown.said, format!("{}\nrun it", call_panel::notice_words(&Notice::Uncertain, "Codex")));
    // A short notice of something else comes first, and the words are shown again, as they were, when it is gone.
    let mut other = kept_at_work(KeptWays::default(), "run it");
    other.notice = Some(Notice::HeardNothing);
    assert_eq!(plan(&model(other.clone()), 780.0).said, call_panel::notice_words(&Notice::HeardNothing, "Codex"));
    other.notice = None;
    assert_eq!(plan(&model(other), 780.0).said, format!("{}: run it", tr!("Not sent")));
}

#[test]
fn what_waits_on_the_screen_is_shown_as_a_warning_with_no_way_that_answers_it() {
    let mut asked = snapshot(Phase::Idle);
    asked.ask_waits = true;
    let shown = plan(&model(asked.clone()), 780.0);
    assert!(shown.warn, "what waits on the screen is a warning");
    assert_eq!(shown.said, call_panel::hint_words(&asked, "Codex", "\u{2303}\u{2325}V", false));
    // Everything the strip can ask of the window is about the conversation itself: none of it says yes or no to what the agent asks.
    for way in &shown.ways {
        assert!(matches!(
            way.event,
            None | Some(CallPanelEvent::HandsFree(_) | CallPanelEvent::Pause | CallPanelEvent::End | CallPanelEvent::Resend | CallPanelEvent::Discard)
        ), "{way:?}");
    }
}

// MENDED TO THE NEW FACT: a notice of a talk that did not work used to stand under a head that still said `Ready`. At rest it is the head now, in place of the stage word (`call_strip::talk_trouble`);
// where the conversation is at another stage (the agent at work) it is still a warning under the head.
#[test]
fn a_notice_is_shown_as_a_warning_in_the_words_of_the_window() {
    let mut told = snapshot(Phase::Idle);
    told.notice = Some(Notice::HeardNothing);
    let at_rest = plan(&model(told), 780.0);
    assert_eq!(at_rest.title, call_panel::notice_words(&Notice::HeardNothing, "Codex"));
    assert!(at_rest.said.is_empty() && at_rest.sign == Sign::Warn, "the head says what happened and nothing is said under it");
    let mut at_work = snapshot(Phase::Waiting);
    at_work.notice = Some(Notice::HeardNothing);
    let at_work = plan(&model(at_work), 780.0);
    assert!(at_work.warn);
    assert_eq!(at_work.said, call_panel::notice_words(&Notice::HeardNothing, "Codex"));
}

#[test]
fn the_words_heard_are_shown_from_their_newest_end_and_the_words_read_from_their_start() {
    let talk = "Make the parser keep going after a bad row and then add a test for the case where the file has no header row at all and the last line is cut";
    let mut listening = snapshot(Phase::Listening);
    listening.listening = true;
    listening.words = talk.into();
    let narrow = plan(&model(listening.clone()), 360.0);
    assert!(narrow.said.starts_with('\u{2026}') && talk.ends_with(narrow.said.trim_start_matches('\u{2026}').trim_start()), "the oldest words are given up: {:?}", narrow.said);
    let wide = plan(&model(listening), 780.0);
    assert!(wide.said.chars().count() > narrow.said.chars().count(), "a wider strip holds more of the talk");
    let mut speaking = snapshot(Phase::Speaking);
    speaking.saying = Some(talk.into());
    let read = plan(&model(speaking), 360.0);
    assert!(read.said.ends_with('\u{2026}') && talk.starts_with(read.said.trim_end_matches('\u{2026}')), "the voice begins at the start: {:?}", read.said);
}

#[test]
fn a_person_who_asked_to_cut_in_by_speaking_is_told_what_holds_under_the_words_that_are_read() {
    use crate::voice::turns::{Limit, Way};
    let mut speaking = snapshot(Phase::Speaking);
    speaking.saying = Some("The suite is green.".into());
    assert_eq!(plan(&model(speaking.clone()), 780.0).said, "The suite is green.", "a conversation that did not ask for it says nothing of it");
    speaking.cut_in = CutIn::Held(Limit::Speakers);
    let held = plan(&model(speaking.clone()), 780.0);
    let why = call_panel::cut_in_words(&speaking.cut_in).unwrap_or_default();
    assert!(held.said.starts_with("The suite is green.") && held.said.ends_with(&why) && !why.is_empty(), "{:?}", held.said);
    assert!(!held.warn, "it is not a warning: the voice goes on and the button stops it");
    // MENDED TO THE NEW FACT: where cutting in by speaking works nothing is said of it (the wave and the microphone show that it listens), and a reply that is read stands in the transcript and
    // the Thread, so what is said under the head of a call that works is what the voice says that is no reply.
    speaking.cut_in = CutIn::On(Way::Isolated);
    assert_eq!(plan(&model(speaking), 780.0).said, "The suite is green.", "it works, and nothing is added to the words that are read");
}

// MENDED TO THE NEW FACT: a call that goes is one row like Cursor's voice tray: the head (the stage, `Voice chat` and the time), the wave and the pictures, with nothing explained under it. A stage
// that waits used to say what it waited for and a hands-free one that it listens by itself; the stage word, the wave and the ways say it now, and the words under the head are for what a person has to
// know or may act on (what did not go, why it stands still, what waits on the screen, the words heard or about to go), which the tests of those hold.
#[test]
fn a_young_talk_with_no_words_is_one_row_that_names_its_stage_and_explains_nothing_under_the_head() {
    for phase in [Phase::Idle, Phase::Listening, Phase::Finalizing, Phase::Waiting, Phase::Sending] {
        for mode in [Mode::PushToTalk, Mode::HandsFree] {
            let mut shot = snapshot(phase);
            shot.mode = mode;
            let plan = plan(&model(shot.clone()), 780.0);
            assert_eq!(plan.title, call_panel::stage_word(&shot), "{phase:?} {mode:?} names the stage");
            assert!(plan.said.trim().is_empty(), "{phase:?} {mode:?} explains nothing under the head: {:?}", plan.said);
            assert!(plan.ways.iter().all(|way| way.probe != "call-pause"), "{phase:?} {mode:?}: the pause is a row of the gear");
        }
    }
}

#[test]
fn the_explanation_names_the_key_that_talks_where_there_is_one() {
    use crate::voice::turns::Place as Where;
    let mut keyed = intro(Where::OnThisMac, false);
    keyed.key = "\u{2303}\u{2325}V".into();
    let said = plan(&keyed, 780.0).said;
    assert!(said.contains("\u{2303}\u{2325}V"), "the key is told once, with the explanation: {said:?}");
    let keyless = plan(&intro(Where::OnThisMac, false), 780.0).said;
    assert!(!keyless.contains('{'), "a call with no key says it without one, and leaves no hole in the words: {keyless:?}");
}

// MENDED TO THE NEW FACT: the head of a call that goes said the agent, the Thread and the computer; the Thread in front is the one that is spoken to and its field names the agent, so the head says
// what the call is (`Voice chat`), the computer where it is not this Mac, and how long it has gone, in Cursor's order. The cut of a long Thread name went with the name (`place_of` is the first call's).
#[test]
fn the_head_says_what_the_call_is_and_the_computer_where_it_is_not_this_mac_and_names_no_agent() {
    let mut here = model(snapshot(Phase::Idle));
    here.thread = "a-very-long-name-of-a-thread-that-goes-on-and-on".into();
    here.elapsed = Some(std::time::Duration::from_secs(48));
    let voice_chat = tr!("Voice chat");
    let plan_here = plan(&here, 780.0);
    assert_eq!(plan_here.note, format!("{voice_chat} \u{b7} 0:48"));
    assert!(!plan_here.note.contains("Codex") && !plan_here.note.contains("a-very-long"), "neither the agent nor the Thread is said: {:?}", plan_here.note);
    here.computer = "macmini".into();
    assert_eq!(plan(&here, 780.0).note, format!("{voice_chat} \u{b7} macmini \u{b7} 0:48"), "the computer is told where it is not this Mac");
    here.elapsed = None;
    assert_eq!(plan(&here, 780.0).note, format!("{voice_chat} \u{b7} macmini"), "and no clock stands before the call has begun");
}

fn intro(place: crate::voice::turns::Place, hands_free: bool) -> Model {
    Model {
        agent: "Claude Code".into(),
        thread: "fix-parser".into(),
        computer: String::new(),
        key: String::new(),
        toggles: false,
        what: What::Intro { place, input: Some("MacBook Pro Microphone".into()), language: "English (US)".into(), hands_free, lack: None },
        elapsed: None,
    }
}

#[test]
fn the_explanation_names_the_agent_where_the_voice_is_recognized_the_language_the_microphone_and_the_draft() {
    use crate::voice::turns::Place as Where;
    let on_the_mac = plan(&intro(Where::OnThisMac, false), 780.0);
    assert!(on_the_mac.title.contains("Claude Code") && on_the_mac.note.contains("fix-parser"), "{:?} {:?}", on_the_mac.title, on_the_mac.note);
    for part in ["Claude Code", "English (US)", "MacBook Pro Microphone"] {
        assert!(on_the_mac.said.contains(part), "{part} is in the explanation: {:?}", on_the_mac.said);
    }
    let online = plan(&intro(Where::AppleServers, false), 780.0);
    assert_ne!(on_the_mac.said, online.said, "where the voice is recognized is said, and it is not the same words for the Mac and for Apple's servers");
    assert!(on_the_mac.said.contains(draft_words()), "and that the typed words are left alone is one of its lines: {:?}", on_the_mac.said);
    assert_eq!(probes(&on_the_mac), ["call-not-now", "call-begin"]);
    assert_eq!(way(&on_the_mac, "call-begin").event, Some(CallPanelEvent::Begin));
    let by_hand = plan(&intro(Where::OnThisMac, true), 780.0);
    assert_ne!(by_hand.said, on_the_mac.said, "the mode of the conversation is told, and hands-free is another one");
}

#[test]
fn where_the_voice_cannot_be_recognized_there_is_nothing_to_begin_and_the_one_way_is_to_close() {
    use crate::voice::turns::Place as Where;
    let nowhere = plan(&intro(Where::Nowhere, false), 780.0);
    assert!(nowhere.warn);
    assert_eq!(probes(&nowhere), ["call-not-now"], "no button that does nothing");
    assert_eq!(nowhere.ways[0].event, Some(CallPanelEvent::NotNow));
}

#[test]
fn every_way_of_every_stage_is_named_and_says_what_it_does() {
    use crate::voice::turns::Place as Where;
    let mut hands_free = snapshot(Phase::Idle);
    hands_free.mode = Mode::HandsFree;
    let mut plans: Vec<Plan> = vec![plan(&intro(Where::OnThisMac, false), 780.0)];
    for phase in [
        Phase::Idle,
        Phase::Listening,
        Phase::Finalizing,
        Phase::Pending,
        Phase::Sending,
        Phase::Waiting,
        Phase::Speaking,
        Phase::Paused(Pause::Person),
        Phase::Ended(End::Person),
    ] {
        for mode in [Mode::PushToTalk, Mode::HandsFree] {
            let mut shot = snapshot(phase);
            shot.mode = mode;
            plans.push(plan(&model(shot), 780.0));
        }
    }
    for plan in &plans {
        let mut names: Vec<&str> = probes(plan);
        let all = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), all, "a name stands for one way only: {:?}", probes(plan));
        for way in &plan.ways {
            assert!(way.probe.starts_with("call-") && !way.label.trim().is_empty(), "{way:?}");
        }
    }
}

#[test]
fn a_conversation_that_may_not_listen_offers_the_way_to_where_it_is_allowed_beside_the_one_that_tries_again() {
    let denied = plan(&model(snapshot(Phase::Paused(Pause::Permission))), 780.0);
    assert_eq!(probes(&denied), ["call-open-access", "call-main", "call-end"]);
    assert_eq!(way(&denied, "call-open-access").event, Some(CallPanelEvent::OpenAccess));
    assert_eq!(way(&denied, "call-main").event, Some(CallPanelEvent::Resume), "trying again is one press, and nothing that was typed or kept is touched by it");
    // No other pause sends a person to System Settings.
    for why in [Pause::Person, Pause::Inactive, Pause::Sleep, Pause::Link, Pause::Device] {
        let other = plan(&model(snapshot(Phase::Paused(why))), 780.0);
        assert!(!probes(&other).contains(&"call-open-access"), "{why:?}");
    }
}

// ---- a PC: its system is read first, what it lacks is said with the one thing that mends it, and a PC is never told of a Mac ------------------------------------------------

fn on_a_pc(place: Where, lack: Option<Lack>) -> Model {
    Model {
        agent: "Claude Code".into(),
        thread: "fix-parser".into(),
        computer: String::new(),
        // What the shell gives the strip of a PC: no key (a PC holds none for talking, `hotkey::holds_the_talk_key`), and the words of one that is toggled.
        key: String::new(),
        toggles: true,
        what: What::Intro { place, input: None, language: "en-US".into(), hands_free: false, lack },
        elapsed: None,
    }
}

fn lacking(fix: Fix) -> Lack {
    Lack { words: format!("What is missing, and what to do about it ({fix:?})"), fix, own_settings_too: false }
}

#[test]
fn while_the_pc_is_read_the_strip_says_so_and_offers_nothing_but_to_put_it_away() {
    let reading = plan(&on_a_pc(Where::Checking, None), 780.0);
    assert!(reading.said.contains("Reading what this PC can hear"), "{:?}", reading.said);
    assert_eq!(probes(&reading), ["call-not-now"], "no Begin while nothing is known");
    assert!(!reading.warn && !reading.said.contains("recognized"), "nothing is said of where the voice goes before it is known: {:?}", reading.said);
}

#[test]
fn what_a_pc_lacks_is_said_in_its_own_words_with_the_one_button_that_mends_it() {
    for (fix, probe, event) in [
        (Fix::Microphone, "call-open-access", CallPanelEvent::OpenAccess),
        (Fix::Sound, "call-open-access", CallPanelEvent::OpenAccess),
        (Fix::OnlineSwitch, "call-open-access", CallPanelEvent::OpenAccess),
        (Fix::Languages, "call-open-access", CallPanelEvent::OpenAccess),
        (Fix::OwnSettings, "call-open-settings", CallPanelEvent::OpenOwnSettings),
        (Fix::Consent, "call-allow-online", CallPanelEvent::AllowOnline),
    ] {
        let lack = lacking(fix);
        let shown = plan(&on_a_pc(Where::Nowhere, Some(lack.clone())), 780.0);
        assert!(shown.warn && shown.said == lack.words, "{fix:?}: {:?}", shown.said);
        // Mended to the new fact: what a person can mend elsewhere is also offered `Try again`, which reads the system once more; the yes that Windows asks for has its own button and is not.
        let trying = if fix == Fix::Consent { vec![probe, "call-not-now"] } else { vec![probe, "call-retry", "call-not-now"] };
        assert_eq!(probes(&shown), trying, "{fix:?}: the one thing that mends it, trying again where that is of use, and the way to put the strip away");
        assert_eq!(way(&shown, probe).event, Some(event), "{fix:?}");
        assert!(shown.ways.iter().all(|way| way.event != Some(CallPanelEvent::Begin)), "{fix:?}: nothing begins on what is missing");
    }
    // Words that only say what to do have no button of their own that mends it, and can be tried again; a lack that is not said has no way but to be put away.
    assert_eq!(probes(&plan(&on_a_pc(Where::Nowhere, Some(lacking(Fix::Words))), 780.0)), ["call-retry", "call-not-now"]);
    assert_eq!(probes(&plan(&on_a_pc(Where::Nowhere, None), 780.0)), ["call-not-now"]);
}

#[test]
fn a_lack_is_offered_trying_again_as_the_main_way_and_the_strip_is_put_away_by_the_other() {
    let shown = plan(&on_a_pc(Where::Nowhere, Some(lacking(Fix::Languages))), 780.0);
    assert_eq!(way(&shown, "call-retry").event, Some(CallPanelEvent::Retry));
    assert!(way(&shown, "call-retry").main && !way(&shown, "call-not-now").main, "the way on is the main one once something can be mended");
    // Where only a yes mends it, the yes is the way on, and putting the strip away is the main one as it was.
    let asked = plan(&on_a_pc(Where::Nowhere, Some(lacking(Fix::Consent))), 780.0);
    assert!(way(&asked, "call-not-now").main && !probes(&asked).contains(&"call-retry"));
}

#[test]
fn a_lack_that_cursios_own_settings_mend_too_offers_both_doors_beside_trying_again() {
    let mut lack = lacking(Fix::Languages);
    lack.own_settings_too = true;
    let shown = plan(&on_a_pc(Where::Nowhere, Some(lack)), 780.0);
    assert_eq!(probes(&shown), ["call-open-access", "call-open-settings", "call-retry", "call-not-now"], "the system's door, Cursio's own, trying again, and putting it away");
    assert_eq!(way(&shown, "call-open-access").event, Some(CallPanelEvent::OpenAccess));
    assert_eq!(way(&shown, "call-open-settings").event, Some(CallPanelEvent::OpenOwnSettings));
    // A lack whose one door is Cursio's own does not offer it twice.
    let mut own = lacking(Fix::OwnSettings);
    own.own_settings_too = true;
    assert_eq!(probes(&plan(&on_a_pc(Where::Nowhere, Some(own)), 780.0)), ["call-open-settings", "call-retry", "call-not-now"]);
}

#[test]
fn the_door_to_the_systems_settings_names_the_system_it_is_on_and_no_other() {
    let door = |fix: Fix| way(&plan(&on_a_pc(Where::Nowhere, Some(lacking(fix))), 780.0), "call-open-access").label;
    for fix in [Fix::Microphone, Fix::Sound, Fix::OnlineSwitch, Fix::Languages] {
        let (mac, pc) = (door(fix), crate::testkit::pc_keys::as_a_pc(|| door(fix)));
        assert!(!mac.contains("Windows"), "{fix:?}: a Mac is sent to its own settings: {mac:?}");
        assert!(!pc.contains("System Settings") && !pc.contains("Mac"), "{fix:?}: no word of a Mac is said to a PC: {pc:?}");
        assert_ne!(mac, pc, "{fix:?}");
    }
}

#[test]
fn where_the_voice_is_recognized_on_a_pc_is_said_for_this_pc_and_for_microsoft_and_in_no_words_of_a_mac() {
    let here = crate::testkit::pc_keys::as_a_pc(|| plan(&on_a_pc(Where::OnThisPc, None), 780.0));
    assert!(here.said.contains("recognized on this PC and does not leave it"), "{:?}", here.said);
    assert!(here.said.contains("Windows asks for nothing") && here.said.contains("holding the button"), "a PC is talked in by the button of the strip: {:?}", here.said);
    assert!(!here.said.to_lowercase().contains("key"), "and a PC holds no key for it, so none is named: {:?}", here.said);
    assert!(!here.said.contains("macOS") && !here.said.contains("Mac "), "{:?}", here.said);
    assert_eq!(probes(&here), ["call-not-now", "call-begin"]);
    let online = crate::testkit::pc_keys::as_a_pc(|| plan(&on_a_pc(Where::Microsoft, None), 780.0));
    assert!(online.said.contains("Microsoft") && online.said.contains("keeps no recording"), "the person is told where the voice goes: {:?}", online.said);
    assert_ne!(here.said, online.said);
}

#[test]
fn a_pc_holds_no_key_for_talking_so_no_line_of_a_conversation_there_names_one() {
    // The shell gives a PC's strip no key (`Shell::call_key_words`) and the words of one that is toggled (`call_key_toggles`): the button of the strip is the whole of it.
    for phase in [
        Phase::Idle,
        Phase::Listening,
        Phase::Finalizing,
        Phase::Pending,
        Phase::Sending,
        Phase::Waiting,
        Phase::Speaking,
        Phase::Paused(Pause::Person),
        Phase::Ended(End::Person),
    ] {
        for mode in [Mode::PushToTalk, Mode::HandsFree] {
            for grace_left in [None, Some(std::time::Duration::from_secs(2))] {
                let mut shot = snapshot(phase);
                shot.mode = mode;
                shot.grace_left = grace_left;
                let mut shown = model(shot);
                shown.key = String::new();
                shown.toggles = true;
                let said = crate::testkit::pc_keys::as_a_pc(|| plan(&shown, 780.0)).said;
                assert!(!said.to_lowercase().contains("key") && !said.contains("Press "), "{phase:?} {mode:?}: {said:?}");
            }
        }
    }
    // Where there is no key to name, the words are the ones that hold the button.
    assert_eq!(call_panel::hint_words(&snapshot(Phase::Idle), "Codex", "", true), "Hold the button and speak. Let go to send");
}

#[test]
fn a_call_that_may_not_listen_offers_the_settings_of_windows_on_a_pc_and_the_system_settings_on_a_mac() {
    let on_a_mac = plan(&model(snapshot(Phase::Paused(Pause::Permission))), 780.0);
    assert_eq!(way(&on_a_mac, "call-open-access").label, "Allow in System Settings");
    let on_a_pc = crate::testkit::pc_keys::as_a_pc(|| plan(&model(snapshot(Phase::Paused(Pause::Permission))), 780.0));
    assert_eq!(way(&on_a_pc, "call-open-access").label, "Allow in Settings");
}
