//! Which pane the loop asks, and how it reads that pane, row by row (build143 t1): a Thread that is at rest, at work, asking, not up, over,
//! whose power moved or whose field holds words; a Terminal pane with an agent in it; a Terminal pane with a shell in it; and a branch with
//! no pane at all. What each says is what the person reads under the switches. The windows are those of `run_window_tests`, and so is the
//! stand-in `gh`: nothing real is run.

use super::*;
use crate::chat::{AskKind, Choose, Event, How, Setting};

/// What the loop reads of the pane `PANE` as it stands, with the power as the loop kept it (none: not kept).
fn read(cx: &mut TestAppContext, scene: &Scene, power: Option<&Power>) -> (Agent, bool) {
    cx.update(|cx| scene.workspace.read(cx).loop_agent_of(Some(PANE), power, cx))
}

/// The pane `PANE` hears these of its conversation.
fn hear(cx: &mut TestAppContext, scene: &Scene, events: &[Event]) {
    cx.update(|cx| {
        let terminal = scene.workspace.read(cx).panes[&PANE].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(events, cx));
    });
    cx.run_until_parked();
}

fn asks() -> Event {
    Event::Ask { id: 1, what: AskKind::Permission, title: "Run the tests?".into(), details: Vec::new(), offers: vec!["Allow".into(), "Deny".into()], shape: Default::default() }
}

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
fn line_after(cx: &mut TestAppContext, name: &str, test: u64, before: impl FnOnce(&mut TestAppContext, &Scene)) -> String {
    let (_gh, repo) = (StandIn::new(name), project(name));
    let scene = scene(cx, &repo, true);
    before(cx, &scene);
    let (_, line) = fix_turned_on(cx, &scene, number_of(test));
    let _ = fs::remove_dir_all(&repo);
    line
}

#[gpui_kit::test]
fn a_thread_is_read_by_how_it_stands_idle_busy_asking_over_and_by_the_words_in_its_field(cx: &mut TestAppContext) {
    let (_gh, repo) = (StandIn::new("seat_thread"), project("seat_thread"));
    let scene = scene(cx, &repo, true);

    assert_eq!(read(cx, &scene, None), (Agent::Idle, false), "at rest, and nobody is writing");

    hear(cx, &scene, &[Event::Started, Event::Working { doing: Some("Running tests".into()), secs: 3 }]);
    assert_eq!(read(cx, &scene, None), (Agent::Busy, false), "at work: it is never interrupted");
    hear(cx, &scene, &[Event::Done { how: How::Fine, words: "Done".into(), secs: 4 }]);
    assert_eq!(read(cx, &scene, None), (Agent::Idle, false), "its turn is over");

    hear(cx, &scene, &[asks()]);
    assert_eq!(read(cx, &scene, None), (Agent::Busy, false), "it waits for the person's answer: the loop never answers for them");
    hear(cx, &scene, &[Event::Answered { id: 1, label: None, ok: true }]);
    assert_eq!(read(cx, &scene, None), (Agent::Idle, false));

    // The person has words in the Thread's field that they have not sent: the agent is idle, and the loop waits for the person.
    let chat = cx.update(|cx| scene.workspace.read(cx).panes[&PANE].chat.clone()).expect("the pane shows a Thread");
    cx.update_window(scene.handle, |_, window, cx| chat.update(cx, |chat, cx| chat.type_text("half a thought", window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert_eq!(read(cx, &scene, None), (Agent::Idle, true), "words in the field are the person's");

    // The power: what the Thread's agent may do unasked, as the loop kept it, against what it says now.
    hear(cx, &scene, &[mode("default")]);
    let kept = cx.update(|cx| scene.workspace.read(cx).loop_power_of(PANE, cx)).expect("a Thread says its power");
    assert_eq!(read(cx, &scene, Some(&kept)).0, Agent::Idle, "the same mode: the same power");
    hear(cx, &scene, &[mode("bypass")]);
    assert_eq!(read(cx, &scene, Some(&kept)).0, Agent::Changed, "a mode that moved either way is a power that moved");

    hear(cx, &scene, &[Event::Over]);
    assert_eq!(read(cx, &scene, None), (Agent::Gone, false), "its program has ended");
    let _ = fs::remove_dir_all(&repo);
}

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

#[gpui_kit::test]
fn a_branch_whose_folder_has_no_pane_has_no_agent_and_a_thread_of_another_folder_is_never_asked(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("seat_none"), project("seat_none"));
    // The Thread of the scene is in `repo`; the pull request below is of ANOTHER folder, which no pane is in.
    let scene = scene(cx, &repo, true);
    let other = project("seat_none_other").canonicalize().expect("the folder is there");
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
