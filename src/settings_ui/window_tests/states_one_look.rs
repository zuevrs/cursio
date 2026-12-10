//! A page that has nothing to list says so as every other list of the window does (`controls::StateBlock`): one sentence, the reason
//! under it in quiet words, and no hand-made column of its own. The rules of the words are `controls/states_look_tests.rs`.

use super::*;

/// The Plugins page with no plugin was a 13.5 pt sentence and a 12 pt paragraph that nothing else in the window looked like; it is the
/// empty state of the Sessions list, the Changes list and the Files tree now: its sentence, and the hint under it.
#[gpui_kit::test]
fn plugins_with_none_say_so_as_every_list_does_and_the_hint_is_under_the_sentence(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Plugins, &Config::default());
    // The server has answered, and there is none: before it does, the page says that the server is older than the window.
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_plugins(Vec::new(), true, cx))).expect("the window is open");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("state-plugins-empty-title"), "the sentence is the one shape's: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(boxes.has("state-plugins-empty-hint"), "and so is the line under it");
    let (title, hint) = (boxes.at("state-plugins-empty-title"), boxes.at("state-plugins-empty-hint"));
    assert!(hint.y >= title.bottom() - 1.0, "the hint is under the sentence, not beside it: {title:?} {hint:?}");
    // The button that makes a plugin is the row `New plugin` under the list: the state has none of its own.
    // (The pin that put it above the state, a place on the page, is deleted: the row stands under the list now, as every list has its add.)
    assert!(boxes.has("plugins-new"), "the row's New plugin is there");
    let new = boxes.at("plugins-new");
    assert!(new.y >= hint.bottom() - 1.0 || new.bottom() <= title.y + 1.0, "and not inside the state: {new:?} {title:?} {hint:?}");
}
