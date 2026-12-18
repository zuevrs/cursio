//! How the end of the Thread of a task is told when the Thread holds more than one turn (`workspace/delegate/last_turn.rs`): a turn that was begun after an earlier one ended and has no footer yet is not
//! over, a turn that was cut says what it had said and is no success, a turn that ended says its own words and never those of the turn before it, and the result is told once, to the Thread that handed the
//! work out. A real window of GPUI's test platform; the agents are stand-ins that write down what they were asked (`Wires`), so that no agent is started and nothing is sent anywhere.

use super::*;

/// What the first turn of a Thread says, and what the second says before it is cut and when it ends.
const FIRST: &str = "A: three inputs fail.";
const HALF: &str = "B: the long input is half read.";
const LAST: &str = "B: the long input fails too.";

/// The doors of the world that also write down whom each notice is told to and by which key.
struct Heard {
    wires: Arc<Wires>,
    sent: Mutex<Vec<(String, String)>>,
}

impl Heard {
    /// The Thread that each notice was told to, and the key that the notice is known by.
    fn sent(&self) -> Vec<(String, String)> {
        lock(&self.sent).clone()
    }
}

impl Starter for Heard {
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

impl Parent for Heard {
    fn tell(&self, notice: &Notice<'_>) -> Result<String, Failed> {
        lock(&self.sent).push((notice.to.thread.clone(), notice.key.to_string()));
        self.wires.tell(notice)
    }
}

impl Finder for Heard {
    fn find(&self, lookup: &Lookup<'_>) -> Found {
        self.wires.find(lookup)
    }
}

impl Spend for Heard {
    fn over(&self, folder: &Path) -> Option<String> {
        self.wires.over(folder)
    }
}

/// The doors that write down whom each notice is told to are put in the place of the world's own.
fn listen(cx: &mut TestAppContext, world: &World) -> Arc<Heard> {
    let heard = Arc::new(Heard { wires: world.wires.clone(), sent: Mutex::new(Vec::new()) });
    let doors: Arc<dyn Doors> = heard.clone();
    cx.update(|cx| world.ws.update(cx, |ws, _| ws.delegate.doors = Some(doors)));
    heard
}

fn taken(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

fn said(text: &str) -> Event {
    Event::Said { text: text.into(), fresh: true }
}

fn done(how: How) -> Event {
    Event::Done { how, words: String::new(), secs: 1 }
}

/// Time goes by for the looks that the window makes at the Threads of its tasks, and for what comes of them.
fn looks(cx: &mut TestAppContext, world: &World) {
    for _ in 0..4 {
        settle(cx, world.handle);
    }
}

/// The Threads that are looked after, and whether the look at each is over.
fn live(cx: &mut TestAppContext, world: &World) -> Vec<(PaneId, bool)> {
    cx.update(|cx| world.ws.read(cx).delegate.live.iter().map(|one| (one.pane, one.ended)).collect())
}

/// Cursio starts again: the window knows nothing of what it looked after, and the records are what there is.
fn start_again(cx: &mut TestAppContext, world: &World) {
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
    assert!(live(cx, world).is_empty(), "nothing is looked after");
}

/// The Thread that handed the work out says its conversation again: the Threads of the work are tied to it, and those that were at work are looked after.
fn look_after_again(cx: &mut TestAppContext, world: &World) {
    with(cx, world.handle, &world.ws, |ws, window, cx| {
        ws.delegate.told.clear();
        ws.delegate_thread_told(MINE, window, cx)
    });
    looks(cx, world);
}

/// Each result went to the Thread that handed the work out, once for each of the tasks `ops` and under the key of its round.
fn told_to_the_assistant_once(heard: &Heard, world: &World, ops: &[&String]) {
    let mut keys: Vec<String> = heard
        .sent()
        .into_iter()
        .map(|(to, key)| {
            assert_eq!(to, world.session(), "a result goes to the Thread that handed the work out and to no other");
            key
        })
        .collect();
    keys.sort();
    let mut want: Vec<String> = ops.iter().map(|op| OperationId::try_from(op.to_string()).expect("the id of a task").report_key(0)).collect();
    want.sort();
    assert_eq!(keys, want, "told once for each task");
}

#[gpui_kit::test]
fn a_turn_begun_after_an_earlier_one_ended_is_not_done_by_the_footer_of_the_earlier_and_its_own_end_is_told_once(cx: &mut TestAppContext) {
    let world = world(cx, "delegate-late-turn");
    let heard = listen(cx, &world);
    let op = begin_by_press(cx, &world, "Check the parser");

    // The first turn ends well and the Thread takes another message, between two looks (a follow-up that came quickly, or a Thread told again): the footer is the end of the first turn, and the second has
    // said half of what it has to.
    hears(cx, &world, CHILD, &[taken("go"), Event::Started, said(FIRST), done(How::Fine), taken("and the long input too"), said(HALF)]);
    looks(cx, &world);
    assert!(world.wires.told().is_empty(), "a turn that was begun and has no footer yet is not over: {:?}", world.wires.told());
    assert_eq!((task_of(&world, &op).phase, live(cx, &world)), (Phase::Running, vec![(CHILD, false)]), "the task goes on, and is looked after");

    // Its footer comes late: it ends the second turn, with the words of the second.
    hears(cx, &world, CHILD, &[said(LAST), done(How::Fine)]);
    looks(cx, &world);
    let told = world.wires.told();
    assert_eq!(told.len(), 1, "told once: {told:?}");
    assert_eq!((told[0].kind, told[0].text.as_str()), (ReportKind::Result, LAST), "with the last words of the turn that ended, and none of the turn before it");
    let task = task_of(&world, &op);
    assert_eq!((task.phase, task.outcome), (Phase::Ended, Some(Outcome::Done)));
    told_to_the_assistant_once(&heard, &world, &[&op]);

    // Its program ends after that, and says nothing more of the task.
    hears(cx, &world, CHILD, &[Event::Over]);
    looks(cx, &world);
    assert_eq!(world.wires.told().len(), 1, "an end that comes after the end is not told: {:?}", world.wires.told());
}

#[gpui_kit::test]
fn after_a_restart_a_thread_cut_in_a_later_turn_is_not_done_and_one_that_ended_well_while_the_window_was_closed_is(cx: &mut TestAppContext) {
    let world = world(cx, "delegate-late-restart");
    let heard = listen(cx, &world);
    let cut = begin_by_press(cx, &world, "First check");
    let finished = begin_by_press(cx, &world, "Second check");

    // Cursio starts again, and the Threads are told as they stand: the first ended a turn well and was cut in the middle of the words of the next, and the second ended its only turn.
    start_again(cx, &world);
    hears(cx, &world, CHILD, &[taken("go"), Event::Started, said(FIRST), done(How::Fine), taken("and the long input too"), said(HALF)]);
    hears(cx, &world, SECOND, &[taken("go"), Event::Started, said(LAST), done(How::Fine)]);
    look_after_again(cx, &world);
    assert_eq!(live(cx, &world), vec![(CHILD, false), (SECOND, true)], "both are looked after, and the look at the second is over");
    let told = world.wires.told();
    assert_eq!(told.len(), 1, "only the one that ended is told: {told:?}");
    assert_eq!((told[0].title.as_str(), told[0].kind, told[0].text.as_str()), ("Second check", ReportKind::Result, LAST));
    assert_eq!(task_of(&world, &cut).phase, Phase::Running, "the footer of the first turn does not end the task that the second turn goes on with");
    assert_eq!(task_of(&world, &finished).outcome, Some(Outcome::Done));

    // The program of the first ends: what it had said is told, as the blocker that it is and not as a result.
    hears(cx, &world, CHILD, &[Event::Over]);
    looks(cx, &world);
    let told = world.wires.told();
    assert_eq!(told.len(), 2, "{told:?}");
    assert_eq!((told[1].title.as_str(), told[1].kind, told[1].text.as_str()), ("First check", ReportKind::Blocker, HALF));
    let task = task_of(&world, &cut);
    assert_eq!((task.phase, task.outcome), (Phase::Ended, Some(Outcome::Failed)));
    told_to_the_assistant_once(&heard, &world, &[&cut, &finished]);
}

#[gpui_kit::test]
fn a_turn_that_was_cut_says_what_it_had_said_and_is_no_success_and_it_has_no_word_of_the_turn_before(cx: &mut TestAppContext) {
    let world = world(cx, "delegate-cut-turn");
    let heard = listen(cx, &world);
    let some = begin_by_press(cx, &world, "First check");
    let none = begin_by_press(cx, &world, "Second check");

    // Each Thread ended a turn well and took another that goes on: the first has said half of it, the second nothing yet.
    hears(cx, &world, CHILD, &[taken("go"), Event::Started, said(FIRST), done(How::Fine), taken("and the long input too"), said(HALF)]);
    hears(cx, &world, SECOND, &[taken("go"), Event::Started, said("A: all of it parses."), done(How::Fine), taken("and the long input too")]);
    looks(cx, &world);
    assert!(world.wires.told().is_empty(), "turns that were begun and have no footer are not over: {:?}", world.wires.told());

    // Their programs end in the middle of those turns.
    hears(cx, &world, CHILD, &[Event::Over]);
    hears(cx, &world, SECOND, &[Event::Over]);
    looks(cx, &world);
    let told = world.wires.told();
    assert_eq!(told.len(), 2, "each is told once: {told:?}");
    let of = |title: &str| told.iter().find(|one| one.title == title).expect("a notice for the task");
    let (with_words, without) = (of("First check"), of("Second check"));
    assert_eq!((with_words.kind, with_words.text.as_str()), (ReportKind::Blocker, HALF), "what it had said is kept, and it is no result");
    assert_eq!(without.kind, ReportKind::Blocker);
    assert!(
        without.text.contains("ended before it finished a turn") && !without.text.contains("all of it parses"),
        "the words of the turn before are not the words of a turn that said nothing: {}",
        without.text
    );
    for op in [&some, &none] {
        let task = task_of(&world, op);
        assert_eq!((task.phase, task.outcome), (Phase::Ended, Some(Outcome::Failed)));
    }
    told_to_the_assistant_once(&heard, &world, &[&some, &none]);
}

#[gpui_kit::test]
fn a_turn_that_failed_or_was_stopped_and_said_nothing_has_no_word_of_the_turn_before(cx: &mut TestAppContext) {
    let world = world(cx, "delegate-ended-empty");
    let heard = listen(cx, &world);
    let failed = begin_by_press(cx, &world, "First check");
    let stopped = begin_by_press(cx, &world, "Second check");

    hears(cx, &world, CHILD, &[taken("go"), Event::Started, said(FIRST), done(How::Fine), taken("and the long input too"), done(How::Failed)]);
    hears(cx, &world, SECOND, &[taken("go"), Event::Started, said(FIRST), done(How::Fine), taken("and the long input too"), done(How::Stopped)]);
    looks(cx, &world);
    let told = world.wires.told();
    assert_eq!(told.len(), 2, "each is told once: {told:?}");
    for one in &told {
        assert_eq!(one.kind, ReportKind::Blocker, "{one:?}");
        assert!(!one.text.contains("A:"), "the words of the turn before are not the words of a turn that said nothing: {}", one.text);
    }
    assert_eq!(task_of(&world, &failed).outcome, Some(Outcome::Failed));
    assert_eq!(task_of(&world, &stopped).outcome, Some(Outcome::Blocked));
    told_to_the_assistant_once(&heard, &world, &[&failed, &stopped]);
}

#[gpui_kit::test]
fn a_question_that_closes_while_a_later_turn_goes_on_does_not_end_the_task_by_the_footer_of_the_turn_before(cx: &mut TestAppContext) {
    let world = world(cx, "delegate-late-question");
    let heard = listen(cx, &world);
    let op = begin_by_press(cx, &world, "Check the parser");
    let ask = Event::Ask {
        id: 1,
        what: crate::chat::AskKind::Question,
        title: "Which parser?".into(),
        details: Vec::new(),
        offers: vec!["The old one".into(), "The new one".into()],
        shape: crate::chat::Shape::default(),
    };

    // The first turn ended well, and the second asks a question in the middle of what it says.
    hears(cx, &world, CHILD, &[taken("go"), Event::Started, said(FIRST), done(How::Fine), taken("and the long input too"), said(HALF), ask]);
    looks(cx, &world);
    assert!(world.wires.told().is_empty(), "{:?}", world.wires.told());
    assert_eq!(task_of(&world, &op).phase, Phase::NeedsAnswer, "the question is the task's");

    // It is answered, and the turn that asked it has not ended: the task goes on, and nothing is told.
    hears(cx, &world, CHILD, &[Event::Answered { id: 1, label: Some("The old one".into()), ok: true }]);
    looks(cx, &world);
    assert!(world.wires.told().is_empty(), "the footer of the turn before is no end of the turn that asked: {:?}", world.wires.told());
    assert_eq!((task_of(&world, &op).phase, live(cx, &world)), (Phase::Running, vec![(CHILD, false)]));

    // The turn ends, and that is told: once, with its words.
    hears(cx, &world, CHILD, &[said(LAST), done(How::Fine)]);
    looks(cx, &world);
    let told = world.wires.told();
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!((told[0].kind, told[0].text.as_str()), (ReportKind::Result, LAST));
    told_to_the_assistant_once(&heard, &world, &[&op]);
}

#[gpui_kit::test]
fn a_turn_that_ends_between_two_looks_is_told_with_its_own_words_and_with_none_of_the_turn_before_it(cx: &mut TestAppContext) {
    let world = world(cx, "delegate-fast-end");
    let heard = listen(cx, &world);
    let one_turn = begin_by_press(cx, &world, "First check");
    let two_turns = begin_by_press(cx, &world, "Second check");

    // The first Thread does its turn between two looks. The second does two of them, the last with no word of its own: that it ended well is all that is known of it.
    hears(cx, &world, CHILD, &[taken("go"), Event::Started, said(FIRST), done(How::Fine)]);
    hears(cx, &world, SECOND, &[taken("go"), Event::Started, said(FIRST), done(How::Fine), taken("and the long input too"), Event::Started, done(How::Fine)]);
    looks(cx, &world);
    let told = world.wires.told();
    assert_eq!(told.len(), 2, "each is told once: {told:?}");
    let of = |title: &str| told.iter().find(|one| one.title == title).expect("a notice for the task");
    assert_eq!((of("First check").kind, of("First check").text.as_str()), (ReportKind::Result, FIRST));
    assert_eq!(of("Second check").kind, ReportKind::Result);
    assert!(!of("Second check").text.contains("A:"), "the words of the turn before are not credited to the turn that said nothing: {}", of("Second check").text);
    for op in [&one_turn, &two_turns] {
        let task = task_of(&world, op);
        assert_eq!((task.phase, task.outcome), (Phase::Ended, Some(Outcome::Done)));
    }
    told_to_the_assistant_once(&heard, &world, &[&one_turn, &two_turns]);

    // Their programs end after that: nothing more is told.
    hears(cx, &world, CHILD, &[Event::Over]);
    hears(cx, &world, SECOND, &[Event::Over]);
    looks(cx, &world);
    assert_eq!(world.wires.told().len(), 2, "an end that comes after the end is not told: {:?}", world.wires.told());
}
