//! The window's own `Wake` (`delegate/wake.rs`) with agents that are lines in a list: what a try, a turn-on, a pause and a no come to, and that nothing is begun, said yes to, made a rule of or woken by
//! the clock except by a person's own press. The assistants, the tasks, the yes's and the triggers are files of the test's own; no agent is started, no account is read and nothing is sent anywhere.

use super::*;
use crate::assistant_triggers::make::Make;
use crate::assistant_triggers::record::{Quota, Stage};
use crate::assistant_triggers::status::{Next, Said};
use crate::assistants::record::Draft;
use crate::testkit::agent_sheet::test_home::TestHome;
use crate::testkit::assistants::{of_project, place, seat, store_at};
use crate::workspace::assistants_tests::tie;

mod changed;
mod made;
mod removed;

const NOW: i64 = 1_800_000_000;

/// The agents: a start is a line in a list that says the Thread it made, and nothing is told, found or spent.
#[derive(Default)]
struct Agents {
    begun: Mutex<Vec<String>>,
}

impl Agents {
    fn begun(&self) -> Vec<String> {
        lock(&self.begun).clone()
    }
}

impl Starter for Agents {
    fn computer(&self) -> &str {
        ""
    }

    fn start(&self, request: &StartRequest<'_>) -> Result<Started, Failed> {
        let mut begun = lock(&self.begun);
        begun.push(request.first_message.to_string());
        Ok(Started { native: format!("child-{}", begun.len()) })
    }
}

impl Parent for Agents {
    fn tell(&self, _notice: &Notice<'_>) -> Result<String, Failed> {
        Ok("row-1".to_string())
    }
}

impl Finder for Agents {
    fn find(&self, _lookup: &Lookup<'_>) -> Found {
        Found::Unknown
    }
}

impl Spend for Agents {
    fn over(&self, _folder: &Path) -> Option<String> {
        None
    }
}

/// An assistant of a Project that talks with Claude Code and has Codex do its work, a Thread of it, and the engine of the window over files of this test's own.
struct Rig {
    _home: TestHome,
    stores: Stores,
    triggers: Triggers,
    engine: Engine,
    agents: Agents,
    mira: AssistantId,
    root: PathBuf,
    source: Caller,
}

fn rig(tag: &str) -> Rig {
    let home = TestHome::new(tag);
    let root = std::fs::canonicalize(home.project()).expect("the project is there");
    let people = store_at(&place(tag));
    let mira = people.create(Draft { talks: seat("claude"), works: Some(seat("codex")), ..of_project("Mira", &root.to_string_lossy()) }).expect("Mira is made");
    let session = format!("{tag}-thread");
    tie(&people, &mira, &root, "claude", &session);
    let binding = people
        .read()
        .get(&mira)
        .and_then(|one| one.bindings.iter().find(|binding| binding.is_active() && binding.conversation.as_deref() == Some(session.as_str())).map(|binding| binding.id.clone()))
        .expect("the Thread is tied to Mira");
    let folder = crate::testkit::scratch::fresh(&format!("wake-{tag}"));
    let stores = Stores { people, tasks: Tasks::at(folder.join("tasks.json")), grants: Grants::at(folder.join("grants.json")) };
    let triggers = Triggers::at(crate::assistant_triggers::file::place_in(&folder));
    let engine = Engine::at(stores.clone(), triggers.clone(), Rc::new(Look::default()));
    Rig { _home: home, stores, triggers, engine, agents: Agents::default(), mira, root, source: Caller { host: String::new(), agent: "claude".into(), thread: session, binding: Some(binding) } }
}

impl Rig {
    /// A trigger of Mira that looks at the project every hour, made switched off.
    fn make(&self) -> TriggerId {
        self.make_for("every 1h", Quota::default())
    }

    /// The same for what wakes it, and the limits it is made with.
    fn make_for(&self, when: &str, quota: Quota) -> TriggerId {
        let ask = Make {
            assistant: self.mira.clone(),
            folder: self.root.clone(),
            name: "Watch the build".into(),
            when: when.into(),
            // A time has a zone, and what happens to files has none.
            tz: (!when.starts_with("on ")).then(|| "+03:00".to_string()),
            brief: "Look at what changed and say whether it needs a person.".into(),
            access: Access::Read,
            source: self.source.clone(),
            quota,
        };
        self.triggers.make(&self.stores.people, &self.stores.tasks, ask, NOW).expect("the trigger is made")
    }

    /// What a person does before a trigger is on: a try, the yes to its preview and the start that the yes allows, as the card gives them; then the press that turns it on. The yes is the one
    /// that a rule can be made from.
    fn turned_on(&self, id: &TriggerId) -> GrantId {
        self.engine.act(id, Do::Try, NOW + 1).expect("the try is taken");
        let task = self.task();
        let grant = self.stores.grants.read().grants()[0].clone();
        let config = crate::config::Config::default();
        self.doors(|handoffs| {
            handoffs.approve(&task.id, &grant.preview, &here(&config)).expect("the yes is taken");
            handoffs.start(&task.id, &here(&config)).expect("the Thread is begun");
        });
        assert!(self.status(NOW + 2).tried, "a trial that began its Thread is a trial");
        self.engine.act(id, Do::TurnOn, NOW + 3).expect("tried as it is, it is turned on");
        grant.id
    }

    /// What is in hand about the agents, as the window last looked: nothing confirmed, as for the card.
    fn wheres(&self) -> Wheres {
        Wheres { of: HashMap::new(), rest: Look::default().get() }
    }

    /// The files of the project that a trigger over `src/**/*.rs` looks at.
    fn source_file(&self, text: &str) -> PathBuf {
        let file = self.root.join("src/parser.rs");
        std::fs::create_dir_all(self.root.join("src")).expect("a folder");
        std::fs::write(&file, text).expect("a file");
        file
    }

    /// How the one trigger of Mira stands, as the card is shown it.
    fn status(&self, now: i64) -> crate::assistant_triggers::status::Status {
        let mut shown = self.engine.shown(&self.mira, now);
        assert_eq!(shown.len(), 1, "the trigger of the assistant is listed, and no other");
        shown.remove(0).status
    }

    /// The task that the one try wrote down.
    fn task(&self) -> crate::assistant_tasks::record::Operation {
        let tasks = self.stores.tasks.read();
        assert_eq!(tasks.all().len(), 1, "one task was written down");
        tasks.all()[0].clone()
    }

    /// The doors of the grants, with these agents, for a person's own yes or no.
    fn doors<T>(&self, act: impl FnOnce(&Handoffs<'_>) -> T) -> T {
        with_handoffs(&self.stores, "run-test", &self.agents, act)
    }
}

fn here(config: &crate::config::Config) -> TaskHere<'_> {
    TaskHere { facts: Facts::default(), account: "", config }
}

#[test]
fn looking_lists_what_would_run_and_writes_down_no_task_and_asks_for_no_yes() {
    let rig = rig("wake-look");
    let id = rig.make();
    let shown = rig.engine.shown(&rig.mira, NOW);
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].status.id, id);
    assert_eq!(shown[0].status.said, Said::Off, "made switched off");
    assert_eq!(shown[0].status.next, Next::Off, "and nothing is armed");
    assert!(shown[0].preview.is_ok(), "what it would do is told before it is tried");
    assert!(rig.stores.tasks.read().all().is_empty(), "looking wrote down no task");
    assert!(rig.stores.grants.read().grants().is_empty(), "and asked for no yes");
    assert!(rig.engine.rows(&rig.mira).is_empty(), "nothing has run, so there is nothing in the history");
    assert!(rig.agents.begun().is_empty());
}

#[test]
fn a_try_is_offered_as_a_preview_that_waits_for_a_yes_and_nothing_is_begun() {
    let rig = rig("wake-try");
    let id = rig.make();
    rig.engine.act(&id, Do::Try, NOW + 1).expect("the try is taken");

    let task = rig.task();
    assert_eq!(task.phase, Phase::Proposed, "it waits: it was not begun");
    assert_eq!(task.origin, Origin::Scheduled { automation: id.automation(), run: "1".to_string() }, "it is the run of the trigger, traced back to it");
    assert_eq!(task.caller, rig.source, "its result is owed to the Thread that made the trigger");
    assert_eq!(task.owner, rig.mira);
    let grants = rig.stores.grants.read();
    assert!(grants.grants().iter().all(|grant| grant.state == GrantState::Offered && grant.by.is_none()), "a yes is asked for, and nobody's yes was assumed");
    assert!(grants.rules().is_empty(), "no rule was made");
    drop(grants);
    assert!(rig.agents.begun().is_empty(), "no agent was started");

    let status = rig.status(NOW + 2);
    assert_eq!(status.said, Said::Off, "the trigger is still off: it is the run that waits");
    assert_eq!(status.last_run.as_ref().map(|line| line.stage), Some(Stage::Waiting), "and the run says that it waits for the person");
    assert_eq!(status.counts.waiting, 1);
    assert!(!status.tried, "a run that waits has not shown what it does, so it was not tried as it is");
    assert_eq!(rig.engine.act(&id, Do::TurnOn, NOW + 3), Err(WakeFault::NotTrialled), "and it cannot be turned on");
    assert_eq!(rig.engine.act(&id, Do::Try, NOW + 4), Err(WakeFault::Busy), "a second try while one waits is the same wait and nothing more");
    assert_eq!(rig.stores.tasks.read().all().len(), 1, "no second task was written");
}

#[test]
fn turning_on_before_a_trial_is_refused_in_words() {
    let rig = rig("wake-first");
    let id = rig.make();
    assert_eq!(rig.engine.act(&id, Do::TurnOn, NOW + 1), Err(WakeFault::NotTrialled));
    assert_eq!(rig.status(NOW + 2).next, Next::Off, "it stays off");
    assert!(rig.stores.tasks.read().all().is_empty());
}

#[test]
fn a_no_ends_the_offer_and_a_try_can_be_asked_for_again_but_the_trigger_is_still_not_tried() {
    let rig = rig("wake-no");
    let id = rig.make();
    rig.engine.act(&id, Do::Try, NOW + 1).expect("the try is taken");
    let task = rig.task();

    rig.doors(|handoffs| handoffs.decline(&task.id)).expect("a no is taken");
    let status = rig.status(NOW + 2);
    assert_eq!(status.last.as_ref().map(|line| line.stage), Some(Stage::Stopped), "the run says that it was said no to");
    assert!(!status.tried);
    assert!(rig.agents.begun().is_empty(), "nothing was begun");
    assert_eq!(rig.engine.act(&id, Do::TurnOn, NOW + 3), Err(WakeFault::NotTrialled));

    rig.engine.act(&id, Do::Try, NOW + 4).expect("the run is over, so the person may ask again");
    assert_eq!(rig.stores.tasks.read().all().len(), 2, "a new task for a new try");
    assert!(rig.agents.begun().is_empty(), "and still nothing is begun");
}

#[test]
fn a_yes_that_begins_the_thread_is_the_trial_and_then_it_can_be_turned_on_paused_and_put_back_with_nothing_waking_by_itself() {
    let rig = rig("wake-yes");
    let id = rig.make();
    rig.engine.act(&id, Do::Try, NOW + 1).expect("the try is taken");
    let task = rig.task();
    let grant = rig.stores.grants.read().grants()[0].clone();
    let config = crate::config::Config::default();

    // The person's yes, as the card gives it: to the preview whose digest was shown, and then the start that the yes allows.
    rig.doors(|handoffs| {
        handoffs.approve(&task.id, &grant.preview, &here(&config)).expect("the yes is taken");
        handoffs.start(&task.id, &here(&config)).expect("the Thread is begun");
    });
    let begun = rig.agents.begun();
    assert_eq!(begun.len(), 1, "one Thread was begun, by the press");
    assert!(begun[0].contains("Look at what changed and say whether it needs a person."), "with the brief of the trigger: {:?}", begun[0]);

    let status = rig.status(NOW + 2);
    assert_eq!(status.last_run.as_ref().map(|line| line.stage), Some(Stage::Running), "the list follows the task");
    assert!(status.tried, "a trial that waited for a yes and then began its Thread is a trial like any other");
    assert_eq!(status.next, Next::Off, "and it is still not on");

    rig.engine.act(&id, Do::TurnOn, NOW + 3).expect("tried as it is, it is turned on");
    assert!(matches!(rig.status(NOW + 4).next, Next::At(_)), "now it waits for its time");
    rig.engine.act(&id, Do::Pause, NOW + 5).expect("a pause is taken");
    assert_eq!(rig.status(NOW + 6).said, Said::PausedByYou);
    rig.engine.act(&id, Do::Resume, NOW + 7).expect("a person puts it back");
    assert!(matches!(rig.status(NOW + 8).next, Next::At(_)));

    // Days pass with the card looked at again and again: nothing wakes, because the card only asks. A trigger wakes in a step of the clock (`Clock`), below.
    for day in 1..=3 {
        rig.status(NOW + day * 86_400);
        rig.engine.rows(&rig.mira);
    }
    assert_eq!(rig.stores.tasks.read().all().len(), 1, "no task was written but the one that was said yes to");
    assert_eq!(rig.stores.grants.read().grants().len(), 1, "and no other yes was asked for");
    assert!(rig.stores.grants.read().rules().is_empty(), "no rule was made");
    assert_eq!(rig.agents.begun().len(), 1, "no other Thread was begun");
    assert_eq!(rig.triggers.read().receipts().len(), 1, "the history is the one run that was asked for");
}

#[test]
fn a_window_that_comes_up_later_finds_the_run_where_it_stood_and_goes_on_from_there() {
    let rig = rig("wake-later");
    let id = rig.make();
    rig.engine.act(&id, Do::Try, NOW + 1).expect("the try is taken");

    // The window is closed and another comes up over the same files: what was asked for waits as it did, and is not asked for twice.
    let later = Engine::at(rig.stores.clone(), rig.triggers.clone(), Rc::new(Look::default()));
    let shown = later.shown(&rig.mira, NOW + 2);
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].status.last_run.as_ref().map(|line| line.stage), Some(Stage::Waiting));
    assert_eq!(later.act(&id, Do::Try, NOW + 3), Err(WakeFault::Busy));
    assert_eq!(rig.stores.tasks.read().all().len(), 1, "no second task was written");

    // The person's yes is said to the task that the files keep, and the later window goes on from there.
    let task = rig.task();
    let grant = rig.stores.grants.read().grants()[0].clone();
    let config = crate::config::Config::default();
    rig.doors(|handoffs| {
        handoffs.approve(&task.id, &grant.preview, &here(&config)).expect("the yes is taken");
        handoffs.start(&task.id, &here(&config)).expect("the Thread is begun");
    });
    assert!(later.shown(&rig.mira, NOW + 4)[0].status.tried, "the trial is the one that was said yes to");
    later.act(&id, Do::TurnOn, NOW + 5).expect("tried as it is, it is turned on");
    assert!(matches!(later.shown(&rig.mira, NOW + 6)[0].status.next, Next::At(_)));
    assert_eq!(rig.agents.begun().len(), 1, "one Thread was begun, by the yes");
}

#[test]
fn what_an_assistant_may_not_do_is_refused_in_words_and_nothing_is_written() {
    let rig = rig("wake-scope");
    let id = rig.make();
    let seen = rig.stores.people.read().get(&rig.mira).map(|one| one.revision).expect("Mira is kept");
    rig.stores.people.archive(&rig.mira, seen).expect("Mira is put away");

    let refused = rig.engine.act(&id, Do::Try, NOW + 1);
    assert!(matches!(refused, Err(WakeFault::Scope(_))), "the refusal of the assistant's rules is said as it was: {refused:?}");
    assert!(rig.stores.tasks.read().all().is_empty(), "no task was written for a run that was refused");
    assert!(rig.stores.grants.read().grants().is_empty(), "and no yes was asked for");
    assert!(rig.triggers.read().receipts().is_empty(), "a refusal of what a person asked for is answered and not written down as a run");
    assert!(rig.agents.begun().is_empty());
}

#[test]
fn a_press_on_a_trigger_that_is_gone_is_unknown() {
    let rig = rig("wake-gone");
    let id = rig.make();
    let seen = rig.triggers.read().get(&id).map(|one| one.revision).expect("the trigger is kept");
    rig.triggers.change(|book| book.delete(&id, seen)).expect("it is deleted");
    for what in [Do::Try, Do::TurnOn, Do::Pause, Do::Resume, Do::Check] {
        assert_eq!(rig.engine.act(&id, what, NOW + 1), Err(WakeFault::Unknown(id.clone())), "{what:?}");
    }
    assert!(rig.engine.shown(&rig.mira, NOW + 2).is_empty());
}

#[test]
fn the_clock_has_nothing_to_step_until_a_trigger_is_on_and_nothing_again_while_it_is_paused() {
    let rig = rig("clock-owners");
    let id = rig.make();
    let clock = rig.engine.clock().expect("the window's own Wake has a clock");
    assert!(clock.owners().is_empty(), "a trigger that was only made is off");
    rig.turned_on(&id);
    assert_eq!(clock.owners(), [rig.mira.clone()], "on: it is the assistant's to step");
    rig.engine.act(&id, Do::Pause, NOW + 4).expect("a pause is taken");
    assert!(clock.owners().is_empty(), "paused: there is nothing to step");
    rig.engine.act(&id, Do::Resume, NOW + 5).expect("a person puts it back");
    assert_eq!(clock.owners(), [rig.mira.clone()]);
}

#[test]
fn files_that_changed_wake_a_trigger_once_and_files_that_stayed_as_they_were_wake_nothing() {
    let rig = rig("clock-files");
    let file = rig.source_file("fn parse() {}\n");
    // The trial is still on its Thread, so the trigger is let have two runs at once.
    let id = rig.make_for(r#"on file_changed "src/**/*.rs" debounce 1s"#, Quota { at_once: 2, ..Quota::default() });
    rig.turned_on(&id);
    let (clock, wheres) = (rig.engine.clock().expect("a clock"), rig.wheres());
    let tasks = || rig.stores.tasks.read().all().len();

    assert!(clock.step(NOW + 10, &wheres).is_empty(), "the first look takes the files as they are: nothing is news");
    assert!(clock.step(NOW + 20, &wheres).is_empty(), "files that stayed as they were wake nothing");
    assert_eq!(tasks(), 1, "no task but the trial");

    std::fs::write(&file, "fn parse() { todo!() }\n").expect("the file changes");
    assert!(clock.step(NOW + 30, &wheres).is_empty(), "a change is waited on until it has stayed as it is");
    let woke = clock.step(NOW + 40, &wheres);
    assert_eq!(woke.len(), 1, "then it wakes the trigger, once");
    assert!(!woke[0].by_rule, "no rule of a person's gave a yes for it");
    for at in [50, 60, 70] {
        assert!(clock.step(NOW + at, &wheres).is_empty(), "the same change wakes nothing again (at {at})");
    }
    assert_eq!(tasks(), 2, "the trial and one task for the change");
    let op = OperationId::try_from(woke[0].operation.clone()).expect("the id of a task");
    let task = rig.stores.tasks.read().get(&op).cloned().expect("the task is kept");
    assert_eq!(task.phase, Phase::Proposed, "it waits for a yes: nothing is begun by the clock");
    assert!(matches!(&task.origin, Origin::Scheduled { automation, .. } if *automation == id.automation()), "it is a run of the trigger: {:?}", task.origin);
    assert_eq!(rig.agents.begun().len(), 1, "no Thread but the trial's was begun");
    assert!(rig.stores.grants.read().rules().is_empty(), "and no rule was made");
    assert_eq!(rig.triggers.read().receipts().len(), 2, "the history is the trial and the wake");
}

#[test]
fn a_time_that_comes_due_wakes_a_trigger_once_and_never_before_it() {
    let rig = rig("clock-time");
    let id = rig.make_for("every 1h", Quota { at_once: 2, minutes: 240, ..Quota::default() });
    rig.turned_on(&id);
    let (clock, wheres) = (rig.engine.clock().expect("a clock"), rig.wheres());

    let mut woke: Vec<i64> = Vec::new();
    for at in (10..=3700).step_by(10) {
        woke.extend(clock.step(NOW + at, &wheres).iter().map(|_| at));
    }
    assert_eq!(woke.len(), 1, "the hour came once: {woke:?}");
    assert!(woke[0] >= 3590, "and not before it came: it was woken {} seconds after it was turned on", woke[0]);
    assert_eq!(rig.stores.tasks.read().all().len(), 2, "the trial and one task for the hour");
    assert_eq!(rig.agents.begun().len(), 1, "nothing was begun by the clock");
}

#[test]
fn a_run_that_a_rule_of_a_person_gave_its_yes_to_is_told_as_such_and_the_clock_begins_nothing() {
    let rig = rig("clock-rule");
    let file = rig.source_file("fn parse() {}\n");
    let id = rig.make_for(r#"on file_changed "src/**/*.rs" debounce 1s"#, Quota { at_once: 2, ..Quota::default() });
    let grant = rig.turned_on(&id);
    // The person keeps the yes that they gave, apart from giving it: a rule for a few times.
    rig.doors(|handoffs| handoffs.remember(&grant, Bounds { uses: 5, seconds: 7 * 24 * 60 * 60 })).expect("a rule is made");
    let (clock, wheres) = (rig.engine.clock().expect("a clock"), rig.wheres());

    clock.step(NOW + 10, &wheres);
    std::fs::write(&file, "fn parse() { todo!() }\n").expect("the file changes");
    assert!(clock.step(NOW + 20, &wheres).is_empty());
    let woke = clock.step(NOW + 30, &wheres);
    assert_eq!(woke.len(), 1, "one run for the change");
    assert!(woke[0].by_rule, "the rule of the person's gave the yes, and the window is told so");
    assert_eq!(rig.agents.begun().len(), 1, "but nothing was begun here: the window begins it, as it begins any request that nobody spoke");
    let rules = rig.stores.grants.read().rules().to_vec();
    assert_eq!((rules[0].uses, rules[0].used), (5, 1), "the rule was used once");
}

#[test]
fn reopening_an_uncertain_trial_recovers_the_existing_preview_once() {
    use crate::assistant_triggers::settle::Update;

    let rig = rig("late-preview");
    let id = rig.make();
    rig.engine.act(&id, Do::Try, NOW + 1).expect("offer");
    let task = rig.task();
    let line = rig.triggers.read().receipts()[0].clone();
    // Simulate the receipt being committed before the task store became readable.
    let uncertain = Update {
        trigger: id.clone(), n: line.n, stage: Stage::Unproven, task: None,
        native: None, why: String::new(), spent: None,
    };
    assert!(rig.triggers.change(|book| book.apply(&uncertain, NOW + 2)).expect("receipt"));
    let later = Engine::at(rig.stores.clone(), rig.triggers.clone(), Rc::new(Look::default()));
    let clock = later.clock().expect("clock");
    let empty = Tasks::at(rig.root.join("unavailable-tasks.json"));
    assert!(!recovery::pending(&rig.triggers.read(), || empty.read()));
    let saved = rig.triggers.read();
    let claim = saved.receipt(&id, line.n).expect("uncertain run");
    let mut other = task.clone();
    other.owner = AssistantId::fresh(|candidate| candidate == &rig.mira).expect("another owner");
    assert!(!recovery::can_settle(claim, &[other]));
    let mut unrelated = task.clone();
    unrelated.origin = Origin::OnDemand;
    assert!(!recovery::can_settle(claim, &[unrelated]));
    let mut wrong_thread = claim.clone();
    wrong_thread.native = Some("unrelated-session".into());
    assert!(!recovery::can_settle(&wrong_thread, std::slice::from_ref(&task)));
    assert!(clock.needs_step());
    let (fresh, changed) = clock.advance(NOW + 3, &rig.wheres());
    assert!(changed && fresh.is_empty());
    let book = rig.triggers.read();
    let restored = book.receipt(&id, line.n).expect("same run");
    assert_eq!(restored.stage, Stage::Waiting);
    assert_eq!(restored.task.as_ref(), Some(&task.id));
    let rows = later.rows(&rig.mira);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].trigger, Some(id.to_string()));
    assert!(rows[0].source.is_none(), "a proposal does not own a child Thread");
    assert_eq!(later.act(&id, Do::Try, NOW + 4), Err(WakeFault::Busy));
    assert!(clock.advance(NOW + 5, &rig.wheres()).0.is_empty());
    assert_eq!(rig.stores.tasks.read().all().len(), 1);
    assert!(rig.agents.begun().is_empty());
}

#[test]
fn reopening_a_paused_schedule_recovers_the_offer_before_a_missed_tick() {
    use crate::assistant_triggers::settle::Update;

    let rig = rig("paused-late-offer");
    let id = rig.make_for("every 37m", Quota { at_once: 2, ..Quota::default() });
    rig.turned_on(&id);
    let due = NOW + 3 + 37 * 60;
    let clock = rig.engine.clock().unwrap();
    let offers = clock.step(due, &rig.wheres());
    assert_eq!(offers.len(), 1);
    let op = OperationId::try_from(offers[0].operation.clone()).unwrap();
    let saved = rig.triggers.read();
    let n = saved.get(&id).unwrap().cursor.seq;
    assert_eq!(saved.receipt(&id, n).unwrap().task.as_ref(), Some(&op));
    let later = due + 37 * 60;
    rig.triggers.change(|book| {
        // The trial is over. The scheduled offer was written, but its id was lost.
        for line in saved.receipts() {
            let update = Update {
                trigger: id.clone(), n: line.n, stage: if line.n == n { Stage::Unproven } else { Stage::Finished },
                task: None, native: None, why: String::new(), spent: None,
            };
            book.apply(&update, later)?;
        }
        book.missed(&id, later, 0, false, later + 600)
    }).unwrap();
    rig.engine.act(&id, Do::Pause, later + 601).unwrap();
    let reopened = Engine::at(rig.stores.clone(), rig.triggers.clone(), Rc::new(Look::default()));
    let idle = reopened.clock().unwrap();
    assert!(idle.owners().is_empty());
    assert!(idle.needs_step());
    assert!(idle.advance(later + 602, &rig.wheres()).0.is_empty());
    let book = rig.triggers.read();
    assert!(!book.get(&id).unwrap().is_enabled());
    let restored = book.receipt(&id, n).unwrap();
    assert_eq!(restored.stage, Stage::Waiting);
    assert_eq!(restored.task.as_ref(), Some(&op));
    assert_eq!(rig.stores.tasks.read().all().len(), 2);
}
