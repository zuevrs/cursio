//! What the queue calls an ask (`Id`) names the notification that tells of it (`notify::Notifier::ask`), and a notification can outlast the run that told it: the system may keep it
//! and hand a press on it to the next run, by its name. So the numbers of a run's asks begin where the run says (`Queue::starting_at`), and a run that begins later never calls an
//! ask what an earlier run called one. This is the queue alone, told what the sources say; how a banner is named and pressed is in `notify/ask_names_tests.rs`.

use super::*;

fn pane(n: u32) -> Key {
    (None, n)
}

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

/// What the chat of a pane says when its agent asks leave: ask number `ask` of that chat.
fn asks(n: u32, ask: u64, title: &str) -> Item {
    let mut item = Item::new(pane(n), Source::Acp, Kind::Permission, title, Route::Acp { pane: pane(n), ask });
    item.ident = ask.to_string();
    item.options = choices(&["Allow once", "Allow always", "Reject"]);
    item
}

/// The one ask that a sync raised.
fn raised(changes: &[Change]) -> Id {
    match changes {
        [Change::Raised(id)] => id.clone(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_queue_that_begins_from_nought_names_its_asks_as_it_always_did() {
    let now = Instant::now();
    let id = raised(&Queue::default().sync(vec![asks(3, 1, "Run ls")], now));
    assert_eq!(id.as_str(), ":3#1");
    assert_eq!(raised(&Queue::starting_at(0).sync(vec![asks(3, 1, "Run ls")], now)), id, "to begin at nought is what `default` does");
}

#[test]
fn a_queue_numbers_its_asks_on_from_where_it_was_told_to_begin_whichever_computer_they_are_on() {
    let now = Instant::now();
    let mut queue = Queue::starting_at(5_000);
    let first = raised(&queue.sync(vec![asks(3, 1, "Run ls")], now));
    assert_eq!(first.as_str(), ":3#5001");
    let mut far = Item::new((Some("box".to_string()), 7), Source::Remote, Kind::Permission, "Permission: ls", Route::Remote { machine: "box".into(), pane: 7 });
    far.options = choices(&["Yes", "No"]);
    // The next number goes to the next ask, on whatever computer it is: the one that is not told again is not touched.
    let second = raised(&queue.sync(vec![asks(3, 1, "Run ls"), far], now + secs(1)));
    assert_eq!(second.as_str(), "box:7#5002");
    assert_eq!(queue.of_pane(&pane(3)).map(|waiting| waiting.id.clone()), Some(first));
}

#[test]
fn a_run_that_begins_later_does_not_call_the_ask_of_a_pane_what_an_earlier_run_called_one() {
    let now = Instant::now();
    // The first ask of each run is for the same pane, as it is where a restart finds the tabs again.
    let old = raised(&Queue::starting_at(1_000).sync(vec![asks(83, 1, "Run ls")], now));
    let new = raised(&Queue::starting_at(2_000).sync(vec![asks(83, 1, "Run ls")], now));
    assert_ne!(old, new);
    // Each is still the computer, the pane, `#` and a number: what the name of its notification is read by (`notify::untag`).
    for id in [&old, &new] {
        let (head, number) = id.as_str().rsplit_once('#').expect("a number after the pane");
        assert_eq!(head, ":83");
        assert!(!number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit()), "{id}");
    }
}

#[test]
fn an_answer_that_names_an_ask_of_an_earlier_run_is_not_one_the_queue_takes() {
    let now = Instant::now();
    let old = raised(&Queue::starting_at(1_000).sync(vec![asks(83, 1, "Run ls")], now));
    let mut later = Queue::starting_at(2_000);
    let new = raised(&later.sync(vec![asks(83, 1, "Run rm -rf target")], now));
    assert_eq!(later.answer(&old, Place::Rail, Pick::Option(0), now), Err(Refused::Gone));
    assert_eq!(later.count(), 1, "what this run asks is still asked");
    let taken = later.answer(&new, Place::Rail, Pick::Option(0), now).expect("its own name is taken");
    assert_eq!(taken.carry.route, Route::Acp { pane: pane(83), ask: 1 });
}

#[test]
fn an_ask_keeps_its_name_while_it_is_asked_and_the_next_ask_of_its_pane_has_the_next_number() {
    let now = Instant::now();
    let mut queue = Queue::starting_at(9_000);
    let id = raised(&queue.sync(vec![asks(5, 1, "Run ls")], now));
    // Said again, and again in other words: the same ask under the same name.
    assert!(queue.sync(vec![asks(5, 1, "Run ls")], now + secs(1)).is_empty());
    assert_eq!(queue.sync(vec![asks(5, 1, "Run ls -l")], now + secs(2)), [Change::Changed(id.clone())]);
    assert_eq!(queue.of_pane(&pane(5)).map(|waiting| waiting.id.clone()), Some(id.clone()));
    // The next ask of the pane takes its place as a new one.
    let changes = queue.sync(vec![asks(5, 2, "Run cargo")], now + secs(3));
    let [Change::Removed { id: gone, why: Why::Replaced, .. }, Change::Raised(next)] = changes.as_slice() else {
        panic!("{changes:?}");
    };
    assert_eq!((gone, next.as_str()), (&id, ":5#9002"));
}
