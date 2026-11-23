//! The engine that the address field of the person's pages searches with (`browser_search`): words typed there that are no address go to the engine that the config names when Enter is
//! pressed, each engine its own, and DuckDuckGo where the config names none. A window of the test platform with the stand-in for the system's web view, which keeps where it was told to go.
//! What each engine's address is, is `browser::stream::engine_tests`; the row that sets it is in `settings_ui`.
use super::scene_tests::{press, type_in_the_field, with_pages_seen};
use crate::config::SearchEngine;
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn words_typed_in_the_field_go_to_the_engine_the_config_names_and_to_duckduckgo_where_it_names_none(cx: &mut TestAppContext) {
    for engine in SearchEngine::ALL {
        // One window at a time: the guard of this one is let go before the next is opened.
        let (_guard, handle, ws, went) = with_pages_seen(cx, &[]);
        cx.update(|cx| ws.update(cx, |ws, _| ws.config.browser_search = engine));
        type_in_the_field(cx, handle, &ws, "how to cook rice");
        press(cx, handle, "enter");
        let want = format!("{}how+to+cook+rice", engine.address());
        assert_eq!(went.to.borrow().as_slice(), [want.as_str()], "{engine:?}: the words go to the engine the config names");
    }
    let (_guard, handle, ws, went) = with_pages_seen(cx, &[]);
    type_in_the_field(cx, handle, &ws, "how to cook rice");
    press(cx, handle, "enter");
    assert_eq!(went.to.borrow().as_slice(), ["https://duckduckgo.com/?q=how+to+cook+rice"], "a config that names none searches where it always did");
}
