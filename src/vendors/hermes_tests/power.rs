//! The one word of Hermes Agent's start line that its card names (`--yolo`, read in the help of the real program on 2026-11-21): what it reads as, that it is never put into a start and
//! never chosen for a person, and that a helper that is started with it is refused where its Manager asks. Pure: no pane, no process.

use super::hermes;
use crate::vendors::power::{Level, asked_by, level_by, power_of, verdict};

fn argv(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_string).collect()
}

#[test]
fn the_card_names_yolo_as_the_one_word_that_raises_it_and_says_where_it_was_read() {
    let spec = hermes();
    assert!(spec.power.is_known(), "a card with a word is a card that says something");
    assert_eq!(spec.power.words.len(), 1, "one word, and no other that its help lists is named");
    let word = &spec.power.words[0];
    assert_eq!((word.flags, word.value, word.level), (&["--yolo"][..], None, Level::Full), "a flag that stands alone and skips every ask");
    // The line says what it stands on: the help of the program, the day, and the help's own words for the flag.
    assert!(word.why.contains("hermes --help") && word.why.contains("2026-11-21"), "{}", word.why);
    assert!(word.why.contains("Bypass all dangerous command approval prompts"), "its meaning is the help's: {}", word.why);
    assert!(spec.power.words.iter().all(|word| !word.flags.contains(&"--accept-hooks")), "the help does not say what `--accept-hooks` lets it do, so it is not named");
    // Its modes are an option of the session whose descriptions speak of edits only: no row says a level, and no mode is the one that a plain start begins in.
    assert!(spec.power.mode_power.is_empty() && spec.power.bare.is_none());
    assert_eq!(spec.power.floor, Level::Safe, "the lowest rung: all that is known of a start with no word");
}

#[test]
fn a_start_with_the_word_may_do_everything_and_a_start_without_it_asks_for_nothing_of_the_table() {
    let spec = hermes();
    let read = |line: &str| power_of(&argv(line), spec);
    assert_eq!(read("hermes"), Level::Safe);
    assert_eq!(read("hermes acp"), Level::Safe);
    assert_eq!(read("hermes --yolo"), Level::Full);
    assert_eq!(read("hermes acp --yolo"), Level::Full, "after a command of its own too");
    assert_eq!(read("--yolo"), Level::Full, "with or without the program in front");
    assert_eq!(read("hermes --accept-hooks"), Level::Safe, "a word that is not named raises nothing the table knows");
    // A flag that has the same letters, or a model or a session that is called so, is not the word.
    for line in ["hermes -m yolo", "hermes --model yolo", "hermes --resume yolo", "hermes --yolo-mode", "hermes --yolos", "hermes --model=--yolo"] {
        assert_eq!(read(line), Level::Safe, "{line}");
    }
    // The way a start line of a pane is read, as the server reads it: what the line asks for, and what the agent may do once it runs.
    assert_eq!((asked_by("hermes"), level_by("hermes")), (Level::Safe, Level::Safe));
    assert_eq!((asked_by("hermes --yolo"), level_by("hermes --yolo")), (Level::Full, Level::Full));
    // The word of another agent is not Hermes Agent's, and Hermes Agent's is not another's.
    assert_eq!(read("hermes --dangerously-skip-permissions --full-auto"), Level::Safe);
    assert_eq!(power_of(&argv("claude --yolo"), crate::vendors::VendorId::Claude.spec()), Level::Edits, "a plain start of Claude Code, whose card has no such word");
}

#[test]
fn the_word_is_never_a_default_and_no_mode_is_chosen_for_the_person() {
    let spec = hermes();
    // The line that Cursio starts it with has no word of power, and no mode is added to it: a start that names none is a start at the floor.
    let own = spec.default_acp_command.expect("its page names the line that serves ACP");
    assert!(!own.split_whitespace().any(|word| word == "--yolo" || word == "--accept-hooks"), "{own}");
    assert_eq!(asked_by(own), Level::Safe, "the card's own start asks for nothing");
    assert!(spec.power.bare.is_none(), "no mode is the one that a plain start begins in, so none is named for the person");
    assert!(spec.power.mode_power.is_empty());
}

#[test]
fn a_helper_that_is_started_with_the_word_is_refused_where_its_manager_asks_and_allowed_where_the_manager_may_do_as_much() {
    let helper = asked_by("hermes --yolo");
    assert_eq!(helper, Level::Full);
    let refused = |manager: Option<&str>| verdict(helper, "Ada", manager.map(argv).as_deref());
    // Managers that ask: Claude Code in plan mode, Hermes Agent that was started plain (read at the floor now that its card names a word), and one whose words could not be read.
    for manager in [Some("claude --permission-mode plan"), Some("hermes"), Some("hermes acp"), None] {
        let said = refused(manager).expect_err(&format!("{manager:?}: a helper does not get more power than its Manager"));
        assert!(said.starts_with("refused: a worker does not get more power than its Manager"), "{said}");
        assert!(said.contains("full access"), "it says what was asked: {said}");
    }
    // Managers that may do as much: Claude Code with every ask off, and Hermes Agent started with the word itself.
    for manager in ["claude --dangerously-skip-permissions", "hermes --yolo"] {
        assert_eq!(refused(Some(manager)), Ok(()), "{manager}");
    }
    // A plain start of it asks for nothing, so no Manager refuses it.
    assert_eq!(verdict(asked_by("hermes acp"), "Ada", Some(&argv("claude --permission-mode plan"))), Ok(()));
    // And a Hermes Agent that asks cannot start a helper of full access.
    let full = asked_by("claude --dangerously-skip-permissions");
    assert!(verdict(full, "Hermes", Some(&argv("hermes"))).is_err());
    assert_eq!(verdict(full, "Hermes", Some(&argv("hermes --yolo"))), Ok(()));
}
