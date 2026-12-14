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
    // Mended to the new fact: the word carries the whole minutes that it has been quiet, as the Board's card says them (`quiet_words`), no longer the span of the seconds.
    assert_eq!(word, quiet_words(2), "the word carries the time that it has been quiet, in whole minutes: {word}");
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

/// One silence is told one way: the roster's row says the whole minutes in the words of the Board's card (`quiet_words`, which the Board's `Remark::Quiet` calls as well; its side of this
/// is `workspace/overview/trays_quiet_tests.rs`'s), for a minute, a quarter of an hour, the last minute before an hour and the hour, in English and in Russian.
#[test]
fn the_roster_tells_a_silence_in_the_words_of_the_board_in_english_and_in_russian() {
    use crate::i18n::Lang;
    use crate::testkit::i18n::forced;
    let said_in = |lang: Lang, minutes: u64, extra_secs: u64| {
        let _speaking = forced::speak(lang);
        Event::Quiet(minutes * 60 + extra_secs, None).words()
    };
    for minutes in [1_u64, 15, 59, 60] {
        let english = said_in(Lang::En, minutes, 0);
        let russian = said_in(Lang::Ru, minutes, 0);
        for (lang, said) in [(Lang::En, &english), (Lang::Ru, &russian)] {
            let _speaking = forced::speak(lang);
            assert_eq!(*said, quiet_words(minutes), "{lang:?}: {minutes} min is the words of the one place");
            assert!(said.contains(&minutes.to_string()), "{lang:?}: the minutes are in the words: {said}");
        }
        assert_ne!(english, russian, "{minutes} min has its Russian words");
        assert!(!russian.chars().any(|letter| letter.is_ascii_alphabetic()), "no English left in the Russian words of {minutes} min: {russian}");
        assert_eq!(said_in(Lang::En, minutes, 59), english, "the seconds of a minute that is not whole are not counted up to the next");
    }
    let _speaking = forced::speak(Lang::En);
    assert_eq!(Event::Quiet(30, None).words(), quiet_words(0), "under a minute has no number to say");
}
