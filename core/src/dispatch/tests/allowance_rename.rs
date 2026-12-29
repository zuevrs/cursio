//! A person who writes the name of an allowed Computer in other capitals has not changed the machine: the settings find one machine for both (`Config::machine`), so its allowance, the places that its
//! work already holds, a place that is held for work, the following of a worker and a notice that waits for its Manager all stay with it, and the allowance is counted once. A name that only begins or
//! ends like it is another machine, and an allowance that was taken back or changed in the same edit is judged as the edit says, never by what was true before it. Simulated Computers only: nothing is
//! started anywhere, nothing is sent, and the names are the ones that the ledger and the settings give each other.

use crate::dispatch::drive::{Ask, Computers, Sent, Told, request, tick};
use crate::dispatch::facts::{Doing, Facts, Folder, Seen as Found};
use crate::dispatch::judge::{Allowance, Target, Why};
use crate::dispatch::ledger::{Assignment, Sending, State, Store, candidates, id_from, same_computer};
use crate::testkit::dispatch_sim::{FIRST, FOLDER, HEAD, Sim, ask, store};
use std::sync::Mutex;

/// What a pass is at when something else happens, counted from the moment that it was planned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Moment {
    /// The nth question how many of the Manager's workers are at work elsewhere. A pass asks it once before it holds a place, and once more before it makes the start, with the place held and the
    /// first look at the Computers already made.
    Elsewhere(u32),
    /// The nth start that is about to be made, with its place already written down as sent.
    Send(u32),
}

type Edit<'a> = Box<dyn FnOnce(&Editing<'a>) + Send + 'a>;

/// The Computers of `Sim`, which finds one by its name in whatever capitals, as the settings find a machine, with a person (or another pass) who changes things at a planned moment of a pass, and a
/// record of what each look and each start was told: the name it was given and, for a look, the folders it was to look in.
struct Editing<'a> {
    sim: &'a Sim,
    looks: Mutex<Vec<(Option<String>, Vec<String>)>>,
    sends: Mutex<Vec<Option<String>>>,
    counts: Mutex<(u32, u32)>,
    edits: Mutex<Vec<(Moment, Edit<'a>)>>,
}

impl<'a> Editing<'a> {
    fn new(sim: &'a Sim) -> Editing<'a> {
        Editing { sim, looks: Mutex::new(Vec::new()), sends: Mutex::new(Vec::new()), counts: Mutex::new((0, 0)), edits: Mutex::new(Vec::new()) }
    }

    /// Does `edit` when the pass reaches `moment`, counted from now.
    fn at(&self, moment: Moment, edit: impl FnOnce(&Editing<'a>) + Send + 'a) {
        *self.counts.lock().unwrap() = (0, 0);
        self.edits.lock().unwrap().push((moment, Box::new(edit)));
    }

    fn reach(&self, moment: Moment) {
        let edit = {
            let mut edits = self.edits.lock().unwrap();
            edits.iter().position(|(planned, _)| *planned == moment).map(|at| edits.remove(at).1)
        };
        if let Some(edit) = edit {
            edit(self);
        }
    }

    /// The folders of each look that was asked of the machine called `name`, in whatever capitals.
    fn looked_at(&self, name: &str) -> Vec<Vec<String>> {
        self.looks.lock().unwrap().iter().filter(|(asked, _)| asked.as_deref().is_some_and(|asked| asked.eq_ignore_ascii_case(name))).map(|(_, folders)| folders.clone()).collect()
    }

    /// The names that the starts were sent to, in order.
    fn sent_to(&self) -> Vec<String> {
        self.sends.lock().unwrap().iter().map(|name| name.clone().unwrap_or_else(|| "this computer".to_string())).collect()
    }
}

impl Computers for Editing<'_> {
    fn allowed(&self) -> Vec<Allowance> {
        self.sim.allowed()
    }

    fn cap(&self) -> u32 {
        self.sim.cap()
    }

    fn elsewhere(&self, manager: u32) -> u32 {
        let nth = {
            let mut counts = self.counts.lock().unwrap();
            counts.0 += 1;
            counts.0
        };
        self.reach(Moment::Elsewhere(nth));
        self.sim.elsewhere(manager)
    }

    fn closed(&self, managers: &[u32]) -> Vec<u32> {
        self.sim.closed(managers)
    }

    fn look(&self, computer: Option<&str>, ask: &Ask<'_>) -> Facts {
        self.looks.lock().unwrap().push((computer.map(str::to_string), ask.folders.to_vec()));
        self.sim.look(computer, ask)
    }

    fn send(&self, sending: &Sending) -> Sent {
        let nth = {
            let mut counts = self.counts.lock().unwrap();
            counts.1 += 1;
            counts.1
        };
        self.sends.lock().unwrap().push(sending.computer.clone());
        self.reach(Moment::Send(nth));
        self.sim.send(sending)
    }

    fn tell(&self, manager: u32, run: Option<u64>, text: &str) -> Told {
        self.sim.tell(manager, run, text)
    }
}

/// The person writes the name of an allowed Computer another way.
fn write_name(sim: &Sim, from: &str, to: &str) {
    for allowance in sim.allowed.lock().unwrap().iter_mut().filter(|allowance| allowance.name == from) {
        allowance.name = to.to_string();
    }
}

/// This Computer is at its limit of Threads, so that what a Manager hands out goes to the Computers that the person allowed.
fn this_is_full(sim: &Sim) {
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
}

/// The link to the Computer `name` breaks, or comes back.
fn link(sim: &Sim, name: &str, up: bool) {
    sim.with(Some(name), |host| {
        host.up = up;
        host.why_down = "ssh: connect timed out".to_string();
    });
}

/// One beat of the window's timer, a good while after the last: the steps of a pass go through the ledger.
fn beat(sim: &Sim, world: &Editing<'_>, store: &Store) {
    sim.tick(120);
    tick(store, world).unwrap();
}

fn item(store: &Store, id: &str) -> Assignment {
    store.read().unwrap().get(id).unwrap().clone()
}

fn state(store: &Store, id: &str) -> State {
    item(store, id).state
}

/// The pane that a start on another Computer began as.
fn pane_of(placed: &Assignment) -> u32 {
    let State::Started { computer: Some(_), pane, .. } = placed.state else { panic!("{placed:?}") };
    pane
}

/// The Computer that a worker began on, as the ledger names it.
fn began_on(placed: &Assignment) -> &str {
    match &placed.state {
        State::Started { computer: Some(name), .. } | State::Over { computer: Some(name), .. } => name,
        other => panic!("it did not begin on another Computer: {other:?}"),
    }
}

/// How many workers of the Computer `name`, as it was added to the world, are at work.
fn at_work(sim: &Sim, name: &str) -> usize {
    sim.of(Some(name), |host| host.workers.iter().filter(|worker| worker.ended.is_none()).count())
}

#[test]
fn an_allowance_is_kept_for_the_work_of_each_spelling_of_the_name_and_counted_once() {
    let sim = Sim::new();
    sim.add("Mini", 2);
    this_is_full(&sim);
    let store = store(&sim, "twice-written");
    let world = Editing::new(&sim);
    let first = request(&store, &world, ask("a")).unwrap().0;
    assert_eq!(began_on(&first), "Mini");
    // The person writes the name another way, and again: the two places that were allowed stand for the one machine under each name.
    write_name(&sim, "Mini", "mini");
    let second = request(&store, &world, ask("b")).unwrap().0;
    assert_eq!(began_on(&second), "mini");
    write_name(&sim, "mini", "MINI");
    let third = request(&store, &world, ask("c")).unwrap().0;
    let fourth = request(&store, &world, ask("d")).unwrap().0;
    assert_eq!((third.state.clone(), fourth.state.clone()), (State::Waiting, State::Waiting), "both places that were allowed are in use");
    assert_eq!(item(&store, &third.id).reasons, [(None, Why::HostFull { working: 1, limit: 1 }), (Some("MINI".to_string()), Why::OwnerFull { ours: 2, workers: 2 })]);
    for _ in 0..2 {
        beat(&sim, &world, &store);
    }
    assert_eq!((state(&store, &third.id), state(&store, &fourth.id)), (State::Waiting, State::Waiting));
    assert_eq!((sim.began(), at_work(&sim, "Mini")), (2, 2));
    // The first worker ends: its place is freed, once, and goes to the one that waited longer, under the name as it is written now; the other worker and the one that still waits are as they were.
    sim.with(Some("Mini"), |host| host.worker_ends(pane_of(&first), 0));
    beat(&sim, &world, &store);
    assert!(matches!(state(&store, &first.id), State::Over { .. }), "{:?}", state(&store, &first.id));
    assert_eq!(began_on(&item(&store, &third.id)), "MINI");
    assert_eq!(state(&store, &fourth.id), State::Waiting);
    assert!(matches!(state(&store, &second.id), State::Started { .. }));
    assert_eq!((sim.began(), at_work(&sim, "Mini")), (3, 2), "one place was freed and one was given");
    // What each worker began as is left as it is written in the ledger, and its end is told once, to the Manager that asked.
    assert_eq!((began_on(&item(&store, &first.id)), began_on(&item(&store, &second.id))), ("Mini", "mini"));
    let told = sim.told();
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].0 == 7 && told[0].1.contains("Worker a on Mini"), "{told:?}");
}

#[test]
fn a_computer_that_comes_back_while_its_name_is_written_another_way_is_given_no_more_than_it_was_allowed() {
    let sim = Sim::new();
    sim.add("Mini", 1);
    this_is_full(&sim);
    link(&sim, "Mini", false);
    let store = store(&sim, "back-and-renamed");
    let world = Editing::new(&sim);
    let first = request(&store, &world, ask("a")).unwrap().0;
    let second = request(&store, &world, ask("b")).unwrap().0;
    assert_eq!((first.state.clone(), second.state.clone()), (State::Waiting, State::Waiting));
    // It comes back, and while the first start is made the person writes its name another way: what the same pass goes on to place is held to the one place that was allowed.
    link(&sim, "Mini", true);
    world.at(Moment::Send(1), |world| write_name(world.sim, "Mini", "mini"));
    sim.tick(120);
    let changed = tick(&store, &world).unwrap();
    assert_eq!(changed.iter().map(|placed| placed.id.as_str()).collect::<Vec<_>>(), [first.id.as_str()], "only the first was placed in this pass");
    assert_eq!(began_on(&item(&store, &first.id)), "Mini");
    assert_eq!(state(&store, &second.id), State::Waiting);
    assert_eq!(item(&store, &second.id).reasons, [(None, Why::HostFull { working: 1, limit: 1 }), (Some("mini".to_string()), Why::OwnerFull { ours: 1, workers: 1 })]);
    assert_eq!(sim.began(), 1);
    assert_eq!(world.sent_to(), ["Mini"]);
    // The first worker ends, and the place that it held is the second's, under the name as it is written now.
    sim.with(Some("Mini"), |host| host.worker_ends(pane_of(&item(&store, &first.id)), 0));
    beat(&sim, &world, &store);
    assert_eq!(began_on(&item(&store, &second.id)), "mini");
    assert_eq!((sim.began(), at_work(&sim, "Mini")), (2, 1));
}

#[test]
fn work_that_ended_while_a_computer_was_away_frees_its_place_after_the_name_was_written_another_way() {
    let sim = Sim::new();
    sim.add("Mini", 2);
    this_is_full(&sim);
    let store = store(&sim, "away-and-renamed");
    let world = Editing::new(&sim);
    let first = request(&store, &world, ask("a")).unwrap().0;
    let second = request(&store, &world, ask("b")).unwrap().0;
    // Both workers are followed from the first beat on.
    beat(&sim, &world, &store);
    // The link breaks, the person writes the name another way, a third piece of work asks, and the first worker ends where nobody can see it.
    link(&sim, "Mini", false);
    write_name(&sim, "Mini", "mini");
    let third = request(&store, &world, ask("c")).unwrap().0;
    assert_eq!(third.state, State::Waiting);
    sim.with(Some("Mini"), |host| host.worker_ends(pane_of(&first), 0));
    for _ in 0..3 {
        beat(&sim, &world, &store);
    }
    // Nothing is decided from what it cannot say: the first still holds its place, the third waits, and nothing was told.
    assert!(matches!(state(&store, &first.id), State::Started { .. }));
    assert_eq!(state(&store, &third.id), State::Waiting);
    assert!(sim.told().is_empty(), "{:?}", sim.told());
    // It comes back: the first is over, its end is told once to the Manager that asked, and its place goes to the third under the name as it is written now. The second worker is where it was.
    link(&sim, "Mini", true);
    beat(&sim, &world, &store);
    assert!(matches!(state(&store, &first.id), State::Over { .. }), "{:?}", state(&store, &first.id));
    assert_eq!(began_on(&item(&store, &third.id)), "mini");
    assert!(matches!(state(&store, &second.id), State::Started { .. }));
    let told = sim.told();
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].0 == 7 && told[0].1.contains("Worker a on Mini"), "{told:?}");
    // The allowance still holds: the two places are in use again, and a fourth waits.
    let fourth = request(&store, &world, ask("d")).unwrap().0;
    assert_eq!(fourth.state, State::Waiting);
    assert_eq!((sim.began(), at_work(&sim, "Mini")), (3, 2));
    for _ in 0..2 {
        beat(&sim, &world, &store);
    }
    assert_eq!((state(&store, &fourth.id), sim.told().len()), (State::Waiting, 1), "nothing is told or started twice");
}

#[test]
fn a_notice_that_waits_for_its_manager_is_handed_over_once_to_that_manager_whatever_the_name_is_written_like_meanwhile() {
    let sim = Sim::new();
    sim.add("devbox", 2);
    this_is_full(&sim);
    let store = store(&sim, "queued-notice");
    let world = Editing::new(&sim);
    let first = request(&store, &world, ask("a")).unwrap().0;
    let pane = pane_of(&first);
    // The worker is followed from the first beat on.
    beat(&sim, &world, &store);
    // The person writes the name another way, and the worker asks a question that its Manager's pane does not take at once (it waits for its user): the notice stays to be handed over again.
    write_name(&sim, "devbox", "DevBox");
    sim.tells.lock().unwrap().push_back(Told::Refused("it waits for its user".to_string()));
    sim.with(Some("devbox"), |host| host.worker_says(pane, Doing::Asking, Some("Which branch?")));
    beat(&sim, &world, &store);
    let waiting = item(&store, &first.id).relay.unwrap().notice.expect("the notice waits for a taker");
    assert_eq!(waiting.tries, 1, "{waiting:?}");
    assert!(sim.told().is_empty());
    // It is written another way again while the notice waits, and work that is asked for now begins under that name and is followed too.
    write_name(&sim, "DevBox", "DEVBOX");
    let second = request(&store, &world, ask("b")).unwrap().0;
    assert_eq!(began_on(&second), "DEVBOX");
    sim.tick(40);
    beat(&sim, &world, &store);
    sim.with(Some("devbox"), |host| host.worker_says(pane_of(&second), Doing::Finished, Some("done b")));
    for _ in 0..3 {
        beat(&sim, &world, &store);
    }
    // Each notice was handed over once, to the pane of the Manager that asked, and names the Computer as its worker began on it: the commands that it tells the Manager to use find the machine in any capitals.
    let told = sim.told();
    assert_eq!(told.iter().map(|(manager, _)| *manager).collect::<Vec<_>>(), [7, 7], "{told:?}");
    assert!(told[0].1.contains("Worker a on devbox") && told[0].1.contains(&format!("--machine devbox {pane}")) && told[0].1.contains("Which branch?"), "{told:?}");
    assert!(told[1].1.contains("Worker b on DEVBOX") && told[1].1.contains("done b"), "{told:?}");
    for placed in [&first, &second] {
        let relay = item(&store, &placed.id).relay.unwrap();
        assert_eq!((relay.told, relay.notice, relay.ended), (1, None, None), "{placed:?}");
    }
    // The assignments are as they were made: where each began is written as it was. The second worker is over and its place is free: the next work goes there, and the one after it waits.
    assert_eq!((began_on(&item(&store, &first.id)), began_on(&item(&store, &second.id))), ("devbox", "DEVBOX"));
    assert!(matches!(state(&store, &second.id), State::Over { .. }), "{:?}", state(&store, &second.id));
    let third = request(&store, &world, ask("c")).unwrap().0;
    assert_eq!(began_on(&third), "DEVBOX");
    let fourth = request(&store, &world, ask("d")).unwrap().0;
    assert_eq!(fourth.state, State::Waiting, "the first worker and the third hold the two places");
    assert_eq!((sim.began(), sim.told().len()), (3, 2));
}

#[test]
fn a_name_that_only_begins_or_ends_like_the_one_written_again_is_another_machine() {
    let sim = Sim::new();
    sim.add("Mini", 1).add("mini2", 1).add("minimal", 1).add("my-mini", 1);
    this_is_full(&sim);
    let store = store(&sim, "other-machines");
    let world = Editing::new(&sim);
    let first = request(&store, &world, ask("a")).unwrap().0;
    assert_eq!(began_on(&first), "Mini");
    write_name(&sim, "Mini", "mini");
    // The machine that was written another way is full, and no other is taken for it: each of the next goes to the machine whose name it is, and the one after them waits.
    let others: Vec<Assignment> = ["b", "c", "d"].into_iter().map(|key| request(&store, &world, ask(key)).unwrap().0).collect();
    assert_eq!(others.iter().map(began_on).collect::<Vec<_>>(), ["mini2", "minimal", "my-mini"]);
    let waits = request(&store, &world, ask("e")).unwrap().0;
    assert_eq!(waits.state, State::Waiting);
    assert_eq!(world.sent_to(), ["Mini", "mini2", "minimal", "my-mini"]);
    // A worker of one machine that ends frees the place of that machine and of no other: what waits goes there.
    sim.with(Some("mini2"), |host| host.worker_ends(pane_of(&others[0]), 0));
    beat(&sim, &world, &store);
    assert!(matches!(state(&store, &others[0].id), State::Over { .. }));
    assert_eq!(began_on(&item(&store, &waits.id)), "mini2");
    for placed in [&first, &others[1], &others[2]] {
        assert!(matches!(state(&store, &placed.id), State::Started { .. }), "{placed:?}");
    }
    assert_eq!([at_work(&sim, "Mini"), at_work(&sim, "mini2"), at_work(&sim, "minimal"), at_work(&sim, "my-mini")], [1, 1, 1, 1]);
}

/// What the person does in the edit that writes the name another way (besides the capitals), how they undo it, and what the start is held to meanwhile (none: it is made).
struct Change {
    what: &'static str,
    edit: fn(&Sim),
    mend: fn(&Sim),
    held_to: Option<fn(&Why) -> bool>,
}

fn change_the_allowance(sim: &Sim, change: impl FnOnce(&mut Allowance)) {
    change(sim.allowed.lock().unwrap().iter_mut().find(|allowance| allowance.name == "mini").expect("the allowance that was written another way"));
}

/// `Mini` has the project at the commit `head`.
fn behind(sim: &Sim, head: &str) {
    sim.with(Some("Mini"), |host| host.folders[0].seen = Found::Repo { first: FIRST.to_string(), head: head.to_string(), dirty: false });
}

#[test]
fn a_place_held_under_the_old_capitals_is_judged_by_the_edit_that_wrote_the_new_ones() {
    let changes = [
        Change { what: "only the capitals", edit: |_| {}, mend: |_| {}, held_to: None },
        Change {
            what: "and no place is allowed any more",
            edit: |sim| change_the_allowance(sim, |allowance| allowance.workers = 0),
            mend: |sim| change_the_allowance(sim, |allowance| allowance.workers = 1),
            held_to: Some(|why| matches!(why, Why::NotAllowed)),
        },
        Change {
            what: "and the allowance is taken back",
            edit: |sim| sim.take_back("mini"),
            mend: |sim| sim.allowed.lock().unwrap().push(Allowance { name: "mini".to_string(), workers: 1, folders: vec![FOLDER.to_string()] }),
            held_to: Some(|why| matches!(why, Why::NotAllowed)),
        },
        Change {
            what: "and another folder is listed, which holds another project",
            edit: |sim| {
                sim.with(Some("Mini"), |host| host.folders.push(Folder { path: "/other".to_string(), seen: Found::Repo { first: "9999999zzzz".to_string(), head: HEAD.to_string(), dirty: false } }));
                change_the_allowance(sim, |allowance| allowance.folders = vec!["/other".to_string()]);
            },
            mend: |sim| change_the_allowance(sim, |allowance| allowance.folders = vec![FOLDER.to_string()]),
            held_to: Some(|why| matches!(why, Why::ProjectMissing { .. })),
        },
        Change { what: "and it stands at another commit", edit: |sim| behind(sim, "older"), mend: |sim| behind(sim, HEAD), held_to: Some(|why| matches!(why, Why::Revision { .. })) },
        Change {
            what: "and the agent uses another account there",
            edit: |sim| {
                sim.with(Some("Mini"), |host| host.agent.as_mut().unwrap().account = Some("other".to_string()));
            },
            mend: |sim| {
                sim.with(Some("Mini"), |host| host.agent.as_mut().unwrap().account = None);
            },
            held_to: Some(|why| matches!(why, Why::Account { .. })),
        },
    ];
    for Change { what, edit, mend, held_to } in changes {
        let sim = Sim::new();
        sim.add("Mini", 1);
        this_is_full(&sim);
        let store = store(&sim, "held-then-edited");
        let world = Editing::new(&sim);
        // The place is held on `Mini`, and before the start is made the person edits the settings, and what was said of the Computer is older than a second look trusts.
        world.at(Moment::Elsewhere(1), move |world| {
            write_name(world.sim, "Mini", "mini");
            edit(world.sim);
            world.sim.tick(6);
        });
        let placed = request(&store, &world, ask("a")).unwrap().0;
        match held_to {
            None => {
                assert_eq!(began_on(&placed), "Mini", "{what}: {placed:?}");
                assert_eq!(sim.began(), 1, "{what}");
                assert_eq!(world.sent_to(), ["Mini"], "{what}");
            }
            Some(why) => {
                assert_eq!(placed.state, State::Waiting, "{what}: {placed:?}");
                assert_eq!((sim.began(), world.sent_to().len()), (0, 0), "{what}: nothing was sent");
                let reasons = item(&store, &placed.id).reasons;
                assert!(matches!(reasons.as_slice(), [(Some(name), said)] if name == "Mini" && why(said)), "{what}: {reasons:?}");
                // The edit stands, and the beats that follow send nothing either.
                for _ in 0..2 {
                    beat(&sim, &world, &store);
                }
                assert_eq!((state(&store, &placed.id), sim.began()), (State::Waiting, 0), "{what}");
                // It is mended, and the next beat makes the start once, under the name as it is written now.
                mend(&sim);
                beat(&sim, &world, &store);
                assert_eq!(began_on(&item(&store, &placed.id)), "mini", "{what}");
                assert_eq!(sim.began(), 1, "{what}");
                assert_eq!(world.sent_to(), ["mini"], "{what}");
            }
        }
        for _ in 0..2 {
            beat(&sim, &world, &store);
        }
        assert_eq!(sim.began(), 1, "{what}: it was made once");
    }
}

#[test]
fn a_start_that_is_on_its_way_under_the_old_capitals_holds_its_place_against_the_new_ones() {
    let sim = Sim::new();
    sim.add("Mini", 1);
    this_is_full(&sim);
    let store = store(&sim, "on-its-way");
    let met = Mutex::new(None);
    let world = Editing::new(&sim);
    // While the start is on its way, the person writes the name another way and the Manager asks for more work: the place that the start holds is counted for the machine under its new name.
    world.at(Moment::Send(1), |world| {
        write_name(world.sim, "Mini", "mini");
        let more = request(&store, world, ask("b")).unwrap().0;
        *met.lock().unwrap() = Some((more, state(&store, &id_from(7, "a"))));
    });
    let first = request(&store, &world, ask("a")).unwrap().0;
    let (more, meanwhile) = met.lock().unwrap().take().expect("the other pass came");
    assert!(matches!(&meanwhile, State::Sent { computer: Some(name), .. } if name == "Mini"), "{meanwhile:?}");
    assert_eq!(more.state, State::Waiting, "the place that is held is the one that was allowed");
    assert_eq!(began_on(&first), "Mini");
    assert_eq!(sim.began(), 1);
    assert_eq!(world.sent_to(), ["Mini"]);
}

#[test]
fn a_world_that_lists_one_machine_twice_in_other_capitals_has_one_allowance_one_look_and_one_limit() {
    let sim = Sim::new();
    sim.add("Mini", 1);
    // A second entry for the same machine, in other capitals, with a limit of its own: the settings never hand it over (`real::allowances` keeps the first), and a world is not trusted to keep from it.
    sim.allowed.lock().unwrap().push(Allowance { name: "mini".to_string(), workers: 5, folders: vec![FOLDER.to_string()] });
    this_is_full(&sim);
    let store = store(&sim, "listed-twice");
    let world = Editing::new(&sim);
    let first = request(&store, &world, ask("a")).unwrap().0;
    assert_eq!(began_on(&first), "Mini");
    let asked = world.looked_at("mini").len();
    let second = request(&store, &world, ask("b")).unwrap().0;
    assert_eq!(second.state, State::Waiting, "one place was allowed on the machine, whatever the entries that name it");
    assert_eq!(world.looked_at("mini").len() - asked, 1, "the machine is one, and is looked at once");
    // Its reason is said once, under the first entry's name, and the place is never held and let go of again: the start waits for the one place that was allowed.
    assert_eq!(item(&store, &second.id).reasons, [(None, Why::HostFull { working: 1, limit: 1 }), (Some("Mini".to_string()), Why::OwnerFull { ours: 1, workers: 1 })]);
    for _ in 0..3 {
        beat(&sim, &world, &store);
    }
    assert_eq!((state(&store, &second.id), sim.began()), (State::Waiting, 1));
    assert_eq!(world.sent_to(), ["Mini"]);
    sim.with(Some("Mini"), |host| host.worker_ends(pane_of(&first), 0));
    beat(&sim, &world, &store);
    assert_eq!(began_on(&item(&store, &second.id)), "Mini", "the place that was freed is the first entry's, which is the one that stands");
    assert_eq!((sim.began(), at_work(&sim, "Mini")), (2, 1));
}

#[test]
fn the_list_of_candidates_holds_a_machine_once_whatever_the_capitals_and_never_joins_another() {
    let listed = |names: &[(&str, u32)]| -> Vec<Allowance> { names.iter().map(|(name, workers)| Allowance { name: name.to_string(), workers: *workers, folders: vec![FOLDER.to_string()] }).collect() };
    let allowed = listed(&[("Mini", 1), ("mini", 5), ("minimal", 2), ("MINI", 9), ("mini2", 3), (" Mini ", 4), ("Mini", 7)]);
    let found = candidates(&allowed);
    // This Computer first; then each machine once, as the first entry names it and with the first entry's limit.
    let named: Vec<(Option<&str>, Option<u32>)> = found.iter().map(|(name, target)| (*name, if let Target::There(allowance) = target { Some(allowance.workers) } else { None })).collect();
    assert_eq!(named, [(None, None), (Some("Mini"), Some(1)), (Some("minimal"), Some(2)), (Some("mini2"), Some(3))]);
    // The rule is the settings' own (`Config::machine`): capitals of the ASCII letters and the spaces around the name, and nothing else.
    for (a, b, same) in [
        ("Mini", "mini", true),
        ("DevBox", "devbox", true),
        ("devbox", " devbox\t", true),
        ("mini", "mini2", false),
        ("mini", "minimal", false),
        ("mini", "my-mini", false),
        ("mini", "mi ni", false),
        ("mini", "", false),
        ("k", "\u{212a}", false),
        ("\u{e4}", "\u{c4}", false),
    ] {
        assert_eq!(same_computer(Some(a), Some(b)), same, "{a:?} and {b:?}");
        assert_eq!(same_computer(Some(b), Some(a)), same, "{b:?} and {a:?}");
    }
    assert!(same_computer(None, None) && !same_computer(None, Some("mini")) && !same_computer(Some("mini"), None), "this Computer is not a machine of that name");
}
