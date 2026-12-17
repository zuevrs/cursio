//! Where a program is, as the window reads it (`kept_programs`): the folders of the PATH are asked together and a folder that does not answer says nothing, which is no word that the program is missing;
//! a PATH that changed is another set of answers; and a reader is never held by a folder that holds its question for seconds. The folders are named, not made, where the test is of the asking, and made
//! where it is of what a folder has.

use super::Seen;
use super::kept_programs::stand_in::{DeadFolder, HELD_FOR};
use super::kept_programs::{Wanted, asked_in, group_of, kept_find, kept_way};
#[cfg(unix)]
use super::kept_programs::look_in;
use crate::catalogue::{self, State};
use crate::testkit::{slack_below, slack_for};
use std::collections::HashSet;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Where the stand-in folders are: a place that is absolute on this system, since a folder of the PATH that is not absolute is not looked in (`asked_in`), and a place with no drive is not absolute on a PC.
fn under() -> PathBuf {
    PathBuf::from(if cfg!(windows) { r"C:\folders-of-a-path" } else { "/folders-of-a-path" })
}

/// Folders of a stand-in PATH by their names, under a root that is the test's own: the questions that are out for a folder are kept for the whole run, and tests that run side by side must not be held
/// by each other's folders.
fn folders(root: &str, names: &[&str]) -> Vec<PathBuf> {
    names.iter().map(|name| under().join(root).join(name)).collect()
}

fn name(word: &str) -> (Wanted, Option<Seen>) {
    (Wanted::Name(word.to_string()), None)
}

fn way(path: &str) -> (Wanted, Option<Seen>) {
    (Wanted::Way { way: path.to_string(), endings: false }, None)
}

/// What a folder says: the folders that are named `has-NAME` have the program `NAME` and all the others none, and a folder named `stuck` holds the question for seconds.
fn says(dir: &Path, words: &[Wanted]) -> Vec<Option<PathBuf>> {
    if dir.ends_with("stuck") {
        std::thread::sleep(HELD_FOR);
    }
    let folder = dir.file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or_default();
    words
        .iter()
        .map(|word| match word {
            Wanted::Name(program) => folder.strip_prefix("has-").filter(|has| has == program).map(|_| dir.join(program)),
            Wanted::Way { way, .. } => (Path::new(way).parent() == Some(dir) && way.ends_with("runs")).then(|| PathBuf::from(way)),
        })
        .collect()
}

#[test]
fn a_name_that_every_answering_folder_lacks_is_missing_and_one_that_a_folder_has_is_found_in_it() {
    let dirs = folders("answers", &["bin", "has-claude", "tools"]);
    let wanted = [name("claude"), name("codex")];
    let said = asked_in(&dirs, slack_for(Duration::from_secs(10)), &wanted, |dir, _in_path, words| says(dir, words));
    assert_eq!(said, vec![Some(Seen::At(dirs[1].join("claude"))), Some(Seen::Missing)]);
}

#[test]
fn a_name_is_not_missing_while_a_folder_that_could_have_it_is_silent_and_one_that_is_found_is_found_all_the_same() {
    let dirs = folders("one-silent", &["bin", "stuck", "has-pi"]);
    let wanted = [name("claude"), name("pi")];
    let began = Instant::now();
    let said = asked_in(&dirs, slack_for(Duration::from_millis(250)), &wanted, |dir, _in_path, words| says(dir, words));
    let took = began.elapsed();
    assert!(took < slack_below(Duration::from_secs(1), HELD_FOR), "the question waited for the folder that does not answer: {took:?}");
    assert_eq!(said, vec![None, Some(Seen::At(dirs[2].join("pi")))], "claude may be in the folder that did not answer: no word of it; pi was found in a folder that did");
}

#[test]
fn a_way_is_asked_of_its_own_folder_alone_and_a_folder_that_is_silent_says_nothing_of_it() {
    let dirs = folders("ways", &["bin"]);
    let places = folders("ways-of", &["well", "stuck"]);
    let runs = places[0].join("runs").to_string_lossy().to_string();
    let does_not = places[0].join("agent").to_string_lossy().to_string();
    let in_stuck = places[1].join("runs").to_string_lossy().to_string();
    let wanted = [way(&runs), way(&does_not), way(&in_stuck)];
    let said = asked_in(&dirs, slack_for(Duration::from_millis(250)), &wanted, |dir, _in_path, words| says(dir, words));
    assert_eq!(said, vec![Some(Seen::At(PathBuf::from(&runs))), Some(Seen::Missing), None]);
}

#[test]
fn a_folder_is_asked_about_every_name_at_once_and_only_the_folders_of_the_path_are_looked_in_for_a_name() {
    let dirs = folders("one-question", &["bin", "tools"]);
    let apart = folders("one-question-apart", &["apart"]);
    let wanted = [name("claude"), name("codex"), name("pi"), way(&apart[0].join("elsewhere").to_string_lossy())];
    let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::<(PathBuf, bool, usize)>::new()));
    let noted = asked.clone();
    asked_in(&dirs, slack_for(Duration::from_secs(10)), &wanted, move |dir, in_path, words| {
        noted.lock().unwrap().push((dir.to_path_buf(), in_path, words.len()));
        vec![None; words.len()]
    });
    let mut asked = asked.lock().unwrap().clone();
    asked.sort();
    assert_eq!(asked.len(), 3, "the two folders of the path and the folder that the way is in, each asked once: {asked:?}");
    assert!(asked.iter().all(|(_, _, words)| *words == 4), "each folder is asked about all four at once");
    assert_eq!(asked.iter().filter(|(_, in_path, _)| *in_path).count(), 2, "only the folders of the path are looked in for a name");
}

#[cfg(unix)]
#[test]
fn what_a_folder_has_is_found_by_its_name_or_by_its_way_and_a_file_that_cannot_be_run_is_none() {
    let folder = crate::testkit::scratch::fresh("kept-look");
    crate::testkit::stage::executable(&folder.join("kept-look-agent"), "#!/bin/sh\nexit 0\n");
    crate::testkit::stage::with_mode(&folder.join("kept-look-text"), "plain text", 0o644);
    let there = folder.join("kept-look-agent");
    let wanted = [
        Wanted::Name("kept-look-agent".into()),
        Wanted::Name("kept-look-text".into()),
        Wanted::Way { way: there.to_string_lossy().to_string(), endings: false },
        Wanted::Way { way: folder.join("kept-look-text").to_string_lossy().to_string(), endings: false },
    ];
    assert_eq!(look_in(&folder, true, &wanted), vec![Some(there.clone()), None, Some(there.clone()), None]);
    assert_eq!(look_in(&folder, false, &wanted), vec![None, None, Some(there), None], "a folder that is not of the path has no name to give, and still tells of the ways that are in it");
}

#[test]
fn the_answers_are_of_a_path_and_a_path_that_changed_is_another_set() {
    let one = group_of(Some(OsStr::new("/usr/bin:/opt/bin")), false);
    assert_eq!(one, group_of(Some(OsStr::new("/usr/bin:/opt/bin")), false), "the same path is the same answers");
    assert_ne!(one, group_of(Some(OsStr::new("/usr/bin:/opt/other")), false), "a folder that came or went is other folders");
    assert_ne!(one, group_of(Some(OsStr::new("/usr/bin:/opt/bin")), true), "a run that looks in no other place asks other folders");
    assert_ne!(one, group_of(None, false), "no path is another path");
}

#[test]
fn a_reader_of_programs_is_not_held_by_a_folder_that_holds_its_question_and_the_word_comes_in_after() {
    let _dead = DeadFolder::in_path();
    let began = Instant::now();
    let said: Vec<Seen> = (0..20).map(|_| kept_find("kept-dead-folder-agent")).collect();
    let way_said = kept_way("/folders-of-a-path/dead-way/agent", true);
    let took = began.elapsed();
    assert!(took < slack_below(Duration::from_secs(1), HELD_FOR), "twenty reads waited {took:?} for a folder that holds its question for {HELD_FOR:?}");
    assert!(said.iter().all(|seen| *seen == Seen::NotKnownYet), "before the first answer nothing is known, and it is not said that the program is missing: {said:?}");
    assert_eq!(way_said, Seen::NotKnownYet);
    let until = Instant::now() + slack_for(Duration::from_secs(30));
    while kept_find("kept-dead-folder-agent") == Seen::NotKnownYet {
        assert!(Instant::now() < until, "the answer never came in");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(kept_find("kept-dead-folder-agent"), Seen::Missing, "the folders answered, and none has it");
}

#[test]
fn a_card_that_asks_if_a_program_is_there_reads_what_is_kept_and_walks_no_folder_on_its_own_thread() {
    use crate::testkit::programs_first::asked_by_this_thread;
    let _dead = DeadFolder::in_path();
    let before = asked_by_this_thread();
    let began = Instant::now();
    let there: Vec<bool> = (0..20).map(|_| super::kept_there("kept-there-dead-folder-agent")).collect();
    let took = began.elapsed();
    assert!(took < slack_below(Duration::from_secs(1), HELD_FOR), "twenty reads waited {took:?} for a folder that holds its question for {HELD_FOR:?}");
    assert_eq!(asked_by_this_thread(), before, "the folders of the PATH were walked on the thread that reads");
    assert!(there.iter().all(|there| !there), "a program that is not known yet is not there: {there:?}");
}

#[test]
fn a_name_with_a_place_in_it_is_nobodys_to_look_for_and_is_missing_without_a_question() {
    let _dead = DeadFolder::in_path();
    assert_eq!(kept_find("/usr/bin/anything"), Seen::Missing);
    assert_eq!(kept_find(""), Seen::Missing);
    assert!(!kept_find("a").is_missing() && !Seen::NotKnownYet.is_missing(), "not known yet is not missing");
}

#[test]
fn an_agents_standing_is_read_with_no_wait_and_what_nobody_has_looked_for_stands_by_the_shell_alone() {
    let _dead = DeadFolder::in_path();
    let merged = catalogue::merged(&crate::config::Config::default());
    let entry = merged.entries.iter().find(|entry| !entry.own).expect("an agent that Cursio knows");
    let began = Instant::now();
    let cold = catalogue::standing_kept(entry, &HashSet::new());
    let told = catalogue::standing_kept(entry, &HashSet::from([entry.needs.clone()]));
    let took = began.elapsed();
    assert!(took < slack_below(Duration::from_secs(1), HELD_FOR), "two reads waited {took:?} for a folder that holds its question for {HELD_FOR:?}");
    assert_eq!(cold, State::NotFound, "nobody has looked, and the person's shell found nothing");
    assert_eq!(told, State::Found, "what the person's shell found is there whatever the folders say");
}

/// The folders that a pane of a PC has behind its PATH (`kept_agent_folders`): where the programs of the cards were last heard to be, each folder once and in the order of the cards, and none for a program that
/// is not known to be anywhere. A test keeps no table, so each ask is a look at the folders that the test gives (`programs_first`), which is how `kept_find` answers there.
#[cfg(windows)]
#[test]
fn the_folders_of_the_programs_of_the_cards_are_told_each_once_in_the_order_of_the_cards_and_none_where_nothing_is_known() {
    use super::kept_programs::kept_agent_folders;
    use crate::testkit::programs_first;
    let _alone = programs_first::alone();
    assert!(kept_agent_folders().is_empty(), "no program of a card is in the folders of the test");
    let mut names: Vec<&str> = Vec::new();
    for id in crate::vendors::all() {
        if !names.contains(&id.spec().tui_binary) {
            names.push(id.spec().tui_binary);
        }
    }
    // The first and the third card have their programs in one folder, the second in another that is made later, so that it is looked in first.
    let together = programs_first::with(&[names[0], names[2]]);
    let apart = programs_first::with(&[names[1]]);
    assert_eq!(kept_agent_folders(), [together.folder().to_path_buf(), apart.folder().to_path_buf()]);
    drop(together);
    assert_eq!(kept_agent_folders(), [apart.folder().to_path_buf()], "a folder that holds no program of a card is not told");
    // From memory, as every reader in the window: where the folders hold a question nothing is waited for, and what is not known yet adds no folder.
    drop(apart);
    let _dead = DeadFolder::in_path();
    let began = Instant::now();
    assert!(kept_agent_folders().is_empty());
    let took = began.elapsed();
    assert!(took < slack_below(Duration::from_secs(1), HELD_FOR), "the folders were waited for: {took:?}");
}
