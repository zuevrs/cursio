//! What a pane that the window lets go of without closing it leaves of the words in its prompt bar. The bar writes its words at a pause in the typing, and the pause goes with the bar when the
//! view of its pane does, so the window writes what was typed in the last moments first (`Workspace::keep_prompt_words_of`), as the close of a pane does (`pane_close_tests`). A pane is let
//! go of without being closed when another takes its place (an agent switched to its other form, a session resumed or forked in it: `replace_pane`), when its shell is started again by
//! the server (`take_restart`) and when it goes out into a window of its own (`release_pane`); the pane of a Computer whose server was lost is made again in `computer_tests`. The words are
//! on the disk under the keys of the pane that went, for the pane that takes its place and for the next bar of its folder. A bar with nothing pending writes nothing: what stands on the disk
//! is not written over, a line that was sent does not come back, the words of a field that was emptied or changed after the last save are not left to come back as they were, and no pane
//! but the one that went is written for. The panes are stand-ins (a closed session, nothing is spawned), each in a folder of its own that is there, and the folder of the drafts is the
//! test's own. Time is the test's clock: the pause lasts as long as the clock is told to pass. The bar of the pane that goes is not held by the test, as the window holds it: the pane's view
//! has the only handle, and it goes with the pane.

use super::*;
use crate::layout::PaneId;
use crate::scrollsave;
use crate::testkit::steps::{wait, with};
use crate::wire::PaneInfo;
use crate::workspace::Workspace;
use crate::workspace::door_tests::{pane_info, quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::time::Duration;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

// Numbers that no other test gives a pane.
const FIRST: PaneId = 6930;
const SECOND: PaneId = 6931;
/// The pane of the tab that stays, so that what happens to the others is not what happens to the window's last tab.
const OTHER: PaneId = 6932;

/// The last moment of the pause in the typing (it is 300 ms, `PromptBar::draft_touch`): the words typed so far are not on the disk yet.
const SHORT_OF_THE_PAUSE: Duration = Duration::from_millis(299);
/// A long while of quiet: every pause in the typing is over, and what it asked of the thread of the drafts is on the disk.
const QUIET: Duration = Duration::from_secs(5);

/// The folder that the pane stands in: it is there, as the folder of a person's pane is.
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
fn act<R>(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
    ws: &Entity<Workspace>,
    what: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>) -> R,
) -> R {
    let done = with(cx, handle, ws, what);
    cx.run_until_parked();
    done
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

/// The bar of the pane is opened and typed in, and the test lets go of it: the view of the pane has the only handle left, as it has in the window.
fn typed_in(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, pane: PaneId, words: &str) {
    let bar = bar_of(cx, handle, ws, pane);
    type_into(cx, handle, &bar, words);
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

/// The folder that the terminal of the pane `id` stands in.
fn cwd_of(cx: &mut TestAppContext, ws: &Entity<Workspace>, id: PaneId) -> Option<PathBuf> {
    cx.update(|cx| ws.read(cx).panes[&id].terminal.read(cx).cwd.clone())
}

/// The pane `id` replaced as a switch of an agent or a resumed session replaces it (`Workspace::replace_pane`): a new pane takes its place, in the folder the old one stands in.
/// The number of the pane that took the place.
fn replaced(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, id: PaneId) -> PaneId {
    let folder = cwd_of(cx, ws, id);
    act(cx, handle, ws, |ws, window, cx| ws.replace_pane(id, "true\r".to_string(), folder, None, window, cx)).expect("the pane is replaced")
}

/// The shell of the pane `id` started again by the server in its place, as the window hears of it (`PaneInfo::restarted_from`): the new shell is in the folder of the old one.
/// The number of the pane that took the place.
fn restarted(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, id: PaneId) -> PaneId {
    let new = id + 100;
    let folder = cwd_of(cx, ws, id).map(|folder| folder.to_string_lossy().into_owned());
    act(cx, handle, ws, move |ws, window, cx| {
        let info = PaneInfo { restarted_from: Some(id), cwd: folder, ..pane_info(new) };
        ws.adopt(&info, window, cx);
        // The new pane is a made-up number that nothing runs under: the server of the test never heard of it (`restart_tests`).
        ws.session.unregister(new);
        crate::workspace::panes::set_pane_procs_for_test(new, pane_info(new).pid, Vec::new());
    });
    new
}

#[gpui_kit::test]
fn a_pane_that_is_replaced_writes_the_unwritten_words_of_its_bar_for_the_pane_that_takes_its_place(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("prompt-replace-pending");
    let home = drafts.path();
    let (_guard, handle, ws) = open(cx, home, &[&[FIRST, SECOND], &[OTHER]]);
    // Every bar is opened before any is typed in: moving the keyboard from a bar that has words in it would write them (its editor lets go of it), and the pauses are what is tested here.
    let (second, other) = (bar_of(cx, handle, &ws, SECOND), bar_of(cx, handle, &ws, OTHER));
    let first = bar_of(cx, handle, &ws, FIRST);
    type_into(cx, handle, &first, "git rebase --interactiv");
    type_into(cx, handle, &second, "cargo test --releas");
    type_into(cx, handle, &other, "npm run dev");
    drop(first);
    wait(cx, SHORT_OF_THE_PAUSE);
    assert_eq!(by_pane(home, FIRST), None, "the pause is not over: nothing is written while it runs");
    let new = replaced(cx, handle, &ws, FIRST);
    assert_eq!(tabs_of(cx, &ws), vec![vec![new, SECOND], vec![OTHER]], "a new pane stands in the place of the old one");
    assert_eq!(by_pane(home, FIRST).as_deref(), Some("git rebase --interactiv"), "the words did not go with the bar");
    assert_eq!(by_folder(home, FIRST).as_deref(), Some("git rebase --interactiv"), "they are kept for the folder as well");
    assert_eq!(by_pane(home, new), None, "nothing is written under the number of the pane that took the place");
    // The field of a Thread is kept under keys of its own (a pane of this Mac has the empty name of a Computer in them): none of the words of the bar is put there.
    let of_a_thread = [format!("chat-pane::{FIRST}"), format!("chat-pane::{new}")];
    assert!(scrollsave::read_chat_draft_in(home, &of_a_thread).is_none(), "and none is kept as the words of the field of a Thread");
    // The panes that were not let go of are as they were, and their pauses write their words as they always did.
    assert_eq!(by_pane(home, SECOND), None, "the replacement wrote nothing of the words of the bar beside it");
    assert_eq!(by_pane(home, OTHER), None, "nor of the bar in the other tab");
    assert_eq!(field(cx, &second), "cargo test --releas");
    wait(cx, QUIET);
    assert_eq!(by_pane(home, SECOND).as_deref(), Some("cargo test --releas"));
    assert_eq!(by_pane(home, OTHER).as_deref(), Some("npm run dev"));
    assert_eq!(by_pane(home, FIRST).as_deref(), Some("git rebase --interactiv"), "and nothing is written under the old pane after the replacement");
    assert_eq!(by_pane(home, new), None, "nor under the new one");
    // The bar that the person opens in the pane that took the place is in the same folder, and has the words that were typed in the last moments.
    let again = bar_of(cx, handle, &ws, new);
    assert_eq!(field(cx, &again), "git rebase --interactiv");
}

#[gpui_kit::test]
fn a_pane_whose_bar_has_nothing_pending_is_replaced_without_writing_over_what_stands_on_the_disk(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("prompt-replace-written");
    let home = drafts.path();
    let (_guard, handle, ws) = open(cx, home, &[&[FIRST, SECOND], &[OTHER]]);
    typed_in(cx, handle, &ws, FIRST, "make check");
    wait(cx, QUIET);
    assert_eq!(by_pane(home, FIRST).as_deref(), Some("make check"), "the pause wrote the words");
    // What stands on the disk now is not for a bar with no pause waiting to write over.
    scrollsave::write_draft_in(home, &[format!("prompt-pane:{FIRST}")], "words that came after").unwrap();
    // A pane that never had a bar open is replaced as it always was: the words kept for its folder are where they were.
    scrollsave::write_draft_in(home, &[format!("prompt-cwd:{}", folder_of(home, SECOND).display())], "words of the folder").unwrap();
    let (new, new_beside) = (replaced(cx, handle, &ws, FIRST), replaced(cx, handle, &ws, SECOND));
    assert_eq!(tabs_of(cx, &ws), vec![vec![new, new_beside], vec![OTHER]], "both panes are replaced");
    assert_eq!(by_pane(home, FIRST).as_deref(), Some("words that came after"), "a bar with no pause waiting writes nothing as its pane is replaced");
    assert_eq!(by_folder(home, FIRST).as_deref(), Some("make check"), "and none for its folder");
    assert_eq!(by_folder(home, SECOND).as_deref(), Some("words of the folder"), "a pane with no bar writes nothing");
    wait(cx, QUIET);
    assert_eq!(by_pane(home, FIRST).as_deref(), Some("words that came after"), "and nothing is written after the replacement either");
    // The bar of the pane that took the place has what its folder kept, as any bar of the folder has.
    let again = bar_of(cx, handle, &ws, new);
    assert_eq!(field(cx, &again), "make check");
}

#[gpui_kit::test]
fn the_words_of_a_line_that_was_sent_do_not_come_back_when_its_pane_is_replaced(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("prompt-replace-sent");
    let home = drafts.path();
    let (_guard, handle, ws) = open(cx, home, &[&[FIRST, SECOND], &[OTHER]]);
    {
        let (first, second) = (bar_of(cx, handle, &ws, FIRST), bar_of(cx, handle, &ws, SECOND));
        type_into(cx, handle, &first, "echo sent");
        type_into(cx, handle, &second, "echo sent too");
        wait(cx, QUIET);
        assert_eq!(by_pane(home, FIRST).as_deref(), Some("echo sent"), "the pause wrote the words before the line was sent");
        send(cx, handle, &first);
        send(cx, handle, &second);
        assert_eq!(field(cx, &first), "", "the line went and the bar is empty");
        assert_eq!(by_pane(home, FIRST), None, "and its draft with it");
        // The second bar is typed in again after the line, and its pane is replaced before that pause is over.
        type_into(cx, handle, &second, "echo next");
        wait(cx, SHORT_OF_THE_PAUSE);
    }
    replaced(cx, handle, &ws, FIRST);
    replaced(cx, handle, &ws, SECOND);
    assert_eq!(by_pane(home, FIRST), None, "the line that was sent does not come back from the replacement");
    assert_eq!(by_folder(home, FIRST), None);
    assert_eq!(by_pane(home, SECOND).as_deref(), Some("echo next"), "the words typed after a line was sent are kept");
    wait(cx, QUIET);
    assert_eq!(by_pane(home, FIRST), None, "and nothing older is written after the replacement");
}

#[gpui_kit::test]
fn words_that_the_field_no_longer_holds_do_not_come_back_when_its_pane_is_replaced(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("prompt-replace-changed");
    let home = drafts.path();
    let (_guard, handle, ws) = open(cx, home, &[&[FIRST, SECOND], &[OTHER]]);
    {
        let (first, second) = (bar_of(cx, handle, &ws, FIRST), bar_of(cx, handle, &ws, SECOND));
        type_into(cx, handle, &first, "rm -rf build");
        type_into(cx, handle, &second, "git sta");
        wait(cx, QUIET);
        assert_eq!(by_pane(home, FIRST).as_deref(), Some("rm -rf build"), "the pause wrote the words of the first bar");
        assert_eq!(by_pane(home, SECOND).as_deref(), Some("git sta"), "and those of the second");
        // The first field is emptied and the second is changed, and the panes are replaced before the next pause is over.
        type_into(cx, handle, &first, "");
        type_into(cx, handle, &second, "git status --short");
        wait(cx, SHORT_OF_THE_PAUSE);
    }
    replaced(cx, handle, &ws, FIRST);
    replaced(cx, handle, &ws, SECOND);
    assert_eq!(by_pane(home, FIRST), None, "the words that were deleted are not left to come back");
    assert_eq!(by_folder(home, FIRST), None);
    assert_eq!(by_pane(home, SECOND).as_deref(), Some("git status --short"), "the words that the field holds are what the older save is replaced by");
    assert_eq!(by_folder(home, SECOND).as_deref(), Some("git status --short"));
    wait(cx, QUIET);
    assert_eq!(by_pane(home, FIRST), None, "nothing older is written after the replacement");
    assert_eq!(by_pane(home, SECOND).as_deref(), Some("git status --short"));
}

#[gpui_kit::test]
fn a_shell_that_is_started_again_in_its_pane_writes_the_unwritten_words_of_its_bar(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("prompt-restart");
    let home = drafts.path();
    let (_guard, handle, ws) = open(cx, home, &[&[FIRST, SECOND], &[OTHER]]);
    let second = bar_of(cx, handle, &ws, SECOND);
    let first = bar_of(cx, handle, &ws, FIRST);
    type_into(cx, handle, &first, "git stash pop");
    type_into(cx, handle, &second, "cargo fmt");
    drop(first);
    wait(cx, SHORT_OF_THE_PAUSE);
    assert_eq!(by_pane(home, FIRST), None, "the pause is not over: nothing is written while it runs");
    let new = restarted(cx, handle, &ws, FIRST);
    assert_eq!(tabs_of(cx, &ws), vec![vec![new, SECOND], vec![OTHER]], "the new shell stands where the old one stood");
    assert_eq!(by_pane(home, FIRST).as_deref(), Some("git stash pop"), "the words did not go with the bar");
    assert_eq!(by_folder(home, FIRST).as_deref(), Some("git stash pop"), "they are kept for the folder as well");
    assert_eq!(by_pane(home, SECOND), None, "the bar beside it is not let go of: its pause is running");
    assert_eq!(field(cx, &second), "cargo fmt");
    wait(cx, QUIET);
    assert_eq!(by_pane(home, SECOND).as_deref(), Some("cargo fmt"), "its pause writes its words as it always did");
    assert_eq!(by_pane(home, FIRST).as_deref(), Some("git stash pop"), "and nothing is written under the old pane after the restart");
    // The new shell is in the same folder, and the bar that is opened in it has the words.
    let again = bar_of(cx, handle, &ws, new);
    assert_eq!(field(cx, &again), "git stash pop");
}

#[gpui_kit::test]
fn the_words_of_a_line_that_was_sent_do_not_come_back_when_its_shell_is_started_again(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("prompt-restart-sent");
    let home = drafts.path();
    let (_guard, handle, ws) = open(cx, home, &[&[FIRST], &[OTHER]]);
    {
        let first = bar_of(cx, handle, &ws, FIRST);
        type_into(cx, handle, &first, "echo sent");
        wait(cx, QUIET);
        assert_eq!(by_pane(home, FIRST).as_deref(), Some("echo sent"), "the pause wrote the words before the line was sent");
        send(cx, handle, &first);
        assert_eq!(by_pane(home, FIRST), None, "the line went and its draft with it");
    }
    let new = restarted(cx, handle, &ws, FIRST);
    assert_eq!(tabs_of(cx, &ws), vec![vec![new], vec![OTHER]], "the new shell stands where the old one stood");
    assert_eq!(by_pane(home, FIRST), None, "the line that was sent does not come back from the restart");
    assert_eq!(by_folder(home, FIRST), None);
    let again = bar_of(cx, handle, &ws, new);
    assert_eq!(field(cx, &again), "", "the bar of the new shell starts empty");
}

#[gpui_kit::test]
fn a_pane_that_goes_out_into_a_window_of_its_own_writes_the_unwritten_words_of_its_bar(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("prompt-release");
    let home = drafts.path();
    let (_guard, handle, ws) = open(cx, home, &[&[FIRST, SECOND], &[OTHER]]);
    let second = bar_of(cx, handle, &ws, SECOND);
    let first = bar_of(cx, handle, &ws, FIRST);
    type_into(cx, handle, &first, "ssh build-box -t tmux");
    type_into(cx, handle, &second, "ls -la");
    drop(first);
    wait(cx, SHORT_OF_THE_PAUSE);
    assert_eq!(by_pane(home, FIRST), None, "the pause is not over: nothing is written while it runs");
    let (carried, at) = act(cx, handle, &ws, |ws, window, cx| ws.release_pane(FIRST, window, cx)).expect("the pane goes out");
    assert_eq!(tabs_of(cx, &ws), vec![vec![SECOND], vec![OTHER]], "the pane left its tab and the pane beside it stays");
    assert_eq!(by_pane(home, FIRST).as_deref(), Some("ssh build-box -t tmux"), "the words did not go with the bar");
    assert_eq!(by_folder(home, FIRST).as_deref(), Some("ssh build-box -t tmux"), "they are kept for the folder as well");
    assert_eq!(by_pane(home, SECOND), None, "the bar beside it is not let go of: its pause is running");
    assert_eq!(field(cx, &second), "ls -la");
    // The window that takes the pane makes its views again over the same terminal: the bar that is opened there is over the same number and folder.
    act(cx, handle, &ws, move |ws, window, cx| ws.receive_pane(carried, Some(at), window, cx));
    wait(cx, QUIET);
    assert_eq!(by_pane(home, SECOND).as_deref(), Some("ls -la"), "the pause of the bar that stayed writes its words as it always did");
    assert_eq!(by_pane(home, FIRST).as_deref(), Some("ssh build-box -t tmux"), "and nothing older is written under the pane that went out");
    let again = bar_of(cx, handle, &ws, FIRST);
    assert_eq!(field(cx, &again), "ssh build-box -t tmux", "the bar of the pane in its window has the words that were typed in the last moments");
}

#[gpui_kit::test]
fn a_pane_that_goes_out_whose_bar_has_nothing_pending_writes_nothing(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("prompt-release-written");
    let home = drafts.path();
    let (_guard, handle, ws) = open(cx, home, &[&[FIRST, SECOND], &[OTHER]]);
    typed_in(cx, handle, &ws, FIRST, "docker compose up");
    wait(cx, QUIET);
    assert_eq!(by_pane(home, FIRST).as_deref(), Some("docker compose up"), "the pause wrote the words");
    // What stands on the disk now is not for a bar with no pause waiting to write over.
    scrollsave::write_draft_in(home, &[format!("prompt-pane:{FIRST}")], "words that came after").unwrap();
    act(cx, handle, &ws, |ws, window, cx| ws.release_pane(FIRST, window, cx)).expect("the pane goes out");
    assert_eq!(tabs_of(cx, &ws), vec![vec![SECOND], vec![OTHER]], "the pane left its tab");
    assert_eq!(by_pane(home, FIRST).as_deref(), Some("words that came after"), "a bar with no pause waiting writes nothing as its pane goes out");
}
