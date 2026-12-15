//! The line of how the checks of a pull request ended (`b2073`, N18; `chat::CiLine`, `workspace/git_bar/turn_card.rs`, `chat_ui/git_turn_card.rs`), in windows of GPUI's
//! test platform, with a real git repository of the test's own and a stand-in `gh` that answers from files (GitHub is never reached, the real `gh` is never run). What is
//! pinned: while the checks run there is no line; when they end on a pull request whose head is a commit of a card of the Thread there is ONE line, once however often the
//! poll says so, and a failure after a pass is another line; a pull request that is somebody else's push (its head is none of the card's commits) has none; the line of
//! a failure has `Fix`, which puts what failed on the line of this Thread's agent and sends nothing; the setting that hides the lines hides them, and shows them again.
//! The line is DRAWN with nothing but frames to wake the Thread: the window makes the line while it is drawn, and a Thread told of it inside that draw does not hear it (GPUI
//! skips an observer that needs the window, which is then on the update stack), so `git_card_follow` tells the Thread after the frame (`cx.defer`).
//!
//! A child of `branch_window_tests`, as its sibling `git_card_window_tests`, whose helpers it uses.

#[cfg(unix)]
use super::git_bar_window_tests::{beat, dirty, hear, said_in_the_line};
#[cfg(unix)]
use super::git_card_window_tests::{a_turn_that_commits, cards_of, settled, until_cards};
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::chat::{CiLine, GitRow, Item};

/// What `gh pr view` prints for pull request 37 of `main` when GitHub says its head is `head`, with these checks.
#[cfg(unix)]
fn view_at(head: &str, checks: &[String]) -> String {
    view_of(37, "main", "MERGEABLE", checks).replace("\"headRefName\"", &format!("\"headRefOid\":\"{head}\",\"headRefName\""))
}

#[cfg(unix)]
fn pending() -> Vec<String> {
    vec![run_of("build", "COMPLETED", "SUCCESS"), run_of("test", "IN_PROGRESS", ""), run_of("clippy", "QUEUED", "")]
}

/// The same checks as the ones of `one_failed`, as `gh pr view` prints them: what `Fix` reads the failure from.
#[cfg(unix)]
fn failed_runs() -> Vec<String> {
    vec![run_of("build", "COMPLETED", "SUCCESS"), run_of("test", "COMPLETED", "FAILURE"), run_of("clippy", "COMPLETED", "SUCCESS")]
}

/// A few frames go by, for what the window makes of what it was told.
#[cfg(unix)]
fn frames(cx: &mut TestAppContext, scene: &Scene) {
    for _ in 0..24 {
        beat(cx, scene);
    }
}

/// What the poll of the folder's pull request would put there next: pull request 37 of `main` at `head`, with these checks. The poll's own pace is 15 seconds at the
/// least (`branch::BUSY`), so what it would hear is put where it puts it, as the tests of the loop do; the stand-in `gh` answers the first look, at the start.
#[cfg(unix)]
fn poll_says(cx: &mut TestAppContext, scene: &Scene, head: &str, checks: Vec<Check>) {
    let mut told = pr(37, "main", checks);
    told.head_sha = head.to_string();
    cx.update(|cx| {
        scene.workspace.update(cx, |ws, cx| {
            let root = ws.branch_folder_of(PANE).expect("the folder");
            ws.files.card.ship.folders.get_mut(&root).expect("the folder is known").pr = Some(Ok(Some(told)));
            cx.notify();
        })
    });
    frames(cx, scene);
}

#[cfg(unix)]
fn running() -> Vec<Check> {
    vec![check("build", CheckState::Passed), check("test", CheckState::Pending), check("clippy", CheckState::Pending)]
}

#[cfg(unix)]
fn ended_well() -> Vec<Check> {
    vec![check("build", CheckState::Passed), check("test", CheckState::Passed), check("clippy", CheckState::Passed)]
}

#[cfg(unix)]
fn one_failed() -> Vec<Check> {
    vec![check("build", CheckState::Passed), check("test", CheckState::Failed), check("clippy", CheckState::Passed)]
}

/// The lines of how checks ended that the Thread has, with the place of each among its rows.
#[cfg(unix)]
fn lines_of(cx: &mut TestAppContext, scene: &Scene) -> Vec<(usize, CiLine)> {
    cx.update(|cx| {
        let items = scene.workspace.read(cx).panes[&PANE].terminal.read(cx).chat().map(|log| log.items.clone()).unwrap_or_default();
        items
            .into_iter()
            .enumerate()
            .filter_map(|(at, item)| match item {
                Item::Git(row) => match *row {
                    GitRow::Ci(line) => Some((at, line)),
                    GitRow::Turn(_) | GitRow::Company(_) => None,
                },
                _ => None,
            })
            .collect()
    })
}

/// The users' messages the Thread has: a line that sent something would have one more.
#[cfg(unix)]
fn messages_of(cx: &mut TestAppContext, scene: &Scene) -> usize {
    cx.update(|cx| {
        scene.workspace.read(cx).panes[&PANE].terminal.read(cx).chat().map_or(0, |log| log.items.iter().filter(|item| matches!(item, Item::User { .. })).count())
    })
}

#[cfg(unix)]
#[gpui_kit::test]
fn checks_that_end_on_the_agents_pull_request_are_one_quiet_line_once_and_a_failure_has_fix_which_sends_nothing(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("n18-ci"), dirty("n18-ci"));
    git(&repo, &["checkout", "-q", "--", "a.txt"]);
    gh.view(&view_at(&"f".repeat(40), &pending()));
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    settled(cx, &scene);
    a_turn_that_commits(cx, &scene, &repo, "two\n", "Change a.txt");
    until_cards(cx, &scene, 1);
    let head = git(&repo, &["rev-parse", "HEAD"]);

    // The pull request is of the agent's push, and its checks run: no line yet.
    poll_says(cx, &scene, &head, running());
    assert!(cards_of(cx, &scene)[0].1.pull.is_some(), "the card has the pull request");
    assert!(lines_of(cx, &scene).is_empty(), "the checks are not done: {:?}", lines_of(cx, &scene));

    // They end well: ONE line, with the number, how many checks and the short hash.
    poll_says(cx, &scene, &head, ended_well());
    let lines = lines_of(cx, &scene);
    assert_eq!(lines.len(), 1, "{lines:?}");
    let (at, line) = &lines[0];
    let at = *at;
    assert_eq!((line.number, line.total, line.failed, line.sha.as_str()), (37, 3, 0, &head[..7]));
    assert!(line.passed() && !line.hidden);
    assert_eq!(at, cards_of(cx, &scene)[0].0 + 1, "the line is the row right under the card of the turn");

    // It is DRAWN, with nothing but the frames to wake the Thread: the line is made while the window is drawn, and a Thread that was told of it inside that draw did not hear
    // it (GPUI skips an observer that needs the window), so the row stayed out of the list until something else woke the Thread.
    let found = show(cx, &scene, "chat-turn-git-ci-", &format!("chat-turn-git-ci-head-{at}"));
    assert!(found.contains_key(&format!("chat-turn-git-ci-time-{at}")), "the time the window saw the checks end: {found:?}");
    assert!(!found.contains_key(&format!("chat-turn-git-ci-fix-{at}")), "a pass has no Fix: {found:?}");

    // The poll says the same again: still one line.
    poll_says(cx, &scene, &head, ended_well());
    poll_says(cx, &scene, &head, ended_well());
    assert_eq!(lines_of(cx, &scene).len(), 1, "once for the same checks at the same commit");

    // A run that fails after it: another line, with Fix.
    poll_says(cx, &scene, &head, one_failed());
    let lines = lines_of(cx, &scene);
    assert_eq!(lines.len(), 2, "{lines:?}");
    let (_, line) = &lines[1];
    assert_eq!((line.total, line.failed), (3, 1));
    assert!(!line.passed());

    // Its line is drawn, with `Fix`; pressed, `Fix` puts what failed on the line of this Thread's agent (read from the pull request as `gh` says it now), and sends nothing.
    let failed_at = lines[1].0;
    let found = show(cx, &scene, "chat-turn-git-ci-", &format!("chat-turn-git-ci-fix-{failed_at}"));
    assert!(found.contains_key(&format!("chat-turn-git-ci-head-{failed_at}")), "{found:?}");
    gh.view(&view_at(&head, &failed_runs()));
    let before = messages_of(cx, &scene);
    assert_eq!(said_in_the_line(cx, &scene, PANE), "");
    click(cx, scene.handle, "chat-turn-git-ci-", &format!("chat-turn-git-ci-fix-{failed_at}"));
    cx.run_until_parked();
    for _ in 0..80 {
        beat(cx, &scene);
        if !said_in_the_line(cx, &scene, PANE).is_empty() {
            break;
        }
    }
    let said = said_in_the_line(cx, &scene, PANE);
    assert!(said.contains("CI is failing on") && said.contains("#37"), "the report is on the line: {said:?}");
    assert_eq!(messages_of(cx, &scene), before, "nothing was sent");
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_checks_of_somebody_elses_push_have_no_line(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("n18-else"), dirty("n18-else"));
    git(&repo, &["checkout", "-q", "--", "a.txt"]);
    gh.view(&view_at(&"f".repeat(40), &passed()));
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    settled(cx, &scene);
    a_turn_that_commits(cx, &scene, &repo, "two\n", "Change a.txt");
    until_cards(cx, &scene, 1);
    frames(cx, &scene);
    assert_eq!(cards_of(cx, &scene)[0].1.pull, None, "the pull request stands at a commit that is none of the card's");
    assert!(lines_of(cx, &scene).is_empty(), "its checks are not this Thread's agent's: {:?}", lines_of(cx, &scene));
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_line_that_comes_while_the_agent_works_waits_for_the_end_of_the_turn_and_the_setting_hides_the_lines(cx: &mut TestAppContext) {
    use super::git_card_window_tests::{begin, end};
    let (gh, repo) = (StandIn::new("n18-wait"), dirty("n18-wait"));
    git(&repo, &["checkout", "-q", "--", "a.txt"]);
    gh.view(&view_at(&"f".repeat(40), &pending()));
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    settled(cx, &scene);
    a_turn_that_commits(cx, &scene, &repo, "two\n", "Change a.txt");
    until_cards(cx, &scene, 1);
    let head = git(&repo, &["rev-parse", "HEAD"]);

    // The next turn is at work when the checks end: the line is not put in the middle of it.
    hear(cx, &scene, PANE, &begin());
    poll_says(cx, &scene, &head, ended_well());
    assert!(lines_of(cx, &scene).is_empty(), "the agent is at work");
    hear(cx, &scene, PANE, &end(&repo));
    frames(cx, &scene);
    assert_eq!(lines_of(cx, &scene).len(), 1, "the line comes when the turn is over");

    // The setting that hides the lines: the line stays where it is as a row of no height, and no new one is made; shown again, it is drawn again.
    cx.update(|cx| {
        scene.workspace.update(cx, |ws, cx| {
            ws.config.thread_ci_lines = Some(false);
            cx.notify();
        })
    });
    frames(cx, &scene);
    let lines = lines_of(cx, &scene);
    assert_eq!(lines.len(), 1);
    assert!(lines[0].1.hidden, "hidden by the setting");
    cx.update(|cx| {
        scene.workspace.update(cx, |ws, cx| {
            ws.config.thread_ci_lines = None;
            cx.notify();
        })
    });
    frames(cx, &scene);
    assert!(!lines_of(cx, &scene)[0].1.hidden, "shown again");
    let _ = fs::remove_dir_all(&repo);
}
