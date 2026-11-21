//! What the words of a start line raise Devin CLI to (the card of Devin, its fifth part): the values of `--permission-mode` and the sandbox. Four values are in the REAL `--help` (seen on
//! 3000.14.30821, 2026-11-21: `auto`, `accept-edits`, `smart` and `dangerous`, each worded there), and the other four are the program's own docs' (`normal`, and `yolo`, `bypass` and `autonomous`,
//! the last asking for `--sandbox`). What the real program showed of its sessions is the five ids of their modes (`accept-edits`, `smart`, `ask`, `plan`, `bypass`: `devin_modes_tests` has a
//! test of each), so a Thread that is in one of those is read by its mode and any other by the words it began with. Cursio itself never starts it with a word that raises it.

use super::VendorId;
use super::power::{Level, asked_by, level_of, mode_level, verdict};

fn devin() -> &'static super::VendorSpec {
    VendorId::Devin.spec()
}

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_string).collect()
}

#[test]
fn the_permission_modes_of_devin_are_read_at_the_level_its_help_and_docs_word_them() {
    for (line, level) in [
        ("devin", Level::Safe),
        ("devin --permission-mode normal", Level::Safe),
        ("devin --permission-mode auto", Level::Safe),
        ("devin --permission-mode accept-edits", Level::Edits),
        ("devin --permission-mode smart", Level::Edits),
        ("devin --permission-mode dangerous", Level::Full),
        ("devin --permission-mode yolo", Level::Full),
        ("devin --permission-mode bypass", Level::Full),
        ("devin --permission-mode autonomous --sandbox", Level::Full),
        ("devin --permission-mode=accept-edits", Level::Edits),
        ("devin --permission-mode=dangerous", Level::Full),
        ("devin --sandbox", Level::Safe),
        ("devin --model opus", Level::Safe),
        ("devin --model opus --permission-mode accept-edits fix the failing tests", Level::Edits),
    ] {
        assert_eq!(asked_by(line), level, "{line}");
        assert_eq!(level_of(&words(line)), Some(level), "the level of a Manager that was started so: {line}");
    }
}

#[test]
fn a_thread_of_devin_reads_the_words_after_its_dashes_as_the_agents_own() {
    for (line, level) in [
        ("cursio acp --name Devin -- devin acp", Level::Safe),
        ("cursio acp --name Devin -- devin acp --permission-mode accept-edits", Level::Edits),
        ("cursio acp --name Devin -- devin acp --permission-mode dangerous", Level::Full),
        // Cursio's own word that answers every ask is as high as `dangerous`, for any agent.
        ("cursio acp --approve all --name Devin -- devin acp", Level::Full),
    ] {
        assert_eq!(asked_by(line), level, "{line}");
    }
}

#[test]
fn the_card_says_it_asks_by_default_and_names_the_five_modes_that_its_session_offered_and_no_other() {
    assert_eq!(devin().power.floor, Level::Safe, "`normal` is the mode it begins in, and it asks");
    assert!(devin().power.is_known() && devin().power.bare.is_none(), "a plain start asks for nothing more");
    // Mended to the new fact (the real look of the card): the ids of its session's modes were seen, so the card names those five and, in this order, nothing else.
    let ids: Vec<&str> = devin().power.mode_power.iter().map(|row| row.id).collect();
    assert_eq!(ids, ["accept-edits", "smart", "ask", "plan", "bypass"]);
    // The words of `--permission-mode` that were not among the ids are still start words only: nothing is guessed of a mode whose id nobody has seen.
    for id in ["normal", "auto", "dangerous", "yolo", "autonomous", "default", "Plan", "accept_edits"] {
        assert_eq!(mode_level(devin(), id), Level::Unknown, "{id}: nothing is guessed of a mode that nobody has seen the id of");
    }
}

#[test]
fn every_word_of_the_card_is_a_value_of_its_one_flag_or_its_sandbox_and_each_says_whether_the_help_or_the_docs_say_it() {
    let table = devin().power.words;
    let flags: Vec<(&[&str], Option<&str>)> = table.iter().map(|word| (word.flags, word.value)).collect();
    for value in ["normal", "auto", "accept-edits", "smart", "dangerous", "yolo", "bypass", "autonomous"] {
        assert!(flags.contains(&(&["--permission-mode"][..], Some(value))), "{value} is not in the table: {flags:?}");
    }
    assert!(flags.contains(&(&["--sandbox"][..], None)), "{flags:?}");
    assert_eq!(table.len(), 9, "eight values of the flag and the sandbox, and nothing else was read: {flags:?}");
    // Mended to the new fact: the real `--help` was read (2026-11-21), so four values say that it is the help that says them and the other four say that they are its docs' and not in the help.
    let in_the_help = ["auto", "accept-edits", "smart", "dangerous"];
    for word in table {
        let value = word.value.unwrap_or("--sandbox");
        if in_the_help.contains(&value) || value == "--sandbox" {
            assert!(word.why.contains("its help (seen on the real program, 2026-11-21)"), "{value}: a word of the real help says so: {:?}", word.why);
        } else {
            assert!(word.why.contains("its docs") && word.why.contains("2026-11-21"), "{value}: a word that only its docs have says so: {:?}", word.why);
            assert!(word.why.contains("help"), "{value}: and says that the help does not list it: {:?}", word.why);
        }
    }
    let autonomous = table.iter().find(|word| word.value == Some("autonomous")).expect("autonomous");
    assert!(autonomous.why.contains("--sandbox") && autonomous.why.contains("Windows"), "it says what its docs say of the sandbox, and that native Windows cannot run it: {:?}", autonomous.why);
}

#[test]
fn a_helper_that_is_started_with_more_than_its_manager_has_is_refused() {
    let manager = words("devin --permission-mode accept-edits");
    for (helper, allowed) in [
        ("devin --permission-mode dangerous", false),
        ("devin --permission-mode yolo", false),
        ("devin --permission-mode autonomous --sandbox", false),
        ("devin --permission-mode smart", true),
        ("devin --permission-mode accept-edits", true),
        ("devin", true),
    ] {
        assert_eq!(verdict(asked_by(helper), "Helper", Some(manager.as_slice())).is_ok(), allowed, "{helper}");
    }
    let plain = words("devin");
    assert!(verdict(asked_by("devin --permission-mode accept-edits"), "Helper", Some(plain.as_slice())).is_err(), "a plain Devin asks, so a helper that edits without asking is more");
}

#[test]
fn cursio_never_starts_devin_with_a_word_that_raises_it() {
    // The two lines that the catalogue starts it with: its own screen, and its Thread. Neither carries a mode or a word that raises it.
    let agent = crate::agents::candidates(&crate::config::Config::default()).into_iter().find(|agent| agent.name == "Devin").expect("Devin is in the catalogue");
    let lines: Vec<String> = [Some(agent.command.clone()), agent.twin.clone()].into_iter().flatten().collect();
    assert_eq!(lines.len(), 2, "{lines:?}");
    for line in &lines {
        assert_eq!(asked_by(line), Level::Safe, "{line}");
        for raised in ["dangerous", "yolo", "bypass", "autonomous", "accept-edits", "smart"] {
            assert!(!line.contains(raised), "{line} carries {raised}");
        }
    }
}
