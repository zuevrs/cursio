//! The keys and the pointer of the effort slider that stands INSIDE the model's first menu (`build43_effort_in_menu`): the arrows walk the rows and
//! then the block of the levels as ONE place and come round at the ends; with the block held Left and Right move the handle (the keys of the block
//! itself are pinned in `effort_card`); the pointer on the block shuts the list that is open beside a row. What a key did is read from what the
//! window says to the agent (`said_so`) and from which row is lit (`chat-model-row-NAME-lit`), and no agent runs.

use super::effort_card::{FIVE, settings_with, without_motion};
use super::effort_card_frames::key;
use super::effort_menu_block::menu_over;
use super::*;

/// An option of the agent that is neither its model, its mode nor its levels, as a stand-in says it: a row of the menu below its second hairline. (It was the mode that stood
/// there until the owner's A933d: the access is the chip of the foot line where there is room for it, and the menu has no row that says it again.)
pub(super) fn approval() -> chat::Setting {
    let choices = [("default", "Default"), ("never", "Never")].iter().map(|(value, name)| chat::Choose { value: (*value).into(), name: (*name).into(), note: String::new(), group: String::new() }).collect();
    chat::Setting { id: "approval".into(), name: "Approval".into(), category: String::new(), current: "default".into(), choices, note: String::new() }
}

fn set(id: &str, value: &str) -> chat::Input {
    chat::Input::Set { id: id.into(), value: value.into() }
}

/// What the window draws now, after the frame that follows what was done.
fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap()
}

/// The rows of the menu that are lit, as the names a script knows them by.
fn lit_rows(boxes: &Boxes) -> Vec<String> {
    names_with(boxes, "chat-model-row-").into_iter().filter(|name| name.ends_with("-lit")).collect()
}

#[gpui_kit::test]
fn the_arrows_walk_the_rows_and_then_the_block_as_one_place_and_come_round_at_the_ends(cx: &mut TestAppContext) {
    let mut items = settings_with(&FIVE, "medium");
    items.push(approval());
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    without_motion(cx, |cx| {
        let boxes = menu_over(cx, handle, &terminal, &view, &items);
        assert!(boxes.contains_key("chat-model-row-model") && boxes.contains_key("chat-model-row-approval") && boxes.contains_key("chat-effort-card"), "the places: {:?}", names_with(&boxes, "chat-"));
        assert!(lit_rows(&boxes).is_empty(), "nothing is lit when the menu opens: {:?}", lit_rows(&boxes));
        cx.update_window(handle, |_, _, _| forget_told()).unwrap();

        key(cx, handle, "down");
        assert_eq!(lit_rows(&drawn(cx, handle)), ["chat-model-row-model-lit"], "Down: the first row");
        key(cx, handle, "down");
        assert_eq!(lit_rows(&drawn(cx, handle)), ["chat-model-row-approval-lit"], "Down: the next row, the one below the second hairline");
        key(cx, handle, "down");
        assert!(lit_rows(&drawn(cx, handle)).is_empty(), "Down: the block, which is no row, so none is lit");
        // The keys are the block's now: Right moves the handle one stop up and asks the agent once; it opens no list.
        key(cx, handle, "right");
        let boxes = drawn(cx, handle);
        assert_eq!(said_so(), [set("effort", "high")], "Right on the block is a stop up, asked of the agent");
        assert!(!boxes.contains_key("chat-model-side"), "and no list opens: {:?}", names_with(&boxes, "chat-model-"));
        // Down from the block comes round to the first row.
        key(cx, handle, "down");
        assert_eq!(lit_rows(&drawn(cx, handle)), ["chat-model-row-model-lit"], "Down from the block: round to the first row");
        // Up from the first row comes round to the block, and Left is the block's again.
        key(cx, handle, "up");
        assert!(lit_rows(&drawn(cx, handle)).is_empty(), "Up from the first row: the block");
        // The agent has not answered `high` (nothing here says it), so the handle waits there: the first Left takes it back to the level the agent
        // has, which is asked of nobody, and the second is a stop below that.
        key(cx, handle, "left");
        key(cx, handle, "left");
        drawn(cx, handle);
        assert_eq!(said_so(), [set("effort", "high"), set("effort", "low")], "Left on the block is a stop down, asked of the agent once for the level it is not at");
        // Up from the block is the last row.
        key(cx, handle, "up");
        assert_eq!(lit_rows(&drawn(cx, handle)), ["chat-model-row-approval-lit"], "Up from the block: the last row");
        cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    });
}

#[gpui_kit::test]
fn the_pointer_on_the_block_shuts_the_list_that_is_open_beside_a_row(cx: &mut TestAppContext) {
    let items = settings_with(&FIVE, "medium");
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    without_motion(cx, |cx| {
        menu_over(cx, handle, &terminal, &view, &items);
        let boxes = cx
            .update_window(handle, |_, window, cx| {
                click_on(window, cx, "chat-model-row-model");
                drawn_again(window, cx)
            })
            .unwrap();
        assert!(boxes.contains_key("chat-model-side") && boxes.contains_key("chat-effort-card"), "the list of models is open beside the menu, and the block is there: {:?}", names_with(&boxes, "chat-"));
        let boxes = cx
            .update_window(handle, |_, window, cx| {
                point_at(window, cx, "chat-effort-card");
                drawn_again(window, cx)
            })
            .unwrap();
        assert!(!boxes.contains_key("chat-model-side") && boxes.contains_key("chat-model-menu"), "the pointer on the block shuts the list and leaves the menu: {:?}", names_with(&boxes, "chat-"));
        let boxes = cx
            .update_window(handle, |_, window, cx| {
                point_at(window, cx, "chat-model-row-model");
                drawn_again(window, cx)
            })
            .unwrap();
        assert!(boxes.contains_key("chat-model-side"), "and the pointer on the row opens it again: {:?}", names_with(&boxes, "chat-"));
        cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    });
}
