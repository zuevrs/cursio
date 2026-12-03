//! The lines that the config keeps (`kept_in`) are read again only when the config file is not as it stood when they were read (b4925): a Thread asks at each session and each turn.

use super::*;
use crate::hint::Line;
use std::sync::Mutex;

fn config(path: &std::path::Path, text: &str) {
    std::fs::write(path, text).unwrap();
}

#[test]
fn the_lines_are_read_again_when_the_file_changed_and_not_while_it_stands_as_it_did() {
    let dir = crate::testkit::scratch::fresh("briefing-kept");
    let path = dir.join("config.toml");
    let last = Mutex::new(None);
    config(&path, "tell_where = false\n");
    assert!(!kept_in(&path, &last).has(Line::Where), "the switch is off in the file");
    let stood = std::fs::metadata(&path).unwrap().modified().unwrap();

    // Another text of the same size, whose time is put back to what it was: the file stands as it stood, so it is not read, and the lines are the ones that were read.
    config(&path, "tell_where = true \n");
    std::fs::File::options().write(true).open(&path).unwrap().set_modified(stood).unwrap();
    assert!(!kept_in(&path, &last).has(Line::Where), "a file that stands as it stood is not read again");

    // A file of another size is another file, and so is one of another time.
    config(&path, "tell_where = true\n");
    assert!(kept_in(&path, &last).has(Line::Where), "the switch was turned on: the size changed");
    config(&path, "tell_where = false\n");
    std::fs::File::options().write(true).open(&path).unwrap().set_modified(stood + std::time::Duration::from_secs(5)).unwrap();
    assert!(!kept_in(&path, &last).has(Line::Where), "and the time changed with it");
}

#[test]
fn a_config_that_is_not_there_keeps_the_lines_of_a_start_and_one_that_comes_is_read() {
    let dir = crate::testkit::scratch::fresh("briefing-kept-missing");
    let path = dir.join("config.toml");
    let last = Mutex::new(None);
    assert_eq!(kept_in(&path, &last), Kept::TODAY, "no file: the note that every session has always been given");
    assert_eq!(kept_in(&path, &last), Kept::TODAY, "and so on the next ask");
    config(&path, "tell_act = false\n");
    assert!(!kept_in(&path, &last).has(Line::Act), "a file that came is read");
    std::fs::remove_file(&path).unwrap();
    assert_eq!(kept_in(&path, &last), Kept::TODAY, "and one that went is read as none");
}

#[test]
fn the_lines_of_another_file_are_not_the_lines_of_this_one() {
    let dir = crate::testkit::scratch::fresh("briefing-kept-two");
    let (one, two) = (dir.join("one.toml"), dir.join("two.toml"));
    config(&one, "tell_where = false\n");
    config(&two, "tell_where = true\n");
    let last = Mutex::new(None);
    assert!(!kept_in(&one, &last).has(Line::Where));
    assert!(kept_in(&two, &last).has(Line::Where), "the memory is of one file and says nothing of another");
}
