//! The pace of an answer in a Thread that is in a tab behind the one in front (`ChatView::set_in_front`): nobody sees it, so it is paced for nobody, as it is for a window that is
//! covered (`a_covered_window_shows_the_answer_whole_and_runs_no_timer`). What comes is in view as it comes, no timer is set, and the Thread that comes to the front paces what
//! comes after, from what is in view.

use super::super::window_tests::chat_window;
use super::tests::{at, done, in_view, open_at, running, said, step, tell, user, words};
use super::*;
use crate::chat::Event;
use gpui_kit::TestAppContext;

#[test]
fn a_thread_behind_the_tab_in_front_is_paced_for_nobody() {
    let text = words(80);
    let (cache, mut pace) = (SaidCache::default(), Reveal::default());
    pace.advance(&running(&text), &cache, false, true, at(0));
    assert!(!pace.is_idle(), "a Thread in front is paced");
    assert!(pace.set_behind(true), "that is a change");
    let outcome = pace.advance(&running(&text), &cache, false, true, at(16));
    assert!(pace.is_idle() && outcome.changed && outcome.next.is_none(), "the pace lets go and no frame is asked for");
    assert_eq!(cache.cut(), None, "the rows are made of all that came");
    let more = format!("{text}{}", words(30));
    let outcome = pace.advance(&running(&more), &cache, false, true, at(500));
    assert!(pace.is_idle() && !outcome.changed && outcome.next.is_none() && cache.cut().is_none(), "what comes is in view as it comes, and nothing is begun");
    assert!(!pace.set_behind(true), "the same again is no change");
    assert!(pace.is_behind());
    assert!(pace.set_behind(false), "in front again is a change");
    assert!(!pace.is_behind());
}

#[test]
fn a_covered_window_and_a_tab_behind_are_reasons_of_their_own() {
    let text = words(80);
    let more = format!("{text}{}", words(60));
    for (hidden, behind) in [(true, false), (false, true), (true, true)] {
        let (cache, mut pace) = (SaidCache::default(), Reveal::default());
        pace.set_hidden(hidden);
        pace.set_behind(behind);
        pace.advance(&running(&text), &cache, false, true, at(0));
        assert!(pace.is_idle(), "hidden {hidden}, behind {behind}: nothing is paced");
    }
    // Each of the two is let go of by itself: a window that is seen again does not pace a Thread that is still behind, and a Thread that comes to the front is not paced in a window
    // that is still covered.
    let (cache, mut pace) = (SaidCache::default(), Reveal::default());
    pace.set_hidden(true);
    pace.set_behind(true);
    pace.set_hidden(false);
    pace.advance(&running(&text), &cache, false, true, at(0));
    assert!(pace.is_idle(), "the window is seen, the Thread is still behind");
    pace.set_behind(false);
    pace.set_hidden(true);
    pace.advance(&running(&more), &cache, false, true, at(100));
    assert!(pace.is_idle(), "the Thread is in front, the window is still covered");
    pace.set_hidden(false);
    pace.advance(&running(&format!("{more}{}", words(70))), &cache, false, true, at(200));
    assert!(!pace.is_idle(), "seen and in front: a burst is paced again");
}

#[gpui_kit::test]
fn a_thread_that_goes_behind_shows_the_answer_whole_runs_no_timer_and_paces_again_in_front(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![user(), Event::Started]);
    open_at(cx, handle, 860.0);
    tell(cx, handle, &terminal, &view, &[said(&words(8), true)]);
    tell(cx, handle, &terminal, &view, &[said(&words(70), false)]);
    let (shown, came) = in_view(&view, cx);
    assert!(shown < came && cx.read(|cx| view.read(cx).reveal.is_asleep()), "the burst is on its way, with a timer for its next step");
    // Its tab goes behind the one in front: the pace lets go at once, the rest is in view as the rows are made again, and nothing asks for a frame.
    cx.update(|cx| view.update(cx, |view, cx| view.set_in_front(false, cx)));
    cx.run_until_parked();
    step(cx, handle, &view, 16);
    assert_eq!(in_view(&view, cx).0, came, "all of it is in view");
    assert!(cx.read(|cx| view.read(cx).reveal.is_idle() && !view.read(cx).reveal.is_asleep()), "no pace and no timer for a Thread that nobody sees");
    // More comes while it is behind: in view as it comes.
    tell(cx, handle, &terminal, &view, &[said(&words(40), false)]);
    let (shown, came) = in_view(&view, cx);
    assert_eq!(shown, came, "what comes while the Thread is behind is in view as it comes");
    assert!(cx.read(|cx| !view.read(cx).reveal.is_asleep()), "and no timer is set for it");
    // In front again: a burst is paced from what is in view, and nothing of what was in view is shown again.
    cx.update(|cx| view.update(cx, |view, cx| view.set_in_front(true, cx)));
    cx.run_until_parked();
    tell(cx, handle, &terminal, &view, &[said(&words(70), false)]);
    let (shown_after, came_after) = in_view(&view, cx);
    assert!(shown_after >= came && shown_after < came_after, "the new burst is paced from where the words stood: {shown_after} of {came_after}, from {came}");
    assert!(cx.read(|cx| view.read(cx).reveal.is_asleep()), "with a timer for its next step");
    for _ in 0..60 {
        step(cx, handle, &view, 16);
    }
    assert_eq!(in_view(&view, cx).0, came_after, "all of it comes into view");
    tell(cx, handle, &terminal, &view, &[done()]);
    step(cx, handle, &view, 300);
    assert!(cx.read(|cx| view.read(cx).reveal.is_idle()), "the end of the turn lets go");
}

#[gpui_kit::test]
fn a_window_that_is_seen_again_does_not_pace_a_thread_that_is_still_behind(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![user(), Event::Started]);
    open_at(cx, handle, 860.0);
    tell(cx, handle, &terminal, &view, &[said(&words(8), true)]);
    cx.update(|cx| view.update(cx, |view, cx| view.set_in_front(false, cx)));
    cx.simulate_window_visibility_change(handle, gpui_kit::WindowVisibility::Hidden);
    cx.run_until_parked();
    cx.simulate_window_visibility_change(handle, gpui_kit::WindowVisibility::Visible);
    cx.run_until_parked();
    tell(cx, handle, &terminal, &view, &[said(&words(70), false)]);
    let (shown, came) = in_view(&view, cx);
    assert_eq!(shown, came, "the window is seen, the Thread is not: a burst is in view whole");
    assert!(cx.read(|cx| view.read(cx).reveal.is_idle() && !view.read(cx).reveal.is_asleep()));
}
