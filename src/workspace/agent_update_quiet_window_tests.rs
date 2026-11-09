//! A line that ends before any mark or any look at the front can see it, in a window of GPUI's test platform (b917, `agent_update.rs`
//! `agent_update_look`; the rule itself is pinned with no window in `update_check/follow_quiet_tests.rs`). The tab of the update is a stand-in
//! whose screen the test sets by hand, as the server's picture of it would be, and whose shell says nothing of its commands: no mark comes and
//! the program is never in front. The quiet is given as the test wants it: the look is told how quiet is quiet enough, as the watch tells it
//! `follow::QUIET`, and a tab that printed is one that is not quiet that long.

#[cfg(unix)]
use super::agent_update_window_tests::open;
#[cfg(unix)]
use super::agent_update_window_tests::Scene;
#[cfg(unix)]
use super::agent_update_window_tests::{in_front, press, settled, stage_of, the_tab};
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::update_check::follow::{Ending, Stage};
#[cfg(unix)]
use gpui_kit::TestAppContext;
#[cfg(unix)]
use std::time::Duration;

/// One look of the quiet watch at the tab with `quiet` as how long it must have printed nothing: whether there is more to watch.
#[cfg(unix)]
fn look(cx: &mut TestAppContext, scene: &Scene, pane: crate::layout::PaneId, quiet: Duration) -> bool {
    scene.2.update(cx, |ws, cx| ws.agent_update_look(pane, quiet, cx))
}

/// The tab prints this: the screen is what the server would send.
#[cfg(unix)]
fn prints(cx: &mut TestAppContext, terminal: &Entity<Terminal>, screen: &str) {
    terminal.update(cx, |terminal, _| terminal.first_screen_for_test(screen.as_bytes()));
}

#[cfg(unix)]
const QUIET_ENOUGH: Duration = Duration::ZERO;
#[cfg(unix)]
const NOT_QUIET: Duration = Duration::from_secs(3_600);

#[cfg(unix)]
#[gpui_kit::test]
fn a_line_that_ran_and_ended_unseen_in_a_shell_with_no_marks_is_over_when_the_tab_is_quiet_with_its_prompt_back(cx: &mut TestAppContext) {
    let scene = open(cx, "quiet-ran");
    press(cx, &scene, 0);
    let (pane, terminal) = the_tab(cx, &scene);
    in_front(cx, &terminal, "zsh");

    // The line waits for Return: it is on the row of the prompt and nothing is under it, however quiet the tab is.
    prints(cx, &terminal, "~ % claude update");
    assert!(look(cx, &scene, pane, QUIET_ENOUGH), "it is looked at, and the watch goes on");
    assert_eq!(stage_of(cx, &scene), Stage::Typed);

    // Return was pressed, the line ran and ended in less than the server's look, and no mark said so: the tab printed, then went quiet.
    assert!(look(cx, &scene, pane, NOT_QUIET), "the tab has not been quiet long enough, and it is not read again for the same quiet");
    prints(cx, &terminal, "~ % claude update\r\nzsh: command not found: claude\r\n~ % ");
    assert!(!look(cx, &scene, pane, QUIET_ENOUGH), "its prompt is back under the line: the watch ends");
    // The version is read again, as after any end, and the agent still says what it said.
    assert_eq!(settled(cx, &scene), Stage::Over(Ending::DidNotTake { still: "2.1.2".into() }));
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_tab_that_is_not_quiet_yet_is_not_read_and_a_program_in_front_is_never_ended_by_its_quiet(cx: &mut TestAppContext) {
    let scene = open(cx, "quiet-not");
    press(cx, &scene, 0);
    let (pane, terminal) = the_tab(cx, &scene);
    in_front(cx, &terminal, "zsh");

    // The prompt is back under the line, but the tab printed a moment ago: the program may print more.
    prints(cx, &terminal, "~ % claude update\r\nChecking\r\n~ % ");
    assert!(look(cx, &scene, pane, NOT_QUIET));
    assert_eq!(stage_of(cx, &scene), Stage::Typed);

    // A program that is in front and prints nothing is still running: the stage is `Running`, and the watch has nothing to do.
    in_front(cx, &terminal, "claude");
    assert_eq!(stage_of(cx, &scene), Stage::Running);
    assert!(!look(cx, &scene, pane, QUIET_ENOUGH), "a stage that is not `Typed` is not the watch's");
    assert_eq!(stage_of(cx, &scene), Stage::Running);
}
