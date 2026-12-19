//! The files of a question's card when a folder does not answer: what the disk is asked, what is said of a path whose folder is silent and of one that is gone, and what the other files of the same drop come to.
//!
//! The disk is a stand-in: a question that is out for the place of a folder (`stuck_disk::hold_out`) is a folder that never answers, and `stat` is a closure that the test hands in, so no folder, drive or share is
//! read and no path here is a real one.

use super::*;
use crate::stuck_disk::{hold_out, place_of, until_back};
use crate::testkit::slack_for;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// A folder of a test's own (a path that is no real folder: nothing is read there), so that a question that one test leaves out is no other test's.
fn folder(name: &str) -> PathBuf {
    PathBuf::from(format!("/attach-look/{name}-{}", std::process::id()))
}

fn there(size: u64) -> Look {
    Look::There { size, is_file: true }
}

fn text(path: &Path) -> String {
    path.to_str().expect("a path of a test is text").to_string()
}

#[test]
fn a_timeout_is_a_folder_that_did_not_answer_and_any_other_failure_is_a_path_that_cannot_be_read() {
    assert_eq!(Look::of(Ok((7, true))), there(7));
    assert_eq!(Look::of(Ok((0, false))), Look::There { size: 0, is_file: false }, "a folder answers as what it is");
    assert_eq!(Look::of(Err(ErrorKind::TimedOut.into())), Look::Silent);
    for kind in [ErrorKind::NotFound, ErrorKind::PermissionDenied, ErrorKind::InvalidInput, ErrorKind::Other] {
        assert_eq!(Look::of(Err(kind.into())), Look::Gone, "{kind:?} is an answer and no silence");
    }
}

#[test]
fn a_folder_that_does_not_answer_is_silent_at_once_while_the_folder_beside_it_answers_and_the_file_is_there_when_it_is_asked_again() {
    let (away, here) = (folder("away"), folder("here"));
    // Two files of one name in two folders: the name is the key of nothing.
    let (stuck, fine) = (away.join("shot.png"), here.join("shot.png"));
    let release = hold_out(&place_of("attach", &away));

    let asked = Arc::new(AtomicUsize::new(0));
    let counted = asked.clone();
    let began = Instant::now();
    let silent = look(&stuck, move |_| {
        counted.fetch_add(1, Ordering::SeqCst);
        Ok((9, true))
    });
    assert_eq!(silent, Look::Silent, "a folder that has a question out is not asked another, and it is not told gone");
    assert!(began.elapsed() < slack_for(Duration::from_secs(2)), "it is turned away at once and not after the patience of a press: {:?}", began.elapsed());
    assert_eq!(asked.load(Ordering::SeqCst), 0, "nothing was asked behind the question that stands out");

    assert_eq!(look(&fine, |_| Ok((9, true))), there(9), "the file of the same name in a folder that answers is there beside it");

    release.send(()).expect("the question that stands out is still waiting");
    until_back(&place_of("attach", &away));
    assert_eq!(look(&stuck, |_| Ok((9, true))), there(9), "asked again once the folder has answered, the file is there: nothing is held against it");
}

#[test]
fn a_look_in_passing_is_turned_away_at_once_by_the_question_that_stands_out_for_its_folder_and_the_folder_is_out_for_a_press_too() {
    let away = folder("passing");
    let (first, second) = (away.join("a.png"), away.join("b.png"));
    let release = hold_out(&place_of("attach", &away));

    let asked = Arc::new(AtomicUsize::new(0));
    let counted = asked.clone();
    let began = Instant::now();
    let seen = look_in_passing(&first, move |_| {
        counted.fetch_add(1, Ordering::SeqCst);
        Ok((1, true))
    });
    assert_eq!(seen, Look::Silent, "a key or a frame that asks for a folder that does not answer is told so at once");
    assert!(began.elapsed() < slack_for(Duration::from_secs(2)), "{:?}", began.elapsed());
    assert_eq!(asked.load(Ordering::SeqCst), 0);
    assert_eq!(look(&second, |_| Ok((1, true))), Look::Silent, "the folder that is out for a frame is out for a press");

    release.send(()).expect("the question that stands out is still waiting");
    until_back(&place_of("attach", &away));
    assert_eq!(look_in_passing(&first, |_| Ok((1, true))), there(1));
}

#[test]
fn a_path_that_is_gone_is_told_from_one_whose_folder_is_silent_and_each_is_refused_in_its_own_words() {
    let (away, here) = (folder("silent-split"), folder("gone-split"));
    let _release = hold_out(&place_of("attach", &away));
    // A name with a space, brackets and letters that are not Latin, in two folders.
    let (silent, gone) = (away.join("План работ (2).pdf"), here.join("План работ (2).pdf"));
    let (silent, gone) = ((text(&silent), look(&silent, |_| Ok((1, true)))), (text(&gone), look(&gone, |_| Err(ErrorKind::NotFound.into()))));
    assert_eq!((silent.1, gone.1), (Look::Silent, Look::Gone));

    let (kept, refused) = admit_looked(&[], &[(silent.0.as_str(), silent.1), (gone.0.as_str(), gone.1)]);
    assert!(kept.is_empty(), "{kept:?}");
    assert_eq!(
        refused,
        [Refused::NotAFile { name: "План работ (2).pdf".into() }, Refused::NotAnswering { name: "План работ (2).pdf".into() }],
        "the file that is known to be gone first, then the one that did not answer"
    );
    assert_eq!(refused[0].words(), "План работ (2).pdf is not attached: it is not a file");
    assert_eq!(refused[1].words(), "План работ (2).pdf was not attached: it took too long");
}

#[test]
fn files_that_did_not_answer_take_no_place_and_the_others_of_the_drop_are_kept_in_the_order_they_were_dropped_in() {
    let paths: Vec<String> = (0..8).map(|at| format!("/p/f{at}.txt")).collect();
    // The second and the fifth of the drop are in a folder that is silent.
    let looked: Vec<(&str, Look)> = paths.iter().enumerate().map(|(at, path)| (path.as_str(), if at == 1 || at == 4 { Look::Silent } else { there(10) })).collect();
    let (kept, refused) = admit_looked(&[], &looked);
    // Six files answered and five are the most: the silent ones took no place, so the sixth of the six is the one that is over.
    assert_eq!(kept, [0, 2, 3, 5, 6].map(|at| paths[at].clone()));
    assert_eq!(
        refused,
        [Refused::TooMany { name: "f7.txt".into() }, Refused::NotAnswering { name: "f1.txt".into() }, Refused::NotAnswering { name: "f4.txt".into() }],
        "what is known comes first, and the ones that did not answer follow in their order"
    );
    assert_eq!(refusal_line(&refused).as_deref(), Some("f7.txt is not attached: 5 files are the most that go with an answer; and 2 more are not attached"));
}

#[test]
fn a_file_that_is_held_is_not_refused_for_the_silence_of_its_folder_and_one_that_is_named_twice_is_refused_once() {
    let held = vec!["/p/a.txt".to_string()];
    let offered = [("/p/a.txt", Look::Silent), ("/p/b.txt", Look::Silent), ("/p/b.txt", Look::Silent), ("/p/c.txt", there(5))];
    let (kept, refused) = admit_looked(&held, &offered);
    assert_eq!(kept, ["/p/a.txt", "/p/c.txt"], "what was held stays where it was and is not asked to answer again");
    assert_eq!(refused, [Refused::NotAnswering { name: "b.txt".into() }]);
}

#[test]
fn two_files_of_one_name_in_two_folders_are_each_judged_by_their_own_folder() {
    let (a, b) = ("/Мои документы/A/shot.png", "/Мои документы/B/shot.png");
    let (kept, refused) = admit_looked(&[], &[(a, Look::Silent), (b, there(3))]);
    assert_eq!((kept, refused), (vec![b.to_string()], vec![Refused::NotAnswering { name: "shot.png".into() }]));
    // The other way round it is the other file that is taken: a name says nothing about which of the two it was.
    let (kept, refused) = admit_looked(&[], &[(a, there(3)), (b, Look::Silent)]);
    assert_eq!((kept, refused), (vec![a.to_string()], vec![Refused::NotAnswering { name: "shot.png".into() }]));
    // Both answered: both are kept, in the order they were dropped in, each by its own path.
    let (kept, refused) = admit_looked(&[], &[(b, there(3)), (a, there(4))]);
    assert_eq!((kept, refused), (vec![b.to_string(), a.to_string()], Vec::new()));
}

#[test]
fn the_file_that_did_not_answer_is_attached_when_it_is_offered_again_and_the_file_that_went_before_it_stays_first() {
    let (away, here) = (folder("again-away"), folder("again-here"));
    let (stuck, fine) = (away.join("shot.png"), here.join("shot.png"));
    let release = hold_out(&place_of("attach", &away));

    let first: Vec<(String, Look)> = [&stuck, &fine].into_iter().map(|path| (text(path), look(path, |_| Ok((4, true))))).collect();
    let first: Vec<(&str, Look)> = first.iter().map(|(path, look)| (path.as_str(), *look)).collect();
    let (held, refused) = admit_looked(&[], &first);
    assert_eq!(held, [text(&fine)], "the file of the folder that answers is attached, and the other is left out for now");
    assert!(matches!(refused.as_slice(), [Refused::NotAnswering { name }] if name == "shot.png"), "{refused:?}");

    release.send(()).expect("the question that stands out is still waiting");
    until_back(&place_of("attach", &away));
    let again = text(&stuck);
    let (held, refused) = admit_looked(&held, &[(again.as_str(), look(&stuck, |_| Ok((4, true))))]);
    assert_eq!(held, [text(&fine), text(&stuck)], "the file that was attached stays first and the one that answers now follows it");
    assert!(refused.is_empty(), "{refused:?}");
}

#[test]
fn the_name_of_a_file_that_did_not_answer_is_the_last_part_of_its_path_cut_to_a_line_and_has_no_line_break_in_it() {
    let long = "Очень длинное имя файла с пробелами и скобками (копия 2) финал.docx";
    let path = format!("/Общие документы/{long}");
    let (_, refused) = admit_looked(&[], &[(path.as_str(), Look::Silent)]);
    let head: String = long.chars().take(NAME_CHARS).collect();
    assert_eq!(refused, [Refused::NotAnswering { name: format!("{head}\u{2026}") }]);

    let (_, refused) = admit_looked(&[], &[("/p/two\nlines.txt", Look::Silent)]);
    assert_eq!(refused, [Refused::NotAnswering { name: "two lines.txt".into() }], "a name must not break the line that says it did not answer");
    assert!(!refused[0].words().contains('\n'));
}
