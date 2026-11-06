//! The step `procs` in a window of GPUI's test platform (b949): the sample that a script gives is what the word in the head, the rows of the
//! card and their memory words read, and nothing looks at the machine in its place. Nothing is started; the words themselves are `proc_seed`'s
//! own tests.

use super::proc_card_window_tests::a_pane_with;
use super::proc_rows::RowState;
use super::*;
use crate::project::format_rss;
use gpui_kit::TestAppContext;

const KB: u64 = 1024;
const MB: u64 = KB * 1024;

/// The step: what the pane in front runs is what `words` say.
fn seed(cx: &mut TestAppContext, workspace: &Entity<Workspace>, words: &str) -> Result<usize, String> {
    cx.update(|cx| workspace.update(cx, |workspace, cx| workspace.seed_procs(words, cx)))
}

/// The rows of the card of the pane, each as a person reads it: its name and its memory in the card's own word. `force` is the look that
/// opening the card asks for.
fn card(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, force: bool) -> Vec<(String, String)> {
    cx.update(|cx| workspace.read(cx).settled_rows(pane, force, cx).into_iter().map(|row| (row.name, format_rss(row.memory))).collect())
}

fn said(rows: &[(&str, &str)]) -> Vec<(String, String)> {
    rows.iter().map(|(name, memory)| (name.to_string(), memory.to_string())).collect()
}

#[gpui_kit::test]
fn the_card_and_the_head_read_the_sample_a_script_gives_and_every_look_gives_it_back(cx: &mut TestAppContext) {
    // The pane runs nothing that is given, and a script then says what it runs: an agent, a server and a build.
    let (_guard, _handle, workspace, pane) = a_pane_with(cx, Vec::new());
    assert_eq!(card(cx, &workspace, pane, false), said(&[]), "nothing runs before the step");
    let words = "omp | 48M | /work/web ; npm run dev | 13M | /work/web ; cargo build | 528K | /work/web";
    assert_eq!(seed(cx, &workspace, words), Ok(3));

    let rows = card(cx, &workspace, pane, false);
    assert_eq!(rows, said(&[("omp", "48 MB"), ("npm run dev", "13 MB"), ("cargo build", "528 KB")]), "the card: a row for each, with its memory word");
    // The head counts what is not the pane's own agent, and holds the memory of that.
    let running = cx.update(|cx| workspace.read(cx).pane_running(pane, 800.0, false, cx)).expect("two programs run");
    // The head's word is `processes` (the one word of fix216 and build157); this test was written beside the old word `running`.
    assert_eq!(running.words(), "2 processes");
    assert_eq!(running.memory, 13 * MB + 528 * KB);

    // Another look at it, and the look that opening the card forces, say the same words: nothing is looked at, so nothing moves between draws.
    assert_eq!(card(cx, &workspace, pane, false), rows);
    assert_eq!(card(cx, &workspace, pane, true), rows);
    let forced = cx.update(|cx| workspace.read(cx).pane_running(pane, 800.0, false, cx)).expect("still two");
    assert_eq!((forced.words(), forced.memory), (running.words(), running.memory));
}

#[gpui_kit::test]
fn a_second_step_replaces_the_sample_none_clears_it_and_a_slip_leaves_it_as_it_was(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace, pane) = a_pane_with(cx, Vec::new());
    assert_eq!(seed(cx, &workspace, "node /app/server.js | 40M | /work/web"), Ok(1));
    assert_eq!(card(cx, &workspace, pane, false), said(&[("node server.js", "40 MB")]));

    // Words that are no program say what is wrong, and the pane keeps what it had.
    for slip in ["server | lots", "", "server"] {
        assert!(seed(cx, &workspace, slip).is_err(), "{slip:?}");
        assert_eq!(card(cx, &workspace, pane, false), said(&[("node server.js", "40 MB")]), "{slip:?} left the sample alone");
    }
    // A program is its place in the words (its pid), so the one at the same place is the same process as far as the rows can tell: the sample is
    // replaced and not added to.
    assert_eq!(seed(cx, &workspace, "pytest | 2M"), Ok(1));
    assert_eq!(card(cx, &workspace, pane, false), said(&[("pytest", "2 MB")]), "the sample is replaced, not added to");

    // `none` is a pane that runs nothing, given as a sample too: the head has no word, and the program that was there has ended, which the card
    // says as it does for a real one, Done, for a while.
    assert_eq!(seed(cx, &workspace, "none"), Ok(0));
    let rows = cx.update(|cx| workspace.read(cx).settled_rows(pane, true, cx));
    assert_eq!(rows.iter().map(|row| (row.name.as_str(), row.state)).collect::<Vec<_>>(), [("pytest", RowState::Done)]);
    assert_eq!(cx.update(|cx| workspace.read(cx).pane_running(pane, 800.0, false, cx)), None);
}
