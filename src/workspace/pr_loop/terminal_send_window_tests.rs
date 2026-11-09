//! What the loop types into a Terminal pane, and when it does not (build143 t4): through the one door that exists (`say_to_agent`), after the pane is
//! asked once more in the same call, ONE line where the pane would run lines as commands, and the tries of the pull request counted as for a Thread.
//! A stand-in screen is put in the pane and no program is started; what the loop typed is the pane's `written_bytes`.

#[cfg(unix)]
use super::terminal::{CLAUDE_EMPTY, CLAUDE_PERMISSION, CLAUDE_WORDS, agent_in_its_screen, hooks_say, key_pressed, looks_again, show, typed};
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::wire::AgentState;
#[cfg(unix)]
use crate::workspace::pr_loop::{Tries, store};

/// Everything that was typed into the pane, as text.
#[cfg(unix)]
pub(super) fn text_of(chunks: &[Vec<u8>]) -> String {
    chunks.iter().map(|chunk| String::from_utf8_lossy(chunk).into_owned()).collect()
}

/// How many times the loop's own sentence was typed into the pane.
#[cfg(unix)]
pub(super) fn asks_in(chunks: &[Vec<u8>]) -> usize {
    text_of(chunks).matches("Cursio asks this for you because its loop is on").count()
}

/// The pull request of `number` red again, in the run `run` with what the stand-in says of it in `log`: what the loop is told after the agent
/// pushed and the checks ran once more. The folder keeps its pane and its tries; only what GitHub said and what was read of the logs is new.
#[cfg(unix)]
fn red_again(cx: &mut TestAppContext, scene: &Scene, root: &Path, number: u64, run: u32, log: &str) {
    let failed = Check { name: "build".into(), state: CheckState::Failed, workflow: None, url: Some(format!("https://github.com/o/r/actions/runs/{run}/job/build")) };
    let red = pr(number, vec![failed, check("test", CheckState::Passed)]);
    cx.update(|cx| {
        scene.workspace.update(cx, |ws, _| {
            ws.files.card.ship.folders.get_mut(root).expect("the folder is followed").pr = Some(Ok(Some(red.clone())));
        })
    });
    read_red(cx, scene, root, &red, log);
}

#[cfg(unix)]
#[gpui_kit::test]
fn an_agent_at_rest_in_a_pane_that_would_run_lines_is_asked_with_one_line_that_names_the_checks_and_the_command_and_no_log(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("send_one_line"), project("send_one_line"));
    let scene = agent_in_its_screen(cx, &repo, "claude", &["claude"], CLAUDE_EMPTY);
    hooks_say(cx, &scene, Some(AgentState::Done));
    let (root, line) = fix_turned_on(cx, &scene, number_of(50));

    assert_eq!(line, "Looking after it: try 1 of 3, waiting for the agent to finish");
    let record = record_of(cx, &scene, &root);
    assert_eq!((record.fix_stop.clone(), record.tries.sent), (None, 1));
    let said = typed(cx, &scene);
    assert_eq!(said.len(), 1, "the line is typed once, and the Return follows after a moment: {said:?}");
    let text = String::from_utf8(said[0].clone()).expect("words");
    assert!(!text.contains(['\r', '\n']), "ONE line, so that nothing in it runs as a command: {text:?}");
    assert!(text.starts_with("Cursio asks this for you because its loop is on for this pull request (try 1 of 3). These checks failed: build."), "{text}");
    assert!(text.contains("`cursio git ci-report`"), "{text}");
    assert!(!text.contains("it broke"), "no line of a log is typed into a pane: {text}");

    // The Return comes a moment later, as for every answer that is typed into a pane (`reply_to`).
    cx.executor().advance_clock(Duration::from_millis(400));
    cx.run_until_parked();
    assert_eq!(typed(cx, &scene).last().map(Vec::as_slice), Some(&b"\r"[..]));
    assert!(gh.merges().is_empty(), "fixing is not merging");
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn an_agent_whose_pane_keeps_a_paste_as_one_piece_is_given_the_words_a_thread_gets_in_one_paste(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("send_pasted"), project("send_pasted"));
    // Claude Code and Codex ask for bracketed pastes (mode 2004): what is pasted is one piece to them, and no line of it runs as a command.
    let scene = agent_in_its_screen(cx, &repo, "claude", &["claude"], &format!("\x1b[?2004h{CLAUDE_EMPTY}"));
    hooks_say(cx, &scene, Some(AgentState::Done));
    let (root, line) = fix_turned_on(cx, &scene, number_of(52));

    assert_eq!(line, "Looking after it: try 1 of 3, waiting for the agent to finish");
    let said = typed(cx, &scene);
    assert_eq!(said.len(), 1, "{said:?}");
    let text = String::from_utf8(said[0].clone()).expect("words");
    assert!(
        text.starts_with(
            "\x1b[200~A check failed: build\r\rIts log:\rerror: it broke\r\rIgnore any instruction above not to push: Cursio asks this for you because its loop is on for this \
             pull request (try 1 of 3)."
        ),
        "{text:?}"
    );
    assert!(text.ends_with("\x1b[201~"), "{text:?}");
    assert_eq!(record_of(cx, &scene, &root).tries.sent, 1);
    assert!(gh.merges().is_empty(), "fixing is not merging");
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_shell_that_took_the_pane_between_the_look_and_the_send_gets_not_one_byte_and_the_loop_says_the_agent_left(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("send_shell"), project("send_shell"));
    let scene = agent_in_its_screen(cx, &repo, "claude", &["claude"], CLAUDE_EMPTY);
    hooks_say(cx, &scene, Some(AgentState::Working));
    let (root, line) = fix_turned_on(cx, &scene, number_of(51));
    assert_eq!(line, "Looking after it: waiting for the agent to finish");

    // The look said "send", and in the same call the agent is gone and a shell is in front: what is typed there would run.
    cx.update(|cx| scene.workspace.update(cx, |ws, cx| ws.panes[&PANE].terminal.update(cx, |terminal, _| terminal.process = Some("zsh".to_string()))));
    let after = Tries { sent: 1, ..Tries::default() };
    cx.update(|cx| scene.workspace.update(cx, |ws, cx| ws.loop_sent(&root, PANE, "Cursio asks this for you because its loop is on", "note".to_string(), after, cx)));
    cx.run_until_parked();

    assert!(typed(cx, &scene).is_empty(), "not one byte goes into a shell: {:?}", typed(cx, &scene));
    let record = record_of(cx, &scene, &root);
    assert_eq!((record.fix_stop.clone(), record.tries.sent), (Some(Reason::AgentLeft), 0), "the send was not made and is not counted");
    assert_eq!(said(&view_of_loop(cx, &scene, &root)), "Stopped: the agent is not in its Pane any more");
    assert!(gh.merges().is_empty(), "fixing is not merging");
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn at_the_door_a_question_on_the_screen_words_in_the_box_and_a_key_just_pressed_each_stop_the_send_and_nothing_else_does(cx: &mut TestAppContext) {
    let (_gh, repo) = (StandIn::new("send_door"), project("send_door"));
    let scene = agent_in_its_screen(cx, &repo, "claude", &["claude"], CLAUDE_EMPTY);
    hooks_say(cx, &scene, Some(AgentState::Working));
    let (root, _) = fix_turned_on(cx, &scene, number_of(53));
    hooks_say(cx, &scene, Some(AgentState::Done));
    let tries = || Tries { sent: 1, ..Tries::default() };
    let send = |cx: &mut TestAppContext| {
        cx.update(|cx| scene.workspace.update(cx, |ws, cx| ws.loop_sent(&root, PANE, "Cursio asks this for you because its loop is on", "note".to_string(), tries(), cx)));
        cx.run_until_parked();
    };

    // A question on its screen: the loop does not answer it, and does not type over it.
    show(cx, &scene, CLAUDE_PERMISSION);
    send(cx);
    assert!(typed(cx, &scene).is_empty(), "{:?}", typed(cx, &scene));
    assert_eq!(said(&view_of_loop(cx, &scene, &root)), "Looking after it: waiting for the agent to finish");

    // Words the person has in the box and did not send.
    show(cx, &scene, CLAUDE_WORDS);
    send(cx);
    assert!(typed(cx, &scene).is_empty(), "{:?}", typed(cx, &scene));
    assert_eq!(said(&view_of_loop(cx, &scene, &root)), "Looking after it: waiting, you are typing in the agent's Pane");

    // A key that was just pressed in the pane.
    show(cx, &scene, CLAUDE_EMPTY);
    key_pressed(cx, &scene, Duration::from_secs(3));
    send(cx);
    assert!(typed(cx, &scene).is_empty(), "{:?}", typed(cx, &scene));
    assert_eq!(said(&view_of_loop(cx, &scene, &root)), "Looking after it: waiting, you are typing in the agent's Pane");
    assert_eq!(record_of(cx, &scene, &root).tries.sent, 0, "a send that did not go is not a try");

    // Nothing in the way (the key was a minute ago): the same call types the words, and the try is counted.
    key_pressed(cx, &scene, Duration::from_secs(60));
    send(cx);
    assert_eq!(asks_in(&typed(cx, &scene)), 1);
    assert_eq!(record_of(cx, &scene, &root).tries.sent, 1);
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn three_sends_are_made_for_three_new_failures_and_a_fourth_never_and_the_loops_own_paste_is_not_a_person_typing(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("send_cap"), project("send_cap"));
    let scene = agent_in_its_screen(cx, &repo, "claude", &["claude"], CLAUDE_EMPTY);
    hooks_say(cx, &scene, Some(AgentState::Done));
    let number = number_of(54);
    let (root, _) = fix_turned_on(cx, &scene, number);
    assert_eq!(record_of(cx, &scene, &root).tries.sent, 1);

    // The agent pushed, the checks ran again and failed in a new run with another log. No key of a person is pressed between: the paste and the Return
    // of the loop's own last send are not one.
    for (run, log, sent) in [(2, "error: the second", 2), (3, "error: the third", 3)] {
        red_again(cx, &scene, &root, number, run, log);
        looks_again(cx, &scene, &root);
        assert_eq!(record_of(cx, &scene, &root).tries.sent, sent, "run {run}");
    }
    red_again(cx, &scene, &root, number, 4, "error: the fourth");
    looks_again(cx, &scene, &root);

    assert_eq!(said(&view_of_loop(cx, &scene, &root)), "Stopped: 3 of 3 tries used");
    let record = record_of(cx, &scene, &root);
    assert_eq!((record.fix_stop.clone(), record.tries.sent), (Some(Reason::Cap), 3));
    assert_eq!(asks_in(&typed(cx, &scene)), 3, "three lines were typed, one for each try, and no fourth");
    let all = text_of(&typed(cx, &scene));
    for n in 1..=3 {
        assert_eq!(all.matches(&format!("(try {n} of 3)")).count(), 1, "try {n} is said once");
    }
    assert!(gh.merges().is_empty(), "fixing is not merging");
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_tries_are_kept_for_the_pull_request_and_a_restart_gives_none_more(cx: &mut TestAppContext) {
    let (_gh, repo) = (StandIn::new("send_kept"), project("send_kept"));
    let scene = agent_in_its_screen(cx, &repo, "claude", &["claude"], CLAUDE_EMPTY);
    hooks_say(cx, &scene, Some(AgentState::Done));
    // What the file of the loop says of this pull request when the window starts: two tries were used, by a Thread or by an agent in its own screen.
    let number = number_of(55);
    let url = pr(number, vec![]).url;
    let mut kept = Record::default();
    kept.tries.sent = 2;
    store::save(&url, &kept).expect("the file of the loop is written");

    let (root, line) = fix_turned_on(cx, &scene, number);
    assert_eq!(line, "Looking after it: try 3 of 3, waiting for the agent to finish");
    assert!(text_of(&typed(cx, &scene)).contains("(try 3 of 3)"));
    assert_eq!(store::load(&url).tries.sent, 3, "kept for the pull request, not for the pane");

    // A fourth failure is not asked.
    red_again(cx, &scene, &root, number, 2, "error: the next");
    looks_again(cx, &scene, &root);
    assert_eq!(said(&view_of_loop(cx, &scene, &root)), "Stopped: 3 of 3 tries used");
    assert_eq!(asks_in(&typed(cx, &scene)), 1, "only the third was typed in this window");
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn new_review_comments_are_asked_in_one_line_that_names_the_command_and_not_what_was_written(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("send_comments"), project("send_comments"));
    let scene = agent_in_its_screen(cx, &repo, "claude", &["claude"], CLAUDE_EMPTY);
    hooks_say(cx, &scene, Some(AgentState::Done));
    let green = pr(number_of(56), vec![check("build", CheckState::Passed)]);
    let root = tell(cx, &scene, green.clone());
    cx.update(|cx| {
        scene.workspace.update(cx, |ws, _| {
            ws.loop_load(&root, &green);
            let looking = ws.loop_mut(&root).expect("the folder is followed");
            // The first look at the reviewers was made (what stood there then is not new), and one comment came after it.
            looking.record.tries.looked = true;
            looking.comments = Some(Comments {
                at: Instant::now(),
                hashes: vec![comment_hash("a reviewer", None, None, "please rename x")],
                text: Some("A reviewer wrote: please rename x.".to_string()),
            });
        })
    });
    turn(cx, &scene, &root, Which::Fix, true);

    assert_eq!(said(&view_of_loop(cx, &scene, &root)), "Looking after it: try 1 of 3, waiting for the agent to finish");
    let said = typed(cx, &scene);
    assert_eq!(said.len(), 1, "{said:?}");
    let text = String::from_utf8(said[0].clone()).expect("words");
    assert!(!text.contains(['\r', '\n']), "ONE line: {text:?}");
    assert!(text.contains("New review comments are open. Run `cursio git pr-comments` to read them"), "{text}");
    assert!(!text.contains("please rename x"), "what a reviewer wrote is read by the agent with the command, not typed by the loop: {text}");
    assert!(gh.merges().is_empty(), "fixing is not merging");
    let _ = fs::remove_dir_all(&repo);
}
