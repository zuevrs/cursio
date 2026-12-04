//! Tests only: the six agents whose hooks are in a JSON file that Cursio reads and writes again (Claude Code, Codex, Gemini CLI, Cursor Agent,
//! Grok and Devin), each against every state a settings file can be found in (`states`), and the same asks of each cell (`exercise`).

use serde_json::Value;

use super::states::*;
use crate::install::Hooked;
use crate::testkit::matrix::Matrix;
use crate::testkit::scratch::Scratch;

fn read(setup: &Setup) -> Option<Vec<u8>> {
    std::fs::read(&setup.path).ok()
}

fn parsed(bytes: &Option<Vec<u8>>) -> Option<Value> {
    serde_json::from_slice(bytes.as_deref()?).ok()
}

/// The agent's own word for "Cursio's hooks are in": Codex without its trust table (these cells never write `config.toml`) says they are in
/// and not yet trusted.
fn is_in(kind: &Kind, hooked: &Hooked) -> bool {
    matches!(hooked, Hooked::Yes) || (kind.key == "codex" && matches!(hooked, Hooked::Untrusted(_)))
}

/// The states whose layout is not the one Cursio writes (two spaces, LF, a final newline): the file comes back with its keys and their order
/// and in Cursio's layout, which no verb says.
fn is_restyled(state: State) -> bool {
    matches!(state, State::Crlf | State::Tabs | State::FourSpaces | State::NoFinalNewline | State::OneLine)
}

/// One cell: `kind` against `state`; what each ask found wrong, and one word for what the writer did.
fn exercise(kind: &Kind, state: State) -> (Broken, String) {
    let scratch = Scratch::new("agent-files-json");
    let home = scratch.create().to_path_buf();
    let setup = build(state, kind, &home);
    let writer = vendor(kind.key);
    let mut broken = Broken::default();
    let key = kind.key;
    let here = home.display().to_string();

    let start = snapshot(&home);
    let status0 = writer.install_or_remove_in(&setup.folder, "status", false, false);
    let hooked0 = writer.is_installed_in(&setup.folder);
    let dry = writer.install_or_remove_in(&setup.folder, "install", true, false);
    let after_dry = snapshot(&home);
    let inst1 = writer.install_or_remove_in(&setup.folder, "install", false, false);
    let after1 = snapshot(&home);
    let bytes1 = read(&setup);
    // what is true of the files right after the first install, asked now: a later verb may take them away again
    let link1 = link_facts(&setup.path, &setup.real);
    let left1 = leftovers(&setup);
    let backup1 = std::fs::read(crate::install::backup_path(&setup.real)).ok();
    let hooked1 = writer.is_installed_in(&setup.folder);
    let status1 = writer.install_or_remove_in(&setup.folder, "status", false, false);
    let inst2 = writer.install_or_remove_in(&setup.folder, "install", false, false);
    let after2 = snapshot(&home);
    let uninst = writer.install_or_remove_in(&setup.folder, "uninstall", false, false);
    let bytes3 = read(&setup);
    let link3 = link_facts(&setup.path, &setup.real);
    let left3 = leftovers(&setup);
    let after3 = snapshot(&home);
    let hooked3 = writer.is_installed_in(&setup.folder);
    let uninst2 = writer.install_or_remove_in(&setup.folder, "uninstall", false, false);
    let after4 = snapshot(&home);

    // (i) the words: one line each, in words, and none of the person's file
    for (what, told) in [("status", &status0), ("dry run", &dry), ("install", &inst1), ("status after", &status1), ("install again", &inst2), ("uninstall", &uninst), ("uninstall again", &uninst2)] {
        broken.words(what, told);
    }
    if let Hooked::Unreadable(why) = &hooked0.0
        && let Some(fault) = words_fault(why) {
            broken.0.push(("i", format!("the words of the status: {fault}")));
        }
    // (j) a dry run changes nothing, and refuses what the real one refuses (but for a file that cannot be written: the dry run does not look)
    broken.ask("j", after_dry == start, || "a dry run changed something".into());
    if dry.1.is_some() != inst1.1.is_some() {
        broken.ask("j", false, || format!("dry run said {:?} and the real install said {:?}", dry.1, inst1.1));
    }

    let installed = inst1.1.is_none();
    let refused = |told: &Told| format!("refused: {}", told.1.clone().unwrap_or_default().replace(&here, "~"));
    let outcome = if state.is_unreadable() {
        // (f) a file that cannot be read is left alone with one line, and the three ways of asking say the same fact
        broken.ask("f", !installed, || "installed into a file that it could not read whole".into());
        broken.ask("f", after1 == start, || "a refused install changed something".into());
        broken.ask("f", matches!(hooked0.0, Hooked::Unreadable(_)), || format!("status says {:?} of a file that install refuses ({:?})", hooked0.0, inst1.1));
        broken.ask("f", status0.1.is_some(), || "the status verb says nothing is wrong with a file that cannot be read".into());
        broken.ask("f", uninst.1.is_some() && after3 == start, || format!("uninstall: {:?}, and the file {}", uninst.1, if after3 == start { "is as it was" } else { "was changed" }));
        refused(&inst1)
    } else if state.may_refuse_to_write() {
        broken.ask("f", installed || after1 == start, || "a refused install changed something".into());
        if installed { "installed".into() } else { refused(&inst1) }
    } else if !kind.makes_file && matches!(state, State::NoFolder | State::NoFile) {
        // An agent that makes its own file the first time it runs is not given one: the install says so and writes nothing, and a dry run says the same.
        broken.ask("f", !installed, || "made the file of an agent that makes it itself".into());
        broken.ask("f", after1 == start, || "a refused install changed something".into());
        refused(&inst1)
    } else if state == State::Bom {
        broken.ask("f", installed || after1 == start, || "a refused install changed something".into());
        broken.ask("f", installed == !matches!(hooked0.0, Hooked::Unreadable(_)), || format!("status says {:?} and install says {:?}", hooked0.0, inst1.1));
        if installed { "installed".into() } else { refused(&inst1) }
    } else {
        broken.ask("f", installed, || format!("refused a file it can read: {:?}", inst1.1));
        broken.ask("f", !matches!(hooked0.0, Hooked::Unreadable(_)), || format!("status says {:?} of a file that can be read", hooked0.0));
        if installed { "installed".into() } else { refused(&inst1) }
    };

    if installed {
        let value1 = parsed(&bytes1);
        broken.ask("k", value1.is_some(), || "what install wrote is not JSON".into());
        broken.ask("k", is_in(kind, &hooked1.0), || format!("status after install says {:?}", hooked1.0));
        broken.ask("k", status1.1.is_none() && !status1.0.is_empty(), || format!("the status verb after install says {:?}", status1));
        // (b) a second install changes nothing
        broken.ask("b", inst2.1.is_none() && after2 == after1, || format!("a second install changed something ({:?})", inst2.1));
        // (h) nothing is left beside the file
        broken.ask("h", left1.is_empty(), || format!("left {:?}", left1));
        // (e) a link stays a link, and its target has the change
        if setup.link {
            broken.ask("e", link1.still_a_link, || "the link was replaced by a file".into());
            broken.ask("e", link1.target == bytes1 && bytes1 != setup.before, || "the target of the link does not have the change".into());
        }
        // (d) what is not Cursio's is where it was
        if let (Some(person), Some(value)) = (&setup.person, &value1) {
            let (ours, others) = commands(value, key);
            broken.ask("d", others == commands(person, key).1, || "the hooks of another tool were changed, moved or dropped".into());
            broken.ask("d", !ours.is_empty(), || "Cursio's hooks are not in what was written".into());
            // the person's own keys, in their order (the hooks of another tool are looked at above)
            let keys = |value: &Value| value.as_object().map(|map| map.keys().filter(|key| *key != "hooks").cloned().collect::<Vec<_>>());
            broken.ask("d", keys(value) == keys(person), || format!("the person's keys are {:?} and were {:?}", keys(value), keys(person)));
            let rest = |value: &Value| {
                let mut value = value.clone();
                value.as_object_mut().map(|map| map.shift_remove("hooks"));
                compact(&value)
            };
            broken.ask("d", rest(value) == rest(person), || "a value of the person's own was changed".into());
        }
        // (g) an entry of an older Cursio is told as older, and mended without a second copy
        if state == State::OursOlder {
            // the settings of these agents have no word `older`: the entry is told as a good one (the report says it, and what doctor would say)
            if is_in(kind, &hooked0.0) {
                broken.0.push(("n-old", format!("status says {:?} of an entry that an older Cursio wrote", hooked0.0)));
            } else {
                broken.ask("g", matches!(hooked0.0, Hooked::Old), || format!("status says {:?} of an entry that an older Cursio wrote", hooked0.0));
            }
            let before_value: Value = serde_json::from_slice(setup.before.as_deref().unwrap()).unwrap();
            let (ours0, _) = commands(&before_value, key);
            if let Some(value) = &value1 {
                let (ours, _) = commands(value, key);
                broken.ask("g", ours.len() == ours0.len(), || format!("install left {} of its entries where there were {}", ours.len(), ours0.len()));
                let current = crate::hooks::run_for(key);
                broken.ask("g", ours.iter().all(|(_, command)| *command == current), || "install did not bring the older entries up to date".into());
            }
        }
        if state == State::OursTwice
            && let (Some(value), Some(before)) = (&value1, setup.before.as_deref().and_then(|bytes| serde_json::from_slice::<Value>(bytes).ok())) {
                broken.ask("g", commands(value, key).0.len() <= commands(&before, key).0.len(), || "install added a third copy".into());
            }
        if state == State::OursEdited && bytes1 != setup.before {
            broken.note("n-edit", "d", true, || "an entry of Cursio's that a person tuned by hand is put back to the current words by install, with no word of it".into());
        }
        // what the words of install say, that the file as it was is kept beside the new one
        if bytes1 != setup.before && setup.before.is_some() {
            broken.ask("h", backup1 == setup.before, || "install says the file as it was is kept beside the new one, and it is not".into());
        }
        // (c) the way back
        if is_restyled(state) && bytes1 != setup.before {
            // the keys and their order are kept; the layout is Cursio's (two spaces, LF, a final newline) from the first install on, and the
            // file as it was is kept beside it until the next change, which is the only word of it that install says
            let kept = backup1 == setup.before;
            broken.note("n-style", "c", true, || {
                format!(
                    "install wrote the file in Cursio's layout, not the {} the person had (the file as it was is kept beside it: {kept}); install said: {}",
                    state.name(),
                    inst1.0.join(" / ").replace(&here, "~")
                )
            });
        }
        if uninst.1.is_none() {
            let value3 = parsed(&bytes3);
            let expected = setup.person.as_ref().map(plain);
            match (&expected, &bytes3) {
                (Some(expected), Some(bytes3)) => {
                    let exact = expected.as_bytes() == bytes3.as_slice();
                    let kept_values = value3.as_ref().zip(setup.person.as_ref()).is_some_and(|(back, person)| compact(back) == compact(person));
                    if !exact {
                        if kept_values {
                            broken.0.push(("c", format!("the way back is the same keys and order, not the file: {} bytes against {}", bytes3.len(), expected.len())));
                        } else {
                            broken.0.push(("c", format!("the way back is not the file: {} bytes against {}", bytes3.len(), expected.len())));
                        }
                    }
                }
                (None, Some(bytes3)) => {
                    // a file that was not there, or had nothing in it: what is left is a file that has nothing in it that is Cursio's
                    let allowed: Vec<String> = kind.ours().as_object().map(|map| map.keys().filter(|key| *key != "hooks").cloned().collect()).unwrap_or_default();
                    let nothing_of_ours = parsed(&Some(bytes3.clone())).is_some_and(|value| value.as_object().is_some_and(|map| map.keys().all(|key| allowed.contains(key))));
                    broken.ask("c", nothing_of_ours, || "the way back leaves something that is not the empty file Cursio began with".into());
                    broken.note("n-made", "c", matches!(state, State::NoFolder | State::NoFile | State::Empty | State::Spaces), || {
                        "a file that Cursio made (or that had nothing in it) stays as an object with no hooks after uninstall".into()
                    });
                }
                (_, None) => {}
            }
            // (d) after the way back, what is not Cursio's is where it was
            if let (Some(person), Some(value3)) = (&setup.person, &value3) {
                broken.ask("d", commands(value3, key).1 == commands(person, key).1, || "the hooks of another tool were changed, moved or dropped by uninstall".into());
                broken.ask("d", commands(value3, key).0.is_empty(), || "uninstall left a hook of Cursio's".into());
            }
            broken.ask("k", matches!(hooked3.0, Hooked::No | Hooked::NotHere), || format!("status after uninstall says {:?}", hooked3.0));
            broken.ask("b", uninst2.1.is_none() && after4 == after3, || format!("a second uninstall changed something ({:?})", uninst2.1));
            broken.ask("h", left3.is_empty(), || format!("left {:?}", left3));
            if setup.link {
                broken.ask("e", link3.still_a_link, || "uninstall replaced the link by a file".into());
            }
        } else {
            broken.ask("c", false, || format!("uninstall after install: {:?}", uninst.1));
        }
    } else {
        broken.ask("h", left1.is_empty(), || format!("left {:?}", left1));
    }
    (broken, outcome)
}

fn run_matrix(kind: &Kind) {
    let mut matrix = Matrix::new(&format!("hooks-json {}", kind.key));
    for state in STATES {
        if state.is_a_link() && !links_allowed() {
            eprintln!("CELL hooks-json {} | {} | NOT RUN: no right to make a symbolic link here |", kind.key, state.name());
            continue;
        }
        let size = if state == State::FiveMegabytes { 5_000_000 } else { 4_000 };
        // The 5 MB file is held whole by the writer, by its copy, and by what this test keeps of it: that is a known cost, said here.
        let times = if state == State::FiveMegabytes { 14 } else { 3 };
        matrix.cell_costing(state.name(), size, 1, times, || {
            let (broken, outcome) = exercise(kind, state);
            broken.verdict(kind.key, state.name(), &outcome)
        });
    }
    matrix.end();
}

/// The cards whose hooks are in a JSON file that Cursio writes and that this table has no row for. The table is the shape of Claude Code's settings (`{"hooks": {EVENT: [{"hooks": [..]}]}}`), and
/// each card here keeps its hooks in a file of another shape, so a row of the table would run a writer against cells that say things it does not mean: it is owed a table of its own. The list
/// only shrinks (a card that has a row comes off it, and the test below says so), and a card that is added and keeps its hooks in a JSON file is on the table or on this list with its reason.
const OWED: &[(&str, &str)] = &[
    ("droid", "its `hooks.json` has the events at the top of the file with no `hooks` key, and an event that it has takes the place of the same event of the `settings.json` beside it"),
    ("antigravity", "its `config/hooks.json`, in the root beside its folder, is a map of hooks by NAME (`cursio`), each with its events"),
];

/// The cards of the registry whose hooks are in a JSON file (the place their writer names ends in `.json`) and that are neither on the table nor owed.
fn json_cards_without_a_row() -> Vec<&'static str> {
    let scratch = Scratch::new("agent-files-json-cards");
    let folder = scratch.create().to_path_buf();
    let kinds = json_kinds();
    crate::testkit::vendors::all()
        .iter()
        .map(|vendor| vendor.spec())
        .filter(|spec| spec.hooks.is_some_and(|hooks| hooks.is_installed_in(&folder).1.ends_with(".json")))
        .map(|spec| spec.key)
        .filter(|key| !kinds.iter().any(|kind| kind.key == *key) && !OWED.iter().any(|(owed, _)| owed == key))
        .collect()
}

#[test]
fn every_card_that_keeps_its_hooks_in_a_json_file_has_a_row_in_the_table_or_a_reason_on_the_list_of_the_owed() {
    assert_eq!(json_cards_without_a_row(), Vec::<&str>::new(), "a card that keeps its hooks in a JSON file has a row in `json_kinds`, or a reason in `OWED`");
    // The list only shrinks, and every name on it is a card whose hooks are in such a file.
    let kinds = json_kinds();
    for (key, reason) in OWED {
        assert!(!reason.is_empty(), "{key}: the reason");
        assert!(kinds.iter().all(|kind| kind.key != *key), "{key} has a row now: take it off the list of the owed");
        let card = crate::hooks::card_named(key).unwrap_or_else(|| panic!("{key} is not a card"));
        let scratch = Scratch::new("agent-files-json-owed");
        let place = card.hooks.map(|hooks| hooks.is_installed_in(scratch.create()).1).unwrap_or_default();
        assert!(place.ends_with(".json"), "{key}: its hooks are in {place:?}, which is no JSON file: take it off the list of the owed");
    }
    // A card that is added is seen: the card of the tests that is not one of the real ones keeps its hooks in a JSON file too.
    crate::testkit::vendors::with_tenth(|| assert_eq!(json_cards_without_a_row(), [crate::vendors::VendorId::Tenth.spec().key]));
}

#[test]
fn claude_settings_json_against_every_state() {
    run_matrix(&json_kinds()[0]);
}

#[test]
fn codex_hooks_json_against_every_state() {
    run_matrix(&json_kinds()[1]);
}

#[test]
fn gemini_settings_json_against_every_state() {
    run_matrix(&json_kinds()[2]);
}

#[test]
fn cursor_hooks_json_against_every_state() {
    run_matrix(&json_kinds()[3]);
}

#[test]
fn grok_cursio_json_against_every_state() {
    run_matrix(&json_kinds()[4]);
}

#[test]
fn devin_config_json_against_every_state() {
    run_matrix(&json_kinds()[5]);
}

#[test]
fn cursor_brings_an_entry_that_an_older_cursio_wrote_up_to_date_and_does_not_add_a_second() {
    let cursor = &json_kinds()[3];
    let mut older: Value = serde_json::from_str(&(cursor.add)(None).unwrap().unwrap().0).unwrap();
    for list in older["hooks"].as_object_mut().unwrap().values_mut() {
        for hook in list.as_array_mut().unwrap() {
            hook["command"] = Value::String(crate::testkit::vendors::cursor::RUN_CURSOR.to_string());
        }
    }
    let older = plain(&older);
    let current = crate::hooks::run_for("cursor");
    assert_ne!(crate::testkit::vendors::cursor::RUN_CURSOR, current, "the two forms are told apart in a test build");
    let (text, brought) = (cursor.add)(Some(&older)).unwrap().expect("an older entry is brought up to date");
    assert_eq!(brought.len(), crate::vendors::cursor::CURSOR_EVENTS.len(), "each event's entry counts as added to");
    let value: Value = serde_json::from_str(&text).unwrap();
    let (ours, _) = commands(&value, "cursor");
    assert_eq!(ours.len(), crate::vendors::cursor::CURSOR_EVENTS.len(), "a second copy of an entry was added");
    assert!(ours.iter().all(|(_, command)| *command == current), "an entry is still the older one: {ours:?}");
    assert!((cursor.add)(Some(&text)).unwrap().is_none(), "the entry that is up to date is not written again");
}
