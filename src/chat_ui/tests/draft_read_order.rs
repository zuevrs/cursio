//! The order that the keys of a Thread's draft are read in (`view_draft::own_first`): the number of its pane first, the session's after, and each kind in the order it was given. Two Threads of one
//! session share the key of the session, and the one that wrote it last has its words there; the number of a pane is its own. The window tests of it are in `window_tests/shared_session_draft.rs`.

use crate::chat_ui::view_draft::own_first;

fn keys(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

#[test]
fn the_number_of_the_pane_is_read_before_the_session() {
    assert_eq!(own_first(&keys(&["chat-session::s1", "chat-pane::7"])), keys(&["chat-pane::7", "chat-session::s1"]));
    assert_eq!(own_first(&keys(&["chat-session:devbox:s1", "chat-pane:devbox:7"])), keys(&["chat-pane:devbox:7", "chat-session:devbox:s1"]));
}

#[test]
fn a_thread_with_one_key_reads_it_and_the_other_keys_stay_in_the_order_they_were_given() {
    assert_eq!(own_first(&keys(&["chat-pane::7"])), keys(&["chat-pane::7"]));
    assert_eq!(own_first(&keys(&["chat-session::s1"])), keys(&["chat-session::s1"]));
    assert_eq!(own_first(&keys(&["chat-session::a", "chat-cwd::x", "chat-pane::7"])), keys(&["chat-pane::7", "chat-session::a", "chat-cwd::x"]));
    assert!(own_first(&[]).is_empty());
}
