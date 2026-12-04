//! The notes of a failing check in the Branch view (b3396): under the line about the checks each failing check of GitHub Actions has its name, the first five notes that GitHub holds for it (a
//! file, a line and the words) and `More on GitHub` where there are more, from ONE `gh api` call for each check. A check that GitHub says nothing of, one that is no job of Actions and a
//! call that fails leave the line about the checks as it was.

#[cfg(unix)]
use super::*;

/// A failed check run, as `gh pr view` prints it, whose details are at `address`.
#[cfg(unix)]
fn failed_run(name: &str, address: &str) -> String {
    format!(
        r#"{{"__typename":"CheckRun","completedAt":"2026-10-21T08:03:00Z","conclusion":"FAILURE","detailsUrl":"{address}","name":"{name}","startedAt":"2026-10-21T08:00:00Z","status":"COMPLETED","workflowName":"CI"}}"#
    )
}

/// What `gh api repos/o/r/check-runs/7/annotations` prints for a run with seven notes: three failures, two warnings and two notices, in no order that matters.
#[cfg(unix)]
const SEVEN: &str = r#"[
    {"path":"src/lib.rs","start_line":12,"annotation_level":"warning","title":"Lint","message":"unused variable `x`"},
    {"path":".github","start_line":1,"annotation_level":"failure","message":"Process completed with exit code 101."},
    {"path":"src/main.rs","start_line":30,"annotation_level":"failure","title":"error[E0308]","message":"mismatched types"},
    {"path":"src/app.rs","start_line":7,"annotation_level":"notice","message":"a note"},
    {"path":"src/ui.rs","start_line":9,"annotation_level":"failure","message":"cannot find value `y` in this scope"},
    {"path":"src/ui.rs","start_line":40,"annotation_level":"warning","message":"unused import"},
    {"path":"","annotation_level":"notice","message":"the run as a whole"}]"#;

/// A `gh` of the test's own for the two things this view asks: `pr view` prints what the file `view` has, and `api repos/...` what the file `api` has (or says `Not Found` and ends with 1);
/// anything else is refused. Every call is kept, a call to a line.
#[cfg(unix)]
struct Gh {
    dir: PathBuf,
}

#[cfg(unix)]
impl Gh {
    fn new(name: &str) -> Gh {
        let dir = temp().join(format!("cursio-branch-notes-gh-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("bin")).unwrap();
        let script = [
            "#!/bin/sh",
            "D=\"$(dirname \"$0\")/..\"",
            "echo \"$*\" >> \"$D/calls\"",
            "case \"$1 $2\" in",
            "  \"pr view\")",
            "    [ -f \"$D/view\" ] && { cat \"$D/view\"; exit 0; }",
            "    echo 'no pull requests found for branch \"feature\"' >&2; exit 1 ;;",
            "  \"api repos/\"*)",
            "    [ -f \"$D/api\" ] && { cat \"$D/api\"; exit 0; }",
            "    echo 'gh: Not Found (HTTP 404)' >&2; exit 1 ;;",
            "esac",
            "echo \"stand-in gh: not supported: $*\" >&2",
            "exit 2",
            "",
        ]
        .join("\n");
        crate::testkit::stage::executable(&dir.join("bin/gh"), script);
        crate::testkit::gitops::use_gh_in_tests(Some(dir.join("bin/gh")));
        Gh { dir }
    }

    fn view(&self, json: &str) {
        fs::write(self.dir.join("view"), json).unwrap();
    }

    fn api(&self, json: &str) {
        fs::write(self.dir.join("api"), json).unwrap();
    }

    /// The calls of `gh api`, each as the line of its arguments.
    fn api_calls(&self) -> Vec<String> {
        fs::read_to_string(self.dir.join("calls")).unwrap_or_default().lines().filter(|call| call.starts_with("api ")).map(str::to_string).collect()
    }
}

#[cfg(unix)]
impl Drop for Gh {
    fn drop(&mut self) {
        crate::testkit::gitops::forget_gh_in_tests();
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[cfg(unix)]
const JOB_7: &str = "https://github.com/o/r/actions/runs/1/job/7";

#[cfg(unix)]
#[gpui_kit::test]
fn a_failing_check_has_its_first_five_notes_under_it_and_more_on_github_after_them_from_one_call(cx: &mut TestAppContext) {
    let (gh, repo) = (Gh::new("five"), project("notes-five", false));
    gh.view(&view_of(13, "feature", "MERGEABLE", &[failed_run("build", JOB_7), run_of("test", "COMPLETED", "SUCCESS")]));
    gh.api(SEVEN);
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    until(cx, &scene, "the chip never came", |ws| ws.branch_chip_of(PANE).is_some());
    press_chip(cx, &scene);
    until(cx, &scene, "the notes never came", |ws| ws.branch_folder_of(PANE).is_some_and(|root| !ws.branch_notes_of(&root).is_empty()));

    let names = show(cx, &scene, "branch-note", "branch-notes-0");
    for ix in 0..5 {
        assert!(names.contains_key(&format!("branch-note-0-{ix}")), "note {ix} is drawn; what is: {:?}", names.keys().collect::<Vec<_>>());
    }
    assert!(!names.contains_key("branch-note-0-5"), "never more than five: {:?}", names.keys().collect::<Vec<_>>());
    assert!(names.contains_key("branch-notes-more-0"), "and `More on GitHub` where there are more");
    assert!(!names.contains_key("branch-notes-1"), "one failing check, one section");
    // They stand under the line about the checks, the name first and the five notes in the order that they were read, then the way to the rest.
    let checks = show(cx, &scene, "branch-", "branch-checks")["branch-checks"];
    assert!(names["branch-notes-0"][1] >= checks[1] + checks[3] - 0.5, "the section is under the line about the checks: {:?} under {checks:?}", names["branch-notes-0"]);
    let order = ["branch-notes-0", "branch-note-0-0", "branch-note-0-1", "branch-note-0-2", "branch-note-0-3", "branch-note-0-4", "branch-notes-more-0"];
    for pair in order.windows(2) {
        assert!(names[pair[0]][1] < names[pair[1]][1], "{} is over {}: {names:?}", pair[0], pair[1]);
    }
    // What the notes say: the failures first, then the warnings, and each with its file and line.
    let root = folder_of(cx, &scene);
    let plan = cx.update(|cx| scene.workspace.read(cx).branch_plan_of(&root, cx)).expect("the plan that the block was drawn from");
    assert_eq!(plan.failing.len(), 1);
    let places: Vec<&str> = plan.failing[0].notes.iter().map(|note| note.place.as_str()).collect();
    assert_eq!(places, [".github:1", "src/main.rs:30", "src/ui.rs:9", "src/lib.rs:12", "src/ui.rs:40"]);
    assert_eq!(plan.failing[0].notes[1].words, "error[E0308]: mismatched types");
    assert_eq!(plan.failing[0].more.as_deref(), Some(JOB_7));
    // The block is as tall as the list under it was told.
    let at = show(cx, &scene, "branch-", "branch-view")["branch-view"];
    let told = crate::workspace::card::branch_view::height(&plan);
    assert!((at[3] - told).abs() < 1.0, "the block is as tall as the list under it was told ({told}): {at:?}");
    // One call for the one check that failed, and none for the check that passed.
    for _ in 0..4 {
        frame(cx, &scene);
    }
    assert_eq!(gh.api_calls(), ["api repos/o/r/check-runs/7/annotations?per_page=50"], "one `gh api` call for each failing check, read once");
    // `More on GitHub` opens the page of the check.
    click(cx, scene.handle, "branch-notes-more", "branch-notes-more-0");
    cx.run_until_parked();
    assert_eq!(cx.opened_url().as_deref(), Some(JOB_7));
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_call_that_fails_and_a_check_that_is_no_job_of_actions_leave_the_line_about_the_checks_alone(cx: &mut TestAppContext) {
    let (gh, repo) = (Gh::new("none"), project("notes-none", false));
    // The first check is a job whose notes cannot be read (the stand-in has none to give: `Not Found`), the second is a service's page.
    gh.view(&view_of(13, "feature", "MERGEABLE", &[failed_run("build", JOB_7), failed_run("lint", "https://ci.example.com/d/1")]));
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    until(cx, &scene, "the chip never came", |ws| ws.branch_chip_of(PANE).is_some());
    press_chip(cx, &scene);
    until(cx, &scene, "the notes were never asked for", |_| !gh.api_calls().is_empty());
    for _ in 0..4 {
        frame(cx, &scene);
    }
    let names = show(cx, &scene, "branch-", "branch-checks");
    assert!(names.contains_key("branch-checks"), "the line about the checks is still there: {:?}", names.keys().collect::<Vec<_>>());
    assert!(!names.keys().any(|name| name.starts_with("branch-note")), "and no section stands under it: {:?}", names.keys().collect::<Vec<_>>());
    assert_eq!(gh.api_calls(), ["api repos/o/r/check-runs/7/annotations?per_page=50"], "the service's page is not asked for, and the call that failed is not made again at once");
    let _ = fs::remove_dir_all(&repo);
}
