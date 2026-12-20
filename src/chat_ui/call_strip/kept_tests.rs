//! The words that did not go, shown beside the reason that the strip of a spoken conversation gives (`call_strip::said_of`), as plain values. A phrase that was said in full and waits to go is kept
//! when the microphone goes, another part of the app takes it, or the leave to listen is taken back (`voice::turns`): the person is offered `Discard`, and what it would let go of stands under the
//! reason, as the words of a refusal do. No window is drawn here.

use super::trouble_tests::{model, snapshot};
use super::*;
use crate::voice::turns::{Kept, KeptWays, KeptWhy, Refusal};

const PHRASE: &str = "Open the settings.";

fn probes(plan: &Plan) -> Vec<&'static str> {
    plan.ways.iter().map(|way| way.probe).collect()
}

/// What the engine gives the strip when a phrase that was said in full waits to go and the way that it was to go is lost: the words kept as words that did not go are, and what the call says of it.
fn kept_by(phase: Phase, notice: Option<Notice>, words: &str) -> Snapshot {
    let mut shown = snapshot(phase, notice);
    shown.mode = Mode::HandsFree;
    shown.kept = Some(Kept { text: words.into(), why: KeptWhy::NotSent(Refusal::Declined(String::new())) });
    shown.kept_ways = KeptWays { resend: true, ..Default::default() };
    shown
}

/// The line under the head, as the strip is made of it at this width.
fn under_the_head(shown: Snapshot, width: f32) -> String {
    plan(&model(shown), width).said
}

#[test]
fn words_that_wait_for_a_microphone_that_is_gone_or_a_leave_that_is_refused_are_shown_beside_the_reason() {
    for why in [Pause::Device, Pause::Permission] {
        let shown = plan(&model(kept_by(Phase::Paused(why), None, PHRASE)), 780.0);
        assert!(shown.warn, "{why:?}: the reason is a warning");
        assert_eq!(shown.said, format!("{}\n{PHRASE}", call_panel::pause_words(why, "Codex")), "{why:?}: the reason, and under it what Discard would let go of");
        let offered = probes(&shown);
        assert!(offered.contains(&"call-discard") && offered.contains(&"call-resend"), "{why:?}: the words are offered back, sent again or let go of: {offered:?}");
    }
}

#[test]
fn wherever_discard_is_offered_for_words_that_wait_what_it_would_let_go_of_is_in_sight() {
    let pauses = [Pause::Person, Pause::Inactive, Pause::Sleep, Pause::Target, Pause::Link, Pause::Permission, Pause::Uncertain, Pause::ReplyLost, Pause::Device];
    let mut phases = vec![Phase::Idle, Phase::Listening, Phase::Finalizing, Phase::Pending, Phase::Sending, Phase::Waiting];
    phases.extend(pauses.into_iter().map(Phase::Paused));
    // What a loss tells, what refused words tell, and no notice at all: a notice is gone after a few seconds and the words stay.
    let notices = [None, Some(Notice::Failed("it went".into())), Some(Notice::MicTaken), Some(Notice::AccessAsked), Some(Notice::NotSent(Refusal::Busy)), Some(Notice::Uncertain)];
    for phase in phases {
        for notice in &notices {
            for width in [780.0, 300.0] {
                let shown = plan(&model(kept_by(phase, notice.clone(), PHRASE)), width);
                assert!(probes(&shown).contains(&"call-discard"), "{phase:?} {notice:?} at {width}: the words can be let go of");
                assert!(shown.said.contains(PHRASE), "{phase:?} {notice:?} at {width}: they are not shown: {:?}", shown.said);
            }
        }
    }
}

#[test]
fn a_notice_of_the_loss_comes_first_with_the_words_and_the_reason_that_the_call_stands_still_stays_after_it() {
    let failed = Notice::Failed("The microphone is gone".into());
    let mut lost = kept_by(Phase::Paused(Pause::Device), Some(failed.clone()), PHRASE);
    assert_eq!(under_the_head(lost.clone(), 780.0), format!("{}\n{PHRASE}", call_panel::notice_words(&failed, "Codex")), "while it is told, the notice is the reason");
    lost.notice = None;
    assert_eq!(under_the_head(lost, 780.0), format!("{}\n{PHRASE}", call_panel::pause_words(Pause::Device, "Codex")), "and the reason that the call stands still is the one that is left");
    // A microphone that another part of the app took, and a leave that the system is still asking the person about, leave the call ready: the words are told under the notice, and after it they are
    // the words that did not go, in a line of their own.
    for notice in [Notice::MicTaken, Notice::AccessAsked] {
        let mut ready = kept_by(Phase::Idle, Some(notice.clone()), PHRASE);
        assert_eq!(under_the_head(ready.clone(), 780.0), format!("{}\n{PHRASE}", call_panel::notice_words(&notice, "Codex")), "{notice:?}");
        ready.notice = None;
        let after = under_the_head(ready, 780.0);
        assert!(after.ends_with(PHRASE) && !after.contains('\n'), "{notice:?}: the words alone, in one line: {after:?}");
    }
}

// MENDED TO THE NEW FACT: a short notice of something else (nothing recognized, no sound, nothing said) used to come first and alone over a call that stands still, so that a frame of it could not say
// why it was paused. Such a notice is older than the pause or has nothing to do with it: the reason comes first, with the words under it. A notice that is the very thing that stood the call still
// still comes first, as the test above says.
#[test]
fn a_short_notice_of_something_else_does_not_hide_why_the_call_stands_still() {
    for notice in [Notice::HeardNothing, Notice::NoSound, Notice::Silence] {
        let shown = under_the_head(kept_by(Phase::Paused(Pause::Device), Some(notice.clone()), PHRASE), 780.0);
        assert_eq!(shown, format!("{}\n{PHRASE}", call_panel::pause_words(Pause::Device, "Codex")), "{notice:?}");
    }
}

const PAUSES: [Pause; 9] = [Pause::Person, Pause::Inactive, Pause::Sleep, Pause::Target, Pause::Link, Pause::Permission, Pause::Uncertain, Pause::ReplyLost, Pause::Device];

#[test]
fn a_call_that_stands_still_says_why_whatever_older_notice_is_still_told() {
    // What a talk that did not work, a voice or a reply tells, and a microphone that another part of the app took: none of it is why a call stands still, in any of its pauses.
    let older = [Notice::HeardNothing, Notice::NoSound, Notice::Faint, Notice::DidNotFinish, Notice::Silence, Notice::TooShort, Notice::FocusLost, Notice::MicTaken, Notice::Echo, Notice::HandsFreeOff];
    for why in PAUSES {
        for notice in &older {
            let shown = plan(&model(snapshot(Phase::Paused(why), Some(notice.clone()))), 780.0);
            assert_eq!(shown.said, call_panel::pause_words(why, "Codex"), "{why:?} with {notice:?} still told: the reason is what the frame says");
            assert!(shown.warn, "{why:?} {notice:?}");
            assert_eq!(probes(&shown).contains(&"call-main"), why != Pause::Uncertain, "{why:?} {notice:?}: the way to go on is there where going on is the person's own press");
        }
    }
    // A window that was left, a machine that slept, a pause that was asked for and a reply that was lost have no notice of their own: words that waited for an agent at work, a failure of an earlier
    // talk and the doubt about words that went are older than the pause, and they do not hide it either.
    for why in [Pause::Person, Pause::Inactive, Pause::Sleep, Pause::ReplyLost] {
        for notice in [Notice::NotSent(Refusal::Busy), Notice::Failed("it went".into()), Notice::Uncertain] {
            let shown = plan(&model(snapshot(Phase::Paused(why), Some(notice.clone()))), 780.0);
            assert_eq!(shown.said, call_panel::pause_words(why, "Codex"), "{why:?} with {notice:?} still told");
        }
    }
}

#[test]
fn the_notice_that_stood_the_call_still_comes_first_in_the_words_of_the_system_and_the_reason_is_left_for_when_it_is_gone() {
    let stood = [
        (Pause::Device, Notice::Failed("The microphone was unplugged".into())),
        (Pause::Permission, Notice::Failed("Microphone access is off".into())),
        (Pause::Uncertain, Notice::Uncertain),
        (Pause::Target, Notice::NotSent(Refusal::Target)),
    ];
    for (why, notice) in stood {
        let told = plan(&model(snapshot(Phase::Paused(why), Some(notice.clone()))), 780.0);
        assert_eq!(told.said, call_panel::notice_words(&notice, "Codex"), "{why:?}: while it is told, it is the reason");
        let gone = plan(&model(snapshot(Phase::Paused(why), None)), 780.0);
        assert_eq!(gone.said, call_panel::pause_words(why, "Codex"), "{why:?}: and the reason is what is left");
    }
}

#[test]
fn the_first_words_that_were_kept_when_a_window_was_left_are_shown_beside_the_reason_and_offered_to_write_over_whatever_notice_is_told() {
    for notice in [None, Some(Notice::HeardNothing), Some(Notice::DidNotFinish)] {
        for why in [Pause::Inactive, Pause::Sleep] {
            let shown = plan(&model(heard_in_part(Phase::Paused(why), notice.clone(), "open the sett")), 780.0);
            assert_eq!(shown.said, format!("{}\nopen the sett", call_panel::pause_words(why, "Codex")), "{why:?} {notice:?}: the reason, and under it the words");
            let offered = probes(&shown);
            assert!(offered.contains(&"call-edit") && offered.contains(&"call-discard") && offered.contains(&"call-main"), "{why:?} {notice:?}: {offered:?}");
            assert!(!offered.contains(&"call-resend") && !offered.contains(&"call-pause"), "{why:?} {notice:?}: {offered:?}");
            let main = shown.ways.iter().find(|way| way.probe == "call-main").expect("the way that goes on");
            assert_eq!(main.event, Some(CallPanelEvent::Resume), "{why:?} {notice:?}: going on is the person's own press");
            assert_eq!(main.label, tr!("Resume"), "{why:?} {notice:?}");
        }
    }
    // A pause that the person asked for kept nothing, and offers no way to write over what is not there.
    let asked = plan(&model(snapshot(Phase::Paused(Pause::Person), None)), 780.0);
    assert!(!probes(&asked).contains(&"call-edit") && !probes(&asked).contains(&"call-discard"));
}

#[test]
fn words_that_were_sent_again_or_let_go_of_are_not_shown_after_it_and_a_call_at_rest_says_nothing_of_them() {
    // Sending the words again and letting them go both leave nothing kept: the call stands where it did or is ready again, and what it says is the reason alone.
    let reasons = [
        (Phase::Paused(Pause::Device), None, call_panel::pause_words(Pause::Device, "Codex")),
        (Phase::Paused(Pause::Permission), Some(Notice::Failed("No leave".into())), call_panel::notice_words(&Notice::Failed("No leave".into()), "Codex")),
        (Phase::Idle, Some(Notice::MicTaken), call_panel::notice_words(&Notice::MicTaken, "Codex")),
    ];
    for (phase, notice, reason) in reasons {
        let mut waits = kept_by(phase, notice, PHRASE);
        assert!(under_the_head(waits.clone(), 780.0).contains(PHRASE), "{phase:?}: it waited");
        waits.kept = None;
        waits.kept_ways = KeptWays::default();
        let shown = plan(&model(waits), 780.0);
        assert_eq!(shown.said, reason, "{phase:?}: no word is left of what was sent or let go of");
        assert!(!probes(&shown).contains(&"call-discard"), "{phase:?}: and nothing is offered to let go of");
    }
    // A call that is ready and has nothing kept says nothing under its head, and has the button that is held and the end: no line and no way was added for words that are not there.
    let rest = plan(&model(snapshot(Phase::Idle, None)), 780.0);
    assert!(rest.said.trim().is_empty(), "{:?}", rest.said);
    assert_eq!(probes(&rest), ["call-main", "call-end"]);
}

#[test]
fn long_words_that_wait_show_from_their_newest_end_in_a_line_of_their_own_at_any_width() {
    let phrase = "also check the logs of the build and then the lint output of the whole workspace and the last one";
    for width in [780.0, 300.0] {
        let shown = under_the_head(kept_by(Phase::Paused(Pause::Permission), None, phrase), width);
        let lines: Vec<&str> = shown.lines().collect();
        assert_eq!(lines.len(), 2, "at {width}: the reason and the words, and nothing more: {shown:?}");
        assert_eq!(lines[0], call_panel::pause_words(Pause::Permission, "Codex"), "at {width}");
        assert!(lines[1].ends_with("the last one"), "at {width}: the end of what was said is what shows: {:?}", lines[1]);
    }
}

// The first words of a talk that lost its microphone before anything was said in full (`KeptWhy::Partial`) and the way to where an input is chosen.

/// What the engine gives the strip when a talk lost its microphone with only the first words heard: they are kept as text to write over, and nothing is offered to send them as they are.
fn heard_in_part(phase: Phase, notice: Option<Notice>, words: &str) -> Snapshot {
    let mut shown = snapshot(phase, notice);
    shown.mode = Mode::HandsFree;
    shown.kept = Some(Kept { text: words.into(), why: KeptWhy::Partial });
    shown
}

#[test]
fn the_first_words_of_a_talk_that_lost_its_input_are_shown_and_offered_to_write_over_and_to_let_go_and_never_to_send_again() {
    let failed = Notice::Failed("The microphone was unplugged".into());
    for (phase, notice) in [(Phase::Paused(Pause::Device), Some(failed)), (Phase::Paused(Pause::Device), None), (Phase::Paused(Pause::Permission), None), (Phase::Idle, Some(Notice::MicTaken))] {
        let shown = plan(&model(heard_in_part(phase, notice.clone(), "open the sett")), 780.0);
        assert!(shown.said.contains("open the sett"), "{phase:?} {notice:?}: the words are in sight: {:?}", shown.said);
        let offered = probes(&shown);
        assert!(offered.contains(&"call-discard") && offered.contains(&"call-edit"), "{phase:?} {notice:?}: they can be written over or let go of: {offered:?}");
        assert!(!offered.contains(&"call-resend"), "{phase:?} {notice:?}: half of a phrase is not offered to be sent as it is: {offered:?}");
        let edit = shown.ways.iter().find(|way| way.probe == "call-edit").expect("the way to write them over");
        assert_eq!(edit.event, Some(CallPanelEvent::Edit), "{phase:?} {notice:?}");
    }
}

#[test]
fn the_strip_offers_edit_exactly_where_the_engine_says_that_asking_takes_the_words_in_hand() {
    let phases = [
        Phase::Idle,
        Phase::Listening,
        Phase::Finalizing,
        Phase::Pending,
        Phase::Sending,
        Phase::Waiting,
        Phase::Speaking,
        Phase::Editing,
        Phase::Paused(Pause::Device),
        Phase::Paused(Pause::Permission),
        Phase::Paused(Pause::Uncertain),
        Phase::Paused(Pause::Person),
        Phase::Paused(Pause::Inactive),
        Phase::Paused(Pause::Sleep),
    ];
    let kept = [None, Some(KeptWhy::Partial), Some(KeptWhy::NotSent(Refusal::Declined(String::new()))), Some(KeptWhy::Uncertain)];
    for phase in phases {
        for why in &kept {
            for heard in ["", "run the"] {
                let mut shown = snapshot(phase, None);
                shown.words = heard.into();
                shown.kept = why.clone().map(|why| Kept { text: "run it".into(), why });
                let drawn = probes(&plan(&model(shown.clone()), 780.0)).contains(&"call-edit");
                assert_eq!(drawn, shown.can_edit(), "{phase:?} with {why:?} kept and {heard:?} heard: the strip offers what the engine says and nothing else");
            }
        }
    }
}

#[test]
fn the_first_words_that_were_kept_when_a_talk_ended_with_nothing_are_in_sight_and_offered_to_write_over_while_the_call_listens_again() {
    for phase in [Phase::Idle, Phase::Listening] {
        let shown = plan(&model(heard_in_part(phase, None, "open the sett")), 780.0);
        assert!(shown.said.contains("open the sett"), "{phase:?}: the words are in sight: {:?}", shown.said);
        let offered = probes(&shown);
        assert!(offered.contains(&"call-edit") && offered.contains(&"call-discard"), "{phase:?}: {offered:?}");
        assert!(!offered.contains(&"call-resend"), "{phase:?}: half of a phrase is not offered to be sent as it is: {offered:?}");
    }
    // The talk that was begun after them has words of its own: they are what is said, and the first words are still there to write over or let go of.
    let mut talking = heard_in_part(Phase::Listening, None, "open the sett");
    talking.listening = true;
    talking.words = "check the docs".into();
    let shown = plan(&model(talking), 780.0);
    let offered = probes(&shown);
    assert!(shown.said.contains("check the docs"), "{:?}", shown.said);
    assert!(offered.contains(&"call-edit") && offered.contains(&"call-discard") && !offered.contains(&"call-resend"), "{offered:?}");
}

#[test]
fn a_call_whose_input_went_offers_the_way_to_where_an_input_is_chosen_beside_the_one_that_goes_on_and_a_refused_leave_still_goes_to_its_permissions() {
    for words in [None, Some("open the sett")] {
        let mut lost = snapshot(Phase::Paused(Pause::Device), None);
        lost.kept = words.map(|words| Kept { text: words.into(), why: KeptWhy::Partial });
        let shown = plan(&model(lost), 780.0);
        let offered = probes(&shown);
        let input = shown.ways.iter().find(|way| way.probe == "call-choose-input").expect("the way to where an input is chosen");
        assert_eq!(input.event, Some(CallPanelEvent::Choose(CallChoice::SoundSettings)), "the system's Sound settings, which the gear and the Settings of Dictation open as well");
        assert_eq!(input.label, tr!("Open sound settings"));
        let main = shown.ways.iter().find(|way| way.probe == "call-main").expect("the way that goes on");
        assert_eq!(main.event, Some(CallPanelEvent::Resume), "going on is the person's own press, and choosing an input does not do it");
        assert!(offered.iter().position(|name| *name == "call-choose-input") < offered.iter().position(|name| *name == "call-main"), "{offered:?}");
        assert!(!offered.contains(&"call-open-access"), "the leave is not what went: {offered:?}");
    }
    let refused = plan(&model(snapshot(Phase::Paused(Pause::Permission), None)), 780.0);
    let offered = probes(&refused);
    assert!(!offered.contains(&"call-choose-input"), "{offered:?}");
    let access = refused.ways.iter().find(|way| way.probe == "call-open-access").expect("the way to where the leave is given");
    assert_eq!(access.event, Some(CallPanelEvent::OpenAccess), "a refused leave goes to the permissions, as it did");
}
