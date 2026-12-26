//! Ticket checks and the distinction between an approved action lease and a view lease.

use super::super::fake_tests::WINDOW_AT;
use super::super::platform::{Looks, MOST_TICKETS, Offer, TICKET_MS};
use super::place_tests::{MOVED, at, told_of_moves};
use super::*;

/// The fake Windows behind a gate that says whether the window of a lease is still there, as the shipped one does.
struct Watching(Arc<World>);

impl Gate for Watching {
    fn call(&self, request: &Value) -> Value {
        self.0.call(request)
    }

    fn name(&self, window: u32) -> Option<Named> {
        self.0.name(window)
    }

    fn is_there(&self, window: &str) -> bool {
        self.0.adapter.locked().is_there(window)
    }

    fn place(&self, lease: &str, window: &str, generation: &str) -> Option<crate::screen::attended::Rect> {
        self.0.place(lease, window, generation)
    }

    fn now(&self) -> u64 {
        self.0.now()
    }
}

/// The assembly, open over the platform that a person is given on a PC and the fake Windows. The one controller of the process is this one until it is dropped.
struct Looking {
    live: Arc<Live>,
    looks: Arc<Looks<Watching>>,
    world: Arc<World>,
    _alone: MutexGuard<'static, ()>,
}

impl Drop for Looking {
    fn drop(&mut self) {
        uninstall();
    }
}

fn looking(world: World) -> Looking {
    let alone = ALONE.locked();
    uninstall();
    let (world, port) = (Arc::new(world), Arc::new(Port::new()));
    let looks = Arc::new(Looks::new(Watching(world.clone())));
    let live = Live::open(Consent::when(true), Some(policy()), looks.clone(), port).expect("it opens");
    live.thread_began(THREAD, "claude-code", &json!({}), true).expect("the Thread is bound");
    Looking { live, looks, world, _alone: alone }
}

impl Looking {
    /// The list, as the screen button makes it.
    fn offer(&self) -> Offer {
        let adapter = self.world.adapter.locked();
        self.looks.offer(&adapter.backend, 13)
    }

    /// The ticket that the list gives the window with this title.
    fn ticket_of(&self, title: &str) -> u32 {
        self.offer().windows.iter().find(|window| window.title == title).map(|window| window.id).expect("the window is in the list")
    }

    fn lease(&self) -> Option<String> {
        self.live.controller().lease_of(THREAD)
    }

    /// How many requests the adapter has been asked.
    fn asked(&self) -> usize {
        self.world.ops().len()
    }
}

#[test]
fn a_window_is_lent_by_its_ticket_and_the_numbers_of_the_system_are_no_windows() {
    let looking = looking(World::new());
    let offer = looking.offer();
    assert_eq!(offer.unlisted, None);
    assert_eq!(offer.windows.iter().map(|window| window.title.as_str()).collect::<Vec<_>>(), ["Notes", "Mail"]);
    let notes = offer.windows[0].id;
    assert!(offer.windows.iter().all(|window| window.id != WINDOW as u32 && window.id != OTHER as u32), "the strip is told a ticket and never the system's number");

    // The system's own number of a window, and a number that nobody offered, are not windows that can be lent.
    for number in [WINDOW as u32, OTHER as u32, 0x999, notes + 1000, 0] {
        let refusal = looking.live.share(THREAD, number, Authority::View, 60_000).expect_err("that is no ticket");
        assert_eq!(refusal.code, Code::Failed, "{number:#x}");
        assert!(refusal.reason.contains("not in the list"), "{number:#x}: {}", refusal.reason);
    }
    assert_eq!(looking.asked(), 0, "the adapter was not asked to look at any of them");
    assert_eq!(looking.lease(), None);

    // A ticket is lent to be looked at.
    looking.live.share(THREAD, notes, Authority::View, 60_000).expect("a window of the list is lent");
    assert!(looking.lease().is_some());
    assert_eq!(looking.looks.standing(), Standing::Running);
    assert_eq!(looking.world.ops(), ["preview"], "the one look that makes the adapter's lease");
    looking.world.nothing_was_done();
}

#[test]
fn a_ticket_names_the_window_as_it_was_when_the_list_was_made() {
    type Change = fn(&mut Fake);
    let changes: [(&str, Change); 4] = [
        ("closed", |fake| fake.windows.retain(|window| window.hwnd != WINDOW)),
        ("its number is another window's now", |fake| fake.window_mut(WINDOW).thread += 1),
        ("its program was started again", |fake| fake.program_mut(2000).started += 1),
        ("its program ended", |fake| {
            fake.programs.remove(&2000);
        }),
    ];
    for (what, change) in changes {
        let looking = looking(World::new());
        let notes = looking.ticket_of("Notes");
        looking.world.fake(change);
        let refusal = looking.live.share(THREAD, notes, Authority::View, 60_000).expect_err("that window is not the one that was offered");
        assert_eq!(refusal.code, Code::Failed, "{what}");
        assert_eq!(looking.lease(), None, "{what}");
        assert_eq!(looking.asked(), 0, "{what}: the adapter was not asked to look");
        assert_eq!(looking.looks.standing(), Standing::Idle, "{what}");
    }
}

#[test]
fn a_ticket_is_good_for_a_few_minutes_and_a_list_made_again_gives_new_ones() {
    let looking = looking(World::new());
    let notes = looking.ticket_of("Notes");
    looking.world.fake(|fake| fake.now += TICKET_MS + 1);
    let refusal = looking.live.share(THREAD, notes, Authority::View, 60_000).expect_err("the list is old");
    assert!(refusal.reason.contains("not in the list"), "{}", refusal.reason);
    assert_eq!(looking.asked(), 0);
    // The list made now is the person's to choose from, and it is good.
    let notes = looking.ticket_of("Notes");
    looking.world.fake(|fake| fake.now += TICKET_MS - 1);
    looking.live.share(THREAD, notes, Authority::View, 60_000).expect("a ticket of a list that is not old is good");
}

#[test]
fn only_the_last_lists_are_kept_and_the_oldest_ticket_goes_first() {
    let looking = looking(World::new());
    let first = looking.ticket_of("Notes");
    for _ in 0..MOST_TICKETS {
        looking.offer();
    }
    let refusal = looking.live.share(THREAD, first, Authority::View, 60_000).expect_err("the oldest tickets are let go of");
    assert!(refusal.reason.contains("not in the list"), "{}", refusal.reason);
    let last = looking.ticket_of("Notes");
    looking.live.share(THREAD, last, Authority::View, 60_000).expect("the last list's ticket is good");
}

#[test]
fn a_view_pick_cannot_be_replayed_to_arm_a_second_lease() {
    let looking = looking(World::new());
    let notes = looking.ticket_of("Notes");
    let picked = looking.looks.pick(notes).expect("a listed ticket");
    looking.looks.arm(THREAD, "view", &picked, false, 60).expect("a view lease");
    assert!(looking.looks.arm(THREAD, "replacement", &picked, true, 60).is_err());
    looking.world.nothing_was_done();
}

#[test]
fn a_listed_action_lease_invokes_once_and_spends_the_frame() {
    let looking = looking(World::new());
    let notes = looking.ticket_of("Notes");
    looking.live.share(THREAD, notes, Authority::Do, 60_000).expect("explicit authority on a listed window");
    let facts = looking.live.controller().lease_facts(THREAD).expect("a lease");
    looking.world.nothing_was_done();
    let request = |op: &str, extra: Value| {
        let mut request = json!({ "v": 1, "op": op, "thread": THREAD, "lease": facts.id, "window": facts.window,
            "generation": facts.generation, "scope": "window" });
        request.as_object_mut().expect("request").extend(extra.as_object().expect("fields").clone());
        request
    };
    let preview = looking.looks.call(&request("preview", json!({})));
    let frame = preview["evidence"]["frame"].as_str().expect("a frame");
    let press = request("act", json!({ "frame": frame, "selector": { "ref": 2 }, "action": "press" }));
    let reply = looking.looks.call(&press);
    assert!(is_ok(&reply), "{reply}");
    assert!(!is_ok(&looking.looks.call(&press)));
    assert_eq!(looking.world.fake(|fake| fake.done.clone()), [(WINDOW, vec![42, 2], Do::Invoke)]);
}

#[test]
fn a_look_is_not_worked_by_the_door_whatever_it_is_asked() {
    let looking = looking(World::new());
    let notes = looking.ticket_of("Notes");
    looking.live.share(THREAD, notes, Authority::View, 60_000).expect("lent to look");
    let facts = looking.live.controller().lease_facts(THREAD).expect("lent");
    let request = |op: &str, more: Value| {
        let mut request = json!({ "v": 1, "op": op, "thread": THREAD, "lease": facts.id, "window": facts.window, "generation": facts.generation, "scope": "window" });
        for (key, value) in more.as_object().expect("an object") {
            request[key] = value.clone();
        }
        request
    };
    let looked = looking.looks.call(&request("preview", json!({})));
    assert!(is_ok(&looked), "{looked}");
    let frame = looked["evidence"]["frame"].as_str().expect("a frame").to_string();
    for action in ["press", "invoke", "set_value"] {
        let pressed = looking.looks.call(&request("act", json!({ "frame": frame, "selector": { "ref": 2 }, "action": action })));
        assert_eq!(code_of(&pressed), "view_only", "{action}: {pressed}");
    }
    looking.world.nothing_was_done();
    assert!(looking.world.fake(|fake| fake.lights.is_empty()), "nothing was framed either");
}

#[test]
fn a_window_that_is_closed_ends_the_lease_at_the_next_poll_with_no_request_made_for_it() {
    type Change = fn(&mut Fake);
    let changes: [(&str, Change); 4] = [
        ("closed", |fake| fake.windows.retain(|window| window.hwnd != WINDOW)),
        ("its number is another window's now", |fake| fake.window_mut(WINDOW).thread += 1),
        ("its program was started again", |fake| fake.program_mut(2000).started += 1),
        ("its program ended", |fake| {
            fake.programs.remove(&2000);
        }),
    ];
    for (what, change) in changes {
        let looking = looking(World::new());
        let notes = looking.ticket_of("Notes");
        looking.live.share(THREAD, notes, Authority::View, 60_000).expect("lent to look");
        let lease = looking.lease().expect("lent");
        let before = looking.asked();

        looking.world.fake(change);
        looking.live.poll();

        assert_eq!(looking.lease(), None, "{what}: the host's lease ended at the poll");
        assert_eq!(looking.looks.standing(), Standing::Revoked, "{what}");
        assert_eq!(looking.world.lease(&lease).map(|(state, _)| state), Some("revoked".to_string()), "{what}: the adapter's lease was stopped");
        // Two lets-go cross and nothing else: the door's own, for the lease that it ended, and the one that the host makes when its controller takes the lease away.
        let after = looking.world.ops()[before..].to_vec();
        assert!(!after.is_empty() && after.iter().all(|op| op == "stop"), "{what}: nothing was asked of the window but to let go: {after:?}");
        looking.world.nothing_was_done();
    }
}

#[test]
fn a_window_that_is_only_hidden_minimized_or_behind_another_does_not_end_the_lease_at_the_poll() {
    type Change = fn(&mut Fake);
    let changes: [(&str, Change); 4] = [
        ("minimized", |fake| fake.window_mut(WINDOW).minimized = true),
        ("hidden", |fake| fake.window_mut(WINDOW).visible = false),
        ("on another desktop", |fake| fake.window_mut(WINDOW).cloaked = true),
        ("behind another", |fake| fake.raise(OTHER)),
    ];
    for (what, change) in changes {
        let looking = looking(World::new());
        let notes = looking.ticket_of("Notes");
        looking.live.share(THREAD, notes, Authority::View, 60_000).expect("lent to look");
        let before = looking.asked();

        looking.world.fake(change);
        looking.live.poll();

        assert!(looking.lease().is_some(), "{what}: it is still lent");
        assert_eq!(looking.looks.standing(), Standing::Running, "{what}");
        assert_eq!(looking.asked(), before, "{what}: the poll asked the adapter nothing");
    }
}

#[test]
fn the_person_takes_the_lease_back_and_the_list_is_torn_up() {
    let looking = looking(World::new());
    let notes = looking.ticket_of("Notes");
    looking.live.share(THREAD, notes, Authority::View, 60_000).expect("lent to look");

    looking.live.take_back();
    assert_eq!(looking.lease(), None);
    assert_eq!(looking.looks.standing(), Standing::Revoked);
    let refusal = looking.live.share(THREAD, notes, Authority::View, 60_000).expect_err("the list that was shown is no more");
    assert!(refusal.reason.contains("not in the list"), "{}", refusal.reason);

    // A list that is made now is the person's to choose from.
    let again = looking.ticket_of("Notes");
    assert_ne!(again, notes, "a ticket is never given twice");
    looking.live.share(THREAD, again, Authority::View, 60_000).expect("a new list, a new yes");
    assert!(looking.lease().is_some());
}

#[test]
fn lending_the_same_window_again_takes_the_place_of_the_lease_with_the_same_ticket() {
    let looking = looking(World::new());
    let notes = looking.ticket_of("Notes");
    looking.live.share(THREAD, notes, Authority::View, 60_000).expect("lent to look");
    let first = looking.lease().expect("lent");
    looking.live.share(THREAD, notes, Authority::View, 60_000).expect("the person says yes again");
    let second = looking.lease().expect("lent");
    assert_ne!(first, second, "it is a new lease with its own yes");
    assert_eq!(looking.looks.standing(), Standing::Running);
}

#[test]
fn a_list_that_cannot_be_made_says_why_and_offers_nothing() {
    let world = World::new();
    world.fake(|fake| fake.calm = false);
    let looking = looking(world);
    let offer = looking.offer();
    assert!(offer.windows.is_empty());
    assert!(offer.unlisted.is_some_and(|why| why.contains("locked")), "the words of why are the system's");
    let refusal = looking.live.share(THREAD, 1, Authority::View, 60_000).expect_err("there is nothing to choose");
    assert!(refusal.reason.contains("not in the list"), "{}", refusal.reason);
}

#[test]
fn a_lent_window_is_read_by_the_ticket_it_was_lent_by_and_by_no_other_number_and_its_moves_are_told() {
    let looking = looking(World::new());
    let (notes, mail) = (looking.ticket_of("Notes"), looking.ticket_of("Mail"));
    looking.live.share(THREAD, notes, Authority::View, 60_000).expect("a window of the list is lent");
    let moves = told_of_moves(&looking.live);
    looking.live.poll();
    assert_eq!(looking.looks.window_place(notes), Some(at(WINDOW_AT)));
    // Another ticket of the list, one that nobody gave, and the system's own numbers are not the window that is lent: nothing is read for them.
    for number in [mail, notes + 1000, WINDOW as u32, OTHER as u32, 0] {
        assert_eq!(looking.looks.window_place(number), None, "{number:#x}");
    }
    looking.world.fake(|fake| fake.window_mut(WINDOW).rect = MOVED);
    looking.live.poll();
    assert_eq!(*moves.locked(), [(THREAD.to_string(), at(MOVED))]);
    assert_eq!(looking.asked(), 1, "the one look that made the lease: no request was made to know where the window is");
    looking.world.nothing_was_done();

    // The person's taking the lease back tears the tickets up, and the window is no ticket's.
    looking.live.take_back();
    assert_eq!(looking.looks.window_place(notes), None);
}

#[test]
fn the_window_that_was_lent_last_answers_to_its_own_ticket_and_the_one_that_it_took_the_place_of_answers_to_none() {
    let looking = looking(World::new());
    looking.world.fake(|fake| { fake.trees.insert(OTHER, Ok(super::super::fake_tests::mail_tree())); });
    let (notes, mail) = (looking.ticket_of("Notes"), looking.ticket_of("Mail"));
    looking.live.share(THREAD, notes, Authority::View, 60_000).expect("the first window is lent");
    assert_eq!(looking.looks.window_place(notes), Some(at(WINDOW_AT)));

    looking.live.share(THREAD, mail, Authority::View, 2 * TICKET_MS).expect("the second window takes its place");
    let mail_at = looking.world.fake(|fake| fake.window_mut(OTHER).rect);
    assert_eq!(looking.looks.window_place(notes), None, "the window that was let go of is not read");
    assert_eq!(looking.looks.window_place(mail), Some(at(mail_at)));

    // A ticket that is old is no reason to stop: the lease goes on while its window is the one that was lent, and the ticket's time is not the lease's.
    looking.world.fake(|fake| fake.now += TICKET_MS + 1);
    assert_eq!(looking.looks.window_place(mail), Some(at(mail_at)));
    looking.world.nothing_was_done();
}
