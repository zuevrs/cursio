//! What is read from a diff as a warning: a path outside the folders that were agreed, a test that the change turns off. Each is a signal, never a proof, and nothing is guessed where no folder was agreed.

use super::*;
use crate::gitops::Kind;

fn change(path: &str, kind: Kind) -> Change {
    Change { path: path.into(), was: None, kind, form: Form::Text, added: Some(1), removed: Some(0), held: Held::Uncommitted }
}

fn changes(files: Vec<Change>) -> Changes {
    Changes { totals: Totals { files: files.len(), ..Totals::default() }, files, partly: false }
}

fn patch(text: &str) -> Patch {
    Patch { text: text.to_string(), whole: true }
}

/// A file of a patch as git writes it with no lines of context, where `lines` were put in from the line `start` on.
fn added(path: &str, start: u32, lines: &[&str]) -> String {
    let mut text = format!("diff --git a/{path} b/{path}\nindex 111..222 100644\n--- a/{path}\n+++ b/{path}\n@@ -{},0 +{start},{} @@\n", start - 1, lines.len());
    for line in lines {
        text.push_str(&format!("+{line}\n"));
    }
    text
}

/// A file of a patch where `lines` were taken out, from the line `start` of the file as it was.
fn removed(path: &str, start: u32, lines: &[&str]) -> String {
    let mut text = format!("diff --git a/{path} b/{path}\nindex 111..222 100644\n--- a/{path}\n+++ b/{path}\n@@ -{start},{} +{},0 @@\n", lines.len(), start - 1);
    for line in lines {
        text.push_str(&format!("-{line}\n"));
    }
    text
}

fn signals(flags: &[Flag]) -> Vec<(&str, &Signal)> {
    flags.iter().map(|flag| (flag.path.as_str(), &flag.signal)).collect()
}

#[test]
fn a_path_outside_the_agreed_folders_is_flagged_and_one_inside_is_not() {
    let agreed = Agreed::named(&["app"]);
    let list = changes(vec![change("README.md", Kind::Modified), change("app/main.rs", Kind::Modified), change("app/sub/x.rs", Kind::Added), change("appx/y.rs", Kind::Added), change("other/lib.rs", Kind::Modified)]);
    let flags = flag::read(&list, &patch(""), agreed.as_ref());
    assert_eq!(signals(&flags), [("README.md", &Signal::OutsideFolders), ("appx/y.rs", &Signal::OutsideFolders), ("other/lib.rs", &Signal::OutsideFolders)], "a folder whose name only begins like the agreed one is another folder");
    assert!(flags.iter().all(|flag| flag.level == Level::Warning));
}

#[test]
fn a_rename_is_outside_when_either_of_its_names_is() {
    let agreed = Agreed::named(&["app"]);
    let mut moved_in = change("app/new.rs", Kind::Renamed);
    moved_in.was = Some("lib/old.rs".into());
    let mut moved_out = change("lib/new.rs", Kind::Renamed);
    moved_out.was = Some("app/old.rs".into());
    let mut within = change("app/b.rs", Kind::Renamed);
    within.was = Some("app/a.rs".into());
    let flags = flag::read(&changes(vec![moved_in, moved_out, within]), &patch(""), agreed.as_ref());
    assert_eq!(signals(&flags), [("app/new.rs", &Signal::OutsideFolders), ("lib/new.rs", &Signal::OutsideFolders)]);
}

#[test]
fn where_no_folder_was_agreed_no_path_is_flagged() {
    let list = changes(vec![change("README.md", Kind::Modified), change("anywhere/else.rs", Kind::Added)]);
    assert!(flag::read(&list, &patch(""), None).is_empty());
}

#[test]
fn the_folder_a_task_works_in_is_the_scope_only_when_it_is_below_the_root() {
    let place = |cwd: &str| Place { name: "w".into(), branch: "b".into(), path: "/work/wt".into(), cwd: cwd.into(), from: "main".into(), commit: "c".into() };
    assert_eq!(Agreed::of(&place("/work/wt")), None, "the whole Worktree is no scope");
    assert_eq!(Agreed::of(&place("/work/wt/app")), Agreed::named(&["app"]));
    assert_eq!(Agreed::of(&place("/work/wt/app/sub")), Agreed::named(&["app/sub"]));
    assert_eq!(Agreed::of(&place("/elsewhere/app")), None, "a folder that is not in the Worktree is no scope of it");
    assert_eq!(Agreed::of(&place("")), None);
}

#[test]
fn folders_that_cannot_be_read_as_folders_agree_to_nothing() {
    assert_eq!(Agreed::named(&["./app/", "docs\\guide"]), Agreed::named(&["app", "docs/guide"]));
    for odd in [".", "./", "", "/etc", "../up", "a/../b", "C:/x", "a//b"] {
        assert_eq!(Agreed::named(&[odd]), None, "{odd:?}");
        assert_eq!(Agreed::named(&["app", odd]), None, "one that is odd takes the whole list with it: {odd:?}");
    }
    assert_eq!(Agreed::named(&[]), None);
    assert!(Agreed::named(&["app"]).unwrap().holds("app") && Agreed::named(&["app"]).unwrap().holds("app/x.rs"));
    assert!(!Agreed::named(&["app"]).unwrap().holds("application/x.rs"));
}

#[test]
fn a_mark_that_turns_a_test_off_is_flagged_where_it_was_put_in() {
    let cases = [
        ("src/lib.rs", "    #[ignore]", "#[ignore"),
        ("src/lib.rs", "#[ignore = \"slow\"]", "#[ignore"),
        ("web/a.test.ts", "  it.skip('works', () => {", "it.skip("),
        ("web/a.test.ts", "xit('works', () => {", "xit("),
        ("web/b.spec.js", "describe.only('all', () => {", "describe.only("),
        ("tests/test_a.py", "@pytest.mark.skip(reason='later')", "pytest.mark.skip"),
        ("tests/test_a.py", "    pytest.skip('later')", "pytest.skip("),
        ("pkg/a_test.go", "\tt.Skip(\"flaky\")", "t.Skip("),
        ("src/test/java/ATest.java", "    @Ignore", "@Ignore"),
        ("src/A.kt", "@Disabled(\"x\")", "@Disabled"),
        ("spec/a_spec.rb", "  skip 'later'", "skip"),
        ("Tests/ATests.swift", "        try XCTSkip(\"later\")", "XCTSkip("),
        ("src/a.cpp", "TEST(Suite, DISABLED_name) {", "DISABLED_"),
        ("src/A.cs", "    [Ignore]", "[Ignore"),
        ("tests/ATest.php", "        $this->markTestSkipped('later');", "markTestSkipped("),
    ];
    for (path, line, marker) in cases {
        let flags = flag::read(&changes(vec![change(path, Kind::Modified)]), &patch(&added(path, 7, &["let one = 1;", line])), None);
        assert_eq!(flags.len(), 1, "{path}: {line}");
        assert_eq!(flags[0].signal, Signal::TestTurnedOff { marker: marker.into() }, "{path}: {line}");
        assert_eq!(flags[0].link, Link::Diff { path: path.into(), line: Some(8) }, "the second line that was put in, from line 7");
        assert!(flags[0].excerpt.as_deref().is_some_and(|excerpt| excerpt.contains(line.trim().split(' ').next().unwrap())), "{path}: {:?}", flags[0].excerpt);
    }
}

#[test]
fn a_conditional_ignore_in_a_task_points_to_the_attribute_and_not_to_a_condition_or_reason() {
    let path = "src/input.rs";
    let lines = [
        "#[cfg_attr(any(windows, ignore), allow(dead_code))]",
        "#[cfg_attr(windows, doc = \"example, ignore = true\")]",
        "#[cfg_attr(windows, ignored)]",
        "#[cfg_attr(windows, ignore = \"no shared memory\")]",
        "#[cfg_attr(any(windows, target_os = \"macos\"), ignore)]",
    ];
    let flags = flag::read(&changes(vec![change(path, Kind::Modified)]), &patch(&added(path, 7, &lines)), None);
    assert_eq!(flags.len(), 2, "{flags:?}");
    for (flag, line) in flags.iter().zip([10, 11]) {
        assert_eq!(flag.signal, Signal::TestTurnedOff { marker: "ignore".into() });
        assert_eq!(flag.link, Link::Diff { path: path.into(), line: Some(line) });
    }
}

#[test]
fn a_rust_test_can_be_disabled_after_another_attribute_without_turning_examples_into_warnings() {
    let path = "src/tests.rs";
    let lines = [
        r##"let example = "#[ignore]";"##,
        r##"#[doc = "see ] #[ignore]"]"##,
        "#[ignored_example]",
        "#[test] #[cfg_attr (windows, ignore)]",
        r##"#[doc = "escaped \" ]"] #[ ignore = "slow" ]"##,
    ];
    let flags = flag::read(&changes(vec![change(path, Kind::Modified)]), &patch(&added(path, 7, &lines)), None);
    assert_eq!(flags.len(), 2, "{flags:?}");
    for (flag, line) in flags.iter().zip([10, 11]) {
        assert!(matches!(flag.signal, Signal::TestTurnedOff { .. }));
        assert_eq!(flag.link, Link::Diff { path: path.into(), line: Some(line) });
    }
}

#[test]
fn removing_a_namespaced_test_warns_unless_the_task_moved_it() {
    let list = changes(vec![change("src/a.rs", Kind::Modified), change("src/b.rs", Kind::Modified)]);
    let gone = removed("src/a.rs", 12, &["#[gpui_kit::test]", "fn click() {}"]);
    let fewer = format!("{gone}{}", added("src/b.rs", 4, &["#[gpui_kit::test_support]"]));
    let flags = flag::read(&list, &patch(&fewer), None);
    assert_eq!(signals(&flags), [("src/a.rs", &Signal::FewerTests { removed: 1, added: 0 })]);
    let moved = format!("{gone}{}", added("src/b.rs", 4, &["#[gpui_kit::test]", "fn click() {}"]));
    assert!(flag::read(&list, &patch(&moved), None).is_empty());
}

#[test]
fn a_rust_test_behind_a_guard_counts_on_either_side_of_a_move() {
    let list = changes(vec![change("src/a.rs", Kind::Modified), change("src/b.rs", Kind::Modified)]);
    let gone = removed("src/a.rs", 12, &[
        "#[cfg(test)] #[test] fn guards() {}",
        "#[allow(unused)] #[gpui_kit::test] fn window() {}",
    ]);
    let fewer = format!("{gone}{}", added("src/b.rs", 4, &[
        "#[test_helper] fn helper() {}",
        r##"#[doc = "see ] #[test]"] fn example() {}"##,
        r##"#[doc = "see #[gpui_kit::test]"] fn another() {}"##,
    ]));
    let flags = flag::read(&list, &patch(&fewer), None);
    assert_eq!(signals(&flags), [("src/a.rs", &Signal::FewerTests { removed: 2, added: 0 })]);
    let moved = format!("{gone}{}", added("src/b.rs", 4, &[
        "# [test] fn guards() {}",
        "#[cfg(test)] #[gpui_kit::test] fn window() {}",
    ]));
    assert!(flag::read(&list, &patch(&moved), None).is_empty());
}

#[test]
fn what_only_looks_like_a_mark_is_not_one() {
    let cases = [
        ("src/lib.rs", "// #[ignore]"),
        ("src/lib.rs", "let text = \"a note\";"),
        ("web/a.ts", "process.exit(1);"),
        ("web/a.ts", "const gain = benefit(1);"),
        ("web/a.ts", "// it.skip('later')"),
        ("tests/test_a.py", "# pytest.mark.skip"),
        ("tests/test_a.py", "def test_skipping_is_reported():"),
        ("notes/readme.txt", "it.skip('x')"),
        ("src/lib.rs", ""),
    ];
    for (path, line) in cases {
        let flags = flag::read(&changes(vec![change(path, Kind::Modified)]), &patch(&added(path, 3, &[line])), None);
        assert!(flags.is_empty(), "{path}: {line}: {flags:?}");
    }
}

#[test]
fn taking_a_mark_out_turns_nothing_off() {
    let path = "src/lib.rs";
    let flags = flag::read(&changes(vec![change(path, Kind::Modified)]), &patch(&removed(path, 4, &["#[ignore]"])), None);
    assert!(flags.is_empty(), "{flags:?}");
}

#[test]
fn a_deleted_file_of_tests_is_flagged_and_other_deleted_files_are_not() {
    let list = changes(vec![
        change("docs/tests/readme.md", Kind::Deleted),
        change("src/lib.rs", Kind::Deleted),
        change("tests/one.rs", Kind::Deleted),
        change("tests/two.rs", Kind::Modified),
        change("web/a.test.ts", Kind::Deleted),
    ]);
    let flags = flag::read(&list, &patch(""), None);
    assert_eq!(signals(&flags), [("tests/one.rs", &Signal::TestFileDeleted), ("web/a.test.ts", &Signal::TestFileDeleted)]);
}

#[test]
fn a_file_that_declares_fewer_tests_is_flagged_only_when_the_change_as_a_whole_has_fewer() {
    let path_a = "src/a.rs";
    let path_b = "src/b.rs";
    let list = changes(vec![change(path_a, Kind::Modified), change(path_b, Kind::Modified)]);
    let fewer = format!("{}{}", removed(path_a, 3, &["#[test]", "fn one() {}", "#[test]", "fn two() {}"]), added(path_b, 3, &["#[test]", "fn one() {}"]));
    let flags = flag::read(&list, &patch(&fewer), None);
    assert_eq!(signals(&flags), [(path_a, &Signal::FewerTests { removed: 2, added: 0 })]);
    let moved = format!("{}{}", removed(path_a, 3, &["#[test]", "fn one() {}", "#[test]", "fn two() {}"]), added(path_b, 3, &["#[test]", "fn one() {}", "#[test]", "fn two() {}"]));
    assert!(flag::read(&list, &patch(&moved), None).is_empty(), "tests that moved to another file are not fewer");
}

#[test]
fn flags_come_in_the_order_of_the_files_and_of_the_lines() {
    let text = added("src/a.rs", 20, &["#[ignore]"]) + &added("src/a.rs", 5, &["#[ignore]"]) + &added("src/0.rs", 9, &["#[ignore]"]);
    let list = changes(vec![change("src/a.rs", Kind::Modified), change("src/0.rs", Kind::Modified)]);
    let flags = flag::read(&list, &patch(&text), None);
    let order: Vec<(&str, u32)> = flags.iter().map(|flag| (flag.path.as_str(), if let Link::Diff { line, .. } = &flag.link { line.unwrap_or(0) } else { 0 })).collect();
    assert_eq!(order, [("src/0.rs", 9), ("src/a.rs", 5), ("src/a.rs", 20)], "{order:?}");
}

#[test]
fn a_quoted_line_is_taken_through_the_privacy_rules_and_cut() {
    let path = "src/lib.rs";
    let line = format!("#[ignore] // Authorization: Bearer abcdef0123456789 {}", "x".repeat(400));
    let flags = flag::read(&changes(vec![change(path, Kind::Modified)]), &patch(&added(path, 1, &[&line])), None);
    let excerpt = flags[0].excerpt.as_deref().unwrap();
    assert!(!excerpt.contains("abcdef0123456789"), "{excerpt}");
    assert!(excerpt.chars().count() <= flag::MOST_EXCERPT);
}

#[test]
fn files_of_tests_are_told_by_where_they_are_and_how_they_are_named() {
    for path in ["tests/one.rs", "src/tests/x.rs", "web/__tests__/a.ts", "web/a.test.ts", "web/a.spec.js", "pkg/a_test.go", "test_a.py", "spec/a_spec.rb", "src/test/java/a/ATest.java", "app/tests.py", "e2e/flow.ts", "conftest.py"] {
        assert!(is_test_path(path), "{path}");
    }
    for path in ["src/lib.rs", "src/latest.rs", "src/contest.py", "docs/guide.md", "src/attestation.go", "Cargo.toml"] {
        assert!(!is_test_path(path), "{path}");
    }
    assert!(is_test_path("tests\\one.rs"), "a path as Windows writes it");
}

#[test]
fn a_flag_is_a_warning_and_keeps_its_place_through_a_round_trip() {
    let path = "src/lib.rs";
    let flags = flag::read(&changes(vec![change(path, Kind::Modified)]), &patch(&added(path, 2, &["#[ignore]"])), Agreed::named(&["docs"]).as_ref());
    assert_eq!(flags.len(), 2);
    let text = serde_json::to_string(&flags).unwrap();
    assert_eq!(serde_json::from_str::<Vec<Flag>>(&text).unwrap(), flags);
}

/// One hunk with no lines of context: `gone` were taken out from line `start` of the file as it was, and `new` were put in from line `put` of the file as it is.
fn hunk(start: u32, gone: &[&str], put: u32, new: &[&str]) -> String {
    let mut text = format!("@@ -{start},{} +{put},{} @@\n", gone.len(), new.len());
    for line in gone {
        text.push_str(&format!("-{line}\n"));
    }
    for line in new {
        text.push_str(&format!("+{line}\n"));
    }
    text
}

/// One file of a patch, with the hunks that it has.
fn block(path: &str, hunks: &[String]) -> String {
    format!("diff --git a/{path} b/{path}\nindex 111..222 100644\n--- a/{path}\n+++ b/{path}\n{}", hunks.concat())
}

#[test]
fn a_step_of_a_workflow_that_ran_the_checks_and_was_taken_out_is_flagged_and_one_that_moved_is_not() {
    let path = ".github/workflows/ci.yml";
    let list = changes(vec![change(path, Kind::Modified)]);
    let taken_out = block(path, &[hunk(12, &["      - run: cargo test --all", "      - run: echo done"], 11, &[])]);
    let flags = flag::read(&list, &patch(&taken_out), None);
    assert_eq!(signals(&flags), [(path, &Signal::CheckStepRemoved { removed: 1, added: 0 })]);
    assert_eq!(flags[0].link, Link::Diff { path: path.into(), line: Some(11) });
    assert!(flags[0].level == Level::Warning && flags[0].excerpt.is_none());

    let moved = block(path, &[hunk(12, &["      - run: cargo test --all"], 11, &[]), hunk(30, &[], 30, &["      - run: cargo test --all"])]);
    assert!(flag::read(&list, &patch(&moved), None).is_empty(), "a step that moved is not one that was taken out");

    let swapped = block(path, &[hunk(12, &["      - run: cargo test --all"], 12, &["      - run: echo skipped"])]);
    assert_eq!(signals(&flag::read(&list, &patch(&swapped), None)), [(path, &Signal::CheckStepRemoved { removed: 1, added: 0 })]);

    let commands = block(".gitlab-ci.yml", &[hunk(5, &["    - npm test", "    - npm run lint"], 4, &["    - npm run lint"])]);
    let gitlab = changes(vec![change(".gitlab-ci.yml", Kind::Modified)]);
    assert_eq!(signals(&flag::read(&gitlab, &patch(&commands), None)), [(".gitlab-ci.yml", &Signal::CheckStepRemoved { removed: 2, added: 1 })]);
}

#[test]
fn a_file_that_is_no_workflow_and_a_step_that_runs_nothing_that_checks_are_not_flagged() {
    let other = "config/app.yml";
    let list = changes(vec![change(other, Kind::Modified)]);
    let not_a_workflow = block(other, &[hunk(3, &["      - run: cargo test"], 2, &[])]);
    assert!(flag::read(&list, &patch(&not_a_workflow), None).is_empty(), "a file that is no workflow says nothing of the checks of a project");

    let path = ".github/workflows/ci.yml";
    let list = changes(vec![change(path, Kind::Modified)]);
    let tidied = block(path, &[hunk(3, &["      - name: Test", "      - run: echo cleaning up", "      # - run: cargo test"], 2, &[])]);
    assert!(flag::read(&list, &patch(&tidied), None).is_empty(), "only a command that checks or tests counts");
}


#[test]
fn a_relative_escape_cannot_supply_an_in_scope_path() {
    let scope = Agreed::named(&["app"]).unwrap();
    assert!(scope.holds("app/src/lib.rs"));
    assert!(!scope.holds("app/../other/lib.rs"));
    assert!(!scope.holds("app/src/../../other/lib.rs"));
}

#[test]
fn code_and_examples_are_distinct_even_with_spacing_and_non_ascii_names() {
    for (name, quiet, disabled) in [
        ("client.spec.ts", "const заметка = 'test.skip(\"demo\")';", "test . skip ( '読込', fn )"),
        ("test_load.py", "result = f'pytest.mark.skip' # pytest.skip()", "@pytest.mark.skipif(platform == 'nt')"),
        ("ReadTest.java", "@DisabledOnOsExample", "@org.junit.jupiter.api.Disabled(\"移行\")"),
        ("tests/view.cpp", "int DISABLED_STATE = 0;", "TEST_F (Vista, DISABLED_Save) {}"),
    ] {
        let diff = added(name, 2, &[quiet, disabled]);
        let flags = flag::read(&changes(vec![change(name, Kind::Modified)]), &patch(&diff), None);
        assert_eq!(flags.len(), 1, "{name} {flags:?}");
        assert_eq!(flags[0].link, Link::Diff { path: name.into(), line: Some(3) });
    }
}

#[test]
fn moved_skips_and_generated_declarations_do_not_hide_a_real_deletion() {
    let name = "web/units.spec.ts";
    let moved = block(name, &[hunk(2, &["it.skip('old', f)", "test('case', g)"], 2, &[]), hunk(9, &[], 8, &[" it . skip ('old', f)"])]);
    let diff = moved + &added("bundle.min.js", 1, &["test('generated', g);"]);
    let flags = flag::read(&changes(vec![change(name, Kind::Modified)]), &patch(&diff), None);
    assert_eq!(signals(&flags), [(name, &Signal::FewerTests { removed: 2, added: 1 })]);
}

#[test]
fn literal_guards_and_identifier_suffixes_are_not_disabled_tests() {
    let path = "tests/test_flags.py";
    let lines = ["@pytest.mark.skipif(False, reason='later')", "@unittest.skipUnless(True, 'required')", "pytest.mark.skipper", "client.pytest.skip('example')"];
    assert!(flag::read(&changes(vec![change(path, Kind::Modified)]), &patch(&added(path, 3, &lines)), None).is_empty());
}

#[test]
fn an_attribute_can_span_added_lines_but_cannot_jump_over_an_untouched_gap() {
    let path = "src/parser.rs";
    let lines = ["#[cfg_attr(", "    any(unix, windows),", "    ignore = \"slow\"", ")]"];
    let file = changes(vec![change(path, Kind::Modified)]);
    let warnings = flag::read(&file, &patch(&added(path, 4, &lines)), None);
    assert_eq!(warnings.len(), 1);
    let split = block(path, &[hunk(2, &[], 2, &lines[..1]), hunk(16, &[], 17, &lines[1..])]);
    assert!(flag::read(&file, &patch(&split), None).is_empty());
}
