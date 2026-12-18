//! The card that hangs under the field while the making of a Worktree is held at a step that did not end well (`isolation_halt::isolation_halt_view`). It stands whole inside the pane
//! with its ways or is not drawn, the field and the row over it stay where they are for a Thread that has no card at all, each way asks the window for its own choice and nothing
//! else, and while a step runs again (or a Cancel was asked) the only way left is the one that is not gone. The window of these tests is the Thread alone, so the "pane" is the window.

use super::edit_and_revert::{click_named, Boxes};
use super::isolation_chip::{a_project, drawn, listen, thread_with};
use super::*;

const WIDTHS: [f32; 3] = [320.0, 470.0, 900.0];
const HEIGHTS: [f32; 7] = [150.0, 240.0, 330.0, 420.0, 520.0, 600.0, 700.0];
const CHIPS: [&str; 3] = ["chat-state-starter-explain", "chat-state-starter-review", "chat-state-starter-tests"];
const WAYS: [&str; 4] = ["chat-isolation-cancel", "chat-isolation-terminal", "chat-isolation-continue", "chat-isolation-retry"];

fn halt(failed: bool, retry: bool, busy: bool) -> IsolationHalt {
    IsolationHalt {
        words: "The setup stopped after 12 s (exited with code 1)".into(),
        command: "pnpm install --frozen-lockfile".into(),
        output: ["ERR_PNPM_OUTDATED_LOCKFILE", "Cannot install with frozen-lockfile", "because pnpm-lock.yaml is not up to date", "with package.json", "Failure reason: specifiers differ"]
            .into_iter()
            .map(String::from)
            .collect(),
        note: "The Worktree is in ~/Projects/alpha-worktrees/fix-the-build. Retry runs the line again there, and what it did the first time stays as it is.".into(),
        refused: None,
        busy,
        age: Duration::ZERO,
        retry,
        failed,
        git: false,
    }
}

fn held(halt: IsolationHalt, stopping: bool) -> Isolation {
    Isolation { making: Some(IsolationMaking { words: ISOLATION_MAKING.into(), stopping, age: Duration::ZERO, halt: Some(halt) }), ..a_project(true) }
}

fn walk(cx: &mut TestAppContext, isolation: Isolation) -> Vec<(f32, f32, Boxes)> {
    let (_guard, handle, _terminal, _view, _said) = thread_with(cx, Some(isolation));
    cx.update_window(handle, |_, window, cx| {
        let mut seen = Vec::new();
        for width in WIDTHS {
            for height in HEIGHTS {
                seen.push((width, height, drawn(window, cx, width, height)));
            }
        }
        seen
    })
    .unwrap()
}

/// The card, whole inside the pane, or none of it: its box and every way that is drawn stay inside, and no way is drawn without the card.
fn faults(width: f32, height: f32, boxes: &Boxes) -> Vec<String> {
    let mut found = Vec::new();
    let card = boxes.get("chat-isolation-halt").copied();
    let ways: Vec<&str> = WAYS.iter().copied().filter(|name| boxes.contains_key(*name)).collect();
    if card.is_none() && !ways.is_empty() {
        found.push(format!("{width}x{height}: ways are drawn with no card: {ways:?}"));
    }
    if card.is_some() && !ways.contains(&"chat-isolation-cancel") {
        found.push(format!("{width}x{height}: the card has no Cancel: {ways:?}"));
    }
    for name in std::iter::once("chat-isolation-halt").chain(ways.iter().copied()) {
        let Some(one) = boxes.get(name).copied() else { continue };
        if one.0 < -0.5 || one.0 + one.2 > width + 0.5 {
            found.push(format!("{width}x{height}: {name} leaves the pane at its sides: {one:?}"));
        }
        if one.1 + one.3 > height - 8.0 + 1.5 {
            found.push(format!("{width}x{height}: {name} ends at {} under a foot at {height}: {one:?}", one.1 + one.3));
        }
    }
    found
}

/// The card of a held making either stands whole inside the pane, with the ways that a failed step has (Cancel, Terminal, Continue and Retry), or is not drawn; nothing hangs in
/// the place of one that gave way, and the field, the row and the block are where they are for a Thread that has no card at all. A pane with the room says so at every width.
#[gpui_kit::test]
fn the_card_of_a_held_making_stands_whole_inside_the_pane_with_its_ways_or_is_not_drawn_and_the_field_stays_where_it_is(cx: &mut TestAppContext) {
    let bare = walk(cx, a_project(true));
    let with = walk(cx, held(halt(true, true, false), false));
    let mut found = Vec::new();
    for ((width, height, boxes), (_, _, quiet)) in with.iter().zip(&bare) {
        found.extend(faults(*width, *height, boxes));
        if CHIPS.iter().any(|name| boxes.contains_key(*name)) {
            found.push(format!("{width}x{height}: the starters stand while the making is held"));
        }
        for name in ["chat-field", "chat-state-room", "chat-new-folder"] {
            if boxes.get(name) != quiet.get(name) {
                found.push(format!("{width}x{height}: {name} moved for the card: {:?} against {:?}", boxes.get(name), quiet.get(name)));
            }
        }
        if boxes.contains_key("chat-isolation-halt") {
            for way in WAYS {
                if !boxes.contains_key(way) {
                    found.push(format!("{width}x{height}: the card of a failed step has no {way}"));
                }
            }
            if !boxes.contains_key("chat-isolation-halt-command") {
                found.push(format!("{width}x{height}: the card does not say which line was run"));
            }
        }
        if *height >= 700.0 && !boxes.contains_key("chat-isolation-halt") {
            found.push(format!("{width}x{height} has the room for the card"));
        }
        if *height >= 700.0 && *width >= 470.0 && !boxes.contains_key("chat-isolation-halt-output") {
            found.push(format!("{width}x{height} has the room for the output of the step"));
        }
    }
    assert!(found.is_empty(), "{} faults:\n{}", found.len(), found.join("\n"));
}

/// Each way of the card asks the window for its own choice, once for a press, and nothing asks for a step to run without a press: Retry is Retry, Continue is GoOn, and the rest.
#[gpui_kit::test]
fn each_way_of_the_card_asks_the_window_for_its_own_choice(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, _said) = thread_with(cx, Some(held(halt(true, true, false), false)));
    let (heard, _listening) = listen(&view, cx);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn(window, cx, 900.0, 700.0);
        for way in WAYS {
            assert!(boxes.contains_key(way), "{way} is drawn: {:?}", boxes.keys().filter(|name| name.starts_with("chat-isolation")).collect::<Vec<_>>());
        }
        assert!(heard.borrow().iter().all(|choice| *choice == IsolationChoice::Look), "drawing asks for nothing: {:?}", heard.borrow());
        heard.borrow_mut().clear();
        for way in ["chat-isolation-retry", "chat-isolation-continue", "chat-isolation-terminal", "chat-isolation-cancel"] {
            click_named(window, cx, way);
        }
    })
    .unwrap();
    cx.run_until_parked();
    // The room's own question (`Look`) is told once, when the effects of the first frame are flushed, which can be after the list was cleared.
    heard.borrow_mut().retain(|choice| *choice != IsolationChoice::Look);
    assert_eq!(
        heard.borrow().as_slice(),
        [IsolationChoice::Retry, IsolationChoice::GoOn, IsolationChoice::Terminal, IsolationChoice::Cancel],
        "the four presses, each its own choice"
    );
}

/// While a step runs again the card is one line of what is done with Cancel only, and where a Cancel was asked there is nothing to press; where the step ended well there is no Retry
/// and Continue is the way on; where the window refused a press it says why in the card.
#[gpui_kit::test]
fn the_card_has_only_the_ways_that_make_sense_for_what_it_is_doing(cx: &mut TestAppContext) {
    let ways_of = |cx: &mut TestAppContext, isolation: Isolation| -> Vec<&'static str> {
        let (_guard, handle, _terminal, _view, _said) = thread_with(cx, Some(isolation));
        cx.update_window(handle, |_, window, cx| {
            let boxes = drawn(window, cx, 900.0, 700.0);
            assert!(boxes.contains_key("chat-isolation-halt"), "the card is drawn");
            WAYS.iter().copied().filter(|name| boxes.contains_key(*name)).collect()
        })
        .unwrap()
    };
    let busy = ways_of(cx, held(IsolationHalt { words: "Running pnpm install again".into(), output: Vec::new(), note: String::new(), ..halt(true, true, true) }, false));
    assert_eq!(busy, ["chat-isolation-cancel"], "a step that runs again can be cancelled and nothing more");
    let asked = ways_of(cx, held(halt(true, true, true), true));
    assert!(asked.is_empty(), "a Cancel that was asked leaves nothing to press: {asked:?}");
    let mended = ways_of(cx, held(IsolationHalt { words: "The setup ended well on the second try.".into(), command: String::new(), output: Vec::new(), failed: false, retry: false, ..halt(false, false, false) }, false));
    assert_eq!(mended, ["chat-isolation-cancel", "chat-isolation-terminal", "chat-isolation-continue"], "nothing is left to run again, so Continue is the way on");

    let (_guard, handle, _terminal, _view, _said) =
        thread_with(cx, Some(held(IsolationHalt { refused: Some("The folder of the Worktree is gone, so nothing was run.".into()), ..halt(true, true, false) }, false)));
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn(window, cx, 900.0, 700.0);
        assert!(boxes.contains_key("chat-isolation-halt-refused"), "why the press was refused is said in the card: {:?}", boxes.keys().filter(|name| name.starts_with("chat-isolation")).collect::<Vec<_>>());
    })
    .unwrap();
}

/// Escape asks for the same as Cancel, once per press, for a held making as it does for a making that runs; a held making is a making.
#[gpui_kit::test]
fn escape_cancels_a_held_making(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, _said) = thread_with(cx, Some(held(halt(true, true, false), false)));
    let (heard, _listening) = listen(&view, cx);
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn(window, cx, 900.0, 700.0);
        heard.borrow_mut().clear();
        assert!(view.update(cx, |view, cx| view.isolation_cancel(cx)), "Escape is taken");
    })
    .unwrap();
    cx.run_until_parked();
    heard.borrow_mut().retain(|choice| *choice != IsolationChoice::Look);
    assert_eq!(heard.borrow().as_slice(), [IsolationChoice::Cancel]);
}

/// A making that git stopped has no Worktree to open or to go on in: its card has Cancel and Retry and nothing else, says no line was run, each way asks for its own choice, and the card
/// stands whole inside the pane or is not drawn, as the card of a failed step does.
#[gpui_kit::test]
fn the_card_of_a_making_that_git_stopped_has_cancel_and_retry_only_and_stands_whole_inside_the_pane(cx: &mut TestAppContext) {
    let stopped = || IsolationHalt {
        words: "Making the Worktree stopped after <1s".into(),
        command: String::new(),
        output: ["Cannot make a worktree of the project: the folder for the worktrees", "is not a folder"].into_iter().map(String::from).collect(),
        note: "Retry makes the Worktree again from the same message and files.".into(),
        git: true,
        ..halt(true, true, false)
    };
    let mut found = Vec::new();
    for (width, height, boxes) in walk(cx, held(stopped(), false)) {
        found.extend(faults(width, height, &boxes));
        if boxes.contains_key("chat-isolation-halt") {
            for way in ["chat-isolation-terminal", "chat-isolation-continue"] {
                if boxes.contains_key(way) {
                    found.push(format!("{width}x{height}: a making with no Worktree has {way}"));
                }
            }
            if !boxes.contains_key("chat-isolation-retry") {
                found.push(format!("{width}x{height}: the card has no Retry"));
            }
            if boxes.contains_key("chat-isolation-halt-command") {
                found.push(format!("{width}x{height}: the card says a line was run"));
            }
        }
    }
    assert!(found.is_empty(), "{} faults:\n{}", found.len(), found.join("\n"));

    let (_guard, handle, _terminal, view, _said) = thread_with(cx, Some(held(stopped(), false)));
    let (heard, _listening) = listen(&view, cx);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn(window, cx, 900.0, 700.0);
        let ways: Vec<&str> = WAYS.iter().copied().filter(|name| boxes.contains_key(*name)).collect();
        assert_eq!(ways, ["chat-isolation-cancel", "chat-isolation-retry"], "Cancel and Retry are the ways of a making that has no Worktree");
        assert!(boxes.contains_key("chat-isolation-halt-output"), "what git said stands in the card");
        heard.borrow_mut().clear();
        for way in ["chat-isolation-retry", "chat-isolation-cancel"] {
            click_named(window, cx, way);
        }
    })
    .unwrap();
    cx.run_until_parked();
    heard.borrow_mut().retain(|choice| *choice != IsolationChoice::Look);
    assert_eq!(heard.borrow().as_slice(), [IsolationChoice::Retry, IsolationChoice::Cancel], "each press is its own choice");
}
