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

#[test]
fn a_short_notice_of_something_else_still_comes_first_and_alone() {
    for notice in [Notice::HeardNothing, Notice::NoSound, Notice::Silence] {
        let shown = under_the_head(kept_by(Phase::Paused(Pause::Device), Some(notice.clone()), PHRASE), 780.0);
        assert_eq!(shown, call_panel::notice_words(&notice, "Codex"), "{notice:?}");
    }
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
