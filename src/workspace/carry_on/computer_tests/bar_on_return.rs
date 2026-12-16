//! The words that a person left half written in the prompt bar of a shell of a Computer whose session server is replaced while its window stays open (`Workspace::carry_on_lost`). The pane is
//! made again as another (`remake_lost_pane`) and the pause that was to write the last words goes with the bar of the old one, so the window writes them first, under the keys that are the
//! Computer's (`prompt-pane:<computer>:<number>` and `prompt-cwd:<computer>:<folder>`). The bar of the new pane finds them through the number that the old pane had (`Terminal::revive`), and the
//! panes of this Mac that have the same numbers are neither read nor written. No agent runs: the panes are stand-ins whose session is closed, and time is the test's clock.

use super::*;
use crate::scrollsave;
use crate::testkit::steps::{wait, with};
use crate::workspace::prompt_bar::PromptBar;

/// The last moment of the pause in the typing (it is 300 ms, `PromptBar::draft_touch`): the words typed so far are not on the disk yet.
const SHORT_OF_THE_PAUSE: Duration = Duration::from_millis(299);

/// The panes `ids` hear that their server is gone, as each does when the link comes up with another server (`Incoming::Lost`).
fn gone_with_the_server(cx: &mut TestAppContext, ws: &Entity<Workspace>, ids: &[PaneId]) {
    cx.update(|cx| {
        let terminals: Vec<Entity<Terminal>> = ids.iter().map(|id| ws.read(cx).panes[id].terminal.clone()).collect();
        for terminal in terminals {
            terminal.update(cx, |terminal, _| terminal.lost = true);
        }
    });
}

/// The panes of the first tab, in the order they stand.
fn leaves(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Vec<PaneId> {
    cx.update(|cx| ws.read(cx).tabs[0].root.leaves())
}

/// The window looks at its panes, as it does when the pause after the link came up has passed.
fn replaced(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>) {
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.carry_on_lost(window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// The pane `id` stands in `folder`, a folder of its own that is there, as the folder of a person's pane is.
fn stands_in(cx: &mut TestAppContext, ws: &Entity<Workspace>, id: PaneId, folder: &Path) {
    std::fs::create_dir_all(folder).expect("a folder for the pane");
    cx.update(|cx| {
        let terminal = ws.read(cx).panes[&id].terminal.clone();
        terminal.update(cx, |terminal, _| terminal.cwd = Some(folder.to_path_buf()));
    });
}

/// The bar of the pane `id`, opened as the command opens it.
fn bar_of(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, id: PaneId) -> Entity<PromptBar> {
    with(cx, handle, ws, |ws, window, cx| {
        let view = ws.panes[&id].view.clone();
        view.update(cx, |view, cx| view.toggle_prompt_bar(window, cx));
    });
    cx.update(|cx| ws.read(cx).panes[&id].view.read(cx).prompt_bar.clone().expect("the bar is open"))
}

/// The words are typed as a keystroke leaves them: the pause in the typing is running, and nothing is written until it is over.
fn typed(cx: &mut TestAppContext, handle: AnyWindowHandle, bar: &Entity<PromptBar>, words: &str) {
    cx.update_window(handle, |_, window, cx| bar.update(cx, |bar, cx| bar.typed_apart(words, window, cx))).expect("the window is open");
}

fn under(drafts: &Path, key: &str) -> Option<String> {
    scrollsave::read_draft_in(drafts, &[key.to_string()])
}

/// The key that the words of the bar of the Computer's pane `id` are kept under.
fn on_the_computer(id: PaneId) -> String {
    format!("prompt-pane:build-box:{id}")
}

/// The key that the words kept for a folder of the Computer are under.
fn folder_on_the_computer(folder: &Path) -> String {
    format!("prompt-cwd:build-box:{}", folder.display())
}

#[gpui_kit::test]
fn the_words_half_written_in_the_bars_of_a_computer_whose_server_was_replaced_are_in_the_bars_of_the_panes_that_take_their_places(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("computer-return-bar");
    let home = drafts.path();
    let (_guard, handle, ws) = restored(cx, layout(&[(10, None), (11, None)]), Given::default());
    // The panes of this window are a Computer's: its session says whose server holds them.
    cx.update(|cx| ws.read(cx).session.set_machine_for_test("build-box"));
    let before = leaves(cx, &ws);
    let (folder_first, folder_second) = (home.join("lost-first"), home.join("lost-second"));
    stands_in(cx, &ws, before[0], &folder_first);
    stands_in(cx, &ws, before[1], &folder_second);
    // This Mac has a pane of the number that the first one had, with words of its own.
    scrollsave::write_draft_in(home, &[format!("prompt-pane:{}", before[0])], "words of this Mac").unwrap();
    {
        // Every bar is opened before any is typed in: moving the keyboard from a bar that has words in it would write them, and the pauses are what is tested here.
        let (second, first) = (bar_of(cx, handle, &ws, before[1]), bar_of(cx, handle, &ws, before[0]));
        typed(cx, handle, &first, "git rebase --interactiv");
        typed(cx, handle, &second, "cargo test --releas");
    }
    wait(cx, SHORT_OF_THE_PAUSE);
    assert_eq!(under(home, &on_the_computer(before[0])), None, "the pause is not over: nothing is written while it runs");

    gone_with_the_server(cx, &ws, &before);
    replaced(cx, handle, &ws);
    let after = leaves(cx, &ws);
    assert!(after.iter().all(|id| !before.contains(id)), "each pane is made again: {before:?} became {after:?}");
    assert_eq!(under(home, &on_the_computer(before[0])).as_deref(), Some("git rebase --interactiv"), "the words of the first bar did not go with it");
    assert_eq!(under(home, &on_the_computer(before[1])).as_deref(), Some("cargo test --releas"), "nor those of the second");
    assert_eq!(under(home, &folder_on_the_computer(&folder_first)).as_deref(), Some("git rebase --interactiv"), "they are kept for the folder of each as well");
    assert_eq!(under(home, &folder_on_the_computer(&folder_second)).as_deref(), Some("cargo test --releas"));
    assert_eq!(under(home, &format!("prompt-pane:{}", before[0])).as_deref(), Some("words of this Mac"), "the words of this Mac's pane of the same number are where they were");

    // The bar that the person opens in each pane that took a place finds its words under the number the old pane had: they go over to the number it has now (`PromptBar::draft_restore`)
    // and the old number is let go of, each pane's own and never the other's.
    let _ = (bar_of(cx, handle, &ws, after[0]), bar_of(cx, handle, &ws, after[1]));
    assert_eq!(under(home, &on_the_computer(after[0])).as_deref(), Some("git rebase --interactiv"), "the first pane's words are in the pane that took its place");
    assert_eq!(under(home, &on_the_computer(after[1])).as_deref(), Some("cargo test --releas"), "and the second's in the one that took its own");
    assert_eq!(under(home, &on_the_computer(before[0])), None, "the number of a pane that is gone is nobody's on the Computer");
    assert_eq!(under(home, &on_the_computer(before[1])), None);
    assert_eq!(under(home, &format!("prompt-pane:{}", before[0])).as_deref(), Some("words of this Mac"), "and this Mac's pane of that number is not the one that went");
}

#[gpui_kit::test]
fn a_bar_of_a_computer_whose_pause_is_over_is_made_again_without_writing_over_what_stands_on_the_disk(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("computer-return-bar-written");
    let home = drafts.path();
    let (_guard, handle, ws) = restored(cx, layout(&[(10, None), (11, None)]), Given::default());
    cx.update(|cx| ws.read(cx).session.set_machine_for_test("build-box"));
    let before = leaves(cx, &ws);
    stands_in(cx, &ws, before[0], &home.join("lost-written"));
    {
        let bar = bar_of(cx, handle, &ws, before[0]);
        typed(cx, handle, &bar, "make check");
    }
    wait(cx, Duration::from_secs(5));
    assert_eq!(under(home, &on_the_computer(before[0])).as_deref(), Some("make check"), "the pause wrote the words");
    // What stands on the disk now is not for a bar with no pause waiting to write over.
    scrollsave::write_draft_in(home, &[on_the_computer(before[0])], "words that came after").unwrap();

    gone_with_the_server(cx, &ws, &before);
    replaced(cx, handle, &ws);
    assert_eq!(under(home, &on_the_computer(before[0])).as_deref(), Some("words that came after"), "a bar with no pause waiting writes nothing as its pane is made again");
}
