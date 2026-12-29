//! `[[file_viewers]]` of `plugin.toml`: what a manifest may say, which viewers a file is offered, in which order, and what a viewer is known by. Nothing here starts a program or opens a window:
//! manifests are read and lists of plugins are asked.

use super::file_viewers::{MAX_KEYS, MAX_VIEWERS, Matched, PERMISSION, Provider, allows, function_of, is_viewer_id, offers_for};
use super::*;
use crate::plugin_proto::{FILE_VIEWERS_SINCE, MAX_SHOWN_CONTROLS, PluginFileViewerSpec, PluginSummary};

/// The head of a manifest of Luau code that declares the word and names the Cursio that reads the table, then `extra` (tables go last).
fn text(extra: &str) -> String {
    head("kind = \"luau\"\n", &format!("capabilities = [\"{PERMISSION}\"]\n"), &format!("engines = {{ cursio = \"{FILE_VIEWERS_SINCE}\" }}\n"), extra)
}

fn head(kind: &str, capabilities: &str, engines: &str, extra: &str) -> String {
    format!("id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\n{kind}{capabilities}{engines}{extra}")
}

/// One table of a viewer, as a person writes it.
fn table(id: &str, title: &str, extensions: &str, filenames: &str) -> String {
    format!("[[file_viewers]]\nid = \"{id}\"\ntitle = \"{title}\"\nextensions = [{extensions}]\nfilenames = [{filenames}]\n")
}

fn refusal(manifest: &str) -> String {
    parse_manifest(manifest, "demo").expect_err("the manifest is refused")
}

#[test]
fn a_viewer_names_its_files_by_ending_and_by_exact_name_and_the_manifest_reads_back_what_was_said() {
    let manifest = parse_manifest(&text(&table("table", "Table", "\"csv\", \"tsv\"", "\"Makefile\"")), "demo").expect("a good manifest reads");
    assert_eq!(
        manifest.file_viewers,
        vec![PluginFileViewerSpec { id: "table".into(), title: "Table".into(), extensions: vec!["csv".into(), "tsv".into()], filenames: vec!["Makefile".into()] }]
    );
    assert!(manifest.unknown.is_empty(), "`file_viewers` is a table that this Cursio knows: {:?}", manifest.unknown);
    let by_ending_only = parse_manifest(&text("[[file_viewers]]\nid = \"t\"\ntitle = \"T\"\nextensions = [\"csv\"]\n"), "demo").expect("the names may be left out");
    assert!(by_ending_only.file_viewers[0].filenames.is_empty());
    let none = parse_manifest(&text(""), "demo").expect("a plugin with no viewer is as it was");
    assert!(none.file_viewers.is_empty());
}

#[test]
fn a_plugin_that_is_a_program_or_did_not_declare_the_word_or_does_not_name_this_cursio_is_refused_in_words() {
    let viewer = table("table", "Table", "\"csv\"", "");
    let program = refusal(&head("run = [\"sh\", \"run.sh\"]\n", &format!("capabilities = [\"{PERMISSION}\"]\n"), &format!("engines = {{ cursio = \"{FILE_VIEWERS_SINCE}\" }}\n"), &viewer));
    assert!(program.starts_with("line 7:") && program.contains("kind `luau`"), "{program}");

    let undeclared = refusal(&head("kind = \"luau\"\n", "", &format!("engines = {{ cursio = \"{FILE_VIEWERS_SINCE}\" }}\n"), &viewer));
    assert!(undeclared.contains("capabilities") && undeclared.contains(PERMISSION), "{undeclared}");
    let other_word = refusal(&head("kind = \"luau\"\n", "capabilities = [\"places\"]\n", &format!("engines = {{ cursio = \"{FILE_VIEWERS_SINCE}\" }}\n"), &viewer));
    assert!(other_word.contains(PERMISSION), "another word does not stand for it: {other_word}");

    let unnamed = refusal(&head("kind = \"luau\"\n", &format!("capabilities = [\"{PERMISSION}\"]\n"), "", &viewer));
    assert!(unnamed.contains("engines.cursio"), "code that runs in the window names the Cursio that reads it, whatever the table: {unnamed}");
    let older = refusal(&head("kind = \"luau\"\n", &format!("capabilities = [\"{PERMISSION}\"]\n"), &format!("engines = {{ cursio = \"{}\" }}\n", crate::plugin_proto::LUAU_SINCE), &viewer));
    assert!(older.contains("engines.cursio") && older.contains(FILE_VIEWERS_SINCE) && older.contains(crate::plugin_proto::LUAU_SINCE), "the build that reads Luau is not the build that reads viewers: {older}");
}

#[test]
fn a_viewer_with_an_id_a_title_or_files_that_are_not_plain_is_refused_and_the_words_name_what_is_wrong() {
    let cases: [(&str, String, &str); 12] = [
        ("an id with a capital", table("Table", "Table", "\"csv\"", ""), "id"),
        ("an id that is a dash", table("a-b", "Table", "\"csv\"", ""), "id"),
        ("an id that begins with a digit", table("1x", "Table", "\"csv\"", ""), "id"),
        ("an empty id", table("", "Table", "\"csv\"", ""), "id"),
        ("an id that is too long", table(&"a".repeat(33), "Table", "\"csv\"", ""), "id"),
        ("a title of blanks", table("table", "   ", "\"csv\"", ""), "title"),
        ("no file named", table("table", "Table", "", ""), "extensions"),
        ("an ending with the dot", table("table", "Table", "\".csv\"", ""), "ending"),
        ("an ending in capitals", table("table", "Table", "\"CSV\"", ""), "ending"),
        ("a name that holds a folder", table("table", "Table", "", "\"docs/Makefile\""), "name"),
        ("a name that is the folder above", table("table", "Table", "", "\"..\""), "name"),
        ("an ending said twice", table("table", "Table", "\"csv\", \"csv\"", ""), "twice"),
    ];
    for (what, viewer, word) in cases {
        let said = refusal(&text(&viewer));
        assert!(said.starts_with("line ") && said.contains(word), "{what}: {said}");
    }
    let long_title = refusal(&text(&table("table", &"x".repeat(41), "\"csv\"", "")));
    assert!(long_title.contains("title"), "a title is a line of a menu: {long_title}");
    let many = (0..=MAX_KEYS).map(|at| format!("\"e{at}\"")).collect::<Vec<_>>().join(", ");
    assert!(refusal(&text(&table("table", "Table", &many, ""))).contains("at most"), "the endings of one viewer are few");
}

#[test]
fn a_viewer_id_is_said_once_and_no_more_than_eight_are_declared() {
    let twice = refusal(&text(&format!("{}{}", table("table", "Table", "\"csv\"", ""), table("table", "Table two", "\"tsv\"", ""))));
    assert!(twice.contains("duplicate") && twice.contains("table"), "{twice}");
    let nine: String = (0..=MAX_VIEWERS).map(|at| table(&format!("v{at}"), "V", "\"csv\"", "")).collect();
    let many = refusal(&text(&nine));
    assert!(many.contains("at most 8"), "{many}");
    let eight: String = (0..MAX_VIEWERS).map(|at| table(&format!("v{at}"), "V", "\"csv\"", "")).collect();
    assert_eq!(parse_manifest(&text(&eight), "demo").expect("eight are allowed").file_viewers.len(), MAX_VIEWERS);
}

#[test]
fn the_word_is_one_that_cursio_keeps_and_a_viewer_is_known_by_its_plugin_and_its_id() {
    assert!(needs::is_enforced(PERMISSION), "a word that is checked is not said to be only declared");
    let provider = Provider { plugin: "demo".into(), viewer: "table".into() };
    assert_eq!(provider.function(), "view_table");
    assert_eq!(function_of("by_row"), "view_by_row");
    assert!(is_viewer_id("by_row2") && !is_viewer_id("by-row") && !is_viewer_id("Row") && !is_viewer_id("_row") && !is_viewer_id(""));
}

fn viewer(id: &str, title: &str, extensions: &[&str], filenames: &[&str]) -> PluginFileViewerSpec {
    PluginFileViewerSpec {
        id: id.into(),
        title: title.into(),
        extensions: extensions.iter().map(|ending| ending.to_string()).collect(),
        filenames: filenames.iter().map(|name| name.to_string()).collect(),
    }
}

fn plugin(id: &str, viewers: Vec<PluginFileViewerSpec>) -> PluginSummary {
    PluginSummary {
        id: id.into(),
        name: format!("The {id}"),
        status: PluginStatus::Running,
        kind: PluginKind::Luau,
        capabilities: vec![PERMISSION.into()],
        file_viewers: viewers,
        ..PluginSummary::default()
    }
}

fn keys(offers: &[super::file_viewers::Offer]) -> Vec<String> {
    offers.iter().map(|offer| format!("{}/{}", offer.provider.plugin, offer.provider.viewer)).collect()
}

#[test]
fn a_file_is_offered_by_its_exact_name_before_its_ending_and_then_by_plugin_and_viewer_in_the_alphabet() {
    let plugins = vec![
        plugin("zed", vec![viewer("rows", "Rows", &["csv"], &[]), viewer("by_name", "By name", &[], &["data.csv"])]),
        plugin("acme", vec![viewer("grid", "Grid", &["csv", "tsv"], &[]), viewer("cells", "Cells", &["csv"], &[])]),
    ];
    let file = Path::new("/p/data.csv");
    let offers = offers_for(&plugins, file);
    assert_eq!(keys(&offers), vec!["zed/by_name", "acme/cells", "acme/grid", "zed/rows"]);
    assert_eq!(offers[0].matched, Matched::Name);
    assert!(offers[1..].iter().all(|offer| offer.matched == Matched::Ending));

    let mut turned = plugins.clone();
    turned.reverse();
    turned[0].file_viewers.reverse();
    assert_eq!(keys(&offers_for(&turned, file)), keys(&offers), "the order of the plugins and of the manifests does not move a line");
    assert_eq!(offers[1].plugin_name, "The acme");
    assert_eq!(offers[1].title, "Cells");
}

#[test]
fn an_ending_is_read_in_any_case_and_a_name_exactly_and_a_hidden_file_has_no_ending() {
    let plugins = vec![plugin("acme", vec![viewer("grid", "Grid", &["csv", "tar"], &["Dockerfile", ".env.csv"])])];
    assert_eq!(keys(&offers_for(&plugins, Path::new("/p/Report.CSV"))), vec!["acme/grid"], "the ending is read in lower case");
    assert_eq!(keys(&offers_for(&plugins, Path::new("/p/a.tar.csv"))), vec!["acme/grid"], "the last ending is the one");
    assert!(offers_for(&plugins, Path::new("/p/a.csv.bak")).is_empty(), "the ending is what is last");
    assert_eq!(keys(&offers_for(&plugins, Path::new("/p/Dockerfile"))), vec!["acme/grid"]);
    assert!(offers_for(&plugins, Path::new("/p/dockerfile")).is_empty(), "an exact name is case and all");
    assert_eq!(keys(&offers_for(&plugins, Path::new("/p/.env.csv"))), vec!["acme/grid"]);
    assert!(offers_for(&plugins, Path::new("/p/.csv")).is_empty(), "`.csv` is the name of a hidden file, with no ending");
    assert!(offers_for(&plugins, Path::new("/p/notes")).is_empty() && offers_for(&plugins, Path::new("/")).is_empty());
}

#[test]
fn only_a_plugin_that_runs_is_of_kind_luau_and_declared_the_word_offers_a_viewer() {
    let grid = vec![viewer("grid", "Grid", &["csv"], &[])];
    let mut off = plugin("off", grid.clone());
    off.status = PluginStatus::Off;
    let mut failed = plugin("failed", grid.clone());
    failed.status = PluginStatus::Failed("it fell".into());
    let mut program = plugin("program", grid.clone());
    program.kind = PluginKind::Process;
    let mut undeclared = plugin("undeclared", grid.clone());
    undeclared.capabilities = vec!["places".into()];
    let mut bare = plugin("bare", Vec::new());
    bare.capabilities.clear();
    let on = plugin("on", grid);
    let plugins = vec![off, failed, program, undeclared, bare, on];
    let file = Path::new("/p/a.csv");
    assert_eq!(keys(&offers_for(&plugins, file)), vec!["on/grid"]);
    let provider = |plugin: &str| Provider { plugin: plugin.into(), viewer: "grid".into() };
    assert!(allows(&plugins, &provider("on"), file));
    for refused in ["off", "failed", "program", "undeclared"] {
        assert!(!allows(&plugins, &provider(refused), file), "{refused}");
    }
    assert!(!allows(&plugins, &provider("on"), Path::new("/p/a.txt")), "a viewer is for the files that it names, whenever it is asked");
    assert!(!allows(&plugins, &Provider { plugin: "on".into(), viewer: "other".into() }, file), "and it is the viewer that it still has");
}

#[test]
fn a_menu_has_twelve_lines_at_most_and_a_viewer_beyond_them_is_still_one_that_the_plugin_has() {
    let plugins: Vec<PluginSummary> = (0..15).map(|at| plugin(&format!("p{at:02}"), vec![viewer("grid", "Grid", &["csv"], &[])])).collect();
    let file = Path::new("/p/a.csv");
    let offers = offers_for(&plugins, file);
    assert_eq!(offers.len(), MAX_SHOWN_CONTROLS);
    assert_eq!(offers[0].provider.plugin, "p00");
    assert_eq!(offers[MAX_SHOWN_CONTROLS - 1].provider.plugin, "p11");
    assert!(allows(&plugins, &Provider { plugin: "p14".into(), viewer: "grid".into() }, file));
}

#[test]
fn the_title_may_change_and_the_order_may_move_and_the_viewer_is_still_the_same_provider() {
    let before = vec![plugin("acme", vec![viewer("grid", "Grid", &["csv"], &[]), viewer("cells", "Cells", &["csv"], &[])])];
    let after = vec![plugin("acme", vec![viewer("cells", "Cells, renamed", &["csv", "tsv"], &[]), viewer("grid", "Table", &["csv"], &[])])];
    let file = Path::new("/p/a.csv");
    let (one, two) = (offers_for(&before, file), offers_for(&after, file));
    assert_eq!(one.iter().map(|offer| offer.provider.clone()).collect::<Vec<_>>(), two.iter().map(|offer| offer.provider.clone()).collect::<Vec<_>>());
    assert_ne!(one[0].title, two[0].title);
}

/// The plugin of the repository that the guide sends a reader to copy registers its viewer in the form that the guide says, and a menu would offer it for the files it is for and for no others.
#[test]
fn the_example_plugin_registers_its_viewer_as_the_guide_says_and_is_offered_for_its_files_only() {
    let root = crate::testkit::tree::root();
    let raw = std::fs::read_to_string(root.join("plugins/csv-table/plugin.toml")).expect("the example's manifest");
    let manifest = parse_manifest(&raw, "csv-table").expect("the example is a good manifest");
    assert_eq!(manifest.file_viewers.len(), 1);
    assert_eq!((manifest.file_viewers[0].id.as_str(), manifest.file_viewers[0].extensions.as_slice()), ("table", ["csv".to_string(), "tsv".to_string()].as_slice()));
    assert_eq!(manifest.engines.cursio.as_deref(), Some(FILE_VIEWERS_SINCE), "it names the build that first reads the table");
    let code = std::fs::read_to_string(root.join("plugins/csv-table/init.luau")).expect("the example's code");
    assert!(code.contains(&format!("function {}(", function_of("table"))), "the function that the viewer's id names is in the code");

    let plugins = [plugin("csv-table", manifest.file_viewers.clone())];
    for name in ["people.csv", "PEOPLE.CSV", "data.tsv", "a.b.csv"] {
        assert_eq!(offers_for(&plugins, std::path::Path::new(name)).len(), 1, "{name}");
    }
    for name in ["notes.txt", "csv", "data.csv.bak", ".csv"] {
        assert!(offers_for(&plugins, std::path::Path::new(name)).is_empty(), "{name}");
    }
}

/// The guide says the registration and the grant as the code has them, so that a change of one is a red test that names the line to mend.
#[test]
fn the_guide_says_the_registration_and_the_bounds_that_the_code_holds() {
    let page = std::fs::read_to_string(crate::testkit::tree::root().join("docs/plugins.md")).expect("the guide page").replace("\r\n", "\n");
    let section = page.split("## Open a file with your own viewer").nth(1).expect("the guide has a section for viewers").split("\n## ").next().unwrap_or_default();
    assert!(section.contains(&format!("capabilities = [\"{PERMISSION}\"]")), "the word of the table");
    assert!(section.contains(&format!("cursio = \"{FILE_VIEWERS_SINCE}\"")), "the build that first reads it");
    assert!(section.contains(&format!("up to {} viewers", ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight"][MAX_VIEWERS])), "the most viewers of a plugin");
    assert!(section.contains(&format!("the first {} KiB of it as text", super::viewer_grant::MAX_BYTES / 1024)), "the bound of the grant");
    assert!(section.contains(&format!("{MAX_SHOWN_CONTROLS} lines")) || section.contains("Twelve lines"), "the lines of a menu");
    assert!(section.contains("`view_ID`"), "the function a viewer is called by");
}

/// What the turn-on says of the word: a line of its own with the bound, as the word for places has, and no line for a plugin that did not declare it.
#[test]
fn a_plugin_that_declared_the_word_says_what_it_is_given_on_its_turn_on_line_and_one_that_did_not_says_nothing() {
    let with = parse_manifest(&text(&table("table", "Table", "\"csv\"", "")), "demo").expect("a good manifest");
    let line = needs::files_line(&with).expect("a line for the word");
    assert!(line.starts_with("Files: ") && line.contains(&format!("{} KiB", super::viewer_grant::MAX_BYTES / 1024)), "{line}");
    assert!(needs::declares_files(&with.capabilities));
    assert_eq!(needs::declares_line(&with), None, "Cursio keeps the word, so it is not said as one that Cursio does not keep");

    let without = parse_manifest(&head("kind = \"luau\"\n", "capabilities = [\"places\"]\n", &format!("engines = {{ cursio = \"{}\" }}\n", crate::plugin_proto::LUAU_SINCE), ""), "demo").expect("a good manifest");
    assert_eq!(needs::files_line(&without), None);
    assert!(!needs::declares_files(&without.capabilities));
}
