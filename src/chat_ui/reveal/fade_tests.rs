//! The words of the answer that is being written come in faint (`fade`): the curve, which views are given the fade and which are not, and that it
//! changes nothing that is laid out, selected, found or copied. The clock of the fade is the library's and the wall's, so a window test says what the
//! views were GIVEN and reads the layout and the words of every frame; how clear the glyphs are is looked at in the pictures of `CURSIO_MOTION=1`
//! (`build123`, the report), where a person's eyes can be the judge.

use super::super::code_blocks::{SaidCache, SaidStore};
use super::super::window_tests::chat_window;
use super::fade::{self, alpha_at, motion, motion_for};
use super::tests::{at, done, in_view, log_of, open_at, running, said, step, tell, user, words};
use super::*;
use crate::chat::Event;
use crate::probe;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::TestAppContext;
use widgets::Tempo;

// ---- the curve and the rule ----

#[test]
fn a_word_is_nothing_at_its_moment_and_all_of_it_at_the_tables_time_and_only_goes_forward() {
    assert_eq!(alpha_at(Duration::ZERO), 0.0, "nothing at the moment that the pace lets it into view");
    assert_eq!(alpha_at(Tempo::WORD_IN.time), 1.0, "all of it at the table's time, to the last bit");
    assert_eq!(alpha_at(Duration::from_secs(5)), 1.0, "and after it");
    assert!((alpha_at(Duration::from_millis(75)) - 0.5).abs() < 1e-5, "the table's curve is straight: half of it at half of the time");
    let mut last = 0.0;
    for ms in 0..=200 {
        let now = alpha_at(Duration::from_millis(ms));
        assert!((last..=1.0).contains(&now), "at {ms} ms: {now} after {last}");
        last = now;
    }
}

#[test]
fn the_library_is_given_the_tables_time_and_curve_and_the_words_of_a_step_come_in_as_one_chunk() {
    let given = motion();
    assert_eq!(given.stream_fade(), Tempo::WORD_IN.time, "the time is the table's");
    assert_eq!(given.stream_fade_stagger(), Duration::ZERO, "no stagger: the words of a step are one chunk, from the moment the pace let them in");
    for per_mille in 0..=1000 {
        let progress = per_mille as f32 / 1000.0;
        let age = Tempo::WORD_IN.time.mul_f32(progress);
        let theirs = given.stream_fade_easing().sample(progress);
        assert!((theirs - alpha_at(age)).abs() < 1e-4, "at {progress} of the time the library's curve gives {theirs} and the table's {}", alpha_at(age));
    }
}

#[test]
fn only_the_views_of_the_item_that_is_paced_are_given_a_motion() {
    let text = words(60);
    let (cache, mut pace) = (SaidCache::default(), Reveal::default());
    pace.advance(&running(&text), &cache, false, true, at(0));
    assert!(motion_for(cache.cut(), 1).is_some(), "the answer that is being written is given it");
    assert!(motion_for(cache.cut(), 0).is_none(), "the question before it is not");
    assert!(motion_for(cache.cut(), 2).is_none(), "and an item after it is not");
    for (what, log, away, allowed) in [
        ("an answer that is finished", log_of(vec![user(), Event::Started, said(&text, true), done()]), false, true),
        ("a reader who is away from the end", running(&text), true, true),
        ("motion that is not wanted", running(&text), false, false),
        ("a thought", log_of(vec![user(), Event::Started, Event::Thought { text: "hm".into() }]), false, true),
        ("the user's own words", log_of(vec![said(&text, true), user()]), false, true),
    ] {
        let (cache, mut pace) = (SaidCache::default(), Reveal::default());
        pace.advance(&log, &cache, away, allowed, at(0));
        for ix in 0..4 {
            assert!(motion_for(cache.cut(), ix).is_none(), "{what}: item {ix} is given none");
        }
    }
}

// ---- in a window ----

/// Whether the row of the answer `ix` was drawn, in the last frame, with its views given the fade (it carries the name only then).
fn fading(ix: usize) -> bool {
    probe::all().lines().any(|line| line.starts_with(&format!("{}:", fade::mark(ix))))
}

/// Motion is off for `body` (the system asked for less) and on again after it, also when it fails. The flag is the process's, so a test takes its
/// window first (the lock that the window tests share) and only then turns motion off.
fn without_motion(cx: &mut TestAppContext, body: impl FnOnce(&mut TestAppContext)) {
    cx.update(|cx| {
        cx.set_reduce_motion(true);
        widgets::follow_the_system(cx);
    });
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| body(cx)));
    cx.update(|cx| {
        cx.set_reduce_motion(false);
        widgets::follow_the_system(cx);
    });
    if let Err(panic) = outcome {
        std::panic::resume_unwind(panic);
    }
}

#[gpui_kit::test]
fn the_views_of_the_answer_that_is_being_written_are_given_the_fade_and_no_other_view_is(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![user(), Event::Started, Event::Thought { text: "hm".into() }]);
    open_at(cx, handle, 860.0);
    tell(cx, handle, &terminal, &view, &[said(&words(8), true)]);
    step(cx, handle, &view, 16);
    assert!(fading(2), "the answer that is being written is given the fade: {}", probe::all());
    assert!(!fading(0) && !fading(1), "the question and the thought are not: {}", probe::all());
    // A burst is one answer still: its rows are the same item's.
    tell(cx, handle, &terminal, &view, &[said(&words(70), false)]);
    step(cx, handle, &view, 16);
    assert!(fading(2), "the burst too");
    // The end of the turn lets go of the pace, and no row is given the fade after the frame that sees it.
    tell(cx, handle, &terminal, &view, &[done()]);
    step(cx, handle, &view, 200);
    probe::forget_named("chat-said-fade-");
    step(cx, handle, &view, 16);
    assert!(!fading(2), "a finished answer is given none: {}", probe::all());
}

#[gpui_kit::test]
fn an_answer_that_came_with_the_session_is_given_no_fade(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![user(), Event::Started, said(&words(200), true), done()]);
    open_at(cx, handle, 860.0);
    step(cx, handle, &view, 16);
    assert!(!fading(1), "a session that was restored is shown as it always was: {}", probe::all());
    assert!(probe::all().contains("chat-said-1:"), "and the answer is drawn");
}

#[gpui_kit::test]
fn where_motion_is_off_the_words_are_in_view_at_once_and_no_view_is_given_the_fade(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![user(), Event::Started]);
    without_motion(cx, |cx| {
        open_at(cx, handle, 860.0);
        tell(cx, handle, &terminal, &view, &[said(&words(8), true)]);
        tell(cx, handle, &terminal, &view, &[said(&words(70), false)]);
        step(cx, handle, &view, 16);
        let (shown, came) = in_view(&view, cx);
        assert_eq!(shown, came, "nothing is paced where motion is off, so all of it is in view");
        assert!(!fading(1), "and no view is given the fade: {}", probe::all());
    });
}

/// An answer with a heading, a paragraph with its words in code, in bold and in a link, a list, a quotation, a table and a block of code.
fn a_whole_answer() -> String {
    format!(
        "# A heading {h}\n\nA paragraph with `code`, **bold** and a [link](https://example.com/a) in it {h}\n\n- the first item with `code` {h}\n- the second item {h}\n- the third item {h}\n\n> a quotation {h}\n\n| name | kind |\n|---|---|\n| one | first |\n| two | second |\n\n```rust\nfn main() {{}}\n```\n\nThe end, with needle in it.\n\n",
        h = words(6)
    )
}

#[gpui_kit::test]
fn every_text_view_of_the_answer_is_given_the_fade_and_the_block_of_code_that_the_window_draws_itself_is_not(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![user(), Event::Started]);
    open_at(cx, handle, 860.0);
    tell(cx, handle, &terminal, &view, &[said("A first paragraph of the answer.\n\n", true)]);
    fade::forget_given_in_test();
    tell(cx, handle, &terminal, &view, &[said(&a_whole_answer(), false)]);
    for _ in 0..40 {
        step(cx, handle, &view, 16);
    }
    assert_eq!(in_view(&view, cx).0, in_view(&view, cx).1, "all of it is in view");
    let given = fade::given_in_test();
    let names: std::collections::BTreeSet<&str> = given.iter().map(|(name, _)| *name).collect();
    assert_eq!(names, ["said", "said-head", "said-item", "said-quote"].into(), "the paragraphs, the heading, the items and the quotation: {given:?}");
    assert_eq!(given.iter().filter(|(name, _)| *name == "said-item").count(), 3, "each item of the list has a view of its own, and each is given it: {given:?}");
    assert!(given.iter().filter(|(name, _)| *name == "said").count() >= 3, "the paragraph, the table and the end are views of their own: {given:?}");
}

/// The windows of one burst, frame by frame, in everything of it that is not how clear its words are: the box of the row of the answer, how much of
/// it is in view, what Copy gives, how many places Find has, what a drag over the words picks, and whether a timer of the pace is out. And whether any
/// view was given the fade in a frame.
fn trace(cx: &mut TestAppContext, width: f32) -> (Vec<String>, bool) {
    // The clock moves only by `step`: the live line's room and the glide of the last row read it, and on the wall's time two runs would differ by it.
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![user(), Event::Started]);
    cx.update(crate::app::bind_keys);
    open_at(cx, handle, width);
    probe::forget_named("chat-said-fade-");
    tell(cx, handle, &terminal, &view, &[said(&words(6), true)]);
    tell(cx, handle, &terminal, &view, &[said(&a_whole_answer().replace("```rust\nfn main() {}\n```\n\n", ""), false)]);
    // Find is asked after the burst came, as it is by a person: it counts what came, and not what is in view.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.open_find(window, cx);
            view.find_type("needle", window, cx);
        });
        window.render_frame(cx);
    })
    .unwrap();
    let (mut lines, mut given) = (Vec::new(), false);
    for frame in 0..40 {
        if frame > 0 {
            step(cx, handle, &view, 16);
        }
        given |= fading(1);
        let boxed = probe::drawn_of("chat-said-1").map(|(x, y, w, h, ..)| format!("{x:.1} {y:.1} {w:.1} {h:.1}")).unwrap_or_default();
        let found = cx.read(|cx| view.read(cx).find.count());
        let (shown, came) = in_view(&view, cx);
        cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.copy_message(1, cx))).unwrap();
        let copied = cx.read_from_clipboard().and_then(|item| item.text()).unwrap_or_default();
        let picked = if frame == 3 || frame == 20 {
            cx.update_window(handle, |_, window, cx| {
                let (_, top, ..) = probe::drawn_of("chat-said-1").expect("the answer is drawn");
                let line = top + 12.0;
                window.drag(gpui_kit::point(gpui_kit::px(46.0), gpui_kit::px(line)), gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(line)), cx);
            })
            .unwrap();
            // The release is judged in the next turn of the window (`answer_copy.rs`), so what is picked is read after one.
            cx.update_window(handle, |_, window, cx| {
                window.render_frame(cx);
                view.read(cx).picked.as_ref().map(|picked| picked.text.clone()).unwrap_or_default()
            })
            .unwrap()
        } else {
            String::new()
        };
        let asleep = cx.read(|cx| view.read(cx).reveal.is_asleep());
        lines.push(format!("[{boxed}] {shown}/{came} found {found} copied {copied:?} picked {picked:?} timer {asleep}"));
    }
    assert!(cx.read(|cx| !view.read(cx).reveal.is_asleep()), "all is in view, so the pace has no timer out, with the fade as without it");
    assert!(lines.iter().any(|line| line.contains("found 1")), "Find counts the word at the end of the burst: {lines:#?}");
    assert!(lines.iter().any(|line| line.contains("picked \"") && !line.contains("picked \"\"")), "a drag over the words picks some of them: {lines:#?}");
    (lines, given)
}

#[gpui_kit::test]
fn the_fade_changes_nothing_that_is_laid_out_in_view_found_copied_picked_or_asked_of_the_pace(cx: &mut TestAppContext) {
    for width in [860.0, 410.0] {
        let (with, was_given) = trace(cx, width);
        assert!(was_given, "at {width} pt: the fade was given to the answer while it was written");
        let (without, none_given) = {
            let _off = fade::off_in_test();
            trace(cx, width)
        };
        assert!(!none_given, "at {width} pt: the control run has none");
        assert_eq!(with.len(), without.len());
        for (frame, (a, b)) in with.iter().zip(&without).enumerate() {
            assert_eq!(a, b, "at {width} pt, frame {frame}: with the fade, then without it");
        }
    }
}
