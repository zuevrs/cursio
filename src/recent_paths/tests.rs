//! The list of recently used paths: what it is made of, in which order, how far it goes, what is dropped, and what is typed for a path.

use super::*;
use crate::testkit::{spelled_as_unix, whole};
use std::cell::RefCell;

// The folders and paths of these tests are written from the root as a Unix writes them, and are made whole for the system that runs them where they are
// given to the list (`whole`); the paths that come out are said as a Unix says them (`spelled_as_unix`), so what is expected is read as it was written.

fn run(at: u64, folder: &str, line: &str) -> Run {
    Run { at, folder: whole(folder), line: line.to_string(), exit: Some(0) }
}

/// The paths that are "there": a path is there when it is one of these.
fn there(paths: &[&str]) -> impl Fn(&Path) -> bool {
    let paths: HashSet<PathBuf> = paths.iter().map(|path| PathBuf::from(whole(path))).collect();
    move |path| paths.contains(path)
}

fn shown(list: &[PathBuf]) -> Vec<String> {
    list.iter().map(|path| spelled_as_unix(&path.display().to_string())).collect()
}

const HOME: &str = "/Users/me";

/// The home folder, whole for the system that runs the test.
fn home() -> PathBuf {
    PathBuf::from(whole(HOME))
}

fn list(panes: &[&str], runs: &[Run], exists: &dyn Fn(&Path) -> bool) -> Vec<String> {
    let panes: Vec<PathBuf> = panes.iter().map(|pane| PathBuf::from(whole(pane))).collect();
    shown(&recent(&Sources { panes: &panes, runs, home: Some(&home()) }, exists))
}

#[test]
fn the_newest_come_first_the_panes_before_the_runs_and_a_path_of_the_line_before_the_folder_it_was_run_in() {
    let runs = [
        run(1, "/Users/me/old", "ls"),
        run(2, "/Users/me/work/app", "vim src/main.rs"),
        run(3, "/Users/me/work", "cd app"),
        run(4, "/Users/me/work/app", "cargo test --manifest-path ../lib/Cargo.toml"),
    ];
    let exists = there(&[
        "/Users/me/old",
        "/Users/me/work",
        "/Users/me/work/app",
        "/Users/me/work/app/src/main.rs",
        "/Users/me/work/lib/Cargo.toml",
        "/Users/me/tmp",
    ]);
    // `cd app` names no path by itself (`app` is a name, which the shell would look for in the folder: it is not a word that is surely a path).
    assert_eq!(
        list(&["/Users/me/tmp", "/Users/me/work"], &runs, &exists),
        ["/Users/me/tmp", "/Users/me/work", "/Users/me/work/lib/Cargo.toml", "/Users/me/work/app", "/Users/me/work/app/src/main.rs", "/Users/me/old"],
        "the panes' folders, then the last run's path and folder, then the one before it"
    );
}

#[test]
fn a_path_that_is_not_there_is_dropped_and_each_one_is_listed_and_asked_about_once() {
    let runs = [
        run(1, "/Users/me/p", "cat gone.txt kept.txt"),
        run(2, "/Users/me/p", "cat kept.txt gone.txt"),
        run(3, "/Users/me/p", "cat kept.txt"),
    ];
    let asked = RefCell::new(Vec::new());
    let (folder, kept) = (PathBuf::from(whole("/Users/me/p")), PathBuf::from(whole("/Users/me/p/kept.txt")));
    let exists = |path: &Path| {
        asked.borrow_mut().push(path.display().to_string());
        path == folder || path == kept
    };
    let panes = [folder.clone()];
    let got = shown(&recent(&Sources { panes: &panes, runs: &runs, home: Some(&home()) }, &exists));
    assert_eq!(got, ["/Users/me/p", "/Users/me/p/kept.txt"], "a path that is gone is not offered, and a folder is not listed twice");
    let asked = asked.into_inner();
    let mut once = asked.clone();
    once.sort();
    once.dedup();
    assert_eq!(asked.len(), once.len(), "the disk is asked once for a path, however many runs name it: {asked:?}");
}

#[test]
fn the_list_has_at_most_thirty_and_looks_through_a_bounded_number_of_runs() {
    let runs: Vec<Run> = (0..1000).map(|number| run(number, &format!("/f/{number}"), "true")).collect();
    let everything = |_: &Path| true;
    let got = list(&[], &runs, &everything);
    assert_eq!(got.len(), MOST);
    assert_eq!(got[0], "/f/999", "the last run first");
    assert_eq!(got[29], "/f/970");
    // A run that is older than the last `RUNS_LOOKED_AT` is never looked at, whatever the disk would say.
    let asked = RefCell::new(0usize);
    let counting = |_: &Path| {
        *asked.borrow_mut() += 1;
        false
    };
    let got = list(&[], &runs, &counting);
    assert!(got.is_empty());
    assert!(*asked.borrow() <= 400, "{} lookups for a thousand runs", asked.borrow());
    // Neither does a long line: only its first words are looked at.
    let line = (0..100).map(|number| format!("dir{number}/")).collect::<Vec<_>>().join(" ");
    let long = [run(1, "/p", &line)];
    let got = list(&[], &long, &everything);
    assert_eq!(got.len(), WORDS_LOOKED_AT + 1, "the words that are looked at, and the folder");
}

#[test]
fn the_disk_is_asked_about_at_most_so_many_paths_whatever_the_history_names() {
    // Each of 400 runs names 24 paths that are not there: 10,000 candidates with the folders, and the disk is asked about `DISK_ASKS` of them.
    let line = (0..24).map(|word| format!("d{word}/x.txt")).collect::<Vec<_>>().join(" ");
    let runs: Vec<Run> = (0..400).map(|number| run(number, &format!("/f/{number}"), &line)).collect();
    let asked = RefCell::new(0usize);
    let counting = |_: &Path| {
        *asked.borrow_mut() += 1;
        false
    };
    assert!(list(&[], &runs, &counting).is_empty());
    assert_eq!(*asked.borrow(), DISK_ASKS, "the window does not wait for ten thousand answers of the disk");
}

#[test]
fn a_word_is_a_path_when_it_says_so_and_options_and_patterns_are_not() {
    let folder = PathBuf::from(whole("/Users/me/work"));
    let folder = folder.as_path();
    let home = home();
    let home = Some(home.as_path());
    let path = |word: &str| path_of(word, false, folder, home).map(|path| spelled_as_unix(&path.display().to_string()));
    assert_eq!(path("src/main.rs").as_deref(), Some("/Users/me/work/src/main.rs"));
    assert_eq!(path("./a.sh").as_deref(), Some("/Users/me/work/a.sh"));
    assert_eq!(path("../lib").as_deref(), Some("/Users/me/lib"));
    assert_eq!(path("../../..").as_deref(), Some("/"), "climbing past the root stays at the root");
    assert_eq!(path("..").as_deref(), Some("/Users/me"));
    assert_eq!(path(".").as_deref(), Some("/Users/me/work"));
    assert_eq!(path("~/notes/today.md").as_deref(), Some("/Users/me/notes/today.md"));
    assert_eq!(path("~").as_deref(), Some("/Users/me"));
    assert_eq!(path("/etc/hosts").as_deref(), Some("/etc/hosts"));
    assert_eq!(path("Cargo.toml").as_deref(), Some("/Users/me/work/Cargo.toml"), "a name with an ending is a file");
    assert_eq!(path("--manifest-path=../lib/Cargo.toml").as_deref(), Some("/Users/me/lib/Cargo.toml"));
    assert_eq!(path("-C").as_deref(), None, "an option alone names no path");
    assert_eq!(path("--release").as_deref(), None);
    assert_eq!(path("-").as_deref(), None);
    assert_eq!(path("build").as_deref(), None, "a bare name may be a word of the program's, not a path");
    assert_eq!(path("cargo").as_deref(), None);
    assert_eq!(path("~root/x").as_deref(), None, "another person's home folder is not looked up");
    for hostile in ["$HOME/x", "src/*.rs", "a/b?", "a/[ab]", "`pwd`/x", "x/{a,b}", "a|b/c", "a;b/c", "a\u{1b}[2J/b", "a/\n"] {
        assert_eq!(path(hostile), None, "{hostile:?} names no one path");
    }
    // No home folder: `~` names nothing; a folder that is not whole: a path that is not whole names nothing.
    assert_eq!(path_of("~/x", false, folder, None), None);
    assert_eq!(path_of("src/a.rs", false, Path::new("relative"), home), None);
}

#[test]
fn a_command_line_is_read_in_words_as_a_shell_reads_them() {
    // The reading of a Unix shell, on every system (`words_as`); the one of a Windows shell, where a backslash is no quote, is in `windows_tests`.
    let words = |line: &str| words_as(line, true);
    assert_eq!(words("cd 'My Project/\u{43f}\u{440}\u{43e}\u{435}\u{43a}\u{442}'"), ["cd", "My Project/\u{43f}\u{440}\u{43e}\u{435}\u{43a}\u{442}"]);
    assert_eq!(words(r#"vim "a b/c d.txt" e\ f.txt"#), ["vim", "a b/c d.txt", "e f.txt"]);
    assert_eq!(words("  ls   -la  "), ["ls", "-la"]);
    assert_eq!(words(r#"echo "say \"hi\"" ''"#), ["echo", r#"say "hi""#, ""]);
    assert!(words("   ").is_empty());
}

#[test]
fn a_path_with_a_blank_or_a_cyrillic_name_is_found_whole_through_its_quotes() {
    let runs = [run(1, "/Users/me/\u{41c}\u{43e}\u{438} \u{434}\u{43e}\u{43a}\u{443}\u{43c}\u{435}\u{43d}\u{442}\u{44b}", "open 'order 7.pdf'")];
    let exists = there(&["/Users/me/\u{41c}\u{43e}\u{438} \u{434}\u{43e}\u{43a}\u{443}\u{43c}\u{435}\u{43d}\u{442}\u{44b}", "/Users/me/\u{41c}\u{43e}\u{438} \u{434}\u{43e}\u{43a}\u{443}\u{43c}\u{435}\u{43d}\u{442}\u{44b}/order 7.pdf"]);
    assert_eq!(
        list(&[], &runs, &exists),
        ["/Users/me/\u{41c}\u{43e}\u{438} \u{434}\u{43e}\u{43a}\u{443}\u{43c}\u{435}\u{43d}\u{442}\u{44b}/order 7.pdf", "/Users/me/\u{41c}\u{43e}\u{438} \u{434}\u{43e}\u{43a}\u{443}\u{43c}\u{435}\u{43d}\u{442}\u{44b}"]
    );
}

#[test]
fn a_path_is_normalised_by_its_words_and_never_by_the_disk() {
    assert_eq!(lexical(Path::new("/a/./b/../c")), Path::new("/a/c"));
    assert_eq!(lexical(Path::new("/a/b/../../..")), Path::new("/"));
    assert_eq!(lexical(Path::new("/tmp/link/..")), Path::new("/tmp"), "a link is not followed: the path is the one that was typed");
}

#[test]
fn a_name_with_a_control_character_is_not_listed_it_could_not_be_typed() {
    let runs = [run(1, "/p", "cat 'a\nb.txt' ok.txt")];
    let everything = |_: &Path| true;
    assert_eq!(list(&[], &runs, &everything), ["/p/ok.txt", "/p"]);
    assert_eq!(list(&["/p/line\nbreak"], &[], &everything), Vec::<String>::new());
}

#[test]
fn what_is_typed_for_a_path_is_its_whole_path_quoted_for_the_shell_and_whole_for_a_name_that_needs_it() {
    // A Unix types into the POSIX shell always, and these are its words. A Windows pane takes the spelling of its own shell (`os_shell::typed_form`: PowerShell, cmd
    // or a POSIX shell that the person set), so a word is said there by the form that the pane has, and what is pinned is that the whole path is the word.
    let said = |text: &str, posix: &str| if cfg!(unix) { posix.to_string() } else { crate::os_shell::typed_form().quote(text).expect("a word with no control character") };
    let (app, spaced, apostrophe) = (whole("/Users/me/work/app"), whole("/Users/me/My Project"), whole("/Users/me/it's"));
    let cyrillic = whole("/Users/me/\u{41c}\u{43e}\u{438} \u{434}\u{43e}\u{43a}\u{443}\u{43c}\u{435}\u{43d}\u{442}\u{44b}/\u{43f}\u{440}\u{43e}\u{435}\u{43a}\u{442}");
    assert_eq!(typed(Path::new(&app), false), said(&app, "/Users/me/work/app"));
    assert_eq!(typed(Path::new(&spaced), false), said(&spaced, "'/Users/me/My Project'"), "a blank is held in one word by quotes");
    assert_eq!(
        typed(Path::new(&cyrillic), false),
        said(&cyrillic, "'/Users/me/\u{41c}\u{43e}\u{438} \u{434}\u{43e}\u{43a}\u{443}\u{43c}\u{435}\u{43d}\u{442}\u{44b}/\u{43f}\u{440}\u{43e}\u{435}\u{43a}\u{442}'"),
        "a Cyrillic path stays one word"
    );
    assert_eq!(typed(Path::new(&apostrophe), false), said(&apostrophe, "'/Users/me/it'\\''s'"), "a quote in a name is the shell's own way of saying one");
    assert_eq!(typed(Path::new(&app), true), format!("@{app}"), "where an agent has the keyboard it is a mention");
    assert_eq!(typed(Path::new(&spaced), true), format!("@\"{spaced}\""));
}

#[test]
fn a_row_shows_the_folder_that_holds_the_path_with_the_home_folder_as_a_tilde() {
    let home = Some(Path::new(HOME));
    assert_eq!(shown_folder(Path::new("/Users/me/work/app"), home), "~/work");
    assert_eq!(shown_folder(Path::new("/Users/me/work"), home), "~");
    assert_eq!(shown_folder(Path::new("/Users/me"), home), "/Users", "the home folder itself is held by its parent");
    assert_eq!(shown_folder(Path::new("/etc/hosts"), home), "/etc");
    assert_eq!(shown_folder(Path::new("/"), home), "/");
    assert_eq!(shown_folder(Path::new("/Users/me/work/app"), None), "/Users/me/work");
    assert_eq!(shown_folder(Path::new("/Users/me/\u{41c}\u{43e}\u{438} \u{434}\u{43e}\u{43a}\u{443}\u{43c}\u{435}\u{43d}\u{442}\u{44b}/\u{43f}\u{43b}\u{430}\u{43d}.md"), home), "~/\u{41c}\u{43e}\u{438} \u{434}\u{43e}\u{43a}\u{443}\u{43c}\u{435}\u{43d}\u{442}\u{44b}");
    assert_eq!(shown_folder(Path::new("/Users/mex/a"), home), "/Users/mex", "a folder whose name only begins like the home folder is not below it");
}
