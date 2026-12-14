//! What the window offers for a copy of an agent that its card's lines cannot reach, one whose way has not got the newest version yet, and one whose line needed the person. The press of a copy that no
//! line reaches is the Terminal's from the start and runs nothing in place; a copy whose way has not got the version is no row and no count; what a line that needed the person left stays the Terminal's
//! when the words of that run are let go of; and the words of a tab that changed nothing go when a newer version is found. The agents are stand-in programs of the test's own in a folder of the test's own
//! (`agent_update_in_place_tests`); no real agent runs. Nothing here pins a word: it reads what the window holds, what it counts and what it types.

#[cfg(unix)]
use super::agent_update_in_place_tests::{CLAUDE, Stand, ends, finish, open_agents, ran, runs_of, tabs_of};
#[cfg(unix)]
use super::agent_update_window_tests::{Scene, follows, in_front, open, press, settled, the_tab};
#[cfg(unix)]
use super::update_notice::Action;
#[cfg(unix)]
use crate::update_check::Record;
#[cfg(unix)]
use crate::update_check::follow::{Ending, Stage};
#[cfg(unix)]
use gpui_kit::TestAppContext;

/// An agent whose card has a line for Homebrew (`brew install --cask devin-cli`).
#[cfg(unix)]
const DEVIN: Stand = ("devin", "Devin", "1.0.0", "1.1.0");

/// What a later look says of how the copies came, given to the window as that look's answer is.
#[cfg(unix)]
fn came(cx: &mut TestAppContext, scene: &Scene, ways: &[&str]) {
    scene.2.update(cx, |ws, cx| {
        let mut record: Record = ws.update.record.clone();
        record.agents_ways = ways.iter().map(|way| way.to_string()).collect();
        ws.update_learn(record, false, cx);
    });
}

#[cfg(unix)]
fn mark(cx: &mut TestAppContext, scene: &Scene) -> usize {
    scene.2.read_with(cx, |ws, _| ws.update_mark_count())
}

/// `Update` as the Updates page of Settings presses it, for the agent with this key.
#[cfg(unix)]
fn press_page(cx: &mut TestAppContext, scene: &Scene, key: &str) {
    let (handle, workspace) = (scene.1, &scene.2);
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.agent_update_by_key(key, false, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// The line that the new tab was opened with, as its terminal holds it.
#[cfg(unix)]
fn typed(cx: &mut TestAppContext, scene: &Scene) -> Option<String> {
    let (_, terminal) = the_tab(cx, scene);
    terminal.read_with(cx, |terminal, _| terminal.initial_command().map(str::to_string))
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_copy_that_no_line_of_its_card_reaches_is_the_terminals_from_the_start_and_nothing_is_run_in_place_for_it(cx: &mut TestAppContext) {
    let scene = open_agents(cx, "reach-terminal", &[CLAUDE]);
    // The look found Claude Code's copy to be Homebrew's, and the card names no Homebrew way.
    came(cx, &scene, &["claude brew"]);
    assert_eq!(mark(cx, &scene), 1, "it is behind: the mark counts it, for the person's own hands");
    assert!(scene.2.read_with(cx, |ws, _| ws.agent_update_opens_a_tab("claude")), "the press is the Terminal's before any press");
    assert!(scene.2.read_with(cx, |ws, _| matches!(&ws.update.rows[..], [row] if matches!(row.action, Action::InTerminal { .. }))), "the row says so from the start");
    // `Update all` runs nothing for it.
    let (handle, workspace) = (scene.1, scene.2.clone());
    let tabs = tabs_of(cx, &scene);
    handle.update(cx, |_, _, cx| workspace.update(cx, |ws, cx| ws.update_all(cx))).expect("the window is open");
    finish(cx, &scene);
    assert!(runs_of(cx, &scene).is_empty() && ran(&scene.3).is_empty(), "no line ran for it");
    // The page's press opens a tab with the agent's own line, which says by itself what is to be done for a copy that it does not know, and runs nothing.
    press_page(cx, &scene, "claude");
    assert_eq!(tabs_of(cx, &scene), tabs + 1, "a tab opened");
    assert_eq!(typed(cx, &scene).as_deref(), Some("claude update"));
    assert!(runs_of(cx, &scene).is_empty() && ran(&scene.3).is_empty(), "nothing was run in place");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_copy_of_homebrew_whose_card_has_a_line_for_it_is_typed_that_line_and_not_the_one_of_the_agents_own_installer(cx: &mut TestAppContext) {
    let scene = open_agents(cx, "reach-brew-line", &[DEVIN]);
    came(cx, &scene, &["devin brew"]);
    assert!(!scene.2.read_with(cx, |ws, _| ws.agent_update_opens_a_tab("devin")), "a line reaches it: `Update` runs in place");
    // `Open in Terminal` of the list's row types what `Update` would have run for that way.
    let (handle, workspace) = (scene.1, scene.2.clone());
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.update_terminal_press(0, window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert_eq!(typed(cx, &scene).as_deref(), Some("brew upgrade --cask devin-cli"));
    assert!(ran(&scene.3).is_empty(), "the window ran nothing of the agent");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_copy_whose_way_has_not_got_the_newest_yet_is_no_row_and_no_count_and_is_offered_what_its_way_has_when_that_is_newer(cx: &mut TestAppContext) {
    let scene = open_agents(cx, "reach-quiet", &[CLAUDE]);
    assert_eq!(mark(cx, &scene), 1, "before: Claude Code is behind and the mark counts it");
    // Its channel has what runs: nothing that a press could bring, so nothing is offered, counted or run.
    came(cx, &scene, &["claude own 2.1.2"]);
    assert_eq!(mark(cx, &scene), 0);
    assert!(scene.2.read_with(cx, |ws, _| ws.update.rows.is_empty() && !ws.agent_update_opens_a_tab("claude")));
    assert_eq!(scene.2.read_with(cx, |ws, _| crate::update_check::agents::held(&ws.update.record).len()), 1, "and the page can say where it stands");
    let (handle, workspace) = (scene.1, scene.2.clone());
    handle.update(cx, |_, _, cx| workspace.update(cx, |ws, cx| ws.update_all(cx))).expect("the window is open");
    finish(cx, &scene);
    assert!(ran(&scene.3).is_empty(), "`Update all` has nothing to run");
    // The channel has a version that is newer than what runs and older than the feed's: the row is back, for that one.
    came(cx, &scene, &["claude own 2.1.5"]);
    assert_eq!(mark(cx, &scene), 1);
    assert_eq!(scene.2.read_with(cx, |ws, _| ws.update.rows[0].newest.clone()), "2.1.5", "the row names what a press gives");
    assert!(!scene.2.read_with(cx, |ws, _| ws.agent_update_opens_a_tab("claude")));
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_line_that_needed_the_person_stays_the_terminals_for_that_version_when_the_words_of_the_run_are_let_go_of(cx: &mut TestAppContext) {
    // Each window is let go of before the next one opens: the windows of the tests share one lock, which a window that is still held would never give.
    for mode in ["fail", "password", "denied", "question"] {
        let scene = open_agents(cx, &format!("reach-by-hand-{mode}"), &[CLAUDE]);
        ends(&scene.3, "claude", mode);
        press_page(cx, &scene, "claude");
        finish(cx, &scene);
        assert!(scene.2.read_with(cx, |ws, _| ws.update.record.is_by_hand("claude", "2.1.9")), "{mode}: the window keeps the version that the line could not take");
        assert!(Record::load(&scene.3.join("update.json")).is_by_hand("claude", "2.1.9"), "{mode}: and the file does");
        assert_eq!(mark(cx, &scene), 1, "{mode}: the agent is still behind, so the mark counts it, for the person's own hands");
        // The words of the run are let go of, as a shut list does: what is left is the pair, and the press is the Terminal's.
        scene.2.update(cx, |ws, _| ws.update.runs.clear());
        assert!(scene.2.read_with(cx, |ws, _| ws.agent_update_opens_a_tab("claude")), "{mode}: the same line is not run in place again");
        let tabs = tabs_of(cx, &scene);
        press_page(cx, &scene, "claude");
        assert_eq!(tabs_of(cx, &scene), tabs + 1, "{mode}: a tab opened");
        assert_eq!(ran(&scene.3), ["claude"], "{mode}: and nothing was run in place a second time");
        // A newer version is offered afresh, with the press that runs the line.
        let mut later = scene.2.read_with(cx, |ws, _| ws.update.record.clone());
        later.agents[0].newest = "2.2.0".into();
        scene.2.update(cx, |ws, cx| ws.update_learn(later, false, cx));
        assert!(!scene.2.read_with(cx, |ws, _| ws.agent_update_opens_a_tab("claude")), "{mode}: a version that was not tried is offered as before");
        assert_eq!(mark(cx, &scene), 1);
    }
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_words_of_a_tab_whose_line_changed_nothing_go_when_a_newer_version_is_found_and_the_agent_is_offered_afresh(cx: &mut TestAppContext) {
    let scene = open(cx, "reach-tab-newer");
    press(cx, &scene, 0);
    let (_, terminal) = the_tab(cx, &scene);
    in_front(cx, &terminal, "claude");
    in_front(cx, &terminal, "zsh");
    assert_eq!(settled(cx, &scene), Stage::Over(Ending::DidNotTake { still: "2.1.2".into() }));
    // The list was never open: the words are held, the version is remembered as tried, and the press is the Terminal's.
    assert_eq!(follows(cx, &scene).len(), 1);
    assert!(scene.2.read_with(cx, |ws, _| ws.update.record.is_stuck("claude", "2.1.9") && ws.agent_update_opens_a_tab("claude")));
    assert_eq!(mark(cx, &scene), 0);
    // A look that finds a newer version: the words were for the version that was tried, and the agent is offered afresh.
    let mut later = scene.2.read_with(cx, |ws, _| ws.update.record.clone());
    later.agents[0].newest = "2.2.0".into();
    scene.2.update(cx, |ws, cx| ws.update_learn(later, false, cx));
    assert!(follows(cx, &scene).is_empty(), "the words of the older version are gone");
    assert!(scene.2.read_with(cx, |ws, _| ws.agent_update_said().is_empty()));
    assert_eq!(mark(cx, &scene), 1);
    assert!(!scene.2.read_with(cx, |ws, _| ws.agent_update_opens_a_tab("claude")));
}
