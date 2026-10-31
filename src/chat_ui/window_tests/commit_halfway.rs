//! The pill over the field that offers a commit while a switch of branch stands halfway in the folder (b381, fix153 t2): it stays where it is and is drawn off,
//! a press opens no menu, and it is the pill it was when the window says that the folder is whole. The window's side (what makes it say so) is in
//! `workspace::ship_halfway_window_tests`.

use super::composer_and_bar::frames_of;
use super::edit_and_revert::click_named;
use super::*;
use std::cell::RefCell;
use std::rc::Rc;

const WHY: &str = "The switch stopped halfway: put the files back first";

/// Two files changed in a turn and then a long answer, so that the card of the turn is out of sight and the commit is over the field instead.
fn changes_out_of_sight() -> Vec<Event> {
    let edit = |id: &str, path: &str| {
        [
            Event::ToolBegan { id: id.into(), title: format!("Editing {path}"), kind: "edit".into(), parent: None, agent: None, args: None },
            Event::ToolEnded {
                id: id.into(),
                title: format!("Edited {path}"),
                ok: true,
                details: vec![Detail::File(path.into()), Detail::Removed("old".into()), Detail::Added("new".into())],
                stopped: false,
            },
        ]
    };
    let mut said = vec![Event::User { text: "fix it".into(), queued: false, files: Vec::new() }];
    said.extend(edit("t1", "src/app.rs"));
    said.extend(edit("t2", "web/app.tsx"));
    said.extend([
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
        Event::User { text: "and now tell me about it".into(), queued: false, files: Vec::new() },
        Event::Said { text: "A line of the answer, which goes on a little.\n\n".repeat(40), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
    ]);
    said
}

fn open_at(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        for _ in 0..3 {
            window.render_frame(cx);
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn at_rest_a_press_on_the_pill_over_the_field_opens_the_menu_of_the_commit(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, changes_out_of_sight());
    // A window that is never told about a halfway switch has the pill as it always was.
    open_at(cx, handle);
    assert_eq!(view.read_with(cx, |view, cx| view.halfway_now(cx)), None);
    cx.update_window(handle, |_, window, cx| {
        let boxes = frames_of(window, cx);
        assert!(boxes.contains_key("chat-above-commit"), "the commit is over the field: {:?}", names_with(&boxes, "chat-above"));
        assert!(!boxes.contains_key("chat-above-commit-off"));
        click_named(window, cx, "chat-above-commit");
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let boxes = frames_of(window, cx);
        assert!(boxes.contains_key("chat-above-commit-here"), "a press opens its menu: {:?}", names_with(&boxes, "chat-above"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn while_a_switch_stands_halfway_the_pill_is_off_in_its_place_and_opens_nothing_and_is_the_pill_again_when_it_is_whole(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, changes_out_of_sight());
    let words = Rc::new(RefCell::new(None::<String>));
    let ask = words.clone();
    view.update(cx, |view, _| view.set_halfway_source(Rc::new(move |_| ask.borrow().clone())));
    open_at(cx, handle);
    let rest = cx
        .update_window(handle, |_, window, cx| {
            let boxes = frames_of(window, cx);
            assert!(!boxes.contains_key("chat-above-commit-off"), "nothing stops it at rest");
            *boxes.get("chat-above-commit").expect("the pill is over the field")
        })
        .unwrap();

    *words.borrow_mut() = Some(WHY.to_string());
    assert_eq!(view.read_with(cx, |view, cx| view.halfway_now(cx)).as_deref(), Some(WHY));
    cx.update_window(handle, |_, window, cx| {
        let boxes = frames_of(window, cx);
        let off = *boxes.get("chat-above-commit-off").expect("the pill is drawn off");
        let pill = *boxes.get("chat-above-commit").expect("the pill is where it was");
        for (now, was) in [(pill.0, rest.0), (pill.1, rest.1), (pill.2, rest.2), (pill.3, rest.3)] {
            assert!((now - was).abs() <= 1.0, "it did not move or change its size: {pill:?} was {rest:?}");
        }
        assert!(off.0 >= pill.0 - 1.0 && off.0 + off.2 <= pill.0 + pill.2 + 1.0, "the off pill is the pill: {off:?} {pill:?}");
        click_named(window, cx, "chat-above-commit");
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let boxes = frames_of(window, cx);
        for name in ["chat-above-commit-branch", "chat-above-commit-here", "chat-above-commit-review"] {
            assert!(!boxes.contains_key(name), "a press on the pill that is off opens no menu: {name} in {:?}", names_with(&boxes, "chat-above"));
        }
        assert!(boxes.contains_key("chat-above-commit-off"), "and it stays off, and offered: a commit asked of the agent would have taken it away");
    })
    .unwrap();

    *words.borrow_mut() = None;
    cx.update_window(handle, |_, window, cx| {
        let boxes = frames_of(window, cx);
        assert!(!boxes.contains_key("chat-above-commit-off"), "the folder is whole: the pill is not off any more");
        assert!(boxes.contains_key("chat-above-commit"));
    })
    .unwrap();
}
