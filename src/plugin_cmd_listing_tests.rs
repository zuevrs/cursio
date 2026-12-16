//! `plugin outdated` is given no word: one that was typed was dropped and every plugin was looked at, as if it had been a filter.

use super::*;

#[test]
fn a_word_after_outdated_is_refused_before_anything_is_looked_at() {
    assert_eq!(outdated_plugin_cmd(&["notes".to_string()]), Err("usage: cursio plugin outdated [--json]".to_string()));
}
