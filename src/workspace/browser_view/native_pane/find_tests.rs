//! What the strip that finds words in a native page keeps of a search: the answer that the page gives (`native_found_said`), in a window of the test platform with a stand-in for the system's web view.
use super::scene_tests::with_pages_seen;
use crate::browser::native::model::TabId;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn the_answer_of_a_search_is_kept_for_the_page_in_front_and_for_no_other(cx: &mut TestAppContext) {
    let (_guard, handle, ws, _) = with_pages_seen(cx, &[]);
    let kept = |cx: &mut TestAppContext| cx.update(|cx| ws.read(cx).browser.native.as_ref().map(|native| (native.current, native.finding.found)));
    let (front, said) = kept(cx).expect("the person's pages are in front");
    assert_eq!(said, None, "nothing is looked for yet, so the strip says nothing");
    let hear = |cx: &mut TestAppContext, tab: TabId, found: bool| handle.update(cx, |_, _, cx| ws.update(cx, |ws, _| ws.native_found_said(tab, found))).expect("the window is open");
    hear(cx, front, false);
    assert_eq!(kept(cx), Some((front, Some(false))), "a search that found nothing is what the strip says (`Not found`)");
    hear(cx, front.wrapping_add(1000), true);
    assert_eq!(kept(cx), Some((front, Some(false))), "the answer of a page that is not in front is none of the strip's");
    hear(cx, front, true);
    assert_eq!(kept(cx), Some((front, Some(true))), "and a search that found something takes the words away");
}
