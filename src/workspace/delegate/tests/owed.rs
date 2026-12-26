//! A conversation that is open again in a Thread of its own (`workspace/delegate.rs`, `delegate_thread_told`): the Thread that held it before is gone, and with it what was tied to it, so the new
//! one is looked at for the results that the conversation is owed and for the helpers that it handed work to, as a Thread is when Cursio starts. A helper whose Thread says its conversation after
//! the Thread that handed its work out did is tied to it and looked after all the same. A real window of GPUI's test platform; the assistants and the tasks are kept in files of the test's own; the
//! agents that do the work are stand-ins that write down what they were asked (`Wires`), so that no agent is started, no account is read and nothing is sent anywhere.

use super::*;
use std::collections::HashSet;

#[path = "../../last_turn/receipts.rs"]
mod receipts;

// Numbers that no other test gives a pane.
const REOPENED: PaneId = 9885;
const STRANGER: PaneId = 9886;
const TWICE: PaneId = 9887;
const HELPER_AGAIN: PaneId = 9888;
const HOLDER: PaneId = 9889;

/// One notice as the door was asked to tell it, and whether the conversation was open to be told.
#[derive(Clone)]
struct Tried {
    to: Caller,
    task: OperationId,
    title: String,
    key: String,
    kind: ReportKind,
    text: String,
    cut: bool,
    link: Link,
    open: bool,
}

impl Tried {
    /// What the window would be asked, as the way to it asks it.
    fn job(&self) -> TellJob {
        TellJob {
            to: self.to.clone(),
            task: self.task.clone(),
            title: self.title.clone(),
            key: self.key.clone(),
            kind: self.kind,
            text: self.text.clone(),
            cut: self.cut,
            link: self.link.clone(),
        }
    }
}

/// The doors of the world, with a way to the conversations that only those that are open go through, as the window's own is (`delegate_tell_here`): a result is told to a conversation that is open,
/// and is refused, for certain, by one that is not. What the door was asked to tell is written down.
struct Gate {
    wires: Arc<Wires>,
    open: Mutex<HashSet<String>>,
    tries: Mutex<Vec<Tried>>,
}

impl Gate {
    /// The conversation `session` is held by a Thread of the window, or is not.
    fn hold(&self, session: &str, open: bool) {
        let mut held = lock(&self.open);
        if open {
            held.insert(session.to_string());
        } else {
            held.remove(session);
        }
    }

    /// Each notice that was told, in the order that they came: the conversation, the key that it is known by, and whether the conversation was open.
    fn tries(&self) -> Vec<(String, String, bool)> {
        lock(&self.tries).iter().map(|one| (one.to.thread.clone(), one.key.clone(), one.open)).collect()
    }

    /// The notice that a conversation that was open took.
    fn taken(&self) -> Option<Tried> {
        lock(&self.tries).iter().find(|one| one.open).cloned()
    }
}

impl Starter for Gate {
    fn computer(&self) -> &str {
        self.wires.computer()
    }

    fn start(&self, request: &StartRequest<'_>) -> Result<Started, Failed> {
        self.wires.start(request)
    }

    fn stop(&self, request: &StopRequest<'_>) -> Result<(), Failed> {
        self.wires.stop(request)
    }
}

impl Parent for Gate {
    fn tell(&self, notice: &Notice<'_>) -> Result<String, Failed> {
        let open = lock(&self.open).contains(&notice.to.thread);
        lock(&self.tries).push(Tried {
            to: notice.to.clone(),
            task: notice.task.clone(),
            title: notice.title.to_string(),
            key: notice.key.to_string(),
            kind: notice.kind,
            text: notice.text.to_string(),
            cut: notice.cut,
            link: notice.link.clone(),
            open,
        });
        if open { self.wires.tell(notice) } else { Err(Failed::Nothing("The Thread that handed it over is not open here".to_string())) }
    }
}

impl Finder for Gate {
    fn find(&self, lookup: &Lookup<'_>) -> Found {
        self.wires.find(lookup)
    }
}

impl Spend for Gate {
    fn over(&self, folder: &Path) -> Option<String> {
        self.wires.over(folder)
    }
}

/// The doors of the world are put in the place of the window's own, with the conversation of Mira's Thread open.
fn gate(cx: &mut TestAppContext, world: &World) -> Arc<Gate> {
    let gate = Arc::new(Gate { wires: world.wires.clone(), open: Mutex::new(HashSet::from([world.session()])), tries: Mutex::new(Vec::new()) });
    let doors: Arc<dyn Doors> = gate.clone();
    cx.update(|cx| world.ws.update(cx, |ws, _| ws.delegate.doors = Some(doors)));
    gate
}

/// Time goes by for the looks that the window makes at the Threads of its tasks, and for what comes of them.
fn later(cx: &mut TestAppContext, world: &World) {
    for _ in 0..4 {
        settle(cx, world.handle);
    }
}

/// The tab of the Thread in `pane` is closed, as a person closes it.
fn close(cx: &mut TestAppContext, world: &World, pane: PaneId) {
    with(cx, world.handle, &world.ws, |ws, window, cx| ws.close_pane_by_id(pane, window, cx));
    later(cx, world);
}

/// A Thread is opened in a tab of its own for the conversation `session` of the agent `who`, as a tab that was closed is opened again, and says its conversation.
fn open_again(cx: &mut TestAppContext, world: &World, pane: PaneId, who: &str, session: &str) {
    let root = world.root.clone();
    with(cx, world.handle, &world.ws, |ws, window, cx| {
        tab_of(ws, &[pane], "opened-again", window, cx);
        ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.cwd = Some(root));
    });
    let hello = Event::Hello { who: who.into(), cwd: world.root.to_string_lossy().into_owned(), ready: true, session: Some(session.to_string()) };
    hears(cx, world, pane, &[Event::Reset, hello]);
    later(cx, world);
}

/// The Thread of a helper works and ends its turn well, as its session would tell it.
fn finishes(cx: &mut TestAppContext, world: &World, pane: PaneId, words: &str) {
    let told = [
        Event::User { text: "go".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Said { text: words.into(), fresh: true },
        Event::Done { how: How::Fine, words: String::new(), secs: 1 },
    ];
    hears(cx, world, pane, &told);
    later(cx, world);
}

/// Cursio starts again: the window knows nothing of what it looked at or after, and the records are what there is.
fn forget(cx: &mut TestAppContext, world: &World) {
    cx.update(|cx| {
        world.ws.update(cx, |ws, _| {
            let (stores, doors, health) = (ws.delegate.stores.clone(), ws.delegate.doors.clone(), ws.delegate.health.clone());
            let mut fresh = Delegate::new(stores.people.clone());
            fresh.stores = stores;
            fresh.doors = doors;
            fresh.health = health;
            ws.delegate = fresh;
        })
    });
}

/// The pane of the Thread that the helper in `pane` is tied to.
fn parent_of(cx: &mut TestAppContext, world: &World, pane: PaneId) -> Option<PaneId> {
    cx.update(|cx| world.ws.read(cx).session.parent_pane(pane))
}

/// The Threads that are looked after, and whether the look at each is over.
fn watched(cx: &mut TestAppContext, world: &World) -> Vec<(PaneId, bool)> {
    cx.update(|cx| world.ws.read(cx).delegate.live.iter().map(|one| (one.pane, one.ended)).collect())
}

/// How many rows of results of helpers the Thread in `pane` holds.
fn reports_in(cx: &mut TestAppContext, world: &World, pane: PaneId) -> usize {
    items_of(cx, world, pane).iter().filter(|item| matches!(item, Item::Report { .. })).count()
}

#[gpui_kit::test]
fn a_result_owed_to_a_thread_that_was_closed_is_told_once_when_that_conversation_is_open_again_in_a_thread_of_its_own(cx: &mut TestAppContext) {
    let world = world(cx, "delegate-owed-again");
    let gate = gate(cx, &world);
    let session = world.session();
    // Session ids can repeat across agents. The lookup must record both parts of the address.
    assert!(cx.update(|cx| world.ws.read(cx).delegate.told.values().any(|known| known.session == session && known.provider == "claude")), "the conversation was looked at when its Thread first said it");
    let op = begin_by_press(cx, &world, "Check the parser");
    let key = OperationId::try_from(op.clone()).expect("the id of a task").report_key(0);
    assert_eq!(parent_of(cx, &world, CHILD), Some(MINE), "the Thread of the work is a helper of the Thread that handed it over");

    // The person closes the Thread of the assistant while the work goes on. The helper ends, nobody holds the conversation to be told, and the result is kept: it is owed.
    gate.hold(&session, false);
    close(cx, &world, MINE);
    finishes(cx, &world, CHILD, "Three inputs fail.");
    let task = task_of(&world, &op);
    assert_eq!((task.phase, task.delivery.clone()), (Phase::Ended, Delivery::Owed), "a result for a conversation that is closed is owed");
    assert_eq!(gate.tries(), vec![(session.clone(), key.clone(), false)], "it was tried once, and the conversation was not open");
    assert!(world.wires.told().is_empty(), "and nothing was told");

    // A Thread of another conversation opens (a new one with the same assistant is that too: a result is owed to the conversation that handed the work out, whoever else talks with the assistant):
    // what is owed to Mira's is not its to take, and nothing is tried for it.
    open_again(cx, &world, STRANGER, "Claude Code", &format!("{}-stranger", world.tag));
    assert_eq!(gate.tries().len(), 1, "no result is told for a conversation that did not hand the work out");
    assert_eq!(task_of(&world, &op).delivery, Delivery::Owed, "it is still owed");

    // Mira's conversation is open again, in a Thread that is not the one that was closed. The result is told to it, once, and the helper is a helper of it.
    gate.hold(&session, true);
    open_again(cx, &world, REOPENED, "Claude Code", &session);
    assert_eq!(gate.tries(), vec![(session.clone(), key.clone(), false), (session.clone(), key.clone(), true)], "told when the conversation was open again, under the key of that round");
    let task = task_of(&world, &op);
    assert!(matches!(task.delivery, Delivery::Delivered { .. }), "{:?}", task.delivery);
    let told = world.wires.told();
    assert_eq!((told.len(), told[0].title.as_str(), told[0].kind, told[0].text.as_str()), (1, "Check the parser", ReportKind::Result, "Three inputs fail."), "{told:?}");
    assert_eq!(parent_of(cx, &world, CHILD), Some(REOPENED), "the helper is a helper of the Thread that holds the conversation now");

    // Another Thread that says the same conversation tells nothing more: a result is told once.
    open_again(cx, &world, TWICE, "Claude Code", &session);
    assert_eq!(gate.tries().len(), 2, "a result that was told is not told again");
    assert_eq!(world.wires.told().len(), 1);
}

#[gpui_kit::test]
fn what_the_door_was_asked_to_tell_is_one_row_in_the_thread_that_holds_the_conversation_now_and_in_no_other(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let world = world(cx, "delegate-owed-row");
    let gate = gate(cx, &world);
    let session = world.session();
    let op = begin_by_press(cx, &world, "Check the parser");
    gate.hold(&session, false);
    close(cx, &world, MINE);
    finishes(cx, &world, CHILD, "Three inputs fail.");
    let owed = lock(&gate.tries).first().expect("the result waits for Mira").job();
    let unknown = Event::Hello { who: "UnknownProvider1762".into(), cwd: world.root.to_string_lossy().into_owned(), ready: true, session: Some(session.clone()) };
    hears(cx, &world, OTHER, &[Event::Reset, unknown]);
    with(cx, world.handle, &world.ws, |ws, _, cx| {
        assert_eq!(ws.delegate_pane_of(&session, "claude", cx), None);
        assert_eq!(ws.assistant_holder(&session, "claude", cx), Err(()));
        assert!(matches!(ws.delegate_tell_here(&owed, cx), Err(Failed::Nothing(_))));
    });
    // Bo's agent repeats Mira's session while her own tab is closed. Bo may neither act as Mira nor receive her result.
    let bo = world.stores.people.create(Draft { talks: seat("claude"), ..of_project("Bo", &world.root.to_string_lossy()) }).expect("Bo");
    with(cx, world.handle, &world.ws, |ws, _, _| ws.wait_for_test_assistant(OTHER, bo.clone(), &world.root));
    // Until the expected agent speaks, even a fresh id must not be saved under Bo or expose his memory.
    for who in ["UnknownProvider1762", "Codex"] {
        let unexpected = Event::Hello { who: who.into(), cwd: world.root.to_string_lossy().into_owned(), ready: true, session: Some("wrong-agent".into()) };
        hears(cx, &world, OTHER, &[Event::Reset, unexpected]);
        with(cx, world.handle, &world.ws, |ws, _, cx| {
            ws.assistant_thread_told(OTHER, cx);
            let people = world.stores.people.read();
            assert!(people.get(&bo).unwrap().bindings.is_empty());
            assert!(ws.assistant_waits_for_tie(OTHER));
            assert!(ws.tie_of_pane(OTHER, &people, cx).is_none());
        });
    }
    let hello = |name: &str| Event::Hello { who: "Claude Code".into(), cwd: world.root.to_string_lossy().into_owned(), ready: true, session: Some(name.to_string()) };
    hears(cx, &world, OTHER, &[Event::Reset, hello(&session)]);
    with(cx, world.handle, &world.ws, |ws, _, cx| {
        ws.assistant_thread_told(OTHER, cx);
        assert!(ws.assistant_waits_for_tie(OTHER));
        assert!(ws.delegate_caller(OTHER, cx).is_err());
        assert!(matches!(ws.delegate_tell_here(&owed, cx), Err(Failed::Nothing(_))));
    });
    assert_eq!(reports_in(cx, &world, OTHER), 0);
    hears(cx, &world, OTHER, &[Event::Reset, hello("bo-only")]);
    with(cx, world.handle, &world.ws, |ws, _, cx| {
        ws.assistant_thread_told(OTHER, cx);
        assert_eq!(ws.delegate_caller(OTHER, cx).expect("Bo now has a conversation").1.thread, "bo-only");
    });
    gate.hold(&session, true);
    open_again(cx, &world, HOLDER, "Claude Code", &session);
    let job = gate.taken().expect("the result was told to the conversation that is open again").job();
    assert_eq!(job.task.to_string(), op, "it is the notice of the task that handed the work out, as it was asked for");

    // The window is asked the same, and shows it where the conversation is: once, in the Thread of its own, with the helper that did the work.
    let shown = with(cx, world.handle, &world.ws, |ws, _, cx| ws.delegate_tell_here(&job, cx));
    assert!(shown.is_ok(), "{shown:?}");
    later(cx, &world);
    let rows = items_of(cx, &world, HOLDER);
    assert!(
        rows.iter().filter(|item| matches!(item, Item::Report { pane, name, said, .. } if *pane == CHILD && name == "Check the parser" && said.contains("Three inputs fail"))).count() == 1,
        "one row in the Thread that holds the conversation: {rows:?}"
    );
    for other in [CHILD, SECOND, OTHER] {
        assert_eq!(reports_in(cx, &world, other), 0, "none in a Thread that is not the conversation's ({other})");
    }
    let again = with(cx, world.handle, &world.ws, |ws, _, cx| ws.delegate_tell_here(&job, cx));
    assert_eq!(again, shown, "the same notice is the same row");
    assert_eq!(reports_in(cx, &world, HOLDER), 1, "and is not shown twice");
}

#[gpui_kit::test]
fn a_helper_whose_thread_says_its_conversation_after_the_one_that_handed_the_work_out_is_tied_to_it_and_looked_after(cx: &mut TestAppContext) {
    let world = world(cx, "delegate-owed-helper");
    let gate = gate(cx, &world);
    let session = world.session();
    let op = begin_by_press(cx, &world, "Check the parser");
    let key = OperationId::try_from(op.clone()).expect("the id of a task").report_key(0);

    // Cursio starts again with the Thread of the helper not up yet when the Thread of the assistant says its conversation (the Thread of the helper is closed here, and comes up below): there is
    // nothing to tie and nothing to look after, and the task is not said to be over for that.
    forget(cx, &world);
    close(cx, &world, CHILD);
    with(cx, world.handle, &world.ws, |ws, window, cx| ws.delegate_thread_told(MINE, window, cx));
    later(cx, &world);
    assert!(watched(cx, &world).is_empty(), "no Thread of a task is open to be looked after");
    assert_eq!(task_of(&world, &op).phase, Phase::Running, "the task goes on");

    // The Thread of the helper comes up and says its conversation: it is a helper of the Thread that handed the work out, and it is looked after.
    open_again(cx, &world, HELPER_AGAIN, "Codex", "child-1");
    assert_eq!(parent_of(cx, &world, HELPER_AGAIN), Some(MINE), "tied to the Thread that handed its work out");
    assert_eq!(watched(cx, &world), vec![(HELPER_AGAIN, false)], "looked after");
    assert_eq!(parent_of(cx, &world, OTHER), None, "a Thread that is no helper of any task is tied to nothing");

    // So its end is seen, and told to the conversation that handed the work out, once.
    finishes(cx, &world, HELPER_AGAIN, "All of it parses.");
    assert_eq!(gate.tries(), vec![(session, key, true)], "told once, to the conversation that was open");
    assert_eq!((task_of(&world, &op).phase, world.wires.told().len()), (Phase::Ended, 1));
}

#[gpui_kit::test]
fn a_finished_task_reopened_before_its_parent_is_still_a_child_only_for_its_own_agent(cx: &mut TestAppContext) {
    use crate::workspace::attended_front::Began;

    let world = world(cx, "delegate-ended-origin");
    let gate = gate(cx, &world);
    let op = begin_by_press(cx, &world, "Check the parser");
    finishes(cx, &world, CHILD, "All of it parses.");
    assert_eq!(task_of(&world, &op).phase, Phase::Ended);
    assert_eq!(gate.tries().len(), 1);
    close(cx, &world, CHILD);
    close(cx, &world, MINE);
    forget(cx, &world);

    open_again(cx, &world, HELPER_AGAIN, "Codex", "child-1");
    assert_eq!(parent_of(cx, &world, HELPER_AGAIN), None);
    assert_eq!(cx.update(|cx| world.ws.read(cx).began(HELPER_AGAIN)), Began::Child);
    open_again(cx, &world, STRANGER, "Claude Code", "child-1");
    assert_eq!(cx.update(|cx| world.ws.read(cx).began(STRANGER)), Began::Person);
    assert!(watched(cx, &world).is_empty());
    assert_eq!(gate.tries().len(), 1);
    assert_eq!(world.wires.begun().len(), 1);
}
