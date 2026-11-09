//! Which pane the loop asks, and how it reads that pane, row by row (build143 t1): a Thread that is at rest, at work, asking, not up, over,
//! whose power moved or whose field holds words; a Terminal pane with an agent in it; a Terminal pane with a shell in it; and a branch with
//! no pane at all. What each says is what the person reads under the switches. The windows are those of `run_window_tests`, and so is the
//! stand-in `gh`: nothing real is run.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::chat::{AskKind, Choose, Event, Setting};
#[cfg(unix)]
use crate::chat::How;
#[cfg(unix)]
use crate::workspace::pr_loop::terminal_agent;

/// What the loop reads of the pane `PANE` as it stands, with the power as the loop kept it (none: not kept).
#[cfg(unix)]
fn read(cx: &mut TestAppContext, scene: &Scene, power: Option<&Power>) -> (Agent, Typing) {
    cx.update(|cx| scene.workspace.read(cx).loop_agent_of(Some(PANE), power, None, cx))
}

/// The pane `PANE` hears these of its conversation.
#[cfg(unix)]
fn hear(cx: &mut TestAppContext, scene: &Scene, events: &[Event]) {
    cx.update(|cx| {
        let terminal = scene.workspace.read(cx).panes[&PANE].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(events, cx));
    });
    cx.run_until_parked();
}

#[cfg(unix)]
fn asks() -> Event {
    Event::Ask { id: 1, what: AskKind::Permission, title: "Run the tests?".into(), details: Vec::new(), offers: vec!["Allow".into(), "Deny".into()], shape: Default::default() }
}

#[cfg(unix)]
fn mode(current: &str) -> Event {
    let choice = |value: &str| Choose { value: value.into(), name: value.into(), note: String::new(), group: String::new() };
    Event::Settings {
        items: vec![Setting {
            id: "mode".into(),
            name: "Mode".into(),
            category: "mode".into(),
            current: current.into(),
            choices: vec![choice("default"), choice("bypass")],
            note: String::new(),
        }],
    }
}

/// The words under the switches when fixing is turned on for a red pull request of the folder of `PANE`, after `before` has set the pane up.
#[cfg(unix)]
fn line_after(cx: &mut TestAppContext, name: &str, test: u64, before: impl FnOnce(&mut TestAppContext, &Scene)) -> String {
    let (_gh, repo) = (StandIn::new(name), project(name));
    let scene = scene(cx, &repo, true);
    before(cx, &scene);
    let (_, line) = fix_turned_on(cx, &scene, number_of(test));
    let _ = fs::remove_dir_all(&repo);
    line
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_thread_is_read_by_how_it_stands_idle_busy_asking_over_and_by_the_words_in_its_field(cx: &mut TestAppContext) {
    let (_gh, repo) = (StandIn::new("seat_thread"), project("seat_thread"));
    let scene = scene(cx, &repo, true);

    assert_eq!(read(cx, &scene, None), (Agent::Idle, Typing::No), "at rest, and nobody is writing");

    hear(cx, &scene, &[Event::Started, Event::Working { doing: Some("Running tests".into()), secs: 3 }]);
    assert_eq!(read(cx, &scene, None), (Agent::Busy, Typing::No), "at work: it is never interrupted");
    hear(cx, &scene, &[Event::Done { how: How::Fine, words: "Done".into(), secs: 4 }]);
    assert_eq!(read(cx, &scene, None), (Agent::Idle, Typing::No), "its turn is over");

    hear(cx, &scene, &[asks()]);
    assert_eq!(read(cx, &scene, None), (Agent::Busy, Typing::No), "it waits for the person's answer: the loop never answers for them");
    hear(cx, &scene, &[Event::Answered { id: 1, label: None, ok: true }]);
    assert_eq!(read(cx, &scene, None), (Agent::Idle, Typing::No));

    // The person has words in the Thread's field that they have not sent: the agent is idle, and the loop waits for the person.
    let chat = cx.update(|cx| scene.workspace.read(cx).panes[&PANE].chat.clone()).expect("the pane shows a Thread");
    cx.update_window(scene.handle, |_, window, cx| chat.update(cx, |chat, cx| chat.type_text("half a thought", window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert_eq!(read(cx, &scene, None), (Agent::Idle, Typing::Thread), "words in the field are the person's");

    // The power: what the Thread's agent may do unasked, as the loop kept it, against what it says now.
    hear(cx, &scene, &[mode("default")]);
    let kept = cx.update(|cx| scene.workspace.read(cx).loop_power_of(PANE, cx)).expect("a Thread says its power");
    assert_eq!(read(cx, &scene, Some(&kept)).0, Agent::Idle, "the same mode: the same power");
    hear(cx, &scene, &[mode("bypass")]);
    assert_eq!(read(cx, &scene, Some(&kept)).0, Agent::Changed, "a mode that moved either way is a power that moved");

    hear(cx, &scene, &[Event::Over]);
    assert_eq!(read(cx, &scene, None), (Agent::Gone, Typing::No), "its program has ended");
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_words_under_the_switches_follow_the_thread_at_work_over_and_with_words_in_its_field(cx: &mut TestAppContext) {
    // At work: the loop waits and nothing is stopped.
    let working = line_after(cx, "seat_line_work", 12, |cx, scene| hear(cx, scene, &[Event::Started, Event::Working { doing: None, secs: 1 }]));
    assert_eq!(working, "Looking after it: waiting for the agent to finish");
    // Asking: the same.
    let asking = line_after(cx, "seat_line_ask", 13, |cx, scene| hear(cx, scene, &[asks()]));
    assert_eq!(asking, "Looking after it: waiting for the agent to finish");
    // Over: it is a Thread that is gone.
    let over = line_after(cx, "seat_line_over", 14, |cx, scene| hear(cx, scene, &[Event::Over]));
    assert_eq!(over, "Stopped: the agent of this Thread is gone");
    // Words in the field: the loop waits for the person and says so.
    let typing = line_after(cx, "seat_line_type", 15, |cx, scene| {
        let chat = cx.update(|cx| scene.workspace.read(cx).panes[&PANE].chat.clone()).expect("the pane shows a Thread");
        cx.update_window(scene.handle, |_, window, cx| chat.update(cx, |chat, cx| chat.type_text("half a thought", window, cx))).expect("the window is open");
        cx.run_until_parked();
    });
    assert_eq!(typing, "Looking after it: waiting, you are typing in the Thread");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_branch_whose_folder_has_no_pane_has_no_agent_and_a_thread_of_another_folder_is_never_asked(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("seat_none"), project("seat_none"));
    // The Thread of the scene is in `repo`; the pull request below is of ANOTHER folder, which no pane is in.
    let scene = scene(cx, &repo, true);
    let other = crate::os_fs::canonical(&project("seat_none_other")).expect("the folder is there");
    let red = pr(number_of(16), vec![check("build", CheckState::Failed)]);
    cx.update(|cx| {
        scene.workspace.update(cx, |ws, cx| {
            let mut folder = Folder::new(Some("feature".to_string()));
            folder.pr = Some(Ok(Some(red.clone())));
            folder.graph = Some(Ok(graph()));
            ws.files.card.ship.folders.insert(other.clone(), folder);
            cx.notify();
        })
    });
    read_red(cx, &scene, &other, &red, "error: it broke");

    turn(cx, &scene, &other, Which::Fix, true);

    assert_eq!(cx.update(|cx| scene.workspace.read(cx).files.card.ship.folders[&other].looking.pane), None, "a Thread that is not the branch's own is not the one asked");
    assert_eq!(said(&view_of_loop(cx, &scene, &other)), "Stopped: the agent of this Thread is gone");
    let typed = cx.update(|cx| scene.workspace.read(cx).panes[&PANE].terminal.read(cx).written_bytes());
    assert!(typed.is_empty(), "nothing was said to the Thread of the other folder: {typed:?}");
    assert!(gh.merges().is_empty(), "fixing is not merging");
    let _ = fs::remove_dir_all(&repo);
    let _ = fs::remove_dir_all(&other);
}

// ---- the agent of a Task that runs in its own screen is found (build143 t2) --------------------------------------------------------------

/// Which pane the loop of the folder asks, and how it is seated, as the loop kept them.
#[cfg(unix)]
fn asked(cx: &mut TestAppContext, scene: &Scene, root: &Path) -> (Option<PaneId>, Option<Seated>) {
    cx.update(|cx| {
        let looking = &scene.workspace.read(cx).files.card.ship.folders[root].looking;
        (looking.pane, looking.seated)
    })
}

/// What the pane `id` was given to hear from the loop: nothing is typed into a pane that the loop only looks at.
#[cfg(unix)]
fn typed_into(cx: &mut TestAppContext, scene: &Scene, id: PaneId) -> Vec<Vec<u8>> {
    cx.update(|cx| scene.workspace.read(cx).panes[&id].terminal.read(cx).written_bytes())
}

/// The loop looks at the folder once more, as the timer or a poll would have it do.
#[cfg(unix)]
fn look_again(cx: &mut TestAppContext, scene: &Scene, root: &Path) {
    cx.update(|cx| scene.workspace.update(cx, |ws, cx| ws.loop_look(root, cx)));
    cx.run_until_parked();
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_thread_of_the_branch_wins_over_a_terminal_agent_that_has_the_lower_number_and_the_focus(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("seat_thread_first"), project("seat_thread_first"));
    // Pane 70 has an agent in its own screen, and holds the focus (the first pane of a tab does); pane 71 is a Thread of the same branch.
    let scene = seated_in(cx, vec![(70, Seat::Terminal(Some("claude")), repo.clone()), (PANE, Seat::Thread { ready: true }, repo.clone())]);
    let (root, _) = fix_turned_on(cx, &scene, number_of(20));

    assert_eq!(asked(cx, &scene, &root), (Some(PANE), Some(Seated::Thread)), "the Thread is asked, as it was before Terminal agents were looked for");
    assert!(typed_into(cx, &scene, 70).is_empty(), "nothing was typed into the pane of the Terminal agent");
    assert!(gh.merges().is_empty(), "fixing is not merging");
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn of_two_terminal_agents_of_the_branch_the_lowest_pane_is_asked_and_it_stays_while_it_fits(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("seat_two_agents"), project("seat_two_agents"));
    // The focus is in a shell (the first pane of the tab), which is never asked. The agents are listed by pane 73 first, then 72.
    let scene = seated_in(
        cx,
        vec![
            (PANE, Seat::Terminal(Some("zsh")), repo.clone()),
            (73, Seat::Terminal(Some("claude")), repo.clone()),
            (72, Seat::Terminal(Some("codex")), repo.clone()),
        ],
    );
    let (root, _) = fix_turned_on(cx, &scene, number_of(21));
    assert_eq!(asked(cx, &scene, &root), (Some(72), Some(Seated::Terminal)), "the lowest number of the agents of the branch, and the shell in front is none");

    // The focus moves to the other agent: the pane that was given stays while it fits.
    cx.update(|cx| scene.workspace.update(cx, |ws, _| ws.tabs[0].focused = 73));
    look_again(cx, &scene, &root);
    assert_eq!(asked(cx, &scene, &root).0, Some(72), "the given pane stays");

    for id in [PANE, 72, 73] {
        assert!(typed_into(cx, &scene, id).is_empty(), "nothing is typed into pane {id}");
    }
    assert!(gh.merges().is_empty(), "fixing is not merging");
    let _ = fs::remove_dir_all(&repo);
}

/// b882: the loop asked ANY agent in a Terminal pane of the branch's folder once the Task's own agent was gone, so a second agent that somebody started
/// in the same folder (Codex beside the Task's Claude Code) was told the Task's checks. The loop keeps which agent it was turned on for (`Record::agent`)
/// and asks only a pane that holds that agent.
#[cfg(unix)]
#[gpui_kit::test]
fn another_agent_in_the_same_folder_is_not_the_agent_of_the_task_when_the_tasks_own_has_left(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("seat_other_agent"), project("seat_other_agent"));
    // The Task's agent is Claude Code in pane `PANE`, which holds the focus; pane 72 is Codex in the same folder, on the same branch.
    let scene = seated_in(cx, vec![(PANE, Seat::Terminal(Some("claude")), repo.clone()), (72, Seat::Terminal(Some("codex")), repo.clone())]);
    terminal_agent::set_test_words(PANE, Some(&["claude"]));
    terminal_agent::set_test_words(72, Some(&["codex"]));
    let (root, _) = fix_turned_on(cx, &scene, number_of(26));
    assert_eq!(asked(cx, &scene, &root), (Some(PANE), Some(Seated::Terminal)), "the focused agent is the one asked, and the loop keeps which agent it is");
    assert_eq!(record_of(cx, &scene, &root).agent.as_deref(), Some("claude"));

    // Claude Code ends and the shell of its pane is in front again: the Task's agent has left, and the Codex of the other pane is not it.
    cx.update(|cx| scene.workspace.update(cx, |ws, cx| ws.panes[&PANE].terminal.update(cx, |terminal, _| terminal.process = Some("zsh".to_string()))));
    look_again(cx, &scene, &root);

    assert_eq!(asked(cx, &scene, &root), (None, Some(Seated::Terminal)), "no pane is asked: the other agent is not the Task's, and the loop says the agent left");
    assert_eq!(said(&view_of_loop(cx, &scene, &root)), "Stopped: the agent is not in its Pane any more");
    for id in [PANE, 72] {
        assert!(typed_into(cx, &scene, id).is_empty(), "nothing is typed into pane {id}");
    }
    assert!(gh.merges().is_empty(), "fixing is not merging");
    terminal_agent::set_test_words(PANE, None);
    terminal_agent::set_test_words(72, None);
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_focused_terminal_agent_is_asked_when_none_was_given_as_a_focused_thread_is(cx: &mut TestAppContext) {
    let (_gh, repo) = (StandIn::new("seat_focused"), project("seat_focused"));
    // Both are agents of the branch; the focus is in the one with the higher number.
    let scene = seated_in(cx, vec![(73, Seat::Terminal(Some("claude")), repo.clone()), (PANE, Seat::Terminal(Some("codex")), repo.clone())]);
    let (root, _) = fix_turned_on(cx, &scene, number_of(22));
    assert_eq!(asked(cx, &scene, &root).0, Some(73), "the focused pane, as for Threads");
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_shell_in_the_branchs_folder_is_never_the_agent_whatever_it_said_before_and_an_agent_in_another_branch_is_not_the_branchs(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("seat_shell"), project("seat_shell"));
    // A shell in the folder whose hooks once said something (a stale status), and an agent that is on another branch of the folder's project.
    let scene = seated_in(cx, vec![(PANE, Seat::Terminal(Some("zsh")), repo.clone()), (72, Seat::Terminal(Some("claude")), repo.clone())]);
    cx.update(|cx| {
        scene.workspace.update(cx, |ws, cx| {
            let said = crate::wire::PaneStatus { state: crate::wire::AgentState::Done, message: None, serial: 1, task: None, activity: None, agent: None, subagents: Vec::new(), session: None, doing: None };
            ws.panes[&PANE].terminal.update(cx, |terminal, _| terminal.status = Some(said));
            let root = ws.panes[&PANE].project.as_ref().map(|project| project.root.clone()).expect("the folder is a project");
            ws.panes.get_mut(&72).expect("the pane").project = Some(projects::Found::new(root, Some("other".to_string())));
        })
    });
    let (root, line) = fix_turned_on(cx, &scene, number_of(23));

    assert_eq!(asked(cx, &scene, &root), (None, None), "no pane is asked: a shell is never an agent and the other pane is on another branch");
    assert_eq!(line, "Stopped: the agent of this Thread is gone");
    for id in [PANE, 72] {
        assert!(typed_into(cx, &scene, id).is_empty(), "nothing is typed into pane {id}");
    }
    assert!(gh.merges().is_empty(), "fixing is not merging");
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn an_agent_found_by_the_words_it_was_started_with_is_one_and_a_program_that_is_no_agent_is_not(cx: &mut TestAppContext) {
    let (_gh, repo) = (StandIn::new("seat_words"), project("seat_words"));
    // `python3` runs a script that is Codex under another name: the process says `python3`, and what runs under the shell says `codex`.
    // `less` is a program that is no agent, and nothing under its shell names one.
    let scene = seated_in(cx, vec![(PANE, Seat::Terminal(Some("less")), repo.clone()), (72, Seat::Terminal(Some("python3")), repo.clone())]);
    terminal_agent::set_test_words(72, Some(&["node", "/usr/local/bin/codex", "--model", "gpt-5"]));
    let (root, _) = fix_turned_on(cx, &scene, number_of(24));
    assert_eq!(asked(cx, &scene, &root), (Some(72), Some(Seated::Terminal)), "the agent that its start line names is the one, and `less` is not");
    terminal_agent::set_test_words(72, None);
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn an_agent_that_exits_and_leaves_the_shell_is_no_longer_asked_and_nothing_is_typed_into_the_shell(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("seat_exits"), project("seat_exits"));
    let scene = seated(cx, &repo, Seat::Terminal(Some("claude")));
    let (root, _) = fix_turned_on(cx, &scene, number_of(25));
    assert_eq!(asked(cx, &scene, &root), (Some(PANE), Some(Seated::Terminal)));

    // The agent ends, and the shell of the pane is in front again.
    cx.update(|cx| scene.workspace.update(cx, |ws, cx| ws.panes[&PANE].terminal.update(cx, |terminal, _| terminal.process = Some("zsh".to_string()))));
    look_again(cx, &scene, &root);

    assert_eq!(asked(cx, &scene, &root), (None, Some(Seated::Terminal)), "no pane to ask, and the loop remembers what it was: an agent in its own screen");
    assert!(typed_into(cx, &scene, PANE).is_empty(), "what is typed into a shell would run: nothing is");
    assert!(gh.merges().is_empty(), "fixing is not merging");
    let _ = fs::remove_dir_all(&repo);
}
