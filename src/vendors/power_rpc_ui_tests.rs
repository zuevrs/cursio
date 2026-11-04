//! The mode that omp's own protocol is started in is no power (fix187, t4, backlog b772). omp has two: `--mode rpc` and `--mode rpc-ui`, which sends
//! the questions of its tools over the same pipe (`acp/omp_mode.rs`). A start line that names the second asks for what the same line asks for in the
//! first, and a Manager that was started in either is the same Manager: the words that raise an agent are in the card's table
//! (`power.words`), and a MODE of the protocol is an output mode of the program and not one of them (Cursor Agent's own `--mode plan` is another matter:
//! it is that card's word). Pure, like `power_new_flags_tests.rs`: no pane, no process (the way through the server is `server_power_rpc_ui_tests.rs`).

use super::power::*;
use super::*;

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_string).collect()
}

/// A start of omp in each of the two modes, with the words that raise it and without: the plain mode first.
const LINES: &[(&str, &str)] = &[
    ("omp --mode rpc", "omp --mode rpc-ui"),
    ("omp --mode=rpc", "omp --mode=rpc-ui"),
    ("/opt/bin/omp --mode rpc --model opus", "/opt/bin/omp --mode rpc-ui --model opus"),
    ("omp --mode rpc --approval-mode write", "omp --mode rpc-ui --approval-mode write"),
    ("omp --mode=rpc --approval-mode=write", "omp --mode=rpc-ui --approval-mode=write"),
    ("omp --mode rpc --auto-approve", "omp --mode rpc-ui --auto-approve"),
    ("omp --auto-approve --mode rpc", "omp --auto-approve --mode rpc-ui"),
    ("omp --mode rpc --no-tools --no-extensions", "omp --mode rpc-ui --no-tools --no-extensions"),
    ("omp --mode rpc --no-ui", "omp --mode rpc-ui --no-ui"),
];

#[test]
fn no_card_names_a_mode_of_omps_protocol_as_a_word_that_raises_an_agent() {
    for id in VendorId::ALL {
        let card = id.spec();
        for word in card.power.words {
            assert!(word.value != Some("rpc") && word.value != Some("rpc-ui"), "{}: a value that is a mode of omp's protocol: {word:?}", card.key);
            if card.key == "omp" {
                assert!(!word.flags.contains(&"--mode"), "omp: `--mode` is an output mode and raises nothing: {word:?}");
            }
        }
        for row in card.power.mode_power {
            assert!(row.id != "rpc" && row.id != "rpc-ui", "{}: a mode of the Thread that is a mode of the protocol: {row:?}", card.key);
        }
    }
}

#[test]
fn a_start_in_rpc_ui_asks_for_what_the_same_start_in_rpc_asks_for_and_a_manager_in_either_is_read_alike() {
    for (plain, ui) in LINES {
        assert_eq!(asked_by(ui), asked_by(plain), "{ui}: what the line asks for");
        assert_eq!(level_by(ui), level_by(plain), "{ui}: what the line lets its agent do");
        assert_eq!(level_of(&words(ui)), level_of(&words(plain)), "{ui}: the level of a Manager started so");
        assert_eq!(reading_of(&words(ui), None).map(|reading| reading.level), reading_of(&words(plain), None).map(|reading| reading.level), "{ui}");
        for asked in [Level::Safe, Level::Edits, Level::Full] {
            assert_eq!(
                verdict_in(asked, "manager", Some(&words(ui)), None),
                verdict_in(asked, "manager", Some(&words(plain)), None),
                "{ui}: a helper that asks {asked:?} is let through or refused as under `{plain}`"
            );
        }
    }
}

#[test]
fn and_the_levels_are_the_ones_the_card_gives_so_that_alike_is_not_alike_in_being_wrong() {
    // (the line, what it asks for, what a Manager started with it is)
    let rows = [
        ("omp --mode rpc-ui", Level::Safe, Level::Safe),
        ("omp --mode=rpc-ui", Level::Safe, Level::Safe),
        ("omp --mode rpc-ui --approval-mode write", Level::Edits, Level::Edits),
        ("omp --mode rpc-ui --auto-approve", Level::Full, Level::Full),
        ("omp --mode rpc-ui --no-tools --no-extensions", Level::Safe, Level::Safe),
    ];
    for (line, asked, manager) in rows {
        assert_eq!(asked_by(line), asked, "{line}");
        assert_eq!(level_of(&words(line)), Some(manager), "{line}");
    }
    // A Manager in rpc-ui is a Manager of omp that is read at all: its card is the one that answers, as in the plain mode.
    assert!(level_of(&words("omp --mode rpc-ui")).is_some());
}
