//! The room that the window's top row gives back while it is concealed (`workspace/top_room.rs`): the function that says how much a card's head keeps above its first line, the card at the window's top
//! that is released with the row away and keeps its room with the key at `always`, how far in the row is for the head that belongs to it, and the pointer that brings the row from the gutter alone over what
//! takes presses (the rows of the list, a Thread, a program with the mouse). Nothing here pins a size or a colour of the look.

use super::*;
use crate::workspace::top_room::head_room;

#[test]
fn a_head_keeps_no_room_only_while_the_row_is_concealed_not_along_the_foot_and_not_drawn_all_the_time() {
    let head = 36.0;
    // (concealed, along the foot, heads drawn all the time) -> the room that the head keeps.
    for (concealed, along_foot, heads_drawn, room) in [
        (false, false, false, head),
        (false, false, true, head),
        (false, true, false, head),
        (true, false, true, head),
        (true, true, false, head),
        (true, true, true, head),
        (true, false, false, 0.0),
    ] {
        assert_eq!(head_room(head, concealed, along_foot, heads_drawn), room, "concealed {concealed}, along the foot {along_foot}, heads drawn {heads_drawn}");
    }
}

#[gpui_kit::test]
fn the_card_at_the_top_gives_its_room_back_while_the_row_is_away_and_keeps_it_with_the_key_at_always(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 900.0, ChromeWhenListAway::Hover, true, &[100]);
    names(cx, handle);
    let (id, rect) = panes(cx, &workspace).into_iter().next().expect("a pane");
    assert!(rect.y <= GUTTER + 0.5, "the card is at the window's top: {rect:?}");
    let room = read(cx, &workspace, |ws| ws.top_room_of(id));
    assert!(room.released && room.reveal == 0.0, "the row is away, so the card's head keeps no room and is not in: {room:?}");
    set_toolbar(cx, &workspace, ChromeShows::Always);
    names(cx, handle);
    assert_eq!(read(cx, &workspace, |ws| ws.top_room_of(id)), crate::workspace::top_room::TopRoom::KEPT, "with the key at always the head has its room as it always had");
    set_toolbar(cx, &workspace, ChromeShows::Hidden);
    names(cx, handle);
    let room = read(cx, &workspace, |ws| ws.top_room_of(id));
    assert!(room.released, "a row that is hidden gives the room back too: {room:?}");
}

#[gpui_kit::test]
fn the_head_that_belongs_to_the_row_is_in_as_far_as_the_row_is(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 900.0, ChromeWhenListAway::Hover, true, &[100]);
    names(cx, handle);
    let (id, _) = panes(cx, &workspace).into_iter().next().expect("a pane");
    bring(cx, handle);
    assert!(up(cx, &workspace), "the pointer at the top brings the row");
    let room = read(cx, &workspace, |ws| ws.top_room_of(id));
    assert!(room.released && room.reveal > 0.99, "with the row in, the head is in with it: {room:?}");
    leave(cx, handle, OVER_THE_PANES);
    pass(cx, handle, 1300);
    let room = read(cx, &workspace, |ws| ws.top_room_of(id));
    assert!(room.released && room.reveal == 0.0, "and it goes with the row: {room:?}");
}

#[gpui_kit::test]
fn with_the_list_shown_the_row_comes_from_the_gutter_and_not_from_over_the_rows_of_the_list(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 900.0, ChromeWhenListAway::Hover, false, &[100]);
    names(cx, handle);
    assert!(read(cx, &workspace, |ws| ws.list_head_concealed(900.0)), "the list's title row is concealed at rest with the key at hover");
    // Over a row of the list, below the gutter, the row brings nothing: the first rows of the list are the person's to click.
    point_at(cx, handle, (100.0, 20.0));
    assert!(!up(cx, &workspace), "a pointer over the first rows of the list brings nothing");
    // The gutter along the window's top edge brings it, and the row stays while the pointer goes down into it.
    point_at(cx, handle, (100.0, 3.0));
    assert!(up(cx, &workspace), "the gutter brings the row");
    point_at(cx, handle, (100.0, 20.0));
    assert!(up(cx, &workspace), "a row that is up stays while the pointer is in it");
    leave(cx, handle, OVER_THE_PANES);
    pass(cx, handle, 1300);
    assert!(!up(cx, &workspace), "and it goes when the pointer has left it");
}

// Closing the right split used to clip the Files button until the neighbouring Thread finished growing.
#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn files_takes_a_click_on_the_first_frame_after_closing_the_right_split(cx: &mut TestAppContext) {
    use crate::workspace::split_motion_window_tests::{A, B, make_a_thread};

    let (_guard, handle, workspace) = open(cx, 1180.0, ChromeWhenListAway::Hover, false, &[A, B]);
    make_a_thread(cx, &workspace, A);
    point_at(cx, handle, (600.0, 3.0));
    settle(cx);
    assert!(motion(cx, true));
    let close = middle_of(names(cx, handle)[&format!("pane-close-{B}")]);
    point_at(cx, handle, close);
    press_at(cx, handle, MouseButton::Left, close, 1);
    let frame = names(cx, handle);
    assert!(frame.contains_key(&format!("pane-motion-gone-{B}")));
    assert_eq!(read(cx, &workspace, |ws| ws.thread_files_head()), Some(A));
    assert!(!read(cx, &workspace, |ws| ws.files.open));
    press_at(cx, handle, MouseButton::Left, middle_of(frame["files"]), 1);
    assert!(read(cx, &workspace, |ws| ws.files.open), "Files must be reachable before the animation advances");
}

// A second click where Files was before the row appeared must still reach it after the right Thread closes.
#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn files_stays_under_the_pointer_when_the_row_appears(cx: &mut TestAppContext) {
    use crate::workspace::split_motion_window_tests::{A, B, make_a_thread};
    let (_guard, handle, workspace) = open(cx, 1180.0, ChromeWhenListAway::Hover, false, &[A, B]);
    make_a_thread(cx, &workspace, A);
    make_a_thread(cx, &workspace, B);
    // Match the shipped calm bar. The test platform shows every optional
    // button, including Board, which legitimately occupies the trailing slot.
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| {
        ws.config.bar_buttons_hidden = Some(vec!["bar-board".to_string()]);
        ws.set_glass(true, window, cx);
        ws.focus_pane(B, window, cx);
    })).expect("the window is open");
    point_at(cx, handle, (600.0, 360.0));
    pass(cx, handle, 1300);
    let resting = names(cx, handle);
    assert_eq!(read(cx, &workspace, |ws| ws.thread_files_head()), Some(B));
    let at = middle_of(resting["files"]);
    assert!(motion(cx, true));
    point_at(cx, handle, (600.0, 3.0));
    pass(cx, handle, 600);
    let close = middle_of(names(cx, handle)[&format!("pane-close-{B}")]);
    point_at(cx, handle, close);
    press_at(cx, handle, MouseButton::Left, close, 1);
    // Move from Close to the original target before pressing, as the pointer does in the window.
    point_at(cx, handle, at);
    let after = names(cx, handle);
    assert_eq!(read(cx, &workspace, |ws| ws.thread_files_head()), Some(A));
    assert!(!read(cx, &workspace, |ws| ws.files.open));
    press_at(cx, handle, MouseButton::Left, at, 1);
    assert!(read(cx, &workspace, |ws| ws.files.open), "unreachable at {at:?} after closing at {close:?}: {:?}", after["files"]);
}

#[gpui_kit::test]
fn plain_text_under_the_top_band_does_not_keep_the_row_from_coming(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 900.0, ChromeWhenListAway::Hover, true, &[100]);
    names(cx, handle);
    // A pane of a plain shell takes no press that the row would cover and has no mouse of its own: the row comes from anywhere in its band.
    point_at(cx, handle, (400.0, 20.0));
    assert!(up(cx, &workspace), "the row comes over the first lines of a plain terminal");
}
