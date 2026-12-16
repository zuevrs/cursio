//! The window of omp's sessions when the older rows join a list that is ranked by a search: what was listed stays where it stands, though the new rows rank above it. A test holds the second part of the reading back
//! (`hold_the_rest`) until the words are typed, and lets it go. No agent runs, and no folder of the person's own is read.

use super::staged::{fields, rows_of, titled_home};
use super::*;
use crate::chat_ui::omp_sheets::{hold_the_rest, FIRST_SESSIONS};

#[gpui_kit::test]
fn a_search_keeps_the_rows_it_listed_where_they_stand_when_older_rows_that_match_it_better_join(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    // The newest rows are called "Add a retry flag NN"; the older ones are called "Retry NN", which begin with the word that is searched and so rank above them.
    let home = titled_home("order-search", 60, |at| if at < FIRST_SESSIONS { format!("Add a retry flag {at:02}") } else { format!("Retry {at:02}") });
    let hold = hold_the_rest();
    typed(cx, handle, &view, &home, "/resume");
    report(cx, handle, &view);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_text("retry", window, cx))).unwrap();
    let before = report(cx, handle, &view);
    assert_eq!(fields(&before)[1], "ready, older ones coming", "{before}");
    let listed: Vec<String> = rows_of(&before).iter().map(|row| row.to_string()).collect();
    assert_eq!(listed.len(), FIRST_SESSIONS, "every row of the newest part has the word: {before}");
    hold.send(()).unwrap();
    let after = report(cx, handle, &view);
    assert_eq!(fields(&after)[1], "ready", "{after}");
    let rows: Vec<String> = rows_of(&after).iter().map(|row| row.to_string()).collect();
    assert_eq!(rows.len(), 60, "the older rows that have the word join the list: {after}");
    assert_eq!(rows[..listed.len()], listed[..], "the rows that were listed stand where they stood, though the new ones rank above them: {after}");
    assert!(rows[listed.len()..].iter().all(|row| row.starts_with("Retry ")), "and the older ones stand after them: {after}");
}
