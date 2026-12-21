//! What the bar of the Quick Entry says of an agent that stopped at a limit of its plan (b5054): the words that the head of a pane, the vertical tabs and the list of what goes on have (`limit_mark`), and
//! not the word of a run that broke. A failure that is no limit keeps the word it had.

use super::*;
use crate::quick_entry::Kind;
use crate::theme::Appearance;
use crate::workspace::limit_mark;
use gpui_kit::TestAppContext;

const CAPPED: &str = "Rate limit reached. Try again in 2h";
const BROKEN: &str = "Connection refused";

fn failed(pane: u32, name: &str) -> Agent {
    Agent { pane: (None, pane), name: name.to_string(), place: None, kind: Kind::Terminal, look: Look::Error, secs: 5, ask: None }
}

/// The agent as the rail has it, with what it said when its run stopped.
fn face(pane: u32, name: &str, said: &str) -> rail::Agent {
    rail::Agent {
        key: (None, pane),
        name: name.to_string(),
        seat: None,
        place: None,
        look: Look::Error,
        message: Some(said.to_string()),
        task: None,
        activity: None,
        for_secs: 5,
        guessed: false,
        silence: None,
        subagents: Vec::new(),
        mark: crate::mark::Mark::default(),
        outside: None,
        gone: None,
        how: None,
        plan: None,
    }
}

#[gpui_kit::test]
fn an_agent_that_stopped_at_a_limit_says_so_in_the_bar_and_one_that_broke_says_failed(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let theme = Theme::new(Appearance::Dark);
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::bind_keys(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, move |window, cx| cx.new(|cx| QuickEntryView::new(theme, true, window, cx))).expect("a window")
    });
    let (capped, broken) = (failed(1, "Claude"), failed(2, "Codex"));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let faces = vec![face(1, "Claude", CAPPED), face(2, "Codex", BROKEN)];
            view.set_agents(vec![capped.clone(), broken.clone()], faces, vec![(None, 1), (None, 2)], None, window, cx);
            let limit = limit_mark::words(CAPPED, crate::limits::now()).expect("the agent worded a limit of its plan");
            assert_eq!(limit_mark::words(BROKEN, crate::limits::now()), None, "the other failure is no limit");
            assert_eq!(view.state_words(&Target::of(&capped)), Some(limit), "the bar says what the head of the pane says");
            assert_eq!(view.state_words(&Target::of(&broken)), Some(tr!("Failed").to_string()), "a failure that is no limit keeps its word");
        });
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn an_agent_that_the_rail_has_no_face_for_says_failed_as_it_did(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let theme = Theme::new(Appearance::Dark);
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::bind_keys(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, move |window, cx| cx.new(|cx| QuickEntryView::new(theme, true, window, cx))).expect("a window")
    });
    let lone = failed(3, "Claude");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.set_agents(vec![lone.clone()], Vec::new(), vec![(None, 3)], None, window, cx);
            assert_eq!(view.state_words(&Target::of(&lone)), Some(tr!("Failed").to_string()), "nothing is known of what it said, so nothing of a limit is");
        });
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn an_agent_that_the_window_found_at_its_limit_says_the_time_that_was_kept_for_it_and_counts_none_from_the_moment_it_was_found(cx: &mut TestAppContext) {
    const NOW: i64 = 1_800_000_000;
    let _clock = crate::testkit::limits::clock_in_test(NOW);
    let _guard = crate::probe::lock_window();
    let theme = Theme::new(Appearance::Dark);
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::bind_keys(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, move |window, cx| cx.new(|cx| QuickEntryView::new(theme, true, window, cx))).expect("a window")
    });
    let capped = failed(7, "Claude");
    let key = (None, 7);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.set_agents(vec![capped.clone()], vec![face(7, "Claude", CAPPED)], vec![(None, 7)], None, window, cx);
            // Found at its stop when Cursio was started again: the bar says the time that the window kept for the agent's own Thread (half an hour on), and not the two hours that its words say from the start.
            rail::set_limit_found(&key, Some(rail::LimitFound { resets_at: Some(NOW + 1_800) }));
            assert_eq!(view.state_words(&Target::of(&capped)).as_deref(), Some("Limit \u{b7} back in 30m"));
            // Nothing was kept for it, or what was kept is by: a limit was met and no time is promised.
            rail::set_limit_found(&key, Some(rail::LimitFound { resets_at: None }));
            assert_eq!(view.state_words(&Target::of(&capped)).as_deref(), Some("Limit"));
            rail::set_limit_found(&key, Some(rail::LimitFound { resets_at: Some(NOW - 1) }));
            assert_eq!(view.state_words(&Target::of(&capped)).as_deref(), Some("Limit"));
            // A stop that came while the window looked is counted from its stop, as it was.
            rail::set_limit_found(&key, None);
            assert_eq!(view.state_words(&Target::of(&capped)).as_deref(), Some("Limit \u{b7} back in 2h"));
        });
    })
    .expect("the window is open");
}
