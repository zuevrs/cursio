//! OpenCode 2 lists the sessions of its helpers beside the person's own, each marked `_meta["opencode/child-session"]` (2.4.4: one page held the two sessions that were made and three of
//! helpers). A helper's session is not one to go back to: the person made none of them, and the list of Sessions is the person's.

use super::*;

fn helper_of(parent: &str, id: &str) -> Value {
    json!({"opencode/child-session": {"id": id, "parentID": parent, "depth": 1, "title": "Read first line of notes.txt"}})
}

#[test]
fn the_sessions_of_helpers_are_not_listed_beside_the_persons_own_and_the_cursor_of_the_page_stays() {
    let parent = "ses_dbedc4f6cffeOjRTi609PHvqXK";
    let result = json!({
        "sessions": [
            {"sessionId": parent, "cwd": "/work/app", "title": "notes.txt second line", "updatedAt": "2026-12-04T13:00:09.509Z"},
            {"sessionId": "ses_dbedc0c78ffe9VQk5BlogJN6h4", "cwd": "/work/app", "title": "Read first line of notes.txt", "updatedAt": "2026-12-04T13:00:04.887Z",
             "_meta": helper_of(parent, "ses_dbedc0c78ffe9VQk5BlogJN6h4")},
            {"sessionId": "ses_dbedbf5a1ffeBq8ZxkF2Gg7v1h", "cwd": "/work/app", "title": "An older one of the person's", "_meta": {"other": true}},
        ],
        "nextCursor": "page-2",
    });
    let (listed, next) = page_of(&result, "session/load");
    let ids: Vec<&str> = listed.iter().map(|one| one.session_id.as_str()).collect();
    assert_eq!(ids, [parent, "ses_dbedbf5a1ffeBq8ZxkF2Gg7v1h"], "{listed:?}");
    assert_eq!(next.as_deref(), Some("page-2"), "a page of nothing but helpers is not the last page");
}

#[test]
fn a_mark_that_is_not_a_helpers_leaves_the_session_listed() {
    // Hostile: `_meta` that is a text or a list, a mark that is null, and a mark on another key.
    for meta in [json!("text"), json!([1, 2]), json!({"opencode/child-session": null}), json!({"opencode/child": {"id": "ses_x"}}), json!(null)] {
        let result = json!({"sessions": [{"sessionId": "ses_own", "cwd": "/work/app", "_meta": meta.clone()}]});
        let (listed, _) = page_of(&result, "session/load");
        assert_eq!(listed.len(), 1, "{meta}: {listed:?}");
    }
}
