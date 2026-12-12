//! Which row of a helper says its agent has gone quiet (`Event::Quiet`, `Bar::with_quiet`, `Bar::event_of`): only a pane that is at work, and then with how long and with what it last
//! said under its name; a pane that asks, failed, finished or stands as nothing says what it always did, whatever the list says. What the window puts in the list is
//! `workspace/family_quiet_tests.rs`'s.

use super::*;
use crate::rail::Look;

fn kin(pane: u32, name: &str, look: Look, said: Option<&str>) -> Kin {
    Kin { pane, name: name.into(), look, said: said.map(str::to_string), offers: None, how: None, mark: None, held: None }
}

fn of(bar: &Bar, pane: u32) -> Event {
    let kin = bar.kids.iter().find(|kin| kin.pane == pane).expect("the pane is in the bar");
    bar.event_of(kin, None)
}

#[test]
fn a_helper_at_work_that_is_listed_as_quiet_says_for_how_long_and_keeps_what_it_last_said() {
    let bar = Bar::new(vec![kin(4, "builder", Look::Working, Some("Reading the diff"))], None).with_quiet(vec![(4, 150)]);
    let event = of(&bar, 4);
    assert_eq!(event, Event::Quiet(150, Some("Reading the diff".into())));
    let (word, says) = event.row_words(Some("Reading the diff"));
    assert!(word.contains(&crate::elapsed::span(150)), "the word carries the time that it has been quiet: {word}");
    assert_ne!(word, Event::Working(None).words(), "a stuck helper does not say what a working one says");
    assert_eq!(says.as_deref(), Some("Reading the diff"), "its last line stays under its name");
    assert_eq!(event.words(), word, "the tip and the row call it the same");
}

#[test]
fn a_helper_that_is_quiet_has_the_look_of_a_pane_at_work_and_counts_among_them() {
    assert_eq!(Event::Quiet(150, None).look(), Look::Working);
    let bar = Bar::new(vec![kin(4, "builder", Look::Working, None), kin(5, "scout", Look::Working, None)], None).with_quiet(vec![(5, 400)]);
    assert_eq!(counted(&bar.standing()).working, 2, "it is still at work, and Stop is still its button");
    assert_eq!(of(&bar, 4), Event::Working(None), "the one that is not listed is at work as before");
    assert_eq!(of(&bar, 5), Event::Quiet(400, None));
}

#[test]
fn only_a_pane_that_is_at_work_is_ever_quiet() {
    let kids = vec![
        kin(1, "asker", Look::Waiting, Some("Run the tests?")),
        kin(2, "failer", Look::Error, Some("Build failed")),
        kin(3, "finisher", Look::Done, Some("Shipped it")),
        kin(4, "sleeper", Look::Idle, None),
        kin(5, "worker", Look::Working, Some("Editing")),
    ];
    let plain = Bar::new(kids.clone(), None);
    let told = Bar::new(kids, None).with_quiet((1..=5).map(|pane| (pane, 200)).collect());
    for kin in &told.kids {
        let at_work = kin.look == Look::Working;
        assert_eq!(matches!(told.event_of(kin, None), Event::Quiet(..)), at_work, "{:?}", kin.look);
        if !at_work {
            assert_eq!(told.event_of(kin, None), plain.event_of(kin, None), "{:?} says what it always said", kin.look);
        }
    }
}
