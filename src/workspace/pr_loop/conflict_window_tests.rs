//! A conflict with the base, told to the agent of the pull request (build143 t5), in windows of GPUI's test platform: a stand-in screen in a
//! Terminal pane and a real git folder whose `main` can move. What is pinned: the conflict is typed once for each head and base and each is one of
//! the three sends, the base that moved and the head that moved are new conflicts, a fourth is never made, a conflict and a red check in one look are
//! two sends in two looks, and a send that the door holds back is not counted and is made when nothing is in the way. The Thread's door is the same
//! door: a Thread that refuses stops the loop and the try is not counted.

#[cfg(unix)]
use super::terminal::{CLAUDE_EMPTY, CLAUDE_PERMISSION, agent_in_its_screen, hooks_say, key_pressed, looks_again, show, typed};
#[cfg(unix)]
use super::terminal_send::{asks_in, text_of};
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::wire::AgentState;

/// The commit that a ref of the folder names.
#[cfg(unix)]
fn oid_of(repo: &Path, name: &str) -> String {
    let said = Command::new("git").current_dir(repo).args(["rev-parse", name]).output().expect("git runs");
    assert!(said.status.success(), "git rev-parse {name}: {}", String::from_utf8_lossy(&said.stderr));
    String::from_utf8(said.stdout).expect("a hash").trim().to_string()
}

/// The base moves on: a new commit on `main`, made without touching the folder's files or its branch. Gives the new hash.
#[cfg(unix)]
fn base_moves(repo: &Path, why: &str) -> String {
    let made = Command::new("git")
        .current_dir(repo)
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false"])
        .args(["commit-tree", "main^{tree}", "-p", "main", "-m", why])
        .output()
        .expect("git runs");
    assert!(made.status.success(), "git commit-tree: {}", String::from_utf8_lossy(&made.stderr));
    let oid = String::from_utf8(made.stdout).expect("a hash").trim().to_string();
    git(repo, &["update-ref", "refs/heads/main", &oid]);
    oid
}

/// Pull request `number` as GitHub says it when it conflicts with `main`: its head is at `head_sha` and every check has passed.
#[cfg(unix)]
fn conflicting(number: u64, head_sha: &str) -> Pr {
    Pr { mergeable: Mergeable::Conflicting, head_sha: head_sha.to_string(), ..pr(number, vec![check("build", CheckState::Passed), check("test", CheckState::Passed)]) }
}

/// What GitHub says of the folder now, put where the poll puts it, and what reviewers wrote read a moment ago with nothing open: the loop does
/// not stop to read it. The folder keeps its pane, its tries and its stops.
#[cfg(unix)]
fn github_says(cx: &mut TestAppContext, scene: &Scene, root: &Path, pull: Pr) {
    cx.update(|cx| {
        scene.workspace.update(cx, |ws, _| {
            ws.files.card.ship.folders.get_mut(root).expect("the folder is followed").pr = Some(Ok(Some(pull.clone())));
            ws.loop_load(root, &pull);
            let looking = ws.loop_mut(root).expect("the folder is followed");
            looking.record.tries.looked = true;
            looking.comments = Some(Comments { at: Instant::now(), hashes: Vec::new(), text: None });
        })
    });
}

#[cfg(unix)]
fn pairs_told(cx: &mut TestAppContext, scene: &Scene, root: &Path) -> Vec<(String, String)> {
    record_of(cx, scene, root).tries.conflicts
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_conflict_is_told_to_an_agent_in_its_own_screen_once_for_each_head_and_base_and_a_fourth_is_never_told(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("conflict_each"), project("conflict_each"));
    let scene = agent_in_its_screen(cx, &repo, "claude", &["claude"], CLAUDE_EMPTY);
    hooks_say(cx, &scene, Some(AgentState::Done));
    let number = number_of(60);
    let first_base = oid_of(&repo, "refs/heads/main");
    let root = tell(cx, &scene, conflicting(number, "aaa111"));
    github_says(cx, &scene, &root, conflicting(number, "aaa111"));
    turn(cx, &scene, &root, Which::Fix, true);

    // The first look: ONE line that names the base and the branch, typed once; the pair and the try are kept.
    let chunks = typed(cx, &scene);
    assert_eq!(chunks.len(), 1, "{chunks:?}");
    let line = String::from_utf8(chunks[0].clone()).expect("words");
    assert!(!line.contains(['\r', '\n']), "ONE line, so that nothing in it runs as a command: {line:?}");
    assert!(line.starts_with("Cursio asks this for you because its loop is on for this pull request (try 1 of 3). The pull request conflicts with main."), "{line}");
    assert!(line.contains("Fetch main and merge it into feature"), "{line}");
    assert!(line.contains("push feature with a plain push"), "{line}");
    assert_eq!(pairs_told(cx, &scene, &root), vec![("aaa111".to_string(), first_base.clone())]);
    assert_eq!(record_of(cx, &scene, &root).tries.sent, 1);
    assert_eq!(said(&view_of_loop(cx, &scene, &root)), "Looking after it: try 1 of 3, waiting for the agent to finish");

    // The agent is at rest, and this head and this base are the ones it was told of: nothing more is typed, and the line says what stands.
    github_says(cx, &scene, &root, conflicting(number, "aaa111"));
    looks_again(cx, &scene, &root);
    assert_eq!(asks_in(&typed(cx, &scene)), 1, "the same head and base are not told again");
    assert_eq!(said(&view_of_loop(cx, &scene, &root)), "Looking after it: try 1 of 3, held back, conflicts with main");

    // The base moved on and the branch did not: a new conflict, the second try.
    let second_base = base_moves(&repo, "the base moves on");
    github_says(cx, &scene, &root, conflicting(number, "aaa111"));
    looks_again(cx, &scene, &root);
    assert_eq!(asks_in(&typed(cx, &scene)), 2, "a new base is told: {}", said(&view_of_loop(cx, &scene, &root)));
    assert!(text_of(&typed(cx, &scene)).contains("(try 2 of 3)"));
    assert_eq!(pairs_told(cx, &scene, &root), vec![("aaa111".to_string(), first_base.clone()), ("aaa111".to_string(), second_base.clone())]);

    // The agent pushed and the conflict is still there: a new head, the third try.
    github_says(cx, &scene, &root, conflicting(number, "bbb222"));
    looks_again(cx, &scene, &root);
    assert_eq!(asks_in(&typed(cx, &scene)), 3, "a new head is told");
    assert_eq!(record_of(cx, &scene, &root).tries.sent, 3);
    assert_eq!(pairs_told(cx, &scene, &root).len(), 3);

    // A conflict that the agent cannot settle ends the loop at the cap, as a check that it cannot mend does: the fourth is never typed.
    base_moves(&repo, "and again");
    github_says(cx, &scene, &root, conflicting(number, "bbb222"));
    looks_again(cx, &scene, &root);
    assert_eq!(asks_in(&typed(cx, &scene)), 3, "no fourth line");
    assert_eq!(said(&view_of_loop(cx, &scene, &root)), "Stopped: 3 of 3 tries used");
    assert_eq!(record_of(cx, &scene, &root).fix_stop, Some(Reason::Cap));
    assert!(gh.merges().is_empty(), "fixing is not merging");
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_conflict_and_a_red_check_in_one_look_are_two_sends_in_two_looks_and_never_both_at_once(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("conflict_red"), project("conflict_red"));
    let scene = agent_in_its_screen(cx, &repo, "claude", &["claude"], CLAUDE_EMPTY);
    hooks_say(cx, &scene, Some(AgentState::Done));
    let number = number_of(61);
    let both = Pr { mergeable: Mergeable::Conflicting, head_sha: "aaa111".to_string(), ..pr(number, vec![check("build", CheckState::Failed), check("test", CheckState::Passed)]) };
    let root = tell(cx, &scene, both.clone());
    github_says(cx, &scene, &root, both.clone());
    read_red(cx, &scene, &root, &both, "error: it broke");
    turn(cx, &scene, &root, Which::Fix, true);

    // Look one: the conflict, and nothing of the checks.
    let first = text_of(&typed(cx, &scene));
    assert_eq!(asks_in(&typed(cx, &scene)), 1, "{first}");
    assert!(first.contains("The pull request conflicts with main."), "{first}");
    assert!(!first.contains("These checks failed"), "never both at once: {first}");
    assert_eq!(record_of(cx, &scene, &root).tries.sent, 1);

    // Look two: the agent is at rest, the conflict was told and the checks are still red: now the checks, one line of their own.
    github_says(cx, &scene, &root, both.clone());
    read_red(cx, &scene, &root, &both, "error: it broke");
    looks_again(cx, &scene, &root);
    let chunks = typed(cx, &scene);
    assert_eq!(asks_in(&chunks), 2, "{}", text_of(&chunks));
    let second = String::from_utf8(chunks.last().expect("a line").clone()).expect("words");
    assert!(second.contains("(try 2 of 3). These checks failed: build."), "{second}");
    assert!(!second.contains("conflicts with"), "{second}");
    let record = record_of(cx, &scene, &root);
    assert_eq!((record.tries.sent, record.tries.conflicts.len()), (2, 1));
    assert!(gh.merges().is_empty(), "fixing is not merging");
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_conflict_is_not_told_over_a_question_or_to_a_person_who_types_and_is_told_when_nothing_is_in_the_way(cx: &mut TestAppContext) {
    let (_gh, repo) = (StandIn::new("conflict_door"), project("conflict_door"));
    let scene = agent_in_its_screen(cx, &repo, "claude", &["claude"], CLAUDE_EMPTY);
    hooks_say(cx, &scene, Some(AgentState::Done));
    let number = number_of(62);
    let root = tell(cx, &scene, conflicting(number, "aaa111"));
    github_says(cx, &scene, &root, conflicting(number, "aaa111"));

    // A question on its screen: nothing is typed, nothing is counted, and the pair is not marked as told.
    show(cx, &scene, CLAUDE_PERMISSION);
    turn(cx, &scene, &root, Which::Fix, true);
    assert!(typed(cx, &scene).is_empty(), "{:?}", typed(cx, &scene));
    assert_eq!((record_of(cx, &scene, &root).tries.sent, pairs_told(cx, &scene, &root).len()), (0, 0));
    assert_eq!(said(&view_of_loop(cx, &scene, &root)), "Looking after it: waiting for the agent to finish");

    // A key that was just pressed.
    show(cx, &scene, CLAUDE_EMPTY);
    key_pressed(cx, &scene, Duration::from_secs(3));
    github_says(cx, &scene, &root, conflicting(number, "aaa111"));
    looks_again(cx, &scene, &root);
    assert!(typed(cx, &scene).is_empty(), "{:?}", typed(cx, &scene));
    assert_eq!(said(&view_of_loop(cx, &scene, &root)), "Looking after it: waiting, you are typing in the agent's Pane");

    // Nothing in the way (the key was a minute ago): told, and the pair is kept.
    key_pressed(cx, &scene, Duration::from_secs(60));
    github_says(cx, &scene, &root, conflicting(number, "aaa111"));
    looks_again(cx, &scene, &root);
    assert_eq!(asks_in(&typed(cx, &scene)), 1);
    assert_eq!((record_of(cx, &scene, &root).tries.sent, pairs_told(cx, &scene, &root).len()), (1, 1));
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_shell_that_took_the_pane_at_the_door_is_not_told_of_a_conflict_and_the_loop_says_the_agent_left(cx: &mut TestAppContext) {
    let (_gh, repo) = (StandIn::new("conflict_shell"), project("conflict_shell"));
    let scene = agent_in_its_screen(cx, &repo, "claude", &["claude"], CLAUDE_EMPTY);
    // At work: the loop looks, knows the pane and waits.
    hooks_say(cx, &scene, Some(AgentState::Working));
    let number = number_of(63);
    let root = tell(cx, &scene, conflicting(number, "aaa111"));
    github_says(cx, &scene, &root, conflicting(number, "aaa111"));
    turn(cx, &scene, &root, Which::Fix, true);
    assert_eq!(said(&view_of_loop(cx, &scene, &root)), "Looking after it: waiting for the agent to finish");

    // The look said "send", and in the same call the agent is gone and a shell is in front: what is typed there would run.
    cx.update(|cx| scene.workspace.update(cx, |ws, cx| ws.panes[&PANE].terminal.update(cx, |terminal, _| terminal.process = Some("zsh".to_string()))));
    let pull = conflicting(number, "aaa111");
    cx.update(|cx| scene.workspace.update(cx, |ws, cx| ws.loop_send_conflict(&root, &pull, ("aaa111".to_string(), "base".to_string()), cx)));
    cx.run_until_parked();

    assert!(typed(cx, &scene).is_empty(), "not one byte goes into a shell: {:?}", typed(cx, &scene));
    assert_eq!(said(&view_of_loop(cx, &scene, &root)), "Stopped: the agent is not in its Pane any more");
    assert_eq!((record_of(cx, &scene, &root).tries.sent, pairs_told(cx, &scene, &root).len()), (0, 0), "the send was not made and is not counted");
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_thread_is_asked_by_the_same_door_and_a_thread_that_refuses_stops_the_loop_without_a_try(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("conflict_thread"), project("conflict_thread"));
    let scene = scene(cx, &repo, true);
    let number = number_of(64);
    let root = tell(cx, &scene, conflicting(number, "aaa111"));
    github_says(cx, &scene, &root, conflicting(number, "aaa111"));
    // The Thread is at rest and the person is not typing: the loop asks. The test session has no agent behind it, so the Thread refuses.
    turn(cx, &scene, &root, Which::Fix, true);

    let record = record_of(cx, &scene, &root);
    assert!(matches!(record.fix_stop, Some(Reason::SendRefused(ref why)) if why.contains("Reconnecting")), "{:?}", record.fix_stop);
    assert_eq!((record.tries.sent, record.tries.conflicts.len()), (0, 0), "what was refused is no try, and the pair is not marked as told");
    assert!(said(&view_of_loop(cx, &scene, &root)).starts_with("Stopped: "));
    assert!(gh.merges().is_empty(), "fixing is not merging");
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn with_the_first_switch_off_a_conflict_is_nobodys_to_tell_and_merge_alone_only_holds(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("conflict_off"), project("conflict_off"));
    let scene = agent_in_its_screen(cx, &repo, "claude", &["claude"], CLAUDE_EMPTY);
    hooks_say(cx, &scene, Some(AgentState::Done));
    let number = number_of(65);
    let root = tell(cx, &scene, conflicting(number, "aaa111"));
    github_says(cx, &scene, &root, conflicting(number, "aaa111"));
    turn(cx, &scene, &root, Which::Merge, true);
    github_says(cx, &scene, &root, conflicting(number, "aaa111"));
    looks_again(cx, &scene, &root);

    assert!(typed(cx, &scene).is_empty(), "`Merge when green` alone asks nobody: {:?}", typed(cx, &scene));
    assert_eq!(said(&view_of_loop(cx, &scene, &root)), "Looking after it: held back, conflicts with main");
    assert!(gh.merges().is_empty(), "a conflict holds the merge, as it did");
    let _ = fs::remove_dir_all(&repo);
}
