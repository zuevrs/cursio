//! The language is chosen once, by reading the settings file, and a file that cannot be read says why in words that ask for the language. Asked from inside the choosing, a
//! `OnceLock` waits for itself for ever: Cursio did not open when its `config.toml` was shut to the person, was a folder, or was not text.

use super::*;
use std::sync::mpsc;
use std::time::Duration;

#[test]
fn a_language_asked_for_while_it_is_being_chosen_is_english_and_the_choice_does_not_wait_for_itself() {
    let (done, ended) = mpsc::channel();
    // On a thread of its own, so that a choice that waits for itself fails this test in words after the time, and does not stand in it.
    std::thread::spawn(move || {
        let cell = OnceLock::new();
        let seen = Cell::new(None);
        // The line that says why the settings file could not be read asks for the language from inside the reading of that file.
        let chosen = chosen_once(&cell, || {
            seen.set(Some(chosen_once(&cell, || Lang::Ru)));
            Lang::Ru
        });
        let again = chosen_once(&cell, || Lang::En);
        // The choice is over: the next language that is chosen is chosen, and is not English because one was being chosen before it.
        let other = OnceLock::new();
        let next = chosen_once(&other, || Lang::Ru);
        let _ = done.send((seen.get(), chosen, again, next));
    });
    let (inside, chosen, again, next) = ended
        .recv_timeout(crate::testkit::slack_for(Duration::from_secs(20)))
        .expect("asked for from inside its own choosing, the language waited for itself");
    assert_eq!(inside, Some(Lang::En), "the words of the failure are English");
    assert_eq!(chosen, Lang::Ru, "what the choice decided");
    assert_eq!(again, Lang::Ru, "chosen once, and kept");
    assert_eq!(next, Lang::Ru, "the end of a choice lets the next one be made");
}
