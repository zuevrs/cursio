//! Each rule of `rank`, on its own, with just the lines it needs. The table of twelve (`twelve.rs`) shows them together.

use super::fixture::{DAY, NOW};
use crate::typeahead::{pick, Evidence, Run, Why};
use std::collections::HashMap;

const HERE: &str = "/work/app";
const OTHER: &str = "/work/other";

fn ran(line: &str, folder: &str, days_ago: u64, exit: Option<i32>) -> Run {
    Run { at: NOW - days_ago * DAY, folder: folder.to_string(), line: line.to_string(), exit }
}

/// What is offered after `typed` from a shell file (latest first, with how many times each line is in it) and some runs.
fn choose(typed: &str, shell: &[(&str, u32)], runs: &[Run], folder: Option<&str>) -> Option<(String, Why)> {
    let commands: Vec<String> = shell.iter().map(|(line, _)| line.to_string()).collect();
    let counts: HashMap<String, u32> = shell.iter().map(|(line, times)| (line.to_string(), *times)).collect();
    let mut runs = runs.to_vec();
    runs.sort_by_key(|run| run.at);
    pick(typed, &Evidence { shell: &commands, counts: &counts, runs: &runs, folder, now: NOW }).map(|hint| (hint.rest, hint.why))
}

fn said(rest: &str, why: Why) -> Option<(String, Why)> {
    Some((rest.to_string(), why))
}

#[test]
fn rule_1_a_line_run_in_this_folder_comes_before_one_that_is_run_more_elsewhere() {
    let shell = [("make deploy", 50), ("make test", 3)];
    let runs = [ran("make test", HERE, 2, Some(0))];
    assert_eq!(choose("make ", &shell, &runs, Some(HERE)), said("test", Why::Folder { times: 1 }));
    // In another folder, and with no folder known, the line that is run most is the one.
    assert_eq!(choose("make ", &shell, &runs, Some(OTHER)), said("deploy", Why::History));
    assert_eq!(choose("make ", &shell, &runs, None), said("deploy", Why::History));
}

#[test]
fn rule_2_how_often_and_how_recently_are_one_number_and_the_shells_file_says_the_rest() {
    // Three runs this week outweigh six runs from the spring.
    let runs = [
        ran("make old", HERE, 80, Some(0)),
        ran("make old", HERE, 81, Some(0)),
        ran("make old", HERE, 82, Some(0)),
        ran("make old", HERE, 83, Some(0)),
        ran("make old", HERE, 84, Some(0)),
        ran("make old", HERE, 85, Some(0)),
        ran("make new", HERE, 1, Some(0)),
        ran("make new", HERE, 2, Some(0)),
        ran("make new", HERE, 3, Some(0)),
    ];
    assert_eq!(choose("make ", &[], &runs, Some(HERE)), said("new", Why::Folder { times: 3 }));
    // A run of more than 90 days ago is not counted at all, so it does not make a folder known.
    let ancient = [ran("make ancient", HERE, 91, Some(0))];
    assert_eq!(choose("make ", &[("make ancient", 1)], &ancient, Some(HERE)), said("ancient", Why::History));
    // Where only the shell's file speaks: the line that is in it more often, and of two that are in it as often the later one.
    assert_eq!(choose("make ", &[("make a", 2), ("make b", 9)], &[], None), said("b", Why::History));
    assert_eq!(choose("make ", &[("make a", 4), ("make b", 4)], &[], None), said("a", Why::History));
}

#[test]
fn rule_3_a_command_that_failed_is_not_offered_and_one_that_was_stopped_or_never_heard_of_is_not_a_failure() {
    let shell = [("make test", 40), ("make build", 3)];
    // The latest outcome that is known is a failure: the other one.
    let failed = [ran("make test", HERE, 3, Some(0)), ran("make test", HERE, 1, Some(2))];
    assert_eq!(choose("make ", &shell, &failed, Some(HERE)), said("build", Why::History));
    // It failed, and was run again and worked: it is back.
    let mended = [ran("make test", HERE, 3, Some(2)), ran("make test", HERE, 1, Some(0))];
    assert_eq!(choose("make ", &shell, &mended, Some(HERE)), said("test", Why::Folder { times: 2 }));
    // A failure in another folder does not shut it out of this one, where it works.
    let elsewhere = [ran("make test", HERE, 5, Some(0)), ran("make test", OTHER, 1, Some(2))];
    assert_eq!(choose("make ", &shell, &elsewhere, Some(HERE)), said("test", Why::Folder { times: 1 }));
    // Where it was only heard of in another folder, a failure there is what is known.
    let there_only = [ran("make test", OTHER, 1, Some(2))];
    assert_eq!(choose("make ", &shell, &there_only, Some(HERE)), said("build", Why::History));
    // Stopped on purpose (hang-up, Ctrl-C, quit, terminate, suspended) is not a failure; and an end that was not heard of is not one.
    for stopped in [129, 130, 131, 143, 148] {
        let runs = [ran("make test", HERE, 1, Some(stopped))];
        assert_eq!(choose("make ", &shell, &runs, Some(HERE)), said("test", Why::Folder { times: 1 }), "status {stopped}");
    }
    let unknown = [ran("make test", HERE, 1, None)];
    assert_eq!(choose("make ", &shell, &unknown, Some(HERE)), said("test", Why::Folder { times: 1 }));
    // A line that failed is not offered when it is the only one, either.
    assert_eq!(choose("make t", &[], &failed, Some(HERE)), None);
}

#[test]
fn the_statuses_that_are_failures() {
    use crate::typeahead::rank::failed;
    assert!(!failed(0));
    for stopped in [129, 130, 131, 143, 148] {
        assert!(!failed(stopped), "{stopped}");
    }
    for status in [1, 2, 101, 126, 127, 128, 137, 255, -1] {
        assert!(failed(status), "{status}");
    }
}

#[test]
fn rule_4_a_one_off_tail_is_offered_only_where_the_same_line_was_run_in_this_folder_lately() {
    let line = "omp --resume 01a164ee-86bf-71c6-93aa-85b4376adadf";
    let shell = [(line, 1)];
    // Never run here: no.
    assert_eq!(choose("omp", &shell, &[], Some(HERE)), None);
    // Run in another folder lately: no.
    assert_eq!(choose("omp", &shell, &[ran(line, OTHER, 1, Some(0))], Some(HERE)), None);
    // Run here, but not lately (8 days ago): no.
    assert_eq!(choose("omp", &shell, &[ran(line, HERE, 8, Some(0))], Some(HERE)), None);
    // Run here in the last week: yes, and it says where from.
    let rest = " --resume 01a164ee-86bf-71c6-93aa-85b4376adadf";
    assert_eq!(choose("omp", &shell, &[ran(line, HERE, 6, Some(0))], Some(HERE)), said(rest, Why::Folder { times: 1 }));
    // Begun by hand, the id is being typed and is finished from what is known.
    assert_eq!(choose("omp --resume 01a1", &shell, &[], Some(OTHER)), said("64ee-86bf-71c6-93aa-85b4376adadf", Why::History));
    // A plain line with no id in it is not a one-off, however few times it was run.
    assert_eq!(choose("omp", &[("omp --continue", 1)], &[], Some(OTHER)), said(" --continue", Why::History));
}

#[test]
fn rule_5_after_a_few_letters_only_a_line_that_is_often_run_is_offered() {
    let shell = [("npm run dev", 4), ("node server.js", 40)];
    // One letter and two: the often one (40), not the one that is run four times.
    assert_eq!(choose("n", &shell, &[], None), said("ode server.js", Why::History));
    assert_eq!(choose("np", &[("npm run dev", 4)], &[], None), None);
    assert_eq!(choose("np", &[("npm run dev", 5)], &[], None), said("m run dev", Why::History));
    // Three letters and more are not few.
    assert_eq!(choose("npm", &[("npm run dev", 1)], &[], None), said(" run dev", Why::History));
    // The panes' own runs count as often too: five runs, though the file has none of them.
    let runs: Vec<Run> = (1..=5).map(|day| ran("zig build", HERE, day, Some(0))).collect();
    assert_eq!(choose("z", &[], &runs, Some(HERE)), said("ig build", Why::Folder { times: 5 }));
    assert_eq!(choose("z", &[], &runs[..4], Some(HERE)), None);
}

#[test]
fn rule_6_a_secret_is_never_offered_however_often_it_was_typed() {
    let shell = [("export API_TOKEN=abc123", 90), ("export PATH=$HOME/bin:$PATH", 2)];
    assert_eq!(choose("export ", &shell, &[], None), said("PATH=$HOME/bin:$PATH", Why::History));
    assert_eq!(choose("export API", &shell, &[], None), None);
    // Nor in the folder where it was run last week.
    let runs = [ran("export API_TOKEN=abc123", HERE, 1, Some(0))];
    assert_eq!(choose("export API", &shell, &runs, Some(HERE)), None);
}

#[test]
fn rule_7_the_line_itself_is_not_the_rest() {
    assert_eq!(choose("git status", &[("git status", 9)], &[], None), None);
    assert_eq!(choose("git status", &[("git status", 9), ("git status -sb", 1)], &[], None), said(" -sb", Why::History));
    assert_eq!(choose("", &[("git status", 9)], &[], None), None);
}

#[test]
fn rule_8_a_command_that_deletes_or_kills_is_offered_only_where_it_was_run() {
    let shell = [("rm -rf target", 8), ("sudo rm -rf /var/cache/old", 3), ("pkill -f server", 6), ("git clean -fd", 2)];
    for typed in ["rm", "rm ", "sudo", "pkill"] {
        assert_eq!(choose(typed, &shell, &[], Some(HERE)), None, "{typed:?} in a folder that never ran it");
    }
    let runs = [ran("rm -rf target", HERE, 12, Some(0))];
    assert_eq!(choose("rm ", &shell, &runs, Some(HERE)), said("-rf target", Why::Folder { times: 1 }));
    assert_eq!(choose("rm ", &shell, &runs, Some(OTHER)), None);
    // The command is the first word that is not sudo or a setting, and a path to it is the same command.
    assert_eq!(choose("FORCE=1 /bin/r", &[("FORCE=1 /bin/rm -r build", 9)], &[], None), None);
    // Other lines are not touched by it.
    assert_eq!(choose("git cl", &[("git clean -fd", 2)], &[], None), said("ean -fd", Why::History));
}

#[test]
fn a_line_with_a_control_character_in_it_is_never_typed_out() {
    assert_eq!(choose("echo", &[("echo a\tb", 9), ("echo ab", 1)], &[], None), said(" ab", Why::History));
}

#[test]
fn a_line_that_only_the_panes_have_seen_is_the_newest_of_those_that_are_as_often_run() {
    // Run a moment ago and not yet in the shell's file (which a shell writes when it ends, or as it is set to): of three
    // lines run once each, it is the one that was run last.
    let shell = [("just-lint", 1), ("just-fmt", 1)];
    let runs = [ran("just-run", OTHER, 0, Some(0))];
    assert_eq!(choose("just", &shell, &runs, Some(HERE)), said("-run", Why::History));
    // Where it was run it is the folder's, as any line is.
    assert_eq!(choose("just", &shell, &runs, Some(OTHER)), said("-run", Why::Folder { times: 1 }));
    // And with nothing of the panes, the line that the file has last is the one.
    assert_eq!(choose("just", &shell, &[], Some(HERE)), said("-lint", Why::History));
}

#[test]
fn folders_are_the_same_folder_with_or_without_a_slash_and_with_or_without_privates_prefix() {
    use crate::typeahead::rank::same_folder;
    assert!(same_folder("/work/app", "/work/app/"));
    assert!(same_folder("/tmp/x", "/private/tmp/x"));
    assert!(same_folder("/var/folders/ab", "/private/var/folders/ab/"));
    assert!(!same_folder("/work/app", "/work/app2"));
    assert!(!same_folder("/work/app", "/work"));
    assert!(!same_folder("/private/work", "/work"));
    // And it is what decides what is "here".
    let runs = [ran("make x", "/private/tmp/proj", 1, Some(0))];
    assert_eq!(choose("make ", &[("make y", 3)], &runs, Some("/tmp/proj/")), said("x", Why::Folder { times: 1 }));
}

/// b2467: the folder of a pane and the folder of a run that was recorded come from shells, and a shell spells a folder as it likes (the slashes of Git Bash, the letters it
/// was typed in, the `\\?\` of a real path). Windows reads those alike, so a command that was run in a folder is the folder's however the shell spelled it.
#[test]
fn on_windows_the_spellings_of_one_folder_are_one_folder_and_on_a_unix_a_letter_of_another_case_is_another_folder() {
    use crate::typeahead::rank::same_folder;
    let spellings = [r"C:\Users\Me\app", r"c:\users\me\app\", "C:/Users/Me/app", r"\\?\C:\Users\Me\app"];
    for a in spellings {
        for b in spellings {
            assert_eq!(same_folder(a, b), cfg!(windows) || a == b, "{a} and {b}");
        }
    }
    // Another folder is another on every system, and so is the same name on another drive.
    assert!(!same_folder(r"C:\Users\Me\app", r"C:\Users\Me\app2"));
    assert!(!same_folder(r"C:\Users\Me\app", r"D:\Users\Me\app"));
    assert!(!same_folder(r"C:\Users\Me\app", r"C:\Users\Me"));
    // And it is what decides what is "here".
    #[cfg(windows)]
    {
        let runs = [ran("make x", r"c:\users\me\proj", 1, Some(0))];
        assert_eq!(choose("make ", &[("make y", 3)], &runs, Some(r"C:\Users\Me\proj\")), said("x", Why::Folder { times: 1 }));
    }
}

/// b2732: on Windows two spellings of one folder are one (`C:\Work\App` and `c:/work/app`, the capitals of any alphabet, a `\\?\` in front), by the rule that the rest of the program uses
/// (`os_fs::same_place`); on a Mac they are two folders, as the system tells them.
#[test]
fn folders_are_the_same_folder_in_the_spellings_that_windows_does_not_tell_apart_and_two_folders_on_a_mac() {
    use crate::typeahead::rank::same_folder;
    for (one, other) in [
        (r"C:\Work\App", "c:/work/app"),
        (r"C:\Work\App\", r"c:\WORK\app"),
        (r"\\?\C:\Work\App", r"C:\Work\App"),
        ("C:\\\u{420}\u{430}\u{431}\u{43e}\u{442}\u{430}", "c:/\u{440}\u{430}\u{431}\u{43e}\u{442}\u{430}"),
    ] {
        assert_eq!(same_folder(one, other), cfg!(windows), "{one} and {other}");
    }
    assert!(!same_folder(r"C:\Work\App", r"C:\Work\App2") && !same_folder(r"C:\Work\App", r"D:\Work\App") && !same_folder(r"C:\Work\App", r"C:\Work"));
    // What decides what is "here" on Windows is the same: a line run in `C:\Work\App` is the folder's where the pane stands in `c:/work/app/`.
    let runs = [ran("make x", r"C:\Work\App", 1, Some(0))];
    let elsewhere = choose("make ", &[("make y", 3)], &runs, Some("D:/elsewhere"));
    let here = choose("make ", &[("make y", 3)], &runs, Some("c:/work/app/"));
    assert_eq!(here, if cfg!(windows) { said("x", Why::Folder { times: 1 }) } else { elsewhere }, "the pane stands in the folder that the line was run in, on Windows");
}
