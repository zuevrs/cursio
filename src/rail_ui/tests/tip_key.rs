//! The key of a tile on its bubble: one small cap at the end of the first line, drawn for a bubble that was given a key and for no other. The window is counted
//! for it (`rail::tip_size_with_chip`), so the cap does not push the words out of their line.

use super::*;
use gpui_kit::test::TestWindowExt as _;

#[gpui_kit::test]
fn a_bubble_given_the_key_of_its_tile_draws_one_cap_level_with_its_first_line_and_one_without_a_key_draws_none(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    let line = |words: &str, tone| rail::TipLine { words: words.to_string(), tone };
    let lines = vec![line("Fix the build", rail::TipTone::Plain), line("api", rail::TipTone::Quiet)];
    let keyed = rail::Tip { key: (None, 1), lines: lines.clone(), chip: Some("\u{2303}\u{2325}2".to_string()) };
    let bare = rail::Tip { key: (None, 1), lines, chip: None };
    let state = cx.new(|_| RailState {
        theme: Theme::new(crate::theme::Appearance::Dark),
        mono: "Menlo".into(),
        agents: Vec::new(),
        card: None,
        side: Side::Right,
        tucked: false,
        peek: None,
    });
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |_, cx| cx.new(|_| TipView::new(state.clone(), keyed.clone()))).expect("a window")
    });
    let (w, h) = rail::tip_size_with_chip(&keyed.lines, keyed.chip.as_deref());
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(w as f32), px(h as f32)));
        window.bounds_changed(cx);
        crate::probe::forget_named("rail-");
        window.render_frame(cx);
        let seen = drawn(window, cx, &["rail-tip-1", "rail-tip-key"]);
        let (first, cap) = (seen.of("rail-tip-1"), seen.of("rail-tip-key"));
        let (level_of_line, level_of_cap) = (first[1] + first[3] / 2.0, cap[1] + cap[3] / 2.0);
        assert!((level_of_line - level_of_cap).abs() < 1.5, "the cap is level with the first line: {cap:?} in {first:?}");
        assert!(cap[0] > first[0] && cap[0] + cap[2] <= first[0] + first[2] + 0.5, "the cap stands inside the line, at its end: {cap:?} in {first:?}");
    })
    .unwrap();
    // The pointer goes on to a tile that has no key that works: the same bubble window says its lines and draws no cap.
    view.update(cx, |view, cx| view.say(bare, cx));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let seen = drawn(window, cx, &["rail-tip-1"]);
        assert!(seen.has("rail-tip-1") && !seen.has("rail-tip-key"), "no key, no cap: {:?}", seen.0.keys().collect::<Vec<_>>());
    })
    .unwrap();
    crate::probe::forget_named("rail-");
}
