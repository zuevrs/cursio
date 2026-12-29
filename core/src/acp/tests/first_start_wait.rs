//! How long a Thread waits for an agent to answer `initialize` (`START_WITHIN`, 30 s), and the card that says its start is longer (b3472: the launcher of Hermes Agent syncs its dependencies into
//! every NEW data root before it answers, 20 to 26 s on a quiet Mac and 59 to 82 s at a load of 20, and the Thread was ended at 30 s with `the agent did not answer when Cursio started it`). The
//! engine names no agent: the card says it (`VendorSpec::initialize_within_secs`). The clock is the engine's own and is stepped (`Talk::later`), so nothing here waits.

use super::*;

/// A Thread that was started with this command and has been answered by nobody.
fn silent(words: &[&str]) -> Talk {
    let mut talk = Talk::new(Options { command: words.iter().map(|word| word.to_string()).collect(), ..options(true) });
    talk.ev(Ev::Start);
    talk
}

#[test]
fn a_card_that_says_its_start_is_long_is_not_told_dead_at_31_seconds_and_says_that_it_is_still_starting_until_its_number() {
    let within = Duration::from_secs(crate::vendors::VendorId::Hermes.spec().initialize_within_secs.expect("its card says that its start is slow"));
    assert!(within > Duration::from_secs(30), "else the card says nothing that the engine does not already give");
    let mut talk = silent(&["hermes", "acp"]);
    talk.later(Duration::from_secs(31));
    talk.ev(Ev::Tick);
    assert_eq!(talk.exit, None, "{}", talk.plain());
    assert!(talk.plain().contains("still starting `hermes`"), "{}", talk.plain());
    talk.later(within - Duration::from_secs(40));
    talk.ev(Ev::Tick);
    assert_eq!(talk.exit, None, "not yet: {}", talk.plain());
    talk.later(Duration::from_secs(20));
    talk.ev(Ev::Tick);
    assert_eq!(talk.exit, Some(1), "an agent that never answers is given up on at last");
}

#[test]
fn a_card_that_does_not_say_it_keeps_the_30_seconds_that_a_program_on_the_disk_always_had() {
    for words in [["gemini", "--acp"], ["/opt/fake/agent", "--acp"]] {
        let mut talk = silent(&words);
        talk.later(Duration::from_secs(31));
        talk.ev(Ev::Tick);
        assert_eq!(talk.exit, Some(1), "{words:?}: {}", talk.plain());
        assert!(!talk.plain().contains("still starting"), "{words:?}: {}", talk.plain());
    }
}
