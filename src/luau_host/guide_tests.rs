//! The guide page of the Luau API (`docs/plugins.md`, b2710) says what the code says: the kinds of node that `ui` has, the names that the code can see, the limits that hold it, the places and their
//! shapes, the words that the window shows while it starts no code, and what a check prints for the example. A change of the code that the page does not follow is a red test that names the line to mend.


use serde_json::json;

use super::{api, sandbox, ui};
use crate::plugin_host::places::{self, Fill};
use crate::plugin_host::{Budgets, PLACE_HOLD, luau_kind};
use crate::plugin_proto::{LUAU_SINCE, MAX_LAYER_DEPTH, Tone};
use crate::testkit::scratch::Scratch;
use crate::tsp::panel::{ID_BYTES, PANEL_HOLD, PANEL_NODES, PANEL_TEXT};

/// The text of the guide page.
fn page() -> String {
    std::fs::read_to_string(crate::testkit::tree::root().join("docs/plugins.md")).expect("the guide page of the Luau API").replace("\r\n", "\n")
}

/// Names as the page writes a list of them: each in backticks, commas between, and "and" before the last.
fn listed(names: &[&str]) -> String {
    let ticked: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
    match ticked.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        Some((last, _)) => last.clone(),
        None => String::new(),
    }
}

#[test]
fn the_page_lists_every_kind_of_node_and_the_face_of_each_kind_that_shows_words() {
    let page = page();
    let kinds: Vec<&str> = ui::kinds().collect();
    let sentence = format!("The kinds are {}.", listed(&kinds));
    assert!(page.contains(&sentence), "docs/plugins.md does not say: {sentence}");
    for face in ["text", "label", "name"] {
        let owners: Vec<String> = ui::FACES.iter().filter(|(_, own)| *own == face).map(|(kind, _)| format!("`{kind}`")).collect();
        let row = format!("| {} | `{face}` |", owners.join(", "));
        assert!(page.contains(&row), "docs/plugins.md has no row: {row}");
    }
    assert!(ui::FACES.iter().all(|(_, face)| ["text", "label", "name"].contains(face)), "a face that is new needs its row in docs/plugins.md");
}

#[test]
fn the_page_lists_the_names_that_the_code_can_see() {
    let sentence = format!("These are all it can see: {}.", listed(sandbox::GLOBALS));
    assert!(page().contains(&sentence), "docs/plugins.md does not say: {sentence}");
}

#[test]
fn the_page_says_the_limits_that_hold_the_code() {
    let page = page();
    let limits = api::limits(&Budgets::default());
    assert!(limits.memory.is_multiple_of(1 << 20) && limits.call.subsec_nanos() == 0 && limits.load.subsec_nanos() == 0, "the page says whole mebibytes and seconds: {limits:?}");
    // The four rows of what a chip may hold are the chip's own table (`PANE_CHIP.limits`), in the page's words for each, so that a number of a place is said once in the code.
    let chip = (places::PANE_CHIP.limits)();
    let held = |what: &str| chip.iter().find(|limit| limit.what == what).unwrap_or_else(|| panic!("the table of the chip has no limit `{what}`")).amount.said();
    let rows = [
        format!("| Memory of the code | {} MiB |", limits.memory >> 20),
        format!("| One call into the code | {} seconds |", limits.call.as_secs()),
        format!("| The load, with every file it requires | {} seconds |", limits.load.as_secs()),
        format!("| One `.luau` file | {} MiB |", limits.source_bytes >> 20),
        format!("| `print` | {} lines of {} letters |", limits.log_lines, limits.log_line_chars),
        format!("| A place or a panel set again within {} ms | held, and the newest held one is sent after it |", PLACE_HOLD.as_millis()),
        format!("| The words of a chip | {} |", held("Words of the chip")),
        format!("| The tip of a chip | {} |", held("Tip of the chip")),
        format!("| The name of an icon or a command | {} |", held("Name of an icon or a command")),
        format!("| A picture | {} |", held("Size of the chip's picture")),
    ];
    for row in rows {
        assert!(page.contains(&row), "docs/plugins.md has no row: {row}");
    }
    assert_eq!(PLACE_HOLD, PANEL_HOLD, "a panel is held as long as a place, and the page says one number");
    let document = format!("A document may have {} nodes, {} MiB of text, ids of {ID_BYTES} bytes and a depth of {}.", crate::diff::thousands(PANEL_NODES), PANEL_TEXT >> 20, crate::tsp::MAX_DEPTH);
    assert!(page.contains(&document), "docs/plugins.md does not say: {document}");
    let depth = format!("up to {MAX_LAYER_DEPTH}, which follows the pointer most");
    assert!(page.contains(&depth), "docs/plugins.md does not say: {depth}");
}

#[test]
fn the_page_names_each_place_with_how_it_is_filled_and_what_it_takes() {
    let page = page();
    for place in places::TABLE.iter() {
        let how = match place.fill {
            Fill::Call => "`cursio.place`".to_string(),
            Fill::Manifest(table) => format!("`{table}` in `plugin.toml`"),
        };
        let row = format!("| `{}` | {how} | `{}` |", place.id, place.shape);
        assert!(page.contains(&row), "docs/plugins.md has no row: {row}");
    }
    let tones = [Tone::Neutral, Tone::Accent, Tone::Good, Tone::Warn, Tone::Bad, Tone::Info].map(Tone::word);
    let sentence = format!("`tone` is one of {}.", listed(&tones));
    assert!(page.contains(&sentence), "docs/plugins.md does not say: {sentence}");
}

#[test]
fn the_page_says_the_words_of_a_build_that_cannot_run_the_code_and_the_build_a_plugin_names() {
    let page = page();
    assert!(page.contains(&format!("`{}`", luau_kind::NO_ENGINE)), "the words of a plugin in a build that cannot run it have changed: {}", luau_kind::NO_ENGINE);
    assert!(page.contains(&format!("cursio = \"{LUAU_SINCE}\"")) && page.contains(&format!("names `{LUAU_SINCE}` in `engines.cursio`")), "the build that reads this kind is {LUAU_SINCE}");
}

#[test]
fn the_page_says_in_what_form_a_refusal_comes_to_the_code() {
    // A plugin that did not declare `places` is refused by the host's own door, and what its code catches is printed.
    let scratch = Scratch::new("guide-refusal");
    let dir = scratch.create();
    std::fs::write(dir.join("plugin.toml"), format!("id = \"asks\"\nname = \"Asks\"\nversion = \"0.1.0\"\nkind = \"luau\"\nengines = {{ cursio = \"{LUAU_SINCE}\" }}\n")).expect("a manifest");
    std::fs::write(dir.join("init.luau"), "local _, why = pcall(cursio.place, { place = \"pane.chip\", data = { text = \"x\" } })\nprint(why)\n").expect("the entry");
    let report = crate::plugin_check::check_folder(dir, None);
    let [caught] = report.printed.as_slice() else { panic!("the code printed what it caught: {:?}", report.printed) };
    assert!(caught.contains("place: permission_denied: "), "the form of a refusal has changed, and docs/plugins.md says it in the section on `cursio.panel`: {caught}");
    assert!(page().contains("`place: permission_denied: words`"), "docs/plugins.md does not show the form of a refusal");
}

/// A check's words with what changes from one run to the next taken out: the time and the memory of the load, what the pictures of a scene weigh (they are files that a script draws again, and another
/// encoder gives other bytes), and the note that this Cursio is older than the plugin asks.
fn steady(words: &str) -> String {
    let kept = words.lines().filter(|line| !(line.trim_start().starts_with("note") && line.contains("needs Cursio")));
    kept.map(|line| match line.find(" in ") {
        Some(at) if line.trim_start().starts_with("loaded") => format!("{} in N ms, N KiB held", &line[..at]),
        _ if line.trim_start().starts_with("scene") && line.ends_with(" bytes") => match line.rfind(", ") {
            Some(at) => format!("{}, N bytes", &line[..at]),
            None => line.to_string(),
        },
        _ => line.to_string(),
    })
    .collect::<Vec<_>>()
    .join("\n")
}

#[test]
fn the_sample_of_the_page_is_what_a_check_of_the_example_prints() {
    let page = page();
    let command = "cursio plugin check plugins/project-grounds --call ground_for --with '{\"name\":\"api\",\"path\":\"/work/api\"}'";
    assert!(page.contains(command), "docs/plugins.md does not show the command: {command}");
    let start = page.find("```text\n").expect("the sample of the page") + "```text\n".len();
    let sample = &page[start..start + page[start..].find("```").expect("the end of the sample")];
    let folder = crate::testkit::tree::root().join("plugins/project-grounds");
    let ask = crate::plugin_check::Ask { function: "ground_for".to_string(), with: json!({ "name": "api", "path": "/work/api" }) };
    let said = crate::plugin_check::check_folder(&folder, Some(&ask)).words();
    assert_eq!(steady(sample), steady(&said), "the sample of docs/plugins.md is not what the check prints; it prints:\n{said}");
}
