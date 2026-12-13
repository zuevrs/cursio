//! The card that finds words in the page stands over the page's place and takes none of it, and its two steps have somewhere to go only while there is something to go to.
use super::scene_tests::with_pages_seen;
use super::*;
use crate::workspace::float_window_tests::settle;
use crate::workspace::popover_kit as kit;
use gpui_kit::TestAppContext;

#[test]
fn previous_and_next_have_somewhere_to_go_only_with_words_typed_that_the_page_has() {
    assert!(!find_steps(false, None), "nothing is typed: there is nothing to go to");
    assert!(!find_steps(false, Some(true)), "and the answer of an earlier search is not an answer for no words");
    assert!(find_steps(true, None), "a search that has not been answered yet is not a search that found nothing");
    assert!(find_steps(true, Some(true)));
    assert!(!find_steps(true, Some(false)), "words that the page does not have are nowhere to go to");
}

#[gpui_kit::test]
fn the_find_card_stands_in_the_pages_place_and_the_page_stays_where_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, ws, _) = with_pages_seen(cx, &[]);
    settle(cx, handle);
    let place = |cx: &mut TestAppContext| cx.update(|cx| ws.read(cx).browser.area.get());
    let before = place(cx);
    assert!(before.2 > 100.0, "the page has a place before anything is asked: {before:?}");
    assert!(kit::spots(cx, handle, "native-find").is_empty(), "the card is not drawn until it is asked for");
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.native_open_find(window, cx))).expect("the window is open");
    settle(cx, handle);
    let drawn = kit::spots(cx, handle, "native-find");
    for name in ["native-find", "native-find-prev", "native-find-next", "native-find-close"] {
        assert!(drawn.contains_key(name), "{name} is on the card: {:?}", drawn.keys().collect::<Vec<_>>());
    }
    assert_eq!(place(cx), before, "the page is not pushed down or narrowed by the card that opens over it");
    let (left, top, wide, high) = before;
    for (name, [x, y, w, h]) in &drawn {
        assert!(*x >= left && *y >= top && x + w <= left + wide && y + h <= top + high, "{name} is inside the page's place {before:?}: {x} {y} {w} {h}");
    }
    kit::click(cx, handle, "native-find", "native-find-close");
    settle(cx, handle);
    assert!(kit::spots(cx, handle, "native-find").is_empty(), "Close takes the card away");
    assert_eq!(place(cx), before);
}
