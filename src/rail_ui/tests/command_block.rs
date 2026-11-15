//! The command of an ask in the card (`build161_landing_rail` items 5 and 6, his A586 and A614: the landing's card says what an agent asks in a
//! sentence and shows the command it wants to run in a box under it, ours cut the command off with the sentence's ellipsis): the card of an agent that
//! waits for leave to run a command has the command as a block of its own, in lines that are cut before they are drawn, as tall as it was counted.

use super::*;
use crate::theme::Appearance;

/// A card of an agent that waits for leave to run `command` and says `message`, as the window finds it: what the agent does is the ask.
fn asking_to_run(message: &str, command: &str) -> Card {
    rail::clear_slot_controls();
    let doing = crate::activity::Doing { now: Some(crate::activity::Now::Approval(format!("run {command}"))), ..Default::default() };
    plain_card(Agent { message: Some(message.into()), ..agent(1, Look::Waiting) }.with_doing(doing, 0))
}

/// What the hooks of Claude Code say of an ask to run `command`: `Wants to run ...`, cut at 48 letters with an ellipsis.
fn said_by_the_hooks(command: &str) -> String {
    crate::hooks::shorten(&format!("Wants to run {command}")).expect("words")
}

/// The card drawn at its counted height, and what it drew of the controls that begin with `rail-`.
fn drawn_card(cx: &mut gpui_kit::TestAppContext, card: &Card, wanted: &[&str]) -> Seen {
    use gpui_kit::test::TestWindowExt as _;
    let state = cx.new(|_| RailState {
        theme: Theme::new(Appearance::Dark),
        mono: "Menlo".into(),
        agents: vec![card.agent.clone()],
        card: Some(card.clone()),
        side: Side::Right,
        tucked: false,
        peek: None,
    });
    let handle = cx.update(|cx| {
        gpui_kit::init(cx);
        let (handle, _view) =
            gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| cx.new(|cx| CardView::new(state.clone(), window, cx)))
                .expect("a window");
        handle
    });
    let height = rail::card_height(card);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(CARD_WIDTH as f32), px(height as f32)));
        window.bounds_changed(cx);
        crate::probe::forget_named("rail-");
        window.render_frame(cx);
        drawn(window, cx, wanted)
    })
    .unwrap()
}

#[gpui_kit::test]
fn the_ask_card_shows_the_command_in_its_own_block(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    let command = "cargo test --locked --release --features offscreen --all-targets -- --test-threads 1";
    let card = asking_to_run(&said_by_the_hooks(command), command);
    let lines = rail::command_lines(command);
    assert_eq!(lines.len(), 2, "{lines:?}");
    let seen = drawn_card(cx, &card, &["rail-card", "rail-card-said", "rail-card-command", "rail-card-blocks"]);
    // The lead is a line of its own and the box is under it, a block's gap away and as wide as the column the blocks stand in.
    let (said, boxed, column) = (seen.of("rail-card-said"), seen.of("rail-card-command"), seen.of("rail-card-blocks"));
    assert!(is(said[3], rail::LINE), "{said:?}: what leads to the command is one line, not the whole sentence cut by an ellipsis");
    assert!(is(boxed[1], f64::from(bottom(said)) + rail::BLOCK), "{boxed:?} under {said:?}");
    assert!(is(boxed[2], f64::from(column[2])) && is(boxed[0], f64::from(column[0])), "{boxed:?} in {column:?}");
    // It is as tall as its lines were counted: a line of the screen's box for each, and the padding of it.
    assert!(is(boxed[3], rail::TAIL_PAD + rail::TAIL_LINE * lines.len() as f64), "{boxed:?} for {} lines", lines.len());
    // It is the command's own box and not the box of a screen: that is for a program that says nothing.
    assert!(!seen.has("rail-card-screen"));
    rail::clear_slot_controls();
}

#[gpui_kit::test]
fn an_ask_that_is_not_a_command_draws_no_command_box(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    rail::clear_slot_controls();
    let doing = crate::activity::Doing { now: Some(crate::activity::Now::Approval("edit main.rs".into())), ..Default::default() };
    let edit = plain_card(Agent { message: Some("Wants to edit main.rs".into()), ..agent(1, Look::Waiting) }.with_doing(doing, 0));
    let seen = drawn_card(cx, &edit, &["rail-card", "rail-card-said"]);
    assert!(seen.has("rail-card-said") && !seen.has("rail-card-command"), "{:?}", seen.0.keys().collect::<Vec<_>>());
    rail::clear_slot_controls();
}

#[gpui_kit::test]
fn a_card_with_a_command_is_as_tall_as_it_was_counted(cx: &mut gpui_kit::TestAppContext) {
    let _turn = one_at_a_time();
    let long = ["abcdefgh"; 30].join(" ");
    for (what, command) in [("one line", "cargo test --locked"), ("four lines", long.as_str())] {
        let card = asking_to_run(&said_by_the_hooks(command), command);
        let (height, lines) = (rail::card_height(&card), rail::command_lines(command));
        let seen = drawn_card(cx, &card, &["rail-card", "rail-card-command", "rail-card-body", "rail-card-blocks"]);
        let (surface, body, column, boxed) =
            (seen.of("rail-card"), seen.of("rail-card-body"), seen.of("rail-card-blocks"), seen.of("rail-card-command"));
        // The card's surface is the window less the margins, as tall as `card_height_with` counted it.
        assert!(is(surface[3], height - 2.0 * PAD), "{what}: {surface:?} for {height}");
        // The body is as tall as the blocks add up to, and the box of the command, the last of them, is not cut off at the bottom of it.
        let counted = rail::body_height(&rail::blocks_of(&card, rail::limits_told(&card.agent)), &card);
        assert!(is(body[3], counted), "{what}: {body:?} for {counted}");
        assert!(bottom(boxed) <= bottom(column) + 1.0 && bottom(column) <= bottom(body) + 1.0, "{what}: {boxed:?} in {column:?} in {body:?}");
        assert!(is(boxed[3], rail::TAIL_PAD + rail::TAIL_LINE * lines.len() as f64), "{what}: {boxed:?} for {} lines", lines.len());
    }
    rail::clear_slot_controls();
}
