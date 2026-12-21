//! A Worktree whose making stopped halfway (`halt`): what stands at its folder, what a retry is run on and what stops it, and what a person is shown of what the step said. Real git
//! in a repository of the test's own and a setup that is a line of `sh`; no agent, no network, nothing outside the test's own folder. A test that finds no git says SKIPPED.

use super::halt::{self, Drift, Seal, Stage, Stand, drift, output_of, retry, rows_of, seal, stand};
use super::own_command_tests::{a_task, git_ok, project};
use super::*;
use crate::testkit::scratch::Scratch;

/// How many lines a record file holds: each run of a step adds one.
fn runs(record: &Path) -> usize {
    fs::read_to_string(record).map_or(0, |text| text.lines().count())
}

/// Puts `line` in the project's file of settings as its setup and reads the project again, as the window does when a person opens the form.
pub(super) fn with_setup(project: &mut Project, line: &str) {
    fs::create_dir_all(project.top.join(".cursio")).unwrap();
    fs::write(project.top.join(SETTINGS), format!("setup = '{line}'\n")).unwrap();
    *project = look(&project.top).unwrap();
    assert_eq!(project.setup.as_deref(), Some(line), "the file is read as written");
}

/// The line of a setup that writes where it ran to `record` (outside the folder) and ends well only where `ready.txt` is in the folder, so that a test says when it would end well by
/// putting that file there.
pub(super) fn setup_line(record: &Path) -> String {
    format!("pwd >> \"{}\"; test -f ready.txt", record.display())
}

/// A task whose setup ran once and failed, and what the window keeps of it.
pub(super) fn failed_once(project: &mut Project, record: &Path, name: &str) -> (Plan, Made, Seal) {
    with_setup(project, &setup_line(record));
    let (planned, files) = a_task(project, name);
    let made = make_setup_with(&planned, files, None, &Stop::default());
    let Setup::Failed { command, .. } = &made.setup else { panic!("the setup was to fail: {:?}", made.setup) };
    let sealed = seal(&planned, &made, command).expect("a Worktree that is there has a commit to seal");
    (planned, made, sealed)
}

#[test]
fn what_stands_at_the_folder_is_nothing_a_whole_worktree_or_something_left_that_is_never_taken_away() {
    let Some((scratch, project)) = project("halt-stand") else { return };
    let planned = plan(&project, "fix", None, &Options::default()).unwrap();
    assert_eq!(stand(&project.main, &planned.path, &planned.branch), Stand::Nothing, "nothing is made yet");
    let made = make_files(&planned).unwrap();
    let head = git_ok(&project.main, &["rev-parse", "HEAD"]);
    assert_eq!(stand(&project.main, &made.path, &made.branch), Stand::Whole { head }, "a worktree that git lists on its branch is whole");
    // A folder that git does not list, with something in it that a person may want: left alone, and told as not whole.
    let stray = scratch.path().join("stray");
    fs::create_dir_all(&stray).unwrap();
    fs::write(stray.join("half.txt"), "keep me").unwrap();
    assert!(matches!(stand(&project.main, &stray, "cursio/stray"), Stand::Partial { .. }));
    assert_eq!(fs::read_to_string(stray.join("half.txt")).unwrap(), "keep me", "looking at a folder takes nothing from it");
    // On another branch than the one of the task: it is a worktree, but it is not this one.
    git_ok(&made.path, &["switch", "-q", "-c", "elsewhere"]);
    let Stand::Partial { why } = stand(&project.main, &made.path, &made.branch) else { panic!("another branch is not the task's") };
    assert!(why.contains("elsewhere"), "{why}");
    // Git lists a folder that is not there: a making that was cut, told as not whole.
    git_ok(&made.path, &["switch", "-q", &made.branch]);
    fs::remove_dir_all(&made.path).unwrap();
    assert!(matches!(stand(&project.main, &made.path, &made.branch), Stand::Partial { .. }));
}

#[test]
fn what_a_step_said_is_shown_by_its_end_only_and_with_nothing_in_it_that_a_terminal_would_act_on() {
    let scratch = Scratch::new("halt-output");
    let log = scratch.create().join("setup.log");
    let mut text = String::from("$ npm install\n");
    for n in 1..=8 {
        text.push_str(&format!("\u{1b}[31mstep {n}\u{1b}[0m\n"));
    }
    text.push_str("\n   \n");
    text.push_str("bell\u{7} and\ttab \u{202e}turned\n");
    text.push_str(&format!("{}\n", "w".repeat(500)));
    fs::write(&log, text).unwrap();
    let told = output_of(&log, 3, 40);
    assert_eq!(told.len(), 3, "the last three lines that say something: {told:?}");
    assert_eq!(told[0], "step 8", "colours are not words, and the blank lines are not lines: {told:?}");
    assert_eq!(told[1], "bell and tab turned", "controls and the mark that turns text round are gone: {told:?}");
    assert_eq!(told[2].chars().count(), 40, "a long line is cut to the width asked: {told:?}");
    assert!(told.iter().all(|line| !line.chars().any(|ch| ch.is_control())), "{told:?}");
    // The command that begins the log is the Thread's to say in its own place.
    let all = output_of(&log, 100, 80);
    assert!(all.iter().all(|line| !line.starts_with("$ ")) && all.first().map(String::as_str) == Some("step 1"), "{all:?}");
    // A log that is nowhere says nothing.
    assert!(output_of(&scratch.path().join("no-such.log"), 3, 40).is_empty());
}

#[test]
fn a_log_of_megabytes_is_read_by_its_end_and_never_whole() {
    let scratch = Scratch::new("halt-output-big");
    let log = scratch.create().join("build.log");
    let body: String = (0..400_000).map(|n| format!("compiling crate number {n}\n")).collect();
    assert!(body.len() > 8 << 20, "the log is bigger than what a Thread would hold");
    fs::write(&log, body).unwrap();
    let told = output_of(&log, 2, 80);
    assert_eq!(told, ["compiling crate number 399998", "compiling crate number 399999"]);
}

#[test]
fn a_failed_setup_is_run_again_in_the_same_folder_with_the_same_line_and_no_other_step_runs() {
    let Some((scratch, mut project)) = project("halt-retry") else { return };
    let record = scratch.path().join("record.txt");
    with_setup(&mut project, &setup_line(&record));
    let (planned, files) = a_task(&project, "fix");
    let own = scratch.path().join("own.txt");
    let own_line = format!("echo own >> \"{}\"", own.display());
    let made = make_setup_with(&planned, files, Some(&own_line), &Stop::default());
    let Setup::Failed { command, .. } = made.setup.clone() else { panic!("the setup was to fail: {:?}", made.setup) };
    assert_eq!((runs(&record), runs(&own)), (1, 1), "the making ran the setup and then the person's command, once each");
    let sealed = seal(&planned, &made, &command).expect("a seal");
    assert_eq!(sealed.head, git_ok(&made.path, &["rev-parse", "HEAD"]));

    // Nothing has moved, so it is run again: it fails again (the file that it asks for is not there), in the folder it failed in.
    assert_eq!(drift(&sealed, Stage::Setup, None), None);
    let again = retry(&sealed, Stage::Setup, None, &Stop::default()).expect("nothing moved");
    assert!(matches!(&again, Setup::Failed { command: ran, .. } if *ran == command), "{again:?}");
    // What the person does in the Terminal, and a second try: it ends well.
    fs::write(made.path.join("ready.txt"), "").unwrap();
    let done = retry(&sealed, Stage::Setup, None, &Stop::default()).expect("nothing moved");
    assert!(matches!(&done, Setup::Done { command: ran, .. } if *ran == command), "{done:?}");
    // Three runs of the setup, one for each time that it was asked for, and never in another folder; the command of the person was not run again.
    assert_eq!((runs(&record), runs(&own)), (3, 1), "only the step that failed was tried again");
    let places: Vec<PathBuf> = fs::read_to_string(&record).unwrap().lines().map(|line| crate::os_fs::canonical(Path::new(line)).unwrap()).collect();
    assert!(places.iter().all(|place| *place == made.path), "every run was in the folder of the Worktree: {places:?} against {}", made.path.display());
}

#[test]
fn the_command_of_the_person_is_run_again_by_itself_and_with_the_line_that_failed() {
    let Some((scratch, mut project)) = project("halt-own") else { return };
    let (setups, own) = (scratch.path().join("setup.txt"), scratch.path().join("own.txt"));
    with_setup(&mut project, &format!("echo ran >> \"{}\"", setups.display()));
    let (planned, files) = a_task(&project, "fix");
    let own_line = format!("echo ran >> \"{}\"; test -f ready.txt", own.display());
    let made = make_setup_with(&planned, files, Some(&own_line), &Stop::default());
    assert!(matches!(made.setup, Setup::Done { .. }), "{:?}", made.setup);
    let Setup::Failed { command, .. } = made.own.clone() else { panic!("the command was to fail: {:?}", made.own) };
    let sealed = seal(&planned, &made, &command).expect("a seal");
    // The config says the same line: it is run again, and the setup, which ended well, is not.
    let again = retry(&sealed, Stage::Own, Some(&own_line), &Stop::default()).expect("nothing moved");
    assert!(matches!(again, Setup::Failed { .. }), "{again:?}");
    assert_eq!((runs(&setups), runs(&own)), (1, 2));
    // The config says another line now: nothing is run, and the answer is the line.
    assert_eq!(retry(&sealed, Stage::Own, Some("echo another"), &Stop::default()), Err(Drift::Setup));
    assert_eq!((runs(&setups), runs(&own)), (1, 2));
}

#[test]
fn nothing_is_run_again_where_the_folder_the_project_the_branch_the_commit_or_the_line_is_not_as_it_was() {
    let Some((scratch, mut project)) = project("halt-drift") else { return };
    let record = scratch.path().join("record.txt");
    let (planned, made, sealed) = failed_once(&mut project, &record, "fix");
    assert_eq!(runs(&record), 1);
    let refused = |sealed: &Seal, stage: Stage, own_now: Option<&str>, why: Drift| {
        assert_eq!(drift(sealed, stage, own_now), Some(why));
        assert_eq!(retry(sealed, stage, own_now, &Stop::default()), Err(why));
        assert_eq!(runs(&record), 1, "{why:?}: a step that is refused is not run");
    };
    assert_eq!(drift(&sealed, Stage::Setup, None), None, "as it was, nothing is in the way");

    // The line: the project's file of settings says another now, and the same line again is no change.
    let toml = project.top.join(SETTINGS);
    fs::write(&toml, "setup = 'echo something else'\n").unwrap();
    refused(&sealed, Stage::Setup, None, Drift::Setup);
    fs::write(&toml, format!("setup = '{}'\n", sealed.command)).unwrap();
    assert_eq!(drift(&sealed, Stage::Setup, None), None, "the file says what it said, so nothing has changed");
    fs::remove_file(&toml).unwrap();
    refused(&sealed, Stage::Setup, None, Drift::Setup);
    fs::write(&toml, format!("setup = '{}'\n", sealed.command)).unwrap();
    // A command of the config that is not the one that failed, or that is gone, is a change as well.
    let own = Seal { command: "make setup".to_string(), ..sealed.clone() };
    assert_eq!(drift(&own, Stage::Own, Some("make setup")), None);
    assert_eq!(drift(&own, Stage::Own, Some("  make setup \n")), None, "blanks round the line are not another line");
    refused(&own, Stage::Own, Some("make other"), Drift::Setup);
    refused(&own, Stage::Own, None, Drift::Setup);
    // Git has no step to run again.
    assert_eq!(drift(&sealed, Stage::Git, None), Some(Drift::NoStep));

    // The project: a repository that does not list the folder among its worktrees is another project than the one the Worktree was made from.
    let other = scratch.path().join("other");
    fs::create_dir_all(&other).unwrap();
    git_ok(&other, &["init", "-q"]);
    refused(&Seal { main: other.clone(), top: other, ..sealed.clone() }, Stage::Setup, None, Drift::Project);

    // The commit and the branch of the folder.
    git_ok(&made.path, &["-c", "commit.gpgsign=false", "commit", "-q", "--allow-empty", "-m", "moved on"]);
    refused(&sealed, Stage::Setup, None, Drift::Revision);
    git_ok(&made.path, &["switch", "-q", "-c", "elsewhere"]);
    refused(&sealed, Stage::Setup, None, Drift::Branch);
    git_ok(&made.path, &["switch", "-q", &made.branch]);
    git_ok(&made.path, &["reset", "-q", "--hard", &sealed.head]);
    assert_eq!(drift(&sealed, Stage::Setup, None), None, "put back where it was, it may be run again");

    // The folder, last: with it gone there is nothing to look at, and the project that lists it is no reason to run anything.
    fs::remove_dir_all(&made.path).unwrap();
    refused(&sealed, Stage::Setup, None, Drift::Folder);
    assert!(planned.project.main.is_dir(), "the project is as it was");
}

#[test]
fn a_retry_that_is_asked_to_stop_ends_the_step_and_says_so() {
    let Some((scratch, mut project)) = project("halt-stop") else { return };
    let record = scratch.path().join("record.txt");
    let (_planned, _made, sealed) = failed_once(&mut project, &record, "fix");
    // The line that failed is replaced by one that would run for a minute, and the person is asked to stop it: it ends at once and what it said stays.
    let slow = "echo begun; sleep 60";
    with_setup(&mut project, slow);
    let slow_seal = Seal { command: slow.to_string(), ..sealed };
    let stop = Stop::default();
    let waiting = stop.clone();
    let asker = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        waiting.ask();
    });
    let began = Instant::now();
    let said = retry(&slow_seal, Stage::Setup, None, &stop).expect("the line is the one in the file");
    asker.join().unwrap();
    assert!(matches!(said, Setup::Stopped { .. }), "{said:?}");
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(30)), "it was ended, and not waited for");
}

#[test]
fn every_drift_is_a_case_of_its_own_and_the_output_is_bounded() {
    let all = [Drift::Folder, Drift::Project, Drift::Branch, Drift::Revision, Drift::Setup, Drift::NoStep, Drift::Identity, Drift::Silent];
    for (ix, one) in all.iter().enumerate() {
        assert!(all.iter().skip(ix + 1).all(|other| other != one));
    }
    assert!(halt::OUTPUT_LINES > 0 && halt::OUTPUT_WIDTH > 20);
}

#[test]
fn what_git_left_where_it_stopped_is_told_as_a_whole_worktree_that_was_there_or_a_part_that_is_not_removed() {
    let Some((_scratch, project)) = project("halt-left") else { return };
    let planned = plan(&project, "fix", None, &Options::default()).unwrap();
    assert_eq!(halt::left_behind(&planned, None), None, "nothing is told of a place where nothing is");
    // A folder that git does not list, with something in it that a person may want: told as a part that was left, and left as it is.
    fs::create_dir_all(&planned.path).unwrap();
    fs::write(planned.path.join("half.txt"), "keep me").unwrap();
    let told = halt::left_behind(&planned, None).expect("something is there");
    assert!(told.starts_with("part of a Worktree is left in ") && told.ends_with("and nothing was removed"), "{told}");
    assert_eq!(fs::read_to_string(planned.path.join("half.txt")).unwrap(), "keep me", "looking at a folder takes nothing from it");
    // A whole Worktree of the task that is there already: told as one that was not touched.
    fs::remove_dir_all(&planned.path).unwrap();
    let made = make_files(&planned).unwrap();
    let told = halt::left_behind(&planned, None).expect("a Worktree is there");
    assert!(told.contains("is a Worktree of this project already") && told.ends_with("and was not touched"), "{told}");
    assert!(made.path.join(".git").exists(), "and it is still there");
}

#[test]
fn what_a_refusal_said_is_cut_into_rows_at_the_blanks_and_the_first_rows_are_kept_with_a_sign_of_what_was_left_out() {
    // A short refusal is one row, as it was said.
    assert_eq!(rows_of("Cannot make a worktree: the folder is not a folder", 5, 72), ["Cannot make a worktree: the folder is not a folder"]);
    // A long one is broken at a blank, no row is wider than asked, and nothing is lost where the rows are enough.
    let long = "alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu nu xi omicron pi rho sigma tau";
    let rows = rows_of(long, 10, 24);
    assert!(rows.len() > 1 && rows.iter().all(|row| row.chars().count() <= 24 && !row.is_empty() && row.trim() == row), "{rows:?}");
    assert_eq!(rows.join(" "), long, "every word is there, in order");
    // Where the rows are not enough the first ones are kept, and the last says that something was left out.
    let cut = rows_of(long, 2, 24);
    assert_eq!(cut.len(), 2, "{cut:?}");
    assert!(cut[1].ends_with('\u{2026}') && !cut[0].ends_with('\u{2026}'), "{cut:?}");
    assert!(long.starts_with(cut[0].as_str()), "the start is kept: {cut:?}");
    // A word wider than a row is cut at the row; a line that says nothing and what a terminal would act on are left out; no rows asked for gives none, and a row of no width is no endless loop.
    assert_eq!(rows_of("abcdefghij", 5, 4), ["abcd", "efgh", "ij"]);
    // A path has no blank to break at: it is broken after a slash, so that no name is split, and cut at the row only where a name is wider than the row.
    assert_eq!(rows_of("/usr/local/share/tool", 5, 12), ["/usr/local/", "share/tool"]);
    let wide = format!("a /{}", "a".repeat(20));
    assert_eq!(rows_of(&wide, 5, 12), ["a".to_string(), format!("/{}", "a".repeat(11)), "a".repeat(9)]);
    assert_eq!(rows_of("one\n\n\u{1b}[31mtwo\u{1b}[0m\r\n", 5, 72), ["one", "two"]);
    assert!(rows_of("anything", 0, 72).is_empty());
    assert!(!rows_of("anything", 3, 0).is_empty());
}
