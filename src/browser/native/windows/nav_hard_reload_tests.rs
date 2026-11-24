//! What a hard reload tells the web view's DevTools protocol, read as the protocol reads it: the method that loads the page again and its one setting that skips the cache. The protocol takes a setting that
//! it does not know as no error and leaves it out, so a word spelt a little wrong would load the page again from the cache and no call would say so.

use super::*;

#[test]
fn a_hard_reload_is_the_reload_of_the_protocol_with_its_cache_ignored() {
    assert_eq!(HARD_RELOAD, "Page.reload");
    let settings: serde_json::Value = serde_json::from_str(HARD_RELOAD_WITH).expect("the settings are one JSON object");
    assert_eq!(settings, serde_json::json!({ "ignoreCache": true }), "{HARD_RELOAD_WITH}");
}
