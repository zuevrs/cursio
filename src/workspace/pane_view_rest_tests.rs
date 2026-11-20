//! The head of a pane at rest (`fix401`): it is drawn while the pointer is on its band and not while the pointer is somewhere else, the buttons and the
//! tile with the name alike, except what asks the person for something (a pane that waits, failed, sleeps, lost its computer, has a problem in its notices),
//! which stays with its name (a limit keeps only its chip, his A1028). A head that a menu or a card of it holds open is drawn whole. What is not drawn keeps its room and its name for a script, so
//! nothing moves when the pointer comes. `AtRest::of` is the table of what asks; the window is GPUI's test platform, and GPUI's own account of whether a
//! part is drawn (`test_support`) is what the window test reads, for the pointer's place is the only thing that decides it.
use super::{Asks, AtRest, Stand};
use crate::config::InterfaceStyle;
use crate::mark::Status;
use crate::notices::Notice;
use crate::wire::{AgentState, PaneStatus};
use crate::workspace::chrome_window_tests::scene;
use crate::workspace::glass_edges_window_tests::{open_scene, LOOKS, SCENES};
use crate::workspace::popover_kit::spots;
use crate::workspace::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, ElementId, InputEvent as _, TestAppContext};
use std::sync::Arc;

/// The buttons of a head that a plain pane has and that the head of a pane in a tab of three shows with the head.
const BUTTONS: [&str; 3] = ["pane-move", "pane-close", "pane-split-right"];

#[test]
fn a_head_that_nothing_asks_anything_of_draws_nothing_at_rest_and_one_that_is_held_open_draws_every_part() {
    let rest = AtRest::of(Asks::default());
    assert_eq!(rest, AtRest { who: false, state: false, asleep: false, words: false, rest: false });
    let held = AtRest::of(Asks { open: true, ..Default::default() });
    assert_eq!(held, AtRest { who: true, state: true, asleep: true, words: true, rest: true });
}

#[test]
fn what_asks_the_person_stays_drawn_at_rest_with_the_name_and_what_does_not_is_left_to_the_pointer() {
    // Mended to the new fact (his A1028, the form answer `chip_only`): a limit is not in this list any more, only its chip stays at rest (the test below).
    let asking = [
        ("a dot that waits", Asks { dot: Some(Status::Needs), ..Default::default() }),
        ("a dot that failed", Asks { dot: Some(Status::Failed), ..Default::default() }),
        ("the chip of a pane that waits", Asks { chip: Some(Stand::Needs), ..Default::default() }),
        ("the chip of a pane that failed", Asks { chip: Some(Stand::Failed), ..Default::default() }),
        ("a computer that does not answer", Asks { chip: Some(Stand::Link), ..Default::default() }),
        ("a Thread that sleeps", Asks { asleep: true, ..Default::default() }),
        ("a problem in the notices", Asks { notices: 1, ..Default::default() }),
        ("a pane that ended or lost its server", Asks { ended: true, ..Default::default() }),
        ("the pane's other form on its way", Asks { switching: true, ..Default::default() }),
    ];
    for (what, asks) in asking {
        let rest = AtRest::of(asks);
        assert!(rest.who, "{what}: its tile and its name stay");
        assert!(!rest.rest, "{what}: but what does not ask does not stay with them");
    }
    let quiet = [
        ("a pane at work", Asks { dot: Some(Status::Working), ..Default::default() }),
        ("an answer nobody has looked at yet", Asks { dot: Some(Status::Unseen), ..Default::default() }),
        ("a chat that the person stopped", Asks { chip: Some(Stand::Stopped), ..Default::default() }),
    ];
    for (what, asks) in quiet {
        assert_eq!(AtRest::of(asks), AtRest::of(Asks::default()), "{what} asks nothing, so its head is the one that nothing asks anything of");
    }
    // Each says it in the part that is its own: the chip of state with the chip, the chip of a sleeping Thread with that, the line with what became of the pane.
    assert!(AtRest::of(Asks { chip: Some(Stand::Needs), ..Default::default() }).state);
    assert!(!AtRest::of(Asks { dot: Some(Status::Needs), ..Default::default() }).state, "a dot has no chip to draw");
    assert!(AtRest::of(Asks { asleep: true, ..Default::default() }).asleep);
    assert!(AtRest::of(Asks { ended: true, ..Default::default() }).words);
    assert!(AtRest::of(Asks { switching: true, ..Default::default() }).words);
    assert!(!AtRest::of(Asks { chip: Some(Stand::Failed), ..Default::default() }).words, "the quiet line says where the pane is, which only the pointer asks for");
}

/// A pane that hit a limit keeps only its chip at rest (his A1028, the form answer `chip_only`: in his window the head of a Droid pane at a limit stayed drawn with its tile, its name and the word
/// `Limit`, where the head of a Claude pane was clear). Nothing is broken at a limit, so the tile and the name are the pointer's, as a pane at work has them; the chip is the one part that says it.
#[test]
fn at_a_limit_only_the_chip_stays_drawn_at_rest_and_the_tile_and_the_name_are_the_pointers() {
    let chip = AtRest::of(Asks { chip: Some(Stand::Limit), ..Default::default() });
    assert!(chip.state, "the word that says the limit stays");
    assert!(!chip.who && !chip.asleep && !chip.words && !chip.rest, "and nothing else of the head does: {chip:?}");
    let dot = AtRest::of(Asks { dot: Some(Status::Limit), ..Default::default() });
    assert_eq!(dot, AtRest::of(Asks::default()), "a dot has no chip to draw, and the tile that carries it is the pointer's");
    // What else asks keeps its own parts: a limit with a problem in the notices still has the tile and the name.
    let both = AtRest::of(Asks { chip: Some(Stand::Limit), notices: 1, ..Default::default() });
    assert!(both.state && both.who, "a limit with a problem in the notices keeps the tile as well: {both:?}");
}

/// A pane whose agent has stopped to ask the person something.
fn waits() -> PaneStatus {
    PaneStatus {
        state: AgentState::Waiting,
        message: Some("May I run the tests?".to_string()),
        serial: 1,
        task: Some("Fix the build".to_string()),
        activity: None,
        agent: Some("claude".to_string()),
        subagents: Vec::new(),
        session: None,
        doing: None,
    }
}

/// The pointer is at this point of the window, as a hand puts it, and the frames after it are drawn (what a head draws is decided by where the pointer is).
fn point_at(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let _ = window.dispatch_event(
            gpui_kit::MouseMoveEvent { position: gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y)), pressed_button: None, modifiers: Default::default() }.to_platform_input(),
            cx,
        );
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// A point of the body of the pane, well under its head.
fn in_the_body_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> (f32, f32) {
    let rect = cx.update(|cx| workspace.read(cx).layout.rect_of(pane)).expect("the pane is drawn");
    (rect.x + rect.w / 2.0, rect.y + rect.h - 60.0)
}

/// A point of the head's own band, between its ends.
fn on_the_head_of(cx: &mut TestAppContext, handle: AnyWindowHandle, pane: PaneId) -> (f32, f32) {
    let head = spots(cx, handle, "pane-head-")[&format!("pane-head-{pane}")];
    (head[0] + head[2] / 2.0, head[1] + head[3] / 2.0)
}

/// Whether GPUI draws a part of the head that is a part of its own (the tile, the name, the chip): not clear, not hidden, and with a box.
fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, id: (&'static str, PaneId)) -> bool {
    cx.update_window(handle, |_, window, _| window.try_find(id).map(|part| part.visible()))
        .expect("the window is open")
        .unwrap_or_else(|| panic!("{id:?} is not in the window"))
}

/// What GPUI says of the picture of a button that comes with the head: `Some(drawn)`, or none where the button has no group to wait for.
fn picture(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &'static str, pane: PaneId) -> Option<bool> {
    let id = ElementId::NamedChild(Arc::new(ElementId::from((name, pane))), "picture".into());
    cx.update_window(handle, |_, window, _| window.try_find(id).map(|part| part.visible())).expect("the window is open")
}

/// The tile, the name and the buttons of the head of `pane`, drawn or not, in this order: `(tile, name, [(button, picture)])`.
fn head(cx: &mut TestAppContext, handle: AnyWindowHandle, pane: PaneId) -> (bool, bool, Vec<(&'static str, Option<bool>)>) {
    let buttons = BUTTONS.iter().copied().map(|name| (name, picture(cx, handle, name, pane))).collect();
    (drawn(cx, handle, ("pane-head-tile", pane)), drawn(cx, handle, ("pane-drag", pane)), buttons)
}

/// Whether the buttons of a head are all clear at rest: the `...` and Close, which a head has at every width, are there and not drawn, and no button is drawn. (The head of a
/// pane that has a chip is the one that has no room for the split buttons.)
fn clear(buttons: &[(&'static str, Option<bool>)]) -> bool {
    let veiled = |name: &str| buttons.iter().any(|(button, picture)| *button == name && *picture == Some(false));
    veiled("pane-move") && veiled("pane-close") && buttons.iter().all(|(_, picture)| *picture != Some(true))
}

/// What a head shows when none of it is drawn, and when all of it is.
const GONE: (bool, bool, [Option<bool>; 3]) = (false, false, [Some(false); 3]);
const WHOLE: (bool, bool, [Option<bool>; 3]) = (true, true, [Some(true); 3]);

fn shape(head: (bool, bool, Vec<(&'static str, Option<bool>)>)) -> (bool, bool, [Option<bool>; 3]) {
    let pictures: Vec<Option<bool>> = head.2.into_iter().map(|(_, picture)| picture).collect();
    (head.0, head.1, pictures.try_into().expect("three buttons"))
}

#[gpui_kit::test]
fn a_head_is_drawn_while_the_pointer_is_on_it_and_at_rest_only_where_its_pane_asks_the_person(cx: &mut TestAppContext) {
    // Three panes of 500 points side by side: a head has room for every part it has. The middle one has an agent that waits for the person.
    let (_guard, handle, workspace) = scene(cx, 1500.0, &[91, 92, 93], None, None);
    cx.update(|cx| workspace.read(cx).panes[&92].terminal.clone().update(cx, |terminal, _| terminal.status = Some(waits())));

    // The pointer is in the body of the first pane: no head is pointed at. The first and the third are clear, and the second, which asks, is not.
    let away = in_the_body_of(cx, &workspace, 91);
    point_at(cx, handle, away);
    assert_eq!(shape(head(cx, handle, 91)), GONE, "the pointer is in the body of this pane: nothing of its head is drawn");
    assert_eq!(shape(head(cx, handle, 93)), GONE, "and none of the head of a pane the pointer is not in");
    let asking = head(cx, handle, 92);
    assert!(asking.0 && asking.1, "the pane that waits has its tile and its name at rest: {asking:?}");
    assert!(clear(&asking.2), "but not its buttons, which are the pointer's: {asking:?}");
    assert!(drawn(cx, handle, ("pane-state", 92)), "and the chip that says what it waits for");
    let at_rest = spots(cx, handle, "pane-");

    // The pointer comes onto the band of the first head: the whole of it is drawn, and no other head is.
    let on = on_the_head_of(cx, handle, 91);
    point_at(cx, handle, on);
    assert_eq!(shape(head(cx, handle, 91)), WHOLE, "the pointer is on the head: its tile, its name and its buttons are drawn");
    assert_eq!(shape(head(cx, handle, 93)), GONE, "the head beside it is not pointed at");
    assert!(clear(&head(cx, handle, 92).2), "and neither are the buttons of the pane that waits");
    // Nothing moved when it came: the parts that were clear were laid out where they are drawn now.
    let pointed = spots(cx, handle, "pane-");
    for part in ["pane-head-tile-91", "pane-head-name-91", "pane-drag-91", "pane-move-91", "pane-close-91", "pane-split-right-91"] {
        assert_eq!(at_rest.get(part), pointed.get(part), "{part} stands where it stood");
    }

    // It leaves again, to the pane that waits: the first head is clear, and the head of the pane that waits is whole.
    let into_92 = in_the_body_of(cx, &workspace, 92);
    point_at(cx, handle, into_92);
    assert_eq!(shape(head(cx, handle, 91)), GONE, "the pointer left the head and the head is clear again");
    assert!(clear(&head(cx, handle, 92).2), "the body of the pane that waits is not its head");

    // A menu of the third head is open: the pointer is on the menu and not on the head, which is drawn whole all the while, buttons too.
    cx.update_window(handle, |_, window, cx| {
        workspace.update(cx, |ws, cx| ws.open_head_menu(93, gpui_kit::point(gpui_kit::px(1300.0), gpui_kit::px(120.0)), window, cx))
    })
    .expect("the window is open");
    point_at(cx, handle, away);
    let (tile, name, buttons) = head(cx, handle, 93);
    assert!(tile && name, "the head that holds a menu open keeps its tile and its name");
    assert!(buttons.iter().all(|(_, picture)| picture.is_none()), "and its buttons wait for no pointer: {buttons:?}");
    assert_eq!(shape(head(cx, handle, 91)), GONE, "while the head beside it is as it was");
}

#[gpui_kit::test]
fn a_pane_with_a_problem_in_its_notices_keeps_its_head_and_the_dot_of_its_menu_at_rest(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 1500.0, &[91, 92, 93], None, None);
    let away = in_the_body_of(cx, &workspace, 91);
    point_at(cx, handle, away);
    assert_eq!(shape(head(cx, handle, 93)), GONE, "no problem, no pointer: clear");
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.tell_notice(Notice::problem("docs did not start. Continuing without it.").about(93, "calm", "omp"), cx);
        })
    });
    point_at(cx, handle, away);
    let (tile, name, buttons) = head(cx, handle, 93);
    assert!(tile && name, "a pane with a problem in its notices has its tile and its name at rest");
    let more = buttons.iter().find(|(button, _)| *button == "pane-move").expect("the `...` is a button of the head");
    assert_eq!(more.1, None, "its `...` is drawn without a pointer, with the dot that says it");
    assert!(buttons.iter().filter(|(button, _)| *button != "pane-move").all(|(_, picture)| *picture == Some(false)), "and the other buttons are the pointer's: {buttons:?}");
    assert_eq!(shape(head(cx, handle, 92)), GONE, "while a pane with none is clear");
}

/// What GPUI says of the picture of a button of the bar, which has one name and no pane: `Some(drawn)`, or none where the button has no group to wait for.
fn bar_picture(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &'static str) -> Option<bool> {
    let id = ElementId::NamedChild(Arc::new(ElementId::from(name)), "picture".into());
    cx.update_window(handle, |_, window, _| window.try_find(id).map(|part| part.visible())).expect("the window is open")
}

/// His A949f: the bar's Files button lies over the right end of the head of the card at the window's right edge, and it comes and goes with that head as the head's own `...` and `x` do.
/// With the pointer in the body of the pane none of the three is drawn; on the head's band, or on the room beside it that the buttons lie over, all three are; and with the panel of
/// files open the button is drawn wherever the pointer is, for it is the way to put the panel away (his A899e). Where the pointer is the only thing that decides it.
#[gpui_kit::test]
fn the_bars_files_button_comes_with_the_head_it_lies_over_and_stays_while_the_panel_is_open(cx: &mut TestAppContext) {
    let size = (1180.0, 760.0);
    let scene_of = |name: &str| *SCENES.iter().find(|scene| scene.name == name).expect("the scene is in the table");
    for (look, style) in LOOKS {
        if style == InterfaceStyle::Glass && !crate::theme::glass_supported() {
            continue;
        }
        {
            let (_guard, handle, workspace) = open_scene(cx, scene_of("one pane, list at left"), style, false, size);
            assert!(cx.update(|cx| workspace.read(cx).bar_over_the_heads()), "{look}: the bar's buttons lie over the head of the card");
            let three = |cx: &mut TestAppContext| [picture(cx, handle, "pane-move", 1), picture(cx, handle, "pane-close", 1), bar_picture(cx, handle, "files")];

            let away = in_the_body_of(cx, &workspace, 1);
            point_at(cx, handle, away);
            assert_eq!(three(cx), [Some(false); 3], "{look}: the pointer is in the body of the pane: the `...`, the `x` and the Files button are not drawn");

            let on = on_the_head_of(cx, handle, 1);
            point_at(cx, handle, on);
            assert!(three(cx).iter().all(|part| *part != Some(false)), "{look}: the pointer is on the head: all three are drawn: {:?}", three(cx));

            point_at(cx, handle, away);
            assert_eq!(three(cx), [Some(false); 3], "{look}: it leaves, and they go together");

            // The room beside the head, where the Files button is, is the head to the eye: the pointer there keeps the head's own buttons drawn too.
            let files = spots(cx, handle, "files")["files"];
            point_at(cx, handle, (files[0] + files[2] / 2.0, files[1] + files[3] / 2.0));
            assert!(three(cx).iter().all(|part| *part != Some(false)), "{look}: the pointer is on the Files button itself: all three stay: {:?}", three(cx));
            cx.update_window(handle, |_, window, _| window.remove_window()).ok();
        }
        {
            let (_guard, handle, workspace) = open_scene(cx, scene_of("one pane, Files dock at right"), style, false, size);
            let away = in_the_body_of(cx, &workspace, 1);
            point_at(cx, handle, away);
            assert_ne!(bar_picture(cx, handle, "files"), Some(false), "{look}: the panel is open: the Files button is drawn with the pointer off the card");
            cx.update_window(handle, |_, window, _| window.remove_window()).ok();
        }
    }
}
