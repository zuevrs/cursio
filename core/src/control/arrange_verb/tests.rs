//! `cursio pane split|focus|zoom|move|swap|resize` and `cursio tab rename` as the command line holds them: what a line asks, which panes it means, what the answer of the server is
//! printed as, the code that each way of not doing it earns, and the JSON held to its shape file. No server and no window are asked: `read`, `resolve` and `told` are pure, the
//! server's side is `server_arrange_tests.rs` and the window's `workspace/arrange_window_tests.rs`.

use super::*;
use crate::helper_worktree::{Made, Why};
use crate::testkit::shapes::conforms;
use crate::wire::pane_info_for_test;

macro_rules! shape {
    ($name:literal) => {
        serde_json::from_str::<Value>(include_str!(concat!("../../../../src/cli_contract_tests/shapes/", $name, ".json"))).expect($name)
    };
}

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_string).collect()
}

fn asked(sub: &str, line: &str) -> Asked {
    read(sub, &words(line)).unwrap_or_else(|why| panic!("{sub} {line}: {why}"))
}

fn refused_with(sub: &str, line: &str) -> String {
    read(sub, &words(line)).expect_err(line)
}

/// The panes of a server: 1 and 2 are plain, 3 is called `build`, 4 is called `tests`.
fn panes() -> Vec<PaneInfo> {
    let called = |id: u32, name: &str| PaneInfo { name: Some(name.to_string()), ..pane_info_for_test(id) };
    vec![pane_info_for_test(1), pane_info_for_test(2), called(3, "build"), called(4, "tests")]
}

/// What a split asks, in the order of the line: the side, the command, the name, the folder, the share and whether the folder is the pane's own.
type SplitAsked<'a> = (Edge, Option<&'a str>, Option<&'a str>, Option<&'a str>, Option<u32>, bool);

fn split_of(asked: &Asked) -> SplitAsked<'_> {
    match &asked.what {
        Wants::Split { edge, input, name, cwd, share, same_folder } => (*edge, input.as_deref(), name.as_deref(), cwd.as_deref(), *share, *same_folder),
        other => panic!("not a split: {other:?}"),
    }
}

// ---- what a line asks ------------------------------------------------------------------------------------------------------------

#[test]
fn a_split_with_nothing_said_is_to_the_right_of_the_pane_that_the_command_runs_in_and_shares_the_room_by_halves() {
    let bare = asked("split", "");
    assert_eq!((bare.pane.as_deref(), bare.json), (None, false));
    assert_eq!(split_of(&bare), (Edge::Right, None, None, None, None, false));
}

#[test]
fn a_split_reads_its_side_its_command_its_name_its_folder_and_its_share() {
    // A folder that is whole on every system, so that it is taken as it was typed.
    let folder = std::env::temp_dir().to_string_lossy().into_owned();
    let line = ["3", "--down", "--run", "npm test", "--name", "tests", "--cwd", folder.as_str(), "--share", "30%", "--same-folder", "--json"].map(str::to_string);
    let said = read("split", &line).expect("a split");
    assert_eq!((said.pane.as_deref(), said.json), (Some("3"), true));
    assert_eq!(split_of(&said), (Edge::Down, Some("npm test"), Some("tests"), Some(folder.as_str()), Some(30), true));
    for (flag, edge) in [("--right", Edge::Right), ("--left", Edge::Left), ("--up", Edge::Up), ("--down", Edge::Down)] {
        assert_eq!(split_of(&asked("split", flag)).0, edge, "{flag}");
    }
    // Equals signs, and a share with no per cent sign.
    assert_eq!(split_of(&asked("split", "--share=70")).4, Some(70));
}

#[test]
fn a_split_is_to_one_side_and_its_share_is_a_whole_number_from_5_to_95() {
    assert!(refused_with("split", "--left --right").contains("one side"));
    assert!(refused_with("split", "--up --down --left").contains("one side"));
    for ok in ["5", "5%", "50", "95", "95%", " 40 "] {
        assert!(read("split", &["--share".to_string(), ok.to_string()]).is_ok(), "{ok:?}");
    }
    for bad in ["4", "96", "0", "100", "500", "-5", "half", "", "30.5", "3 0", "%"] {
        let why = read("split", &["--share".to_string(), bad.to_string()]).expect_err(bad);
        assert!(why.starts_with("--share wants a whole number of per cent from 5 to 95"), "{bad:?}: {why}");
    }
}

#[test]
fn an_empty_command_or_folder_is_none_and_a_split_names_at_most_one_pane() {
    let line = ["--run", "   ", "--cwd", ""].map(str::to_string);
    let said = read("split", &line).expect("a split");
    assert_eq!(split_of(&said), (Edge::Right, None, None, None, None, false), "a command of nothing is a shell, and a folder of nothing is the pane's");
    let why = refused_with("split", "1 2");
    assert!(why.contains("takes one pane"), "{why}");
    assert!(refused_with("split", "--wide").contains("is not an option of this command"));
    // A name with a space is one word in quotes, and an unquoted one is told how.
    assert!(refused_with("focus", "build server").contains("in quotes"));
}

#[test]
fn focus_and_zoom_name_one_pane_and_zoom_is_on_off_or_the_other_of_what_it_is() {
    assert_eq!(asked("focus", "").pane, None);
    assert_eq!(asked("focus", "build").pane.as_deref(), Some("build"));
    assert_eq!(asked("zoom", "3").what, Wants::Zoom(ZoomTo::Toggle));
    assert_eq!(asked("zoom", "3 --on").what, Wants::Zoom(ZoomTo::On));
    assert_eq!(asked("zoom", "--off").what, Wants::Zoom(ZoomTo::Off));
    assert!(refused_with("zoom", "--on --off").contains("not both"));
    // Mended to the new fact: every arranging verb takes `--json` for its short document, `focus` too (it printed a line and nothing else before).
    assert!(asked("focus", "--json").json, "focus prints a document when it is asked for one");
}

#[test]
fn a_move_is_beside_another_pane_on_a_side_or_alone_and_never_both() {
    assert_eq!(asked("move", "--beside 3").what, Wants::Move(Place::Beside { other: "3".into(), edge: Edge::Right }));
    assert_eq!(asked("move", "2 --beside build --edge above").what, Wants::Move(Place::Beside { other: "build".into(), edge: Edge::Up }));
    assert_eq!(asked("move", "2 --beside=3 --edge=left").what, Wants::Move(Place::Beside { other: "3".into(), edge: Edge::Left }));
    assert_eq!(asked("move", "2 --alone").what, Wants::Move(Place::Alone));
    assert_eq!(asked("move", "2 --alone").pane.as_deref(), Some("2"));
    assert!(refused_with("move", "").contains("wants a place"));
    assert!(refused_with("move", "2").contains("wants a place"));
    assert!(refused_with("move", "--beside 3 --alone").contains("not both"));
    assert!(refused_with("move", "--alone --edge left").contains("goes with --beside"));
    assert!(refused_with("move", "--beside 3 --edge sideways").contains("sideways is no side: left, right, up or down"));
    assert!(refused_with("move", "--beside").contains("--beside wants a value"));
}

#[test]
fn a_swap_names_the_other_pane_and_the_pane_that_the_command_runs_in_or_both() {
    let one = asked("swap", "3");
    assert_eq!((one.pane, one.what), (None, Wants::Swap { with: "3".into() }));
    let two = asked("swap", "2 build");
    assert_eq!((two.pane.as_deref(), two.what), (Some("2"), Wants::Swap { with: "build".into() }));
    assert!(refused_with("swap", "").contains("takes two panes"));
    assert!(refused_with("swap", "1 2 3").contains("takes two panes"));
}

#[test]
fn a_resize_is_by_steps_toward_a_side_or_to_a_share_of_the_width_or_the_height() {
    assert_eq!(asked("resize", "--toward left").what, Wants::Resize(Resizing::Step { toward: Edge::Left, steps: 1 }));
    assert_eq!(asked("resize", "3 --toward down --steps 4").what, Wants::Resize(Resizing::Step { toward: Edge::Down, steps: 4 }));
    assert_eq!(asked("resize", "--toward below --steps 20").what, Wants::Resize(Resizing::Step { toward: Edge::Down, steps: 20 }));
    assert_eq!(asked("resize", "--width 40").what, Wants::Resize(Resizing::Share { wide: true, percent: 40 }));
    assert_eq!(asked("resize", "build --height 60%").what, Wants::Resize(Resizing::Share { wide: false, percent: 60 }));
    assert_eq!(asked("resize", "build --height 60%").pane.as_deref(), Some("build"));
    assert!(refused_with("resize", "").contains("wants a size"));
    assert!(refused_with("resize", "--toward left --width 40").contains("one way"));
    assert!(refused_with("resize", "--width 40 --height 40").contains("one way"));
    assert!(refused_with("resize", "--width 40 --steps 2").contains("goes with --toward"));
    for bad in ["0", "21", "-1", "two", "1.5", ""] {
        let why = read("resize", &["--toward".to_string(), "left".to_string(), "--steps".to_string(), bad.to_string()]).expect_err(bad);
        assert!(why.starts_with("--steps wants a whole number from 1 to 20"), "{bad:?}: {why}");
    }
    assert!(refused_with("resize", "--toward sideways").contains("sideways is no side"));
    assert!(refused_with("resize", "--width 3").starts_with("--width wants a whole number of per cent from 5 to 95"));
    assert!(refused_with("resize", "--height 99").starts_with("--height wants a whole number of per cent from 5 to 95"));
}

#[test]
fn a_rename_takes_the_words_as_one_name_or_clears_it_and_names_a_pane_with_dash_dash_pane() {
    let named = asked("rename", "Build and test");
    assert_eq!((named.pane, named.what), (None, Wants::Rename { name: Some("Build and test".into()) }));
    let there = asked("rename", "--pane 4 api");
    assert_eq!((there.pane.as_deref(), there.what), (Some("4"), Wants::Rename { name: Some("api".into()) }));
    assert_eq!(asked("rename", "--clear").what, Wants::Rename { name: None });
    assert_eq!(asked("rename", "--clear --pane build").pane.as_deref(), Some("build"));
    // A name that starts with a dash goes after `--`, as everywhere.
    assert_eq!(asked("rename", "-- --odd").what, Wants::Rename { name: Some("--odd".into()) });
    assert!(refused_with("rename", "").contains("wants a name"));
    assert!(refused_with("rename", "   ").contains("wants a name"));
    assert!(refused_with("rename", "--clear api").contains("takes no name"));
}

#[test]
fn a_verb_that_is_not_one_of_them_is_told_what_they_are() {
    // Mended to the new fact: `equalize`, `park` and `float` are verbs of `pane` now, and the words say so.
    assert!(read("nope", &[]).expect_err("nope").starts_with("pane nope? pane wants one of split, focus, zoom, move, swap, resize, equalize, park or float"));
    assert_eq!(pane(&[]).expect_err("no verb"), SUBS);
    assert!(pane(&words("nope 3")).expect_err("nope").starts_with("pane nope? "));
    // `rename` is a word of `tab`, and `pane rename` is no verb.
    assert!(pane(&words("rename x")).expect_err("rename").starts_with("pane rename? "));
    // A line that is wrong is told before any server is asked: these end with no server running.
    assert!(pane(&words("split --left --right")).expect_err("two sides").contains("one side"));
    assert!(tab_rename(&[]).expect_err("no name").contains("wants a name"));
}

// ---- which panes it means ---------------------------------------------------------------------------------------------------------

fn meant(sub: &str, line: &str, own: Option<u32>) -> Result<Arrange, String> {
    resolve(&asked(sub, line), &panes(), own)
}

#[test]
fn the_pane_is_the_one_typed_by_number_or_name_else_the_one_the_command_runs_in() {
    assert_eq!(meant("focus", "2", Some(1)), Ok(Arrange::Focus { pane: 2 }));
    assert_eq!(meant("focus", "build", Some(1)), Ok(Arrange::Focus { pane: 3 }));
    assert_eq!(meant("focus", "tes", None), Ok(Arrange::Focus { pane: 4 }), "the beginning of a name that only one pane has");
    assert_eq!(meant("focus", "", Some(2)), Ok(Arrange::Focus { pane: 2 }));
    let none = meant("focus", "", None).expect_err("no pane at all");
    assert!(none.starts_with("which pane? name it: cursio pane focus PANE") && none.contains("`cursio ps` lists them"), "{none}");
    assert_eq!(meant("focus", "9", Some(1)), Err("there is no pane 9 (`cursio ps` lists them)".into()));
    assert!(meant("focus", "nobody", Some(1)).expect_err("no such name").starts_with("no pane is called nobody"));
}

#[test]
fn a_split_asks_for_its_command_typed_with_its_return_and_keeps_the_rest_as_said() {
    let folder = std::env::temp_dir().to_string_lossy().into_owned();
    let line = ["build", "--up", "--run", "cargo test", "--name", "t", "--cwd", folder.as_str(), "--share", "25"].map(str::to_string);
    let said = read("split", &line).expect("a split");
    assert_eq!(
        resolve(&said, &panes(), Some(1)),
        Ok(Arrange::Split { pane: 3, edge: Edge::Up, input: Some("cargo test\r".into()), name: Some("t".into()), cwd: Some(folder), share: Some(25) })
    );
    assert_eq!(
        meant("split", "", Some(2)),
        Ok(Arrange::Split { pane: 2, edge: Edge::Right, input: None, name: None, cwd: None, share: None }),
        "a shell on the right of this pane, in its folder"
    );
}

#[test]
fn a_move_and_a_swap_find_both_panes_and_never_a_pane_beside_or_against_itself() {
    assert_eq!(meant("move", "2 --beside build --edge down", Some(1)), Ok(Arrange::Move { pane: 2, goes: Goes::Beside { pane: 3, edge: Edge::Down } }));
    assert_eq!(meant("move", "--beside 4", Some(2)), Ok(Arrange::Move { pane: 2, goes: Goes::Beside { pane: 4, edge: Edge::Right } }));
    assert_eq!(meant("move", "tests --alone", None), Ok(Arrange::Move { pane: 4, goes: Goes::Alone }));
    assert_eq!(meant("move", "2 --beside 2", None), Err("a pane cannot go beside itself".into()));
    assert_eq!(meant("move", "build --beside 3", None), Err("a pane cannot go beside itself".into()), "a name and a number that are one pane");
    assert_eq!(meant("move", "2 --beside 9", None), Err("there is no pane 9 (`cursio ps` lists them)".into()));
    assert_eq!(meant("swap", "3", Some(1)), Ok(Arrange::Swap { pane: 1, with: 3 }));
    assert_eq!(meant("swap", "build tests", None), Ok(Arrange::Swap { pane: 3, with: 4 }));
    assert_eq!(meant("swap", "2 2", None), Err("a pane cannot change places with itself".into()));
    assert!(meant("swap", "3", None).expect_err("no pane of its own").starts_with("which pane? name it: cursio pane swap PANE OTHER"));
}

#[test]
fn a_resize_and_a_zoom_and_a_rename_carry_what_was_said() {
    assert_eq!(meant("resize", "3 --toward right --steps 2", None), Ok(Arrange::Resize { pane: 3, size: Resizing::Step { toward: Edge::Right, steps: 2 } }));
    assert_eq!(meant("resize", "--width 30", Some(4)), Ok(Arrange::Resize { pane: 4, size: Resizing::Share { wide: true, percent: 30 } }));
    assert_eq!(meant("zoom", "build --off", None), Ok(Arrange::Zoom { pane: 3, to: ZoomTo::Off }));
    assert_eq!(meant("rename", "--pane tests Unit tests", None), Ok(Arrange::RenameTab { pane: 4, name: Some("Unit tests".into()) }));
    assert_eq!(meant("rename", "--clear", Some(1)), Ok(Arrange::RenameTab { pane: 1, name: None }));
    let none = meant("rename", "Name", None).expect_err("no pane at all");
    assert!(none.contains("cursio tab rename --pane PANE NAME..."), "{none}");
}

// ---- what is printed and the code ----------------------------------------------------------------------------------------------------

fn arranged(windows: u32, pane: Option<u32>, said: Option<&str>) -> Reply {
    Reply::Arranged { windows, pane, said: said.map(str::to_string) }
}

fn split() -> Arrange {
    Arrange::Split { pane: 1, edge: Edge::Right, input: None, name: None, cwd: None, share: None }
}

/// How a split was settled, as `told` is given it: the placement, and the folder that the pane starts in where it shares one.
fn settled(placed: Placed, folder: &str) -> Settled {
    Settled { placed, folder: folder.to_string() }
}

/// A Worktree that was made for the new pane, as the placer says it.
fn a_worktree() -> Made {
    Made {
        name: "tests".into(),
        branch: "cursio/tests".into(),
        path: "/work/app-worktrees/tests".into(),
        cwd: "/work/app-worktrees/tests/src".into(),
        from: "main at abc123456".into(),
        commit: "abc1234567890".into(),
        base: format!("abc1234567890{}", "0".repeat(27)),
        left_behind: Some(2),
        copied: vec![".env".into()],
        notes: Vec::new(),
    }
}

/// The document that `--json` printed, held to the shape file of the command whatever it says.
fn document_of(told: Result<Told, String>) -> Value {
    let document: Value = serde_json::from_str(&told.expect("an answer").out.expect("a document")).expect("it is JSON");
    let faults = conforms(&shape!("pane-split"), &document);
    assert!(faults.is_empty(), "cursio pane split --json against shapes/pane-split.json: {faults:#?}\nthe document: {document:#}");
    document
}

#[test]
fn a_split_prints_the_number_of_the_new_pane_alone_and_what_the_window_said_as_a_note() {
    let plain = told(&split(), arranged(1, Some(7), None), false, None).expect("done");
    assert_eq!(plain, Told { out: Some("7".into()), lines: Vec::new(), code: 0 });
    let said = told(&split(), arranged(1, Some(7), Some("the tab is zoomed: pane 7 waits behind pane 1")), false, None).expect("done");
    assert_eq!(said.out.as_deref(), Some("7"));
    assert_eq!(said.lines, ["note: the tab is zoomed: pane 7 waits behind pane 1"]);
    // Where a worker's Worktree could not be made the notes say why, after the window's own words.
    let shares = settled(Placed::Shares(Why::NoCommit), "/work/app");
    let noted = told(&split(), arranged(1, Some(7), Some("said")), false, Some(&shares)).expect("done");
    assert_eq!(noted.lines.len(), 2, "{:?}", noted.lines);
    assert_eq!(noted.lines[0], "note: said");
    assert!(noted.lines[1].starts_with("note: this worker shares the Folder"), "{:?}", noted.lines);
    // A server that says it split and names no pane is a fault of the server, not a pane to guess.
    assert!(told(&split(), arranged(1, None, None), false, None).expect_err("no pane").contains("no pane"));
}

#[test]
fn a_split_with_json_prints_one_document_with_the_pane_the_windows_the_words_where_it_works_and_the_notes() {
    let shares = settled(Placed::Shares(Why::NoCommit), "/work/app");
    let documents: Vec<Value> = [
        told(&split(), arranged(1, Some(7), None), true, None),
        told(&split(), arranged(2, Some(8), Some("said")), true, Some(&shares)),
        told(&split(), arranged(0, None, None), true, None),
    ]
    .into_iter()
    .map(document_of)
    .collect();
    assert_eq!((documents[0]["pane"].as_u64(), documents[0]["windows"].as_u64(), documents[0]["said"].as_str()), (Some(7), Some(1), None));
    assert_eq!((documents[1]["pane"].as_u64(), documents[1]["windows"].as_u64(), documents[1]["said"].as_str()), (Some(8), Some(2), Some("said")));
    assert_eq!(documents[1]["notes"].as_array().map(Vec::len), Some(1));
    assert_eq!(documents[0]["notes"], serde_json::json!([]));
    assert_eq!((documents[2]["pane"].is_null(), documents[2]["windows"].as_u64()), (true, Some(0)), "no window: nothing was made");
}

#[test]
fn a_split_with_json_says_where_the_pane_works_and_why_in_the_words_that_spawn_uses() {
    // Every reason that a pane shares the Folder, with the word that a script reads it by.
    let reasons = [
        (Why::Person, "person"),
        (Why::ReadsOnly, "reads_only"),
        (Why::Asked, "same_folder"),
        (Why::OtherComputer, "other_computer"),
        (Why::NoRepository("not a git repository".into()), "no_repository"),
        (Why::NoCommit, "no_commit"),
    ];
    for (why, word) in reasons {
        let shares = settled(Placed::Shares(why), "/work/app");
        let document = document_of(told(&split(), arranged(1, Some(7), None), true, Some(&shares)));
        assert_eq!((document["folder"].as_str(), document["shares_folder"].as_bool(), document["why"].as_str()), (Some("/work/app"), Some(true), Some(word)));
        assert!(document["worktree"].is_null(), "{word}: no Worktree is made where the Folder is shared");
        // The same four keys with the same values as `spawn --json` and `agent start --json` give a placement (they are made by the same `Placed::json`).
        let spawned = shares.placed.json(7, &shares.folder);
        for key in ["folder", "worktree", "shares_folder", "why"] {
            assert_eq!(document[key], spawned[key], "{word}: {key}");
        }
    }
    // A Worktree of its own: its folder is where the pane works, its facts are the object, and nothing is shared.
    let own = settled(Placed::Own(a_worktree()), "/work/app");
    let document = document_of(told(&split(), arranged(1, Some(7), None), true, Some(&own)));
    assert_eq!((document["folder"].as_str(), document["shares_folder"].as_bool(), document["why"].is_null()), (Some("/work/app-worktrees/tests/src"), Some(false), true));
    assert_eq!(document["worktree"]["name"], "tests");
    assert_eq!(document["worktree"]["branch"], "cursio/tests");
    assert_eq!(document["worktree"]["path"], "/work/app-worktrees/tests");
    assert_eq!(document["worktree"]["left_behind"], 2);
    // The notes are the words of the plain way, one for one, so that what a person is told on the error stream is what a script reads.
    let notes: Vec<&str> = document["notes"].as_array().expect("the notes").iter().map(|note| note.as_str().expect("a note is words")).collect();
    assert!(notes[0].starts_with("pane 7 works in a Worktree of its own, tests (branch cursio/tests"), "{notes:?}");
    let plain = told(&split(), arranged(1, Some(7), None), false, Some(&own)).expect("done");
    assert_eq!(plain.lines, notes.iter().map(|note| format!("note: {note}")).collect::<Vec<_>>());
    assert_eq!(plain.out.as_deref(), Some("7"), "the plain way still prints the number alone");
}

#[test]
fn a_split_document_has_every_key_and_holds_nothing_where_no_pane_was_made_or_none_was_settled() {
    let own = settled(Placed::Own(a_worktree()), "/work/app");
    // No window did it (what was settled is of no use: nothing was made), and a split that names no placement.
    for told in [told(&split(), arranged(0, None, None), true, Some(&own)), told(&split(), arranged(1, Some(7), None), true, None)] {
        let document = document_of(told);
        for key in ["folder", "worktree", "shares_folder", "why"] {
            assert!(document[key].is_null(), "{key}: {document:#}");
        }
    }
}

// ---- where the new pane works -------------------------------------------------------------------------------------------------------

#[test]
fn a_split_with_no_command_shares_the_folder_of_the_pane_it_is_split_from_as_a_persons_start_does() {
    let there = PaneInfo { cwd: Some("/work/app".into()), ..pane_info_for_test(2) };
    let panes = vec![pane_info_for_test(1), there];
    let bare = |pane: u32, cwd: Option<&str>| Arrange::Split { pane, edge: Edge::Right, input: None, name: None, cwd: cwd.map(str::to_string), share: None };
    let mut plain = bare(2, None);
    let said = place_split(&mut plain, false, None, &panes).expect("no command, no placer to ask").expect("a split settles");
    assert_eq!((said.placed, said.folder.as_str()), (Placed::Shares(Why::Person), "/work/app"));
    assert_eq!(plain, bare(2, None), "nothing is moved: the server starts the pane in the folder of the pane that is split");
    // A folder that was said is the folder; a pane that has none says none; and what is no split settles nothing.
    let mut typed = bare(2, Some("/elsewhere"));
    assert_eq!(place_split(&mut typed, false, None, &panes).expect("placed").expect("a split settles").folder, "/elsewhere");
    let mut none = bare(1, None);
    assert_eq!(place_split(&mut none, false, None, &panes).expect("placed").expect("a split settles").folder, "");
    assert!(place_split(&mut Arrange::Focus { pane: 2 }, false, None, &panes).expect("nothing to place").is_none());
}

#[test]
fn the_other_verbs_print_what_the_window_said_or_that_it_was_done() {
    let focus = Arrange::Focus { pane: 3 };
    let said = told(&focus, arranged(1, None, Some("pane 3 has the keyboard")), false, None).expect("done");
    assert_eq!(said, Told { out: Some("pane 3 has the keyboard".into()), lines: Vec::new(), code: 0 });
    let zoom = Arrange::Zoom { pane: 3, to: ZoomTo::Toggle };
    assert_eq!(told(&zoom, arranged(1, None, None), false, None).expect("done").out.as_deref(), Some("pane 3: zoom done"));
    let swap = Arrange::Swap { pane: 2, with: 3 };
    assert_eq!(told(&swap, arranged(1, None, None), false, None).expect("done").out.as_deref(), Some("pane 2: swap done"));
    let rename = Arrange::RenameTab { pane: 4, name: None };
    assert_eq!(told(&rename, arranged(1, None, None), false, None).expect("done").out.as_deref(), Some("pane 4: rename done"));
    // Mended to the new fact: `--json` is every verb's, and a line that carries it asks for the short document (`done_json`) before any server is asked.
    assert!(asked("swap", "--json 1 2").json);
}

#[test]
fn with_no_window_open_it_says_so_and_ends_3_and_prints_the_json_first_when_it_was_asked_for() {
    for what in [split(), Arrange::Focus { pane: 1 }, Arrange::RenameTab { pane: 1, name: Some("x".into()) }] {
        let said = told(&what, arranged(0, None, None), false, None).expect("an answer");
        assert_eq!((said.out, said.code), (None, 3), "{what:?}");
        assert_eq!(said.lines.len(), 1);
        assert!(said.lines[0].starts_with("cursio: no window is open to arrange panes in"), "{:?}", said.lines);
    }
    let json = told(&split(), arranged(0, None, None), true, None).expect("an answer");
    assert_eq!(json.code, 3);
    let document: Value = serde_json::from_str(&json.out.expect("the document")).expect("JSON");
    assert_eq!(document["windows"], 0);
}

#[test]
fn a_refusal_is_the_words_of_the_server_and_ends_5_when_it_is_a_rule_and_2_when_it_is_a_fact() {
    let rule = "refused: pane 1 is not yours to arrange: an agent arranges its own pane and the workers that it started";
    let fact = "no room to split pane 1 right: the new pane would have 50% of its room, and each of the two keeps at least 140 points";
    for (words, code) in [(rule, 5), (fact, 2)] {
        let said = told(&split(), Reply::Error { pane: None, message: words.into() }, false, None).expect_err(words);
        assert_eq!(said, words, "the words are the server's, and the command adds none");
        assert_eq!(exit_of(Err(said)), code, "{words}");
    }
    assert_eq!(exit_of(Ok(3)), 3, "no window is its own code");
    assert!(told(&split(), Reply::Ok, false, None).expect_err("another reply").contains("answered something else"));
}

// ---- where the commands are named ---------------------------------------------------------------------------------------------------

#[test]
fn the_commands_are_pane_verbs_with_lines_of_the_usage_a_bullet_of_the_skill_and_rows_of_the_completions() {
    assert!(crate::control::run_known("pane"));
    for sub in ["split", "focus", "zoom", "move", "swap", "resize"] {
        assert!(USAGE.contains(&format!("       cursio pane {sub} ")), "the usage has no line for `pane {sub}`");
        assert!(SKILL_MARKDOWN.contains(&format!("pane {sub}")), "the skill does not say `pane {sub}`");
    }
    assert!(USAGE.contains("       cursio tab rename "), "the usage has no line for `tab rename`");
    assert!(SKILL_MARKDOWN.contains("cursio tab rename "), "the skill does not say `tab rename`");
    // Mended to the new fact: the notes name the verbs of `tab` that came after `rename`.
    assert!(NOTES.contains("`pane` and `tab rename|move|pin|unpin|reopen` arrange the tabs and splits of a window"), "the notes do not say that they need a window");
    let pane = crate::completions::VERBS.iter().find(|verb| verb.name == "pane").expect("the completions have no row for `pane`");
    // Mended to the new fact: the three verbs that came after the first six are in the completions.
    assert_eq!(pane.then, ["split", "focus", "zoom", "move", "swap", "resize", "equalize", "park", "float"]);
    let tab_row = crate::completions::VERBS.iter().find(|verb| verb.name == "tab").expect("tab");
    assert!(tab_row.then.contains(&"rename") && tab_row.flags.contains(&"--clear") && tab_row.flags.contains(&"--pane"), "{tab_row:?}");
    // The help of the verb is its lines and the notes that say its exit codes, and `cursio tab` answers a word it has not with all of its own.
    assert!(tab(&words("nope")).expect_err("a word that tab has not").contains("cursio tab rename NAME..."));
}
