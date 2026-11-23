//! A pane that the person picked in the bar and that closed before the send is no longer the target, and the words would go to the default: to an agent that nobody chose, with
//! nothing said (b3115). The bar says it in its own words, `That pane has gone: sending to Codex`, for as long as that is so, and the line goes with the next pick.

use super::*;
use crate::quick_entry::Kind;
use crate::theme::Appearance;
use gpui_kit::TestAppContext;

fn at_rest(pane: u32, name: &str) -> Agent {
    Agent { pane: (None, pane), name: name.to_string(), place: None, kind: Kind::Terminal, look: Look::Idle, secs: 0, ask: None }
}

#[gpui_kit::test]
fn a_picked_pane_that_closed_before_the_send_is_said_to_have_gone_and_the_default_is_named(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let theme = Theme::new(Appearance::Dark);
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::bind_keys(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, move |window, cx| cx.new(|cx| QuickEntryView::new(theme, true, window, cx))).expect("a window")
    });
    let (claude, codex) = (at_rest(1, "Claude"), at_rest(2, "Codex"));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            // Codex was used last, so it is the default; the person picks Claude.
            view.set_agents(vec![claude.clone(), codex.clone()], Vec::new(), vec![(None, 2), (None, 1)], None, window, cx);
            view.pick(Target::of(&claude), window, cx);
            assert_eq!(view.target().label(), "Claude");
            assert_eq!(view.gone_words(), None, "the pane that was picked is there: nothing to say");
            // The pane of Claude closes before the send.
            view.set_agents(vec![codex.clone()], Vec::new(), vec![(None, 2)], None, window, cx);
            assert_eq!(view.target().label(), "Codex", "the words would go to the default");
            let words = view.gone_words().expect("and the bar says so");
            assert!(words.contains("Codex"), "with the name of where they go: {words}");
            assert!(view.report(cx).contains(&format!("gone: {words}\n")), "the report that a script reads has the line: {}", view.report(cx));
            // The default moves (a new Thread is where the words go when no agent is left): the line follows it.
            view.set_agents(Vec::new(), Vec::new(), Vec::new(), Some("api".into()), window, cx);
            let label = view.target().label();
            assert!(view.gone_words().is_some_and(|words| words.contains(&label)), "the line names the new default: {label}");
            // A new pick is a decision again: the line goes.
            view.set_agents(vec![codex.clone()], Vec::new(), vec![(None, 2)], None, window, cx);
            view.pick(Target::of(&codex), window, cx);
            assert_eq!(view.gone_words(), None, "a pick says where the words go, and nothing is gone");
            assert!(view.report(cx).contains("gone: none\n"), "{}", view.report(cx));
        });
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn a_default_that_nobody_picked_says_nothing_when_it_changes(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let theme = Theme::new(Appearance::Dark);
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::bind_keys(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, move |window, cx| cx.new(|cx| QuickEntryView::new(theme, true, window, cx))).expect("a window")
    });
    let (claude, codex) = (at_rest(1, "Claude"), at_rest(2, "Codex"));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.set_agents(vec![claude.clone(), codex.clone()], Vec::new(), vec![(None, 1), (None, 2)], None, window, cx);
            assert_eq!(view.target().label(), "Claude", "the agent used last is the default");
            view.set_agents(vec![codex.clone()], Vec::new(), vec![(None, 2)], None, window, cx);
            assert_eq!(view.target().label(), "Codex");
            assert_eq!(view.gone_words(), None, "the person picked nothing, so nothing that they picked has gone");
        });
    })
    .expect("the window is open");
}
