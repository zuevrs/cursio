//! What the label of a project (`shown`) asks of the disk, counted where the program asks it (`testkit::disk_watch`, at `os_fs::canonicalize`) and where a question goes to the thread of the disk (`stuck_disk::ASKED_HERE`).
//!
//! The trace, as the code reads: a path that is below the home folder as it is spelled is said by its words and asks nothing. Any other path has its links followed (`below_home_by_links`, the one place where `shown` reaches
//! the disk): `os_fs::canonical` of the path and, where that answers, of the home folder, on a thread of the disk's own, waited for a blink. What the disk answers is kept, in a table for the whole process; a question that
//! does not come back in time is lost and is asked again at the next look. What is left to say (`os_fs::said`, `os_paths::tilde_form`) is words, as are the other labels of the program (`worktree::shown`, `history::shown`,
//! `os_paths::shown`, `said_without_the_disk` of the Files panel).
//!
//! A share or a device of Windows (`os_fs::is_far`) is no folder of this computer: to ask the disk about one is to go to the network. No test here reaches one. The computers in them are made up, the watch answers "not found"
//! for a share before the system is asked, and a disk that is gone is a question that is out for its folder and never comes back (`hold_out`). A Unix has no share, so the tests of shares are for Windows alone, and one test
//! says what a Unix does with the same words.

use super::*;
use crate::stuck_disk::{hold_out, until_back};
use crate::testkit::disk_watch::Watch;

/// The rows of a long list: more than a screen of projects, and far fewer than the 512 that the table of answers keeps (a test must not clear what the tests beside it have put in it).
const LIST: usize = 48;

/// How many questions the thread of this test has handed to the thread of the disk so far (`stuck_disk::within` counts each one, and one that is turned away at once too).
fn handed() -> usize {
    crate::stuck_disk::ASKED_HERE.with(std::cell::Cell::get)
}

/// A home folder that no disk has, spelled as this system spells a whole path (`C:\Users\probe-home-NAME-PID` on Windows).
fn made_up_home(test: &str) -> PathBuf {
    PathBuf::from(crate::testkit::whole(&format!("/Users/probe-home-{test}-{}", std::process::id())))
}

#[test]
fn a_folder_of_this_computer_outside_the_home_folder_is_asked_about_once_and_said_as_it_is_spelled_when_the_disk_does_not_have_it() {
    let home = made_up_home("local");
    let place = crate::testkit::whole(&format!("/probe-local-{}", std::process::id()));
    let path = Path::new(&place).join("app");
    let watch = Watch::on(Path::new(&place));
    let before = handed();
    assert_eq!(shown(&path, Some(&home)), crate::os_fs::said(&path), "a folder that the disk does not have is said as it is spelled");
    assert_eq!(handed() - before, 1, "one question went to the thread of the disk");
    assert_eq!(watch.take(), [path], "the disk was asked about the folder and not about the home folder, which a folder that is not there is not below");
}

#[test]
fn a_path_that_reaches_home_by_a_link_is_said_below_it_while_the_disk_answers_and_as_it_is_spelled_while_the_disk_is_gone() {
    let outer = crate::testkit::scratch::fresh("shown-probe-link");
    let home = outer.join("home");
    let work = home.join("work");
    let elsewhere = outer.join("elsewhere");
    std::fs::create_dir_all(&work).unwrap();
    std::fs::create_dir_all(&elsewhere).unwrap();
    let (told, unknown) = (elsewhere.join("told"), elsewhere.join("unknown"));
    for link in [&told, &unknown] {
        crate::os_fs::link_folder(&work, link).expect("a link to a folder needs no right: a junction where a symbolic link is refused");
    }
    let watch = Watch::on(&outer);
    assert_eq!(shown(&told, Some(&home)), "~/work", "the disk answers: the link is followed and the path is said below the home folder");
    assert_eq!(watch.take(), [told, home.clone()], "it was asked about the link and then about the home folder, and about nothing else");
    // The folder that holds the links stops answering.
    let place = crate::stuck_disk::place_of("shown", &elsewhere);
    let release = hold_out(&place);
    let before = handed();
    assert_eq!(shown(&unknown, Some(&home)), crate::os_fs::said(&unknown), "a path that the disk has not answered for is said as it is spelled");
    assert_eq!(handed() - before, 1, "the question was tried, and was turned away at once");
    assert!(watch.take().is_empty(), "and the disk itself was asked nothing");
    release.send(()).unwrap();
    until_back(&place);
    assert_eq!(shown(&unknown, Some(&home)), "~/work", "when the disk answers again it is asked again");
}

#[test]
fn a_long_list_of_folders_of_this_computer_is_asked_about_once_for_each_at_the_first_look_and_no_more_at_the_next() {
    let home = made_up_home("list-local");
    let place = crate::testkit::whole(&format!("/probe-list-local-{}", std::process::id()));
    let list: Vec<PathBuf> = (0..LIST).map(|n| Path::new(&place).join(format!("project-{n}"))).collect();
    let watch = Watch::on(Path::new(&place));
    let first: Vec<String> = list.iter().map(|path| shown(path, Some(&home))).collect();
    let at_first = watch.take();
    assert_eq!(at_first, list, "each folder of the list was asked about once, in the order of the list, and the home folder not at all (a folder that is not there is not below it)");
    let again: Vec<String> = list.iter().map(|path| shown(path, Some(&home))).collect();
    let at_again = watch.take();
    // What a person who reads the run sees (`--nocapture`): the table of answers is whole for the process and not for the test, so the second count is told and not pinned.
    eprintln!("shown: a list of {LIST} folders of this computer outside the home folder: {} asks at the first look, {} at the second", at_first.len(), at_again.len());
    assert_eq!(again, first, "the words are the same at each look");
    assert!(at_again.len() <= at_first.len(), "a look that follows asks no more than the first");
}

#[test]
fn a_name_that_only_windows_reads_as_a_share_is_an_ordinary_name_elsewhere_and_is_asked_about_like_any_other() {
    let home = made_up_home("unix-twin");
    let written = format!(r"\\probe-twin-{}\share\app", std::process::id());
    let path = Path::new(&written);
    let watch = Watch::on(path);
    assert_eq!(shown(path, Some(&home)), crate::os_fs::said(path));
    assert_eq!(watch.take().len(), usize::from(!cfg!(windows)), "Windows reads it as a share and does not ask; a Unix reads one name with backslashes in it, as it reads every name");
}

#[cfg(windows)]
mod shares {
    use super::*;

    /// The words of each of the rows, as a person is told them.
    fn words(rows: &[PathBuf]) -> Vec<String> {
        rows.iter().map(|row| row.display().to_string()).collect()
    }

    /// The places of a made-up computer in each spelling that Windows reads as a share (the share and a folder in it, the root of the share with a `\` and without, an administrative share, names of other alphabets
    /// and of the characters outside the first plane), as a device (`\\.\`, `\\?\GLOBALROOT`, a volume by its number), each with the words that a person is told for it: as it was written, but for the long spelling of
    /// a share (`\\?\UNC\host\share`), which is told in the short one.
    fn places(test: &str) -> Vec<(String, String)> {
        // A computer for each place: what the disk said of a path is kept for it, and for the paths that `Path` takes to be it (`//h/s/a` is `\\h\s\a`, a `\` at the end is none), so that a place would hide another.
        let host = |n: usize| format!("probe-{test}-{n}-{}", std::process::id());
        let as_written = |text: String| (text.clone(), text);
        vec![
            as_written(format!(r"\\{}\share\app", host(0))),
            as_written(format!("//{}/share/app", host(1))),
            as_written(format!(r"\\{}\share", host(2))),
            as_written(format!(r"\\{}\share\", host(3))),
            as_written(format!(r"\\{}\c$\Users\me\code", host(4))),
            as_written(format!(r"\\{}\share\Проекты\мой проект", host(5))),
            as_written(format!(r"\\{}\share\😀 app", host(6))),
            (format!(r"\\?\UNC\{}\share\app", host(7)), format!(r"\\{}\share\app", host(7))),
            (format!(r"\\?\UNC\{}\share", host(8)), format!(r"\\{}\share", host(8))),
            as_written(format!(r"\\.\pipe\{}", host(9))),
            as_written(format!(r"\\.\C:\{}\app", host(10))),
            as_written(format!(r"\\?\GLOBALROOT\Device\{}", host(11))),
            as_written(format!(r"\\?\Volume{{0a1b2c3d-0000-0000-0000-100000000000}}\{}", host(12))),
        ]
    }

    #[test]
    fn a_share_or_a_device_is_said_as_it_is_written_and_the_disk_is_not_asked_about_it() {
        let home = made_up_home("shares");
        let mut wrong = Vec::new();
        for (written, said) in places("shares") {
            let path = Path::new(&written);
            let watch = Watch::on(path);
            let before = handed();
            let told = shown(path, Some(&home));
            let (asked, to_the_thread) = (watch.take().len(), handed() - before);
            if told != said || asked != 0 || to_the_thread != 0 {
                wrong.push(format!("{written}: said {told:?}, the disk was asked {asked} times and {to_the_thread} questions went to the thread of the disk"));
            }
        }
        assert!(wrong.is_empty(), "{} of the places were not said as they are written, or were asked about:\n{}", wrong.len(), wrong.join("\n"));
    }

    #[test]
    fn a_path_below_a_home_folder_that_is_on_a_share_is_said_by_its_words_and_one_beside_it_on_another_share_is_not_asked_about() {
        let host = format!("probe-home-share-{}", std::process::id());
        let home = PathBuf::from(format!(r"\\{host}\users\me"));
        let watch = Watch::on(Path::new(&format!(r"\\{host}\users")));
        let before = handed();
        assert_eq!(shown(&home.join("code").join("app"), Some(&home)), "~/code/app");
        assert_eq!(shown(&home, Some(&home)), "~");
        assert!(watch.take().is_empty() && handed() == before, "the words of the path tell that it is below the home folder, and nothing is asked");
        // The same share named in other letters than the home folder is (the case of a name): by the words it is the home folder's, which the disk may be asked about, as it always was, once.
        let other = PathBuf::from(format!(r"\\{host}\USERS\me\code"));
        assert_eq!(shown(&other, Some(&home)), crate::os_fs::said(&other), "where the disk does not have it, it is said as it is spelled");
        assert_eq!(watch.take(), [other], "a place that is below the home folder by its words is the home folder's to be asked about");
        // Another share is no part of the home folder, whichever computer it is on.
        let beside = format!(r"\\{host}-beside\share\app");
        let watch = Watch::on(Path::new(&beside));
        assert_eq!(shown(Path::new(&beside), Some(&home)), beside);
        assert!(watch.take().is_empty(), "a share beside the home folder's is not asked about");
    }

    #[test]
    fn a_path_in_the_long_spelling_is_said_in_the_short_one_and_a_share_in_it_is_still_no_question_for_the_disk() {
        let name = format!("probe-long-{}", std::process::id());
        let (home, long_home) = (format!(r"C:\Users\{name}"), format!(r"\\?\C:\Users\{name}"));
        let (share_home, long_share_home) = (format!(r"\\{name}\users\me"), format!(r"\\?\UNC\{name}\users\me"));
        let (on_this, on_share) = (Watch::on(Path::new(&home)), Watch::on(Path::new(&share_home)));
        let said = |path: &str, home: &str| shown(Path::new(path), Some(Path::new(home)));
        // Both in the long spelling: by the words of the path it is below the home folder, and nothing is asked.
        assert_eq!(said(&format!(r"{long_home}\code\app"), &long_home), "~/code/app");
        assert_eq!(said(&format!(r"{long_share_home}\code\app"), &long_share_home), "~/code/app");
        assert!(on_this.take().is_empty() && on_share.take().is_empty(), "nothing is asked where the words tell");
        // A share in the long spelling under a home folder that is on this computer: no question for the disk, and it is told in the short spelling.
        assert_eq!(said(&format!(r"{long_share_home}\code\app"), &home), format!(r"\\{name}\users\me\code\app"));
        assert!(on_share.take().is_empty(), "a share in the long spelling is no more asked about than one in the short");
        // A folder of this computer in the long spelling under a home folder in the short one: the words do not tell (the long spelling is another prefix), so the disk is asked, once, and it is told in the short spelling.
        let long_path = format!(r"{long_home}\code\app");
        assert_eq!(said(&long_path, &home), format!(r"C:\Users\{name}\code\app"));
        assert_eq!(on_this.take(), [PathBuf::from(long_path)], "a folder of this computer is asked about as it always was");
    }

    #[test]
    fn a_long_list_of_shares_is_asked_about_at_no_look_whether_the_share_answers_or_is_gone() {
        let home = made_up_home("list-shares");
        let share = format!(r"\\probe-list-shares-{}\share", std::process::id());
        let rows = |kind: &str| -> Vec<PathBuf> { (0..LIST).map(|n| PathBuf::from(format!(r"{share}\{kind}-{n}"))).collect() };
        let (answering, gone) = (rows("project"), rows("gone"));
        let watch = Watch::on(Path::new(&share));

        // The share answers (here: that the folder is not there, at once). The list is looked at three times.
        let before = handed();
        for look in 1..=3 {
            let said: Vec<String> = answering.iter().map(|row| shown(row, Some(&home))).collect();
            assert_eq!(said, words(&answering), "look {look}: the words as they were written");
        }
        let while_answering = (watch.take().len(), handed() - before);

        // The share is gone: a question about its folder is out and never comes back. The list is looked at three times.
        let place = crate::stuck_disk::place_of("shown", Path::new(&share));
        let release = hold_out(&place);
        let before = handed();
        for look in 1..=3 {
            let said: Vec<String> = gone.iter().map(|row| shown(row, Some(&home))).collect();
            assert_eq!(said, words(&gone), "look {look}: the words as they were written");
        }
        // A question for a folder that one is already out for is turned away at once, so none of these reaches the disk; what is counted is how often the draw asks it.
        let while_gone = (watch.take().len(), handed() - before);
        release.send(()).unwrap();
        until_back(&place);

        assert_eq!(
            (while_answering, while_gone),
            ((0, 0), (0, 0)),
            "for a list of {LIST} rows on a share looked at three times, (asks of the disk, questions handed to the thread of the disk) while the share answers and while it is gone"
        );
    }
}
