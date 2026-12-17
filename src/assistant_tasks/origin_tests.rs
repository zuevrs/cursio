//! Work that is handed out on demand and work that an Automation hands out on its schedule go through one door and are held by the same rules: each restriction that stops one stops the other in
//! the same place and with the same words, and what neither is stopped by goes the same way.

use super::Fault;
use super::dispatch::Here;
use super::fakes::{FakeAgents, Rig};
use super::fixtures::{Case, case};
use super::hand::Go;
use super::limits::Limits;
use super::phase::Phase;
use super::record::{Access, Caller, Origin};
use super::refusal::Refused;

/// How the work was asked for.
#[derive(Clone, Copy, Debug)]
enum Way {
    /// A press of a button, or an assistant on a person's turn.
    Press,
    /// An Automation's run.
    Run,
}

fn tag(what: &str, way: Way) -> String {
    format!("origin-{}-{way:?}", what.replace(' ', "-"))
}

/// What `name` asks for, the way `way` says it: the press `name`, or the run `name` of an Automation.
fn asked(rig: &Rig, way: Way, name: &str) -> Case {
    let base = case(&rig.world, name);
    match way {
        Way::Press => base,
        Way::Run => Case { origin: Origin::Scheduled { automation: "nightly".into(), run: name.into() }, press: String::new(), ..base },
    }
}

/// What a handing out came to in words that name neither the task nor the place it was made in, so that the words of two runs of one scenario can be set beside each other.
fn said(rig: &Rig, ask: &Case, here: &Here<'_>, limits: Limits, go: Go) -> String {
    let words = match rig.dispatcher_with("run-a", limits).hand_out(&ask.proposal(&rig.world), here, go) {
        Ok(handed) => format!("{:?} / {}", handed.phase, handed.held.map_or_else(|| "not held".to_string(), |why| why.to_string())),
        Err(refused) => format!("nothing written / {refused}"),
    };
    let place = rig.world.root.parent().unwrap();
    let mut words = words;
    // The place may be said as it was made and as the system names it, and the second is the longer.
    for named in [std::fs::canonicalize(place).ok(), Some(place.to_path_buf())].into_iter().flatten() {
        words = words.replace(&named.to_string_lossy().into_owned(), "<place>");
    }
    for one in rig.book().all() {
        words = words.replace(one.id.as_str(), "<task>");
    }
    words
}

fn plain(rig: &Rig, way: Way, name: &str) -> String {
    let ask = asked(rig, way, name);
    said(rig, &ask, &rig.here(), Limits::default(), Go::IfCovered)
}

fn a_folder_that_was_not_allowed(way: Way) -> String {
    let rig = Rig::new(&tag("folder", way));
    let outside = rig.world.root.parent().unwrap().to_path_buf();
    let ask = Case { folder: outside, ..asked(&rig, way, "x") };
    said(&rig, &ask, &rig.here(), Limits::default(), Go::IfCovered)
}

fn an_assistant_that_was_put_away(way: Way) -> String {
    let rig = Rig::new(&tag("archived", way));
    rig.world.people.archive(&rig.world.owner, rig.world.read_people().revision()).unwrap();
    plain(&rig, way, "x")
}

fn no_grant_that_covers_it(way: Way) -> String {
    let rig = Rig::new(&tag("grant", way));
    rig.authority.refuse("no grant lets this go");
    plain(&rig, way, "x")
}

fn a_budget_that_is_spent(way: Way) -> String {
    let rig = Rig::new(&tag("budget", way));
    rig.spend.spent("the budget of this project is used up");
    plain(&rig, way, "x")
}

fn another_computer(way: Way) -> String {
    let rig = Rig::with(&tag("elsewhere", way), FakeAgents::on("box"));
    plain(&rig, way, "x")
}

fn another_account(way: Way) -> String {
    let rig = Rig::new(&tag("account", way));
    let ask = asked(&rig, way, "x");
    let personal = Here { account: "personal", ..rig.here() };
    said(&rig, &ask, &personal, Limits::default(), Go::IfCovered)
}

fn too_many_at_once(way: Way) -> String {
    let rig = Rig::new(&tag("caps", way));
    let ask = asked(&rig, way, "x");
    said(&rig, &ask, &rig.here(), Limits { per_thread: 0, ..Limits::default() }, Go::IfCovered)
}

fn too_many_in_an_hour(way: Way) -> String {
    let rig = Rig::new(&tag("hourly", way));
    let ask = asked(&rig, way, "x");
    said(&rig, &ask, &rig.here(), Limits { hourly: 0, ..Limits::default() }, Go::IfCovered)
}

fn too_many_waiting(way: Way) -> String {
    let rig = Rig::new(&tag("waiting", way));
    let ask = asked(&rig, way, "x");
    said(&rig, &ask, &rig.here(), Limits { proposed: 0, ..Limits::default() }, Go::IfCovered)
}

fn handed_out_by_a_task(way: Way) -> String {
    let rig = Rig::new(&tag("nested", way));
    let (_, native) = rig.running("press-first");
    let mut ask = asked(&rig, way, "x");
    ask.caller = Caller { host: String::new(), agent: "codex".into(), thread: native, binding: None };
    said(&rig, &ask, &rig.here(), Limits::default(), Go::IfCovered)
}

fn edits_where_no_worktree_can_be_made(way: Way) -> String {
    let rig = Rig::new(&tag("edits", way));
    let ask = Case { access: Access::Edit, ..asked(&rig, way, "x") };
    said(&rig, &ask, &rig.here(), Limits::default(), Go::IfCovered)
}

fn a_key_that_comes_with_another_brief(way: Way) -> String {
    let rig = Rig::new(&tag("reused", way));
    let first = asked(&rig, way, "x");
    said(&rig, &first, &rig.here(), Limits::default(), Go::Propose);
    let other = Case { packet: "Read src/lexer and say what is missing.".to_string(), ..first };
    said(&rig, &other, &rig.here(), Limits::default(), Go::IfCovered)
}

#[test]
fn each_restriction_that_stops_work_asked_for_on_demand_stops_an_automations_run_the_same_way() {
    let scenarios: [(&str, fn(Way) -> String); 12] = [
        ("a folder that was not allowed", a_folder_that_was_not_allowed),
        ("an assistant that was put away", an_assistant_that_was_put_away),
        ("no grant that covers it", no_grant_that_covers_it),
        ("a budget that is spent", a_budget_that_is_spent),
        ("another computer", another_computer),
        ("another account", another_account),
        ("too many at once", too_many_at_once),
        ("too many in an hour", too_many_in_an_hour),
        ("too many waiting for a yes", too_many_waiting),
        ("handed out by a task", handed_out_by_a_task),
        ("edits where no Worktree can be made", edits_where_no_worktree_can_be_made),
        ("a key that comes with another brief", a_key_that_comes_with_another_brief),
    ];
    for (what, scenario) in scenarios {
        let on_demand = scenario(Way::Press);
        let scheduled = scenario(Way::Run);
        assert_eq!(on_demand, scheduled, "{what}");
        assert!(!on_demand.starts_with("Running") && !on_demand.starts_with("Ended"), "{what}: it went on: {on_demand}");
    }
}

#[test]
fn a_restriction_stops_work_at_the_place_it_always_does_and_the_task_is_kept_where_it_got_to() {
    // Before the task is written down: nothing is kept. After: it is kept, and says where it stands and what stopped it.
    assert!(a_folder_that_was_not_allowed(Way::Run).starts_with("nothing written"));
    assert!(too_many_in_an_hour(Way::Run).starts_with("nothing written"));
    assert!(handed_out_by_a_task(Way::Run).starts_with("nothing written"));
    assert_eq!(no_grant_that_covers_it(Way::Run), "Proposed / no grant lets this go", "it waits for a person's yes");
    assert!(a_budget_that_is_spent(Way::Run).starts_with("Proposed / "), "the budget is asked with the yes");
    assert!(another_computer(Way::Run).starts_with("Proposed / "), "{}", another_computer(Way::Run));
    assert!(too_many_at_once(Way::Run).starts_with("Waiting / "), "said yes to, and not started: {}", too_many_at_once(Way::Run));
    assert!(edits_where_no_worktree_can_be_made(Way::Run).starts_with("Waiting / "));
}

#[test]
fn work_that_nothing_restricts_goes_the_same_way_for_a_press_and_for_a_run_and_a_second_try_is_the_same_task() {
    for way in [Way::Press, Way::Run] {
        let rig = Rig::new(&tag("free", way));
        let ask = asked(&rig, way, "first");
        let got = rig.dispatcher("run-a").hand_out(&ask.proposal(&rig.world), &rig.here(), Go::IfCovered).unwrap();
        assert!(got.fresh && got.held.is_none() && got.phase == Phase::Running, "{way:?}: {got:?}");
        let native = got.native.clone().expect("a Thread was started");

        // The same press, or the same run, again: a duplicate event, a retry after a restart. The same task and the same Thread; nothing new is started.
        let again = rig.dispatcher("run-b").hand_out(&ask.proposal(&rig.world), &rig.here(), Go::IfCovered).unwrap();
        assert_eq!((again.id.clone(), again.fresh, again.phase, again.native.clone(), again.held.clone()), (got.id.clone(), false, Phase::Running, Some(native), None), "{way:?}");
        assert_eq!((rig.agents.sessions(), rig.book().all().len()), (1, 1), "{way:?}");

        let task = rig.op(&got.id);
        assert_eq!(task.origin, ask.origin, "the file says how it was asked for");
        assert!(task.grant.is_some(), "{way:?}: a grant covers it");
        // Another press, or another run, is another task.
        let next = rig.dispatcher("run-a").hand_out(&asked(&rig, way, "second").proposal(&rig.world), &rig.here(), Go::IfCovered).unwrap();
        assert!(next.fresh && next.id != got.id && next.phase == Phase::Running, "{way:?}: {next:?}");
        assert_eq!(rig.agents.sessions(), 2);
    }
}

#[test]
fn a_task_that_waits_for_a_yes_is_not_started_by_the_door_and_is_picked_up_where_it_stands() {
    for way in [Way::Press, Way::Run] {
        let rig = Rig::new(&tag("propose", way));
        let ask = asked(&rig, way, "first");
        let checks = rig.authority.checks();
        let waiting = rig.dispatcher("run-a").hand_out(&ask.proposal(&rig.world), &rig.here(), Go::Propose).unwrap();
        assert_eq!((waiting.fresh, waiting.phase, waiting.native.clone(), waiting.held.clone()), (true, Phase::Proposed, None, None), "{way:?}");
        assert_eq!((rig.authority.checks(), rig.agents.sessions()), (checks, 0), "{way:?}: the door asked for no grant and started nothing");

        // A person says yes to what they were shown, and the same press or run, asked to go on, starts it.
        rig.dispatcher("run-a").approve(&waiting.id, &rig.here()).unwrap();
        let started = rig.dispatcher("run-b").hand_out(&ask.proposal(&rig.world), &rig.here(), Go::IfCovered).unwrap();
        assert_eq!((started.id.clone(), started.fresh, started.phase), (waiting.id.clone(), false, Phase::Running), "{way:?}");
        assert_eq!(rig.agents.sessions(), 1);

        // A task that is over is left as it is: asking again starts nothing.
        rig.ended(&waiting.id, super::phase::Outcome::Done);
        let over = rig.dispatcher("run-b").hand_out(&ask.proposal(&rig.world), &rig.here(), Go::IfCovered).unwrap();
        assert_eq!((over.id, over.fresh, over.phase, over.held), (waiting.id, false, Phase::Ended, None), "{way:?}");
        assert_eq!(rig.agents.sessions(), 1);
    }
}

#[test]
fn a_door_that_is_given_no_grants_goes_no_further_than_writing_the_task_down_whoever_asks() {
    for way in [Way::Press, Way::Run] {
        let rig = Rig::new(&tag("no-door", way));
        let ask = asked(&rig, way, "first");
        let bare = super::dispatch::Dispatcher::new(&rig.world.tasks, &rig.world.people, &rig.agents, &rig.agents, "run-a");
        let got = bare.hand_out(&ask.proposal(&rig.world), &rig.here(), Go::IfCovered).unwrap();
        assert_eq!((got.phase, got.native.clone()), (Phase::Proposed, None), "{way:?}");
        assert!(matches!(got.held, Some(Refused::Grant(_))), "{way:?}: {got:?}");
        assert_eq!(rig.agents.sessions(), 0);
        let refused = bare.dispatch(&got.id, &rig.here()).unwrap_err();
        assert!(matches!(refused, Refused::Fault(Fault::Phase { .. })), "a task that was never said yes to is not started: {refused}");
    }
}
