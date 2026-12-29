//! What a Terminal screen for a Thread of OpenCode is begun with, for every state of what the window knows of the program that will run (`here::flags_go_on_the_line`): `--model` and the
//! mode's `--agent`, which the 2 line's top-level help does not list, only for a program that is READ as the 1 line, and the session's line (`--session ID`, which both lines take) for
//! every other. The programs are stand-ins that a test writes (a script that prints a version, or the help page of the 2 line for a flag it does not take): a real OpenCode is never started,
//! and the window's own memory of the program is not used, the facts being handed to `known_of` as `look` hands them.

use super::Line;
use super::here::{Known, flags_go_on_the_line, forced, known_of};
#[cfg(unix)]
use super::here::{kept_with, learn};
use super::two_line_tests::{HERE, SESSION, picks};
use crate::agents::Seen;
use crate::sessions::Product;
use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::time::Duration;

/// The top-level help page of the 2 line, as it prints it for `--help` and for a flag it does not know: the names of what it lists, their short forms and the kinds of value. `--model` and
/// `--agent` are not on it (they are flags of `opencode run`), and neither is the subcommand `attach`.
const TWO_HELP: &str = "USAGE
  opencode <subcommand> [flags] [<directory>]

FLAGS
  --standalone
  --server string
  --auto
  --continue, -c
  --session, -s string
  --prompt string

GLOBAL FLAGS
  --help, -h
  --version, -v
  --wizard
  --completions choice    bash | zsh | fish | powershell | sh | pwsh
  --log-level choice      all | trace | debug | info | warn | warning | error | fatal | none
  --print-logs

SUBCOMMANDS
  upgrade (update)
  uninstall
  acp
  api
  debug
  auth
  mcp
  plugin
  models
  stats
  mini
  run
  session
  service
  reload
  machine
  pair
  serve                   Start the v2 API and web server
";

/// The flags that a help page lists: its words that begin with a dash, without the comma that follows one.
fn listed(help: &str) -> Vec<&str> {
    help.split_whitespace().map(|word| word.trim_end_matches(',')).filter(|word| word.starts_with('-')).collect()
}

/// The flags that a line names: its words that begin with a dash.
fn flags_of(line: &str) -> Vec<&str> {
    line.split_whitespace().filter(|word| word.starts_with('-')).collect()
}

/// The line that a Terminal screen for the Thread of `picks()` is begun with, when the window has read `read` of the program (none: nothing is read of it), on a computer whose folder is
/// `cwd` (none: another computer). A test says what is read as it says the line of the program (`forced`); nothing is run.
fn line_for(read: Option<Line>, cwd: Option<&str>) -> String {
    let _said = read.map(forced);
    Product::OpenCode.terminal_with_in(Some(SESSION), &picks(), cwd).expect("a screen")
}

/// The line for a program that takes the model and the mode on its screen, and the line that every program takes.
fn both_flags() -> String {
    format!("opencode --model glm-5.3-flash --agent plan --session {SESSION}")
}

fn the_sessions_line() -> String {
    format!("opencode --session {SESSION}")
}

#[test]
fn the_flags_of_the_1_line_go_on_a_line_only_for_a_program_that_is_read_as_the_1_line() {
    assert!(flags_go_on_the_line(Some(Line::One)));
    assert!(!flags_go_on_the_line(Some(Line::Two)));
    assert!(!flags_go_on_the_line(None), "a program that is not read is not the 1 line");
}

#[test]
fn a_version_that_does_not_read_is_read_as_no_line_where_the_plugin_file_takes_it_for_the_1_line() {
    for said in [None, Some(""), Some("USAGE"), Some("ERROR Unrecognized flag: --version in command opencode"), Some("not a version")] {
        assert_eq!(Line::read(said), None, "{said:?}");
        assert_eq!(Line::of(said), Line::One, "{said:?}: the plugin file is put in for the 1 line where the program says nothing");
    }
    assert_eq!(Line::read(Some("1.19.6")), Some(Line::One));
    assert_eq!(Line::read(Some("2.5.1")), Some(Line::Two));
    assert_eq!(Line::read(Some("opencode v2.5.0")), Some(Line::Two), "the whole first line that the program prints is read");
}

/// Where the program is comes as what the folders have said (`Seen`: found, not there, or not said yet) and the line kept for it as what the file of lines said (none where it did not answer). The
/// two that have not said yet read as no line and are not settled, so the next look asks again; every other row is as it was.
#[test]
fn what_the_window_makes_of_the_facts_about_the_program_is_a_line_only_where_one_is_kept_for_the_file() {
    let program = PathBuf::from("/usr/local/bin/opencode");
    let nothing_to_look_for = || -> Seen { panic!("a program that is being asked is not looked for") };
    let nothing_to_look_at = |_: &Path| -> Option<Option<Line>> { panic!("a file is not looked at while the program is being asked") };
    assert_eq!(known_of(true, nothing_to_look_for, nothing_to_look_at), Known::Asking);
    let none_found = known_of(false, || Seen::Missing, |_| panic!("a program that is not found has no file to look at"));
    assert_eq!(none_found, Known::Is(None), "it is settled that nothing is read of a program that is not there");
    let kept = known_of(false, || Seen::At(program.clone()), |file| {
        assert_eq!(file, program.as_path(), "the line is looked for the program that was found");
        Some(Some(Line::One))
    });
    assert_eq!(kept, Known::Is(Some(Line::One)));
    let not_kept = known_of(false, || Seen::At(program.clone()), |_| Some(None));
    assert_eq!(not_kept, Known::Ask(program.clone()));
    // The folders have not said where the program is (nobody has asked them yet, or one of them does not answer): that is not "no program", and nothing is run or kept for it.
    let unheard = known_of(false, || Seen::NotKnownYet, |_| panic!("a program that nobody found has no file to look at"));
    assert_eq!(unheard, Known::NotYet);
    // The file that keeps the lines did not answer: the program is not asked while it has not, for what it said would be put into a file that is not there to be read.
    let silent = known_of(false, || Seen::At(program), |_| None);
    assert_eq!(silent, Known::NotYet);
    for unknown in [Known::Asking, Known::Is(None), not_kept, unheard, silent] {
        assert_eq!(unknown.read(), None, "{unknown:?}");
    }
    assert_eq!(kept.read(), Some(Line::One));
}

/// A program that prints `prints` for whatever it is asked, and ends well.
#[cfg(unix)]
fn stand_in(dir: &Path, name: &str, prints: &str) -> PathBuf {
    assert!(!prints.contains('\''), "a stand-in prints its text inside single quotes");
    crate::testkit::stage::executable(&dir.join(name), format!("#!/bin/sh\nprintf '%s\\n' '{prints}'\n"))
}

/// What the window knows of the program at `program` (none: it is not found) the first time it looks, with the answers that `file` keeps.
#[cfg(unix)]
fn first_look(file: &Path, program: Option<&Path>) -> Known {
    known_of(false, || program.map_or(Seen::Missing, |program| Seen::At(program.to_path_buf())), |program| Some(kept_with(file, program, || None)))
}

/// Writes the stand-in `name` and asks it, as the thread that asks in the background does: what it is read as, and the answer is kept in `file` where there is one.
#[cfg(unix)]
fn asked(dir: &Path, file: &Path, name: &str, prints: &str, within: Duration) -> (PathBuf, Option<Line>) {
    let program = stand_in(dir, name, prints);
    let read = learn(file, &program, within);
    (program, read)
}

/// The table: for each state of what is known about the program, the line that a Terminal screen for a Thread with a picked model and mode is begun with, and it is the line that the 2
/// line's help accepts for every state in which the program is not positively the 1 line.
#[cfg(unix)]
#[test]
fn every_state_of_what_is_known_of_the_program_has_the_line_that_its_program_takes() {
    let dir = crate::testkit::scratch::fresh("opencode-screen-line");
    let file = dir.join("opencode-program-line.json");
    // Time enough for a program that is run for the first time on a Mac, which the system looks at before it lets it run.
    let enough = crate::testkit::slack_for(Duration::from_secs(20));
    let check = |state: &str, read: Option<Line>, right: String| {
        assert_eq!(line_for(read, HERE), right, "{state}: the window reads {read:?} of the program");
    };

    // A version kept for the file as it is now.
    let (one, learned) = asked(&dir, &file, "kept-1x", "1.19.6", enough);
    assert_eq!(learned, Some(Line::One));
    assert_eq!(first_look(&file, Some(&one)), Known::Is(Some(Line::One)), "what was kept is what the next look finds");
    check("kept 1.19.6", first_look(&file, Some(&one)).read(), both_flags());
    let (two, learned) = asked(&dir, &file, "kept-2x", "2.5.1", enough);
    assert_eq!(learned, Some(Line::Two));
    check("kept 2.5.1", first_look(&file, Some(&two)).read(), the_sessions_line());
    let (whole, learned) = asked(&dir, &file, "kept-whole-line", "opencode v2.5.0", enough);
    assert_eq!(learned, Some(Line::Two), "the whole first line is read");
    check("kept opencode v2.5.0", first_look(&file, Some(&whole)).read(), the_sessions_line());

    // Nothing kept yet: the program is asked in the background, and until it has said nothing is read of it.
    let fresh = stand_in(&dir, "never-asked", "1.19.6");
    let first = first_look(&file, Some(&fresh));
    assert_eq!(first, Known::Ask(fresh.clone()));
    check("nothing kept yet", first.read(), the_sessions_line());
    check("an ask is running", known_of(true, || Seen::At(fresh.clone()), |_| Some(None)).read(), the_sessions_line());
    // The folders of the PATH have not said where the program is (a share that is gone holds them), or the file that keeps the lines has not answered: nothing is read of it.
    check("the folders have not said yet", known_of(false, || Seen::NotKnownYet, |_| panic!("nothing was found to look at")).read(), the_sessions_line());
    check("the file of lines has not answered", known_of(false, || Seen::At(fresh.clone()), |_| None).read(), the_sessions_line());

    // The file changed since the version was kept (upgraded in place): what was kept says nothing of the file as it is, and the new program is as yet unread.
    let (moved, learned) = asked(&dir, &file, "moved", "1.19.6", enough);
    assert_eq!(learned, Some(Line::One));
    stand_in(&dir, "moved", "2.5.1");
    let changed = first_look(&file, Some(&moved));
    assert_eq!(changed, Known::Ask(moved.clone()), "the answer kept for the file that was is no answer for the one that is");
    check("changed since kept", changed.read(), the_sessions_line());
    assert_eq!(learn(&file, &moved, enough), Some(Line::Two), "asked again, it says what it is now");

    // A program that says no version, or says what is no version: nothing is read of it.
    let (_, mute) = asked(&dir, &file, "no-version", "", enough);
    assert_eq!(mute, None);
    check("says no version", mute, the_sessions_line());
    let (helpful, help) = asked(&dir, &file, "prints-help", TWO_HELP, enough);
    assert_eq!(help, None, "the first row of a help page is no version");
    assert_eq!(first_look(&file, Some(&helpful)), Known::Ask(helpful.clone()), "what it said is kept as it said it, and does not read");
    check("prints its help for --version", help, the_sessions_line());

    // A program that is not found, and one that held its answer past its time.
    let not_found = first_look(&file, None);
    assert_eq!(not_found, Known::Is(None));
    check("not found", not_found.read(), the_sessions_line());
    let held = crate::testkit::stage::executable(&dir.join("held"), "#!/bin/sh\nexec sleep 30\n");
    let late = learn(&file, &held, Duration::from_millis(100));
    assert_eq!(late, None, "a program that does not answer in time says nothing");
    check("no answer in time", late, the_sessions_line());

    // A screen on another computer is never begun with what was read here, whatever it was.
    assert_eq!(line_for(Some(Line::One), None), the_sessions_line(), "its program is out of reach, and is not the one that was read");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_line_for_a_program_that_is_not_the_1_line_names_only_flags_that_the_2_line_help_lists() {
    let help = listed(TWO_HELP);
    assert!(help.contains(&"--session") && help.contains(&"--prompt"), "{help:?}");
    // What the rule keeps off the line is what the help does not list, and nothing else of the 1 line's line.
    let one = line_for(Some(Line::One), HERE);
    assert_eq!(one, both_flags());
    let unlisted: Vec<&str> = flags_of(&one).into_iter().filter(|flag| !help.contains(flag)).collect();
    assert_eq!(unlisted, ["--model", "--agent"]);
    for read in [None, Some(Line::Two)] {
        let line = line_for(read, HERE);
        assert_eq!(line, the_sessions_line(), "{read:?}");
        let unlisted: Vec<&str> = flags_of(&line).into_iter().filter(|flag| !help.contains(flag)).collect();
        assert!(unlisted.is_empty(), "{read:?}: the line names {unlisted:?}, which the 2 line's help does not list");
    }
    // The program alone, for a screen that goes on with no session.
    let new = Product::OpenCode.terminal_with_in(None, &picks(), HERE).expect("a screen");
    assert_eq!(new, "opencode");
}
