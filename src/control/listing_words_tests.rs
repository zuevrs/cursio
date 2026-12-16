//! A command that lists is given no word. `ps 3` listed every pane as if 3 had been a filter, and `tab ls work` every tab: such a word is refused before the server is asked anything.

use super::*;

fn words(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| item.to_string()).collect()
}

#[test]
fn a_word_after_ps_or_tab_ls_is_refused_before_the_server_is_asked() {
    assert_eq!(ps(&words(&["3"])), Err("usage: cursio ps [--json]".to_string()));
    assert_eq!(ps(&words(&["--json", "3"])), Err("usage: cursio ps [--json]".to_string()));
    assert_eq!(tab_ls(&words(&["work"])), Err("usage: cursio tab ls [--json]".to_string()));
}
