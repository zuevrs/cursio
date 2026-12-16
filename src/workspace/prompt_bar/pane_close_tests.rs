//! What a pane that is closed leaves of the words in its prompt bar. The bar writes its words at a pause in the typing, and the pause goes with the bar when its pane does
//! (`Workspace::drop_pane_as`): the cross of a tab, the key that closes a pane or a tab, and a program that ends all let go of it. So the close writes what was typed in the last moments
//! before it lets go, as closing the bar itself (`view::prompt_bar_close_tests`) and closing the window (`shell::draft_close_tests`) do, for the pane that is brought back at once and for the next bar
//! in its folder. A bar with nothing pending writes nothing: what stands on the disk is not written over, a line that was sent does not come back, and the words of a field that was emptied or
//! changed after the last save are not left to come back as they were. The panes are stand-ins (a closed session, nothing is spawned), each in a folder of its own that is there, and the folder of
//! the drafts is the test's own. Time is the test's clock: the pause lasts as long as the clock is told to pass.

use super::*;
use crate::layout::PaneId;
use crate::scrollsave;
use crate::testkit::steps::{wait, with};
use crate::workspace::Workspace;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

// Numbers that no other test gives a pane.
const FIRST: PaneId = 6910;
const SECOND: PaneId = 6911;
/// The pane of the tab that stays, so that closing the others is closing tabs and not the window's last one.
const OTHER: PaneId = 6912;

/// The last moment of the pause in the typing (it is 300 ms, `PromptBar::draft_touch`): the words typed so far are not on the disk yet.
const SHORT_OF_THE_PAUSE: Duration = Duration::from_millis(299);
/// A long while of quiet: every pause in the typing is over, and what it asked of the thread of the drafts is on the disk.
const QUIET: Duration = Duration::from_secs(5);

/// The folder that the pane stands in: it is there, as the folder of a person's pane is, so that a tab is made again in it.
fn folder_of(home: &Path, pane: PaneId) -> PathBuf {
    home.join(format!("folder-{pane}"))
}

/// A window with a tab for each of `tabs` (the panes of each side by side), the first in front, and every pane in a folder of its own under `home`.
fn open(cx: &mut TestAppContext, home: &Path, tabs: &[&[PaneId]]) -> Scene {
    let tabs: Vec<Vec<PaneId>> = tabs.iter().map(|panes| panes.to_vec()).collect();
    let home = home.to_path_buf();
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for panes in &tabs {
            tab_of(&mut ws, panes, &format!("tab {}", panes[0]), window, cx);
        }
        for (id, held) in &ws.panes {
            let folder = folder_of(&home, *id);
            std::fs::create_dir_all(&folder).expect("a folder for the pane");
            held.terminal.update(cx, |terminal, _| terminal.cwd = Some(folder));
        }
        ws.active = 0;
        ws
    })
}

/// What the window does with `ws` in its own turn: the press, then everything it set going.
fn act(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, what: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>)) {
    with(cx, handle, ws, what);
    cx.run_until_parked();
}

/// The panes of each tab, in the order of the strip.
fn tabs_of(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Vec<Vec<PaneId>> {
    ws.read_with(cx, |ws, _| ws.tabs.iter().map(|tab| tab.root.leaves()).collect())
}

/// The bar of the pane, opened as the command opens it.
fn bar_of(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, pane: PaneId) -> Entity<PromptBar> {
    with(cx, handle, ws, |ws, window, cx| {
        let view = ws.panes[&pane].view.clone();
        view.update(cx, |view, cx| view.toggle_prompt_bar(window, cx));
    });
    cx.update(|cx| ws.read(cx).panes[&pane].view.read(cx).prompt_bar.clone().expect("the bar is open"))
}

/// The words are typed as a keystroke leaves them: the pause in the typing is running, and nothing is written until it is over.
fn type_into(cx: &mut TestAppContext, handle: AnyWindowHandle, bar: &Entity<PromptBar>, words: &str) {
    cx.update_window(handle, |_, window, cx| bar.update(cx, |bar, cx| bar.typed_apart(words, window, cx))).expect("the window is open");
}

/// The line of the bar is sent, as Return sends it.
fn send(cx: &mut TestAppContext, handle: AnyWindowHandle, bar: &Entity<PromptBar>) {
    cx.update_window(handle, |_, window, cx| bar.update(cx, |bar, cx| bar.submit(window, cx))).expect("the window is open");
}

fn field(cx: &mut TestAppContext, bar: &Entity<PromptBar>) -> String {
    cx.update(|cx| bar.read(cx).editor.read(cx).value().to_string())
}

fn under(drafts: &Path, key: &str) -> Option<String> {
    scrollsave::read_draft_in(drafts, &[key.to_string()])
}

/// The words kept under the number of the pane.
fn by_pane(drafts: &Path, pane: PaneId) -> Option<String> {
    under(drafts, &format!("prompt-pane:{pane}"))
}

/// The words kept for the folder of the pane, which the next bar in it is given.
fn by_folder(drafts: &Path, pane: PaneId) -> Option<String> {
    under(drafts, &format!("prompt-cwd:{}", folder_of(drafts, pane).display()))
}

#[gpui_kit::test]
fn closing_a_tab_writes_the_unwritten_words_of_each_of_its_bars_and_leaves_the_other_tab_alone(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("prompt-close-tab");
    let home = drafts.path();
    let (_guard, handle, ws) = open(cx, home, &[&[FIRST, SECOND], &[OTHER]]);
    let (first, second, other) = (bar_of(cx, handle, &ws, FIRST), bar_of(cx, handle, &ws, SECOND), bar_of(cx, handle, &ws, OTHER));
    type_into(cx, handle, &first, "git rebase --interactiv");
    type_into(cx, handle, &second, "cargo test --releas");
    type_into(cx, handle, &other, "npm run dev");
    wait(cx, SHORT_OF_THE_PAUSE);
    assert_eq!(by_pane(home, FIRST), None, "the pause is not over: nothing is written while it runs");
    act(cx, handle, &ws, |ws, window, cx| ws.request_close_tab(0, window, cx));
    assert_eq!(tabs_of(cx, &ws), vec![vec![OTHER]], "the tab is closed");
    assert_eq!(by_pane(home, FIRST).as_deref(), Some("git rebase --interactiv"), "the words did not go with the bar");
    assert_eq!(by_pane(home, SECOND).as_deref(), Some("cargo test --releas"), "and neither did those of the pane beside it");
    assert_eq!(by_folder(home, FIRST).as_deref(), Some("git rebase --interactiv"), "they are kept for the folder as well");
    assert_eq!(by_folder(home, SECOND).as_deref(), Some("cargo test --releas"));
    // The tab that stays has its bar as it was, and its pause is still running.
    assert_eq!(field(cx, &other), "npm run dev");
    assert_eq!(by_pane(home, OTHER), None, "the close wrote nothing of the words of a bar that stays");
    // The pauses of the bars that are gone ask nothing after them, and the pause of the bar that stays writes its words as it always did.
    wait(cx, QUIET);
    assert_eq!(by_pane(home, OTHER).as_deref(), Some("npm run dev"));
    assert_eq!(by_pane(home, FIRST).as_deref(), Some("git rebase --interactiv"));
    assert_eq!(by_pane(home, SECOND).as_deref(), Some("cargo test --releas"));
}

#[gpui_kit::test]
fn closing_one_pane_of_a_tab_writes_its_unwritten_words_and_leaves_the_bar_beside_it_to_its_own_pause(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("prompt-close-pane");
    let home = drafts.path();
    let (_guard, handle, ws) = open(cx, home, &[&[FIRST, SECOND], &[OTHER]]);
    let (first, second) = (bar_of(cx, handle, &ws, FIRST), bar_of(cx, handle, &ws, SECOND));
    type_into(cx, handle, &first, "git log --onelin");
    type_into(cx, handle, &second, "docker ps -");
    wait(cx, SHORT_OF_THE_PAUSE);
    act(cx, handle, &ws, |ws, window, cx| ws.request_close_pane(SECOND, false, window, cx));
    assert_eq!(tabs_of(cx, &ws), vec![vec![FIRST], vec![OTHER]], "the pane is closed and the tab goes on with the one beside it");
    assert_eq!(by_pane(home, SECOND).as_deref(), Some("docker ps -"), "the words of the pane that was closed are on the disk");
    assert_eq!(by_folder(home, SECOND).as_deref(), Some("docker ps -"), "and kept for its folder");
    assert_eq!(by_pane(home, FIRST), None, "the bar beside it is open and its pause is running: the close wrote nothing of its words");
    assert_eq!(field(cx, &first), "git log --onelin");
    wait(cx, QUIET);
    assert_eq!(by_pane(home, FIRST).as_deref(), Some("git log --onelin"), "the pause of the bar that stays writes its words as it always did");
    assert_eq!(by_pane(home, SECOND).as_deref(), Some("docker ps -"));
}

#[gpui_kit::test]
fn closing_a_pane_whose_bar_has_nothing_pending_does_not_write_over_what_stands_on_the_disk(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("prompt-close-written");
    let home = drafts.path();
    let (_guard, handle, ws) = open(cx, home, &[&[FIRST], &[OTHER]]);
    let first = bar_of(cx, handle, &ws, FIRST);
    type_into(cx, handle, &first, "make check");
    wait(cx, QUIET);
    assert_eq!(by_pane(home, FIRST).as_deref(), Some("make check"), "the pause wrote the words");
    // What stands on the disk now is not for a bar with no pause waiting to write over.
    scrollsave::write_draft_in(home, &[format!("prompt-pane:{FIRST}")], "words that came after").unwrap();
    act(cx, handle, &ws, |ws, window, cx| ws.request_close_tab(0, window, cx));
    assert_eq!(tabs_of(cx, &ws), vec![vec![OTHER]], "the tab is closed");
    assert_eq!(by_pane(home, FIRST).as_deref(), Some("words that came after"), "a bar with no pause waiting writes nothing as its pane is closed");
}

#[gpui_kit::test]
fn the_words_of_a_line_that_was_sent_do_not_come_back_when_its_pane_is_closed(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("prompt-close-sent");
    let home = drafts.path();
    let (_guard, handle, ws) = open(cx, home, &[&[FIRST, SECOND], &[OTHER]]);
    let (first, second) = (bar_of(cx, handle, &ws, FIRST), bar_of(cx, handle, &ws, SECOND));
    type_into(cx, handle, &first, "echo sent");
    type_into(cx, handle, &second, "echo sent too");
    wait(cx, QUIET);
    assert_eq!(by_pane(home, FIRST).as_deref(), Some("echo sent"), "the pause wrote the words before the line was sent");
    send(cx, handle, &first);
    send(cx, handle, &second);
    assert_eq!(field(cx, &first), "", "the line went and the bar is empty");
    assert_eq!(by_pane(home, FIRST), None, "and its draft with it");
    // The second bar is typed in again after the line, and the tab is closed before that pause is over.
    type_into(cx, handle, &second, "echo next");
    wait(cx, SHORT_OF_THE_PAUSE);
    act(cx, handle, &ws, |ws, window, cx| ws.request_close_tab(0, window, cx));
    assert_eq!(tabs_of(cx, &ws), vec![vec![OTHER]], "the tab is closed");
    assert_eq!(by_pane(home, FIRST), None, "the line that was sent does not come back from the close");
    assert_eq!(by_folder(home, FIRST), None);
    assert_eq!(by_pane(home, SECOND).as_deref(), Some("echo next"), "the words typed after a line was sent are kept");
}

#[gpui_kit::test]
fn words_that_the_field_no_longer_holds_do_not_come_back_when_its_pane_is_closed(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("prompt-close-changed");
    let home = drafts.path();
    let (_guard, handle, ws) = open(cx, home, &[&[FIRST, SECOND], &[OTHER]]);
    let (first, second) = (bar_of(cx, handle, &ws, FIRST), bar_of(cx, handle, &ws, SECOND));
    type_into(cx, handle, &first, "rm -rf build");
    type_into(cx, handle, &second, "git sta");
    wait(cx, QUIET);
    assert_eq!(by_pane(home, FIRST).as_deref(), Some("rm -rf build"), "the pause wrote the words of the first bar");
    assert_eq!(by_pane(home, SECOND).as_deref(), Some("git sta"), "and those of the second");
    // The first field is emptied and the second is changed, and the tab is closed before the next pause is over.
    type_into(cx, handle, &first, "");
    type_into(cx, handle, &second, "git status --short");
    wait(cx, SHORT_OF_THE_PAUSE);
    act(cx, handle, &ws, |ws, window, cx| ws.request_close_tab(0, window, cx));
    assert_eq!(tabs_of(cx, &ws), vec![vec![OTHER]], "the tab is closed");
    assert_eq!(by_pane(home, FIRST), None, "the words that were deleted are not left to come back");
    assert_eq!(by_folder(home, FIRST), None);
    assert_eq!(by_pane(home, SECOND).as_deref(), Some("git status --short"), "the words that the field holds are what the older save is replaced by");
    assert_eq!(by_folder(home, SECOND).as_deref(), Some("git status --short"));
    wait(cx, QUIET);
    assert_eq!(by_pane(home, SECOND).as_deref(), Some("git status --short"), "and nothing older is written after the close");
}

#[gpui_kit::test]
fn a_tab_that_is_closed_and_brought_back_at_once_has_its_words_in_the_bar_that_is_opened_again(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("prompt-close-reopen");
    let home = drafts.path();
    let (_guard, handle, ws) = open(cx, home, &[&[FIRST], &[OTHER]]);
    let first = bar_of(cx, handle, &ws, FIRST);
    type_into(cx, handle, &first, "docker compose up");
    // No time passes between the close and the reopening: the pause of the bar that was closed is not over.
    act(cx, handle, &ws, |ws, window, cx| ws.request_close_tab(0, window, cx));
    assert_eq!(tabs_of(cx, &ws), vec![vec![OTHER]], "the tab is closed");
    act(cx, handle, &ws, |ws, window, cx| ws.reopen_closed_tab(0, window, cx));
    let back = tabs_of(cx, &ws);
    assert_eq!(back.len(), 2, "the tab is back: {back:?}");
    let again = bar_of(cx, handle, &ws, back[0][0]);
    assert_eq!(field(cx, &again), "docker compose up", "the bar of the tab that came back has the words that were typed in the last moments");
    wait(cx, QUIET);
    assert_eq!(field(cx, &again), "docker compose up", "and the pause of the bar that was closed changes nothing after it");
}

#[gpui_kit::test]
fn a_close_that_only_asks_leaves_the_bar_and_its_pause_as_they_were(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("prompt-close-asked");
    let home = drafts.path();
    let (_guard, handle, ws) = open(cx, home, &[&[FIRST], &[OTHER]]);
    let first = bar_of(cx, handle, &ws, FIRST);
    type_into(cx, handle, &first, "kubectl get pod");
    // A pinned tab asks first and closes nothing: the pane is not let go of, so its bar has nothing to write before that.
    with(cx, handle, &ws, |ws, _, _| ws.tabs[0].pinned = true);
    act(cx, handle, &ws, |ws, window, cx| ws.request_close_tab(0, window, cx));
    assert_eq!(tabs_of(cx, &ws), vec![vec![FIRST], vec![OTHER]], "the tab is asked about and stays");
    assert_eq!(by_pane(home, FIRST), None, "a close that is only asked writes nothing: the pause of the bar goes on");
    assert_eq!(field(cx, &first), "kubectl get pod");
    wait(cx, QUIET);
    assert_eq!(by_pane(home, FIRST).as_deref(), Some("kubectl get pod"), "the pause writes the words as it always did");
}
