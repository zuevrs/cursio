//! The window of omp's sessions when what is being read for it is overtaken: the other scope is asked for, or other words are typed, while a round of previews is on its way. What such a round brings in later is for
//! rows that are not the ones that are looked at, and it hands nothing in. A test holds the preview that is on its way at the gate (`hold_the_previews`), moves the window on, and lets the preview go. No agent
//! runs, and no folder of the person's own is read.

use super::previews::{read_files, rested};
use super::staged::{file_of_session, long_home, rows_of, titled_home};
use super::*;
use crate::chat_ui::omp_sheets::{forget_previews, hold_the_previews, previews_arrived};

#[gpui_kit::test]
fn a_round_of_previews_that_the_other_scope_overtook_hands_nothing_in(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    let home = long_home("stale-scope", 20);
    forget_previews();
    typed(cx, handle, &view, &home, "/resume");
    report(cx, handle, &view);
    let gate = hold_the_previews();
    rested(cx);
    assert!(previews_arrived().is_empty(), "the first preview is read and waits at the gate");
    press(cx, handle, "tab");
    let all = report(cx, handle, &view);
    assert!(all.contains("scope all") && all.contains("| 21 sessions |"), "the other view of the list: {all}");
    let _ = gate.send(());
    let after = report(cx, handle, &view);
    assert!(previews_arrived().is_empty(), "what the round of the list that was let go read reaches nobody");
    assert!(after.contains("| glance none |"), "the first row of the new list is the one that the round began with, and it has no preview yet but its own: {after}");
}

#[gpui_kit::test]
fn a_round_of_previews_that_other_words_overtook_is_ended_and_the_next_is_for_the_rows_that_match(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = omp_thread(cx);
    // Every other session is called "Retry NN": the words that are typed find those and leave the rest.
    let home = titled_home("stale-words", 20, |at| if at % 2 == 0 { format!("Retry {at:02}") } else { format!("Other {at:02}") });
    forget_previews();
    typed(cx, handle, &view, &home, "/resume");
    report(cx, handle, &view);
    let gate = hold_the_previews();
    rested(cx);
    assert!(previews_arrived().is_empty(), "the first preview is read and waits at the gate");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_text("retry", window, cx))).unwrap();
    let found = report(cx, handle, &view);
    assert!(found.contains("| 10 sessions |"), "ten of the twenty have the word: {found}");
    let _ = gate.send(());
    report(cx, handle, &view);
    assert!(previews_arrived().is_empty(), "the round that the words overtook hands nothing in");
    rested(cx);
    let standing: std::collections::HashSet<String> = rows_of(&found).iter().filter_map(|label| label.strip_prefix("Retry ")).map(|at| file_of_session(at.parse().unwrap())).collect();
    let read = read_files();
    assert_eq!(standing.len(), 10, "the rows that stand are the ones called Retry: {found}");
    assert!(!read.is_empty(), "the light rested, and the previews of the rows that stand are read");
    assert!(read.iter().all(|file| standing.contains(file)), "the next round is for the rows that stand under the words: {read:?} of {standing:?}");
}
