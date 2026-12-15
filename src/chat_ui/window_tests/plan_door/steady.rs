//! What stands beside a button under a plan keeps its place when the button says that it is done: `Copy plan` is `Copied` for a moment and `Save to file…` is `Saved`, and the buttons after them
//! (`Implement in a new Thread` above all, which the person may press next) do not slide into the room that the shorter word leaves. What is read is where each button was drawn, by its name;
//! no size, colour, word or gap is pinned.

use super::*;

/// Where `name` stood in a frame, as its left and top edge, its width and its height.
fn at(boxes: &Boxes, name: &str) -> (f32, f32, f32, f32) {
    *boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn: {:?}", names_with(boxes, "chat-")))
}

/// The buttons of `names` that are not where they were, as one line each.
fn moved(before: &Boxes, after: &Boxes, names: &[&str]) -> Vec<String> {
    names
        .iter()
        .filter_map(|name| {
            let (was, now) = (at(before, name), at(after, name));
            let gaps = [was.0 - now.0, was.1 - now.1, was.2 - now.2, was.3 - now.3];
            gaps.iter().any(|gap| gap.abs() > 1.5).then(|| format!("{name} was {was:?} and is {now:?}"))
        })
        .collect()
}

#[gpui_kit::test]
fn the_buttons_under_a_plan_keep_their_boxes_while_copy_plan_says_copied(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, asked(Some((APPROVE, true)), true));
    let before = drawn(cx, handle, 860.0);
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-plan-copy-ask-1")).unwrap();
    let after = drawn(cx, handle, 860.0);
    let moved = moved(&before, &after, &["chat-plan-copy-ask-1", "chat-plan-implement-ask-1"]);
    assert!(moved.is_empty(), "no button under a plan moves when the press of `Copy plan` is done:\n{}", moved.join("\n"));
}

#[gpui_kit::test]
fn the_buttons_under_a_plan_keep_their_boxes_while_save_to_file_says_saved(cx: &mut TestAppContext) {
    let base = crate::os_fs::canonical(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir());
    // The folder goes away with the test whether it passes or an assert fails (`Scratch`), and is under the temporary folder as the system spells it.
    let scratch = crate::testkit::scratch::Scratch::new_in(&base, "plan-steady");
    let folder = scratch.create().to_path_buf();
    // The Thread works in a folder of this computer, so that the row has `Save to file…`.
    let mut events = vec![Event::Hello { who: "Claude Code".into(), cwd: folder.to_string_lossy().into_owned(), ready: true, session: Some("s-plan".into()) }];
    events.extend(asked(Some((APPROVE, true)), true));
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, events);
    let before = drawn(cx, handle, 860.0);
    assert!(before.contains_key("chat-plan-save-ask-1"), "the row has Save to file…: {:?}", names_with(&before, "chat-plan-"));
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-plan-save-ask-1")).unwrap();
    drawn(cx, handle, 860.0);
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-plan-save-ok-ask-1")).unwrap();
    cx.run_until_parked();
    let after = drawn(cx, handle, 860.0);
    assert!(!after.contains_key("chat-plan-save-card-ask-1"), "the plan is saved and the card is put away: {:?}", names_with(&after, "chat-plan-save"));
    let moved = moved(&before, &after, &["chat-plan-copy-ask-1", "chat-plan-save-ask-1", "chat-plan-implement-ask-1"]);
    assert!(moved.is_empty(), "no button under a plan moves when `Save to file…` is done:\n{}", moved.join("\n"));
}
