//! The remark key and what it keeps (`remarks.rs`): when the key exists, the files of a keep and how they are numbered, how old keeps go, who may read what is
//! written, and `cursio remarks` that reads it back. Every test makes a folder of its own under the temporary folder and keeps in it, so nothing here
//! touches the home of the person who runs the tests. What the sheet looks like is not pinned anywhere: only what it does and what is written.

use crate::remarks;
// Read by the tests of a keep, which are for a Unix (they set the mode of a folder): a build for Windows has no use for it.
#[cfg(unix)]
use crate::remarks::REMARK_FILE;
use std::path::{Path, PathBuf};

/// A folder that is made for this test alone, empty.
fn fresh(name: &str) -> PathBuf {
    crate::atomic_file::fresh_private_folder(&std::env::temp_dir().join("cursio-remarks-tests"), name).unwrap()
}

fn words_of(args: &[&str], root: &Path) -> (i32, String, String) {
    let args: Vec<String> = args.iter().map(|word| word.to_string()).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = remarks::run(&args, root, &mut out, &mut err);
    (code, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
}

// ---- the key ------------------------------------------------------------------------------------------------------------------------

#[cfg(unix)]
#[test]
fn the_chord_exists_in_a_trial_window_and_in_no_other() {
    assert_eq!(remarks::chord(false), None, "a window that has no data folder of its own has no such action");
    let chord = remarks::chord(true).expect("a trial window has the chord");
    assert!(chord == remarks::MAC_CHORD || chord == remarks::PC_CHORD);
    // Only the process of this test is asked, and it is no trial: a test never sets `CURSIO_HOME`, which every other test reads.
    if std::env::var_os("CURSIO_HOME").is_none() {
        assert!(!remarks::is_trial());
    }
}

#[cfg(all(unix, feature = "gui"))]
#[test]
fn no_command_of_the_keymap_has_the_chord_of_the_remark() {
    for row in crate::keymap::table::all() {
        for bind in row.binds {
            for chord in bind.chords {
                assert!(*chord != remarks::MAC_CHORD && *chord != remarks::PC_CHORD, "{} has the chord of the remark", row.id);
            }
        }
    }
}

// ---- what a keep is -----------------------------------------------------------------------------------------------------------------

#[cfg(unix)]
mod keeping {
    use super::*;
    use crate::remarks::keeping::{KEEP_NEWEST, LOG_LINES, clean_line, keep_with, prune, remark_text};
    use crate::remarks::{Gathered, Moment, keep};
    use crate::zone::Zone;
    use std::os::unix::fs::PermissionsExt as _;

    /// 2026-12-01 22:41:07 in Moscow.
    fn moment() -> Moment {
        Moment::at(1_796_154_067, Zone::fixed("Europe/Moscow", 3 * 3600))
    }

    fn gathered() -> Gathered {
        Gathered {
            describe: Ok("window: 1320x836\n".to_string()),
            log_tail: Ok("2026-12-01 19:40:00Z  started\n".to_string()),
            scene: Ok("scene: none\n".to_string()),
            panes: Ok("1 terminal (focused)\n".to_string()),
            picture: Ok(b"\x89PNG\r\n\x1a\nnot a real picture".to_vec()),
        }
    }

    fn kept(root: &Path, words: &str) -> remarks::Kept {
        keep(root, words, gathered(), &moment(), "0123456789abcdef0123456789abcdef01234567+4f2a1b9c", "0.1.0-alpha.4").unwrap()
    }

    fn log_tail_for_tests(path: &Path) -> String {
        remarks::log_tail(path, LOG_LINES).unwrap()
    }

    /// The folder of a keep made in `root`.
    fn folder_of(root: &Path, made: &remarks::Kept) -> PathBuf {
        root.join(remarks::name_of(made.number))
    }

    fn names(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(folder).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }

    #[test]
    fn a_keep_is_a_numbered_folder_with_a_file_for_each_piece_and_the_words_last() {
        let root = fresh("layout").join("remarks");
        let first = kept(&root, "the button is under the composer");
        assert_eq!((first.number, folder_of(&root, &first).file_name().unwrap().to_str().unwrap()), (1, "001"));
        assert!(first.missing.is_empty());
        assert_eq!(names(&folder_of(&root, &first)), ["describe.txt", "panes.txt", "remark.txt", "scene.txt", "window.png", "window_log_tail.txt"]);
        assert_eq!(std::fs::read_to_string(folder_of(&root, &first).join("describe.txt")).unwrap(), "window: 1320x836\n");
        assert_eq!(std::fs::read(folder_of(&root, &first).join("window.png")).unwrap(), b"\x89PNG\r\n\x1a\nnot a real picture");
        assert_eq!(
            std::fs::read_to_string(folder_of(&root, &first).join(REMARK_FILE)).unwrap(),
            "remark: the button is under the composer\n\
             when: 2026-12-01 22:41:07 +03:00\n\
             zone: Europe/Moscow\n\
             build: 0123456789abcdef0123456789abcdef01234567+4f2a1b9c\n\
             version: 0.1.0-alpha.4\n\
             kept: describe.txt, window_log_tail.txt, scene.txt, panes.txt, window.png\n"
        );
        let second = kept(&root, "again");
        assert_eq!((second.number, folder_of(&root, &second).file_name().unwrap().to_str().unwrap()), (2, "002"));
    }

    #[test]
    fn the_clock_has_the_zone_and_its_distance_from_utc() {
        assert_eq!(moment().clock(), "2026-12-01 22:41:07 +03:00");
        assert_eq!(Moment::at(1_796_154_067, Zone::utc()).clock(), "2026-12-01 19:41:07 +00:00");
        assert_eq!(Moment::at(1_796_154_067, Zone::fixed("America/St_Johns", -(3 * 3600 + 1800))).clock(), "2026-12-01 16:11:07 -03:30");
        assert_eq!(moment().zone_name(), "Europe/Moscow");
    }

    #[test]
    fn a_piece_that_cannot_be_gathered_is_told_in_the_remark_and_the_others_are_kept() {
        let root = fresh("missing").join("remarks");
        let mut some = gathered();
        some.picture = Err("the window cannot be drawn into a picture here".to_string());
        some.log_tail = Err("window.log cannot be read: it is not there".to_string());
        let made = keep(&root, "no picture", some, &moment(), "abc", "1").unwrap();
        assert_eq!(made.missing.iter().map(|(name, _)| *name).collect::<Vec<_>>(), ["window_log_tail.txt", "window.png"]);
        assert_eq!(names(&folder_of(&root, &made)), ["describe.txt", "panes.txt", "remark.txt", "scene.txt"]);
        let text = std::fs::read_to_string(folder_of(&root, &made).join(REMARK_FILE)).unwrap();
        assert!(text.contains("kept: describe.txt, scene.txt, panes.txt\n"), "{text}");
        assert!(text.contains("window_log_tail.txt: not kept, because window.log cannot be read: it is not there\n"), "{text}");
        assert!(text.ends_with("window.png: not kept, because the window cannot be drawn into a picture here\n"), "{text}");
    }

    #[test]
    fn a_keep_without_its_log_or_its_picture_is_whole_and_one_without_the_scene_is_not() {
        let root = fresh("lost").join("remarks");
        let mut some = gathered();
        some.picture = Err("this build has none".to_string());
        some.log_tail = Err("window.log cannot be read: it is not there".to_string());
        let made = keep(&root, "x", some, &moment(), "abc", "1").unwrap();
        assert_eq!(made.missing.len(), 2);
        assert!(made.lost().is_empty(), "what the machine may not have is told in remark.txt and is no loss");
        let mut some = gathered();
        some.scene = Err("no window is open on this computer".to_string());
        some.picture = Err("this build has none".to_string());
        let made = keep(&root, "y", some, &moment(), "abc", "1").unwrap();
        assert_eq!(made.lost(), ["scene.txt"]);
    }

    #[test]
    fn a_piece_that_cannot_be_written_is_told_in_the_words_of_the_failure_and_stops_none_of_the_others() {
        let root = fresh("one-fails").join("remarks");
        let write = |file: &Path, bytes: &[u8]| {
            if file.ends_with("scene.txt") { Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied)) } else { crate::atomic_file::write(file, bytes, crate::atomic_file::PRIVATE) }
        };
        let made = keep_with(&root, "x", gathered(), &moment(), "abc", "1", &write).unwrap();
        assert_eq!(made.missing, [("scene.txt", "permission was denied".to_string())]);
        assert_eq!(names(&folder_of(&root, &made)), ["describe.txt", "panes.txt", "remark.txt", "window.png", "window_log_tail.txt"]);
        assert!(std::fs::read_to_string(folder_of(&root, &made).join(REMARK_FILE)).unwrap().ends_with("scene.txt: not kept, because permission was denied\n"));
    }

    #[test]
    fn a_full_disk_keeps_nothing_says_why_and_leaves_no_half_folder() {
        let root = fresh("full").join("remarks");
        let full = |_: &Path, _: &[u8]| Err(std::io::Error::from(std::io::ErrorKind::StorageFull));
        let said = keep_with(&root, "x", gathered(), &moment(), "abc", "1", &full).unwrap_err();
        assert_eq!(said, "the disk is full");
        assert!(remarks::numbers(&root).unwrap().is_empty(), "the folder that was begun is taken away");
        // The disk has room again: the number that failed is given again, to a keep that is whole.
        assert_eq!(kept(&root, "later").number, 1);
    }

    #[test]
    fn a_folder_that_cannot_be_made_is_the_reason_that_nothing_was_kept() {
        let dir = fresh("no-folder");
        let blocked = dir.join("a-file");
        std::fs::write(&blocked, "x").unwrap();
        let said = keep(&blocked.join("remarks"), "x", gathered(), &moment(), "abc", "1").unwrap_err();
        assert!(said.contains("not a folder") || said.contains("not there"), "{said}");
        assert!(!said.contains("os error"), "{said}");
    }

    #[test]
    fn what_is_kept_is_the_persons_alone() {
        let root = fresh("modes").join("remarks");
        let made = kept(&root, "private");
        let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o7777;
        assert_eq!(mode(&root), 0o700);
        assert_eq!(mode(&folder_of(&root, &made)), 0o700);
        for name in names(&folder_of(&root, &made)) {
            assert_eq!(mode(&folder_of(&root, &made).join(&name)), 0o600, "{name}");
        }
    }

    #[test]
    fn a_folder_of_keeps_that_others_can_enter_is_refused_and_nothing_is_written_in_it() {
        let root = fresh("open-folder");
        std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o755)).unwrap();
        let said = keep(&root, "x", gathered(), &moment(), "abc", "1").unwrap_err();
        assert_eq!(said, "the folder is not the user's alone");
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 0);
    }

    #[test]
    fn numbers_go_on_from_the_newest_and_a_name_that_is_not_a_number_is_left_alone() {
        let root = fresh("numbers").join("remarks");
        for _ in 0..3 {
            kept(&root, "x");
        }
        std::fs::remove_dir_all(root.join("002")).unwrap();
        assert_eq!(kept(&root, "x").number, 4, "a number that went is not given again while a newer one is there");
        // Things that are named like a keep and are not one: a file, a link, a name with a different spelling, a name of letters.
        std::fs::write(root.join("005"), "a file").unwrap();
        std::os::unix::fs::symlink("/tmp", root.join("006")).unwrap();
        std::fs::create_dir(root.join("0007")).unwrap();
        std::fs::create_dir(root.join("12")).unwrap();
        std::fs::create_dir(root.join("notes")).unwrap();
        let all: Vec<u64> = remarks::numbers(&root).unwrap().into_iter().map(|(number, _)| number).collect();
        assert_eq!(all, [1, 3, 4]);
        // The next keep goes past the file that has the number it would take (005) and the link that has the one after it (006); `0007` is spelled another way and is not 007.
        assert_eq!(kept(&root, "x").number, 7);
    }

    #[test]
    fn the_newest_stay_and_the_older_go_whole_with_what_is_in_them() {
        let root = fresh("prune").join("remarks");
        for _ in 0..5 {
            kept(&root, "x");
        }
        std::fs::create_dir(root.join("notes")).unwrap();
        assert_eq!(prune(&root, 3), 2);
        let all: Vec<u64> = remarks::numbers(&root).unwrap().into_iter().map(|(number, _)| number).collect();
        assert_eq!(all, [3, 4, 5]);
        assert!(root.join("notes").is_dir(), "what is not a keep is not touched");
        assert_eq!(prune(&root, 3), 0);
    }

    #[test]
    fn a_keep_that_is_past_the_two_hundred_newest_takes_the_oldest_out() {
        let root = fresh("two-hundred").join("remarks");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o700)).unwrap();
        for number in 1..=KEEP_NEWEST as u64 + 10 {
            std::fs::create_dir(root.join(remarks::name_of(number))).unwrap();
        }
        let made = kept(&root, "the 211th");
        assert_eq!(made.number, KEEP_NEWEST as u64 + 11);
        let all: Vec<u64> = remarks::numbers(&root).unwrap().into_iter().map(|(number, _)| number).collect();
        assert_eq!(all.len(), KEEP_NEWEST);
        assert_eq!((all.first(), all.last()), (Some(&12), Some(&211)));
    }

    #[test]
    fn two_windows_that_keep_at_one_moment_get_two_numbers() {
        let root = fresh("race").join("remarks");
        let threads: Vec<_> = (0..8)
            .map(|at| {
                let root = root.clone();
                std::thread::spawn(move || kept(&root, &format!("window {at}")).number)
            })
            .collect();
        let mut got: Vec<u64> = threads.into_iter().map(|thread| thread.join().unwrap()).collect();
        got.sort();
        assert_eq!(got, (1..=8).collect::<Vec<u64>>());
        for (number, folder) in remarks::numbers(&root).unwrap() {
            let text = std::fs::read_to_string(folder.join(REMARK_FILE)).unwrap();
            assert!(text.starts_with("remark: window "), "{number}: {text}");
        }
    }

    #[test]
    fn the_words_are_one_line_cut_at_a_whole_letter_and_cannot_say_a_fact_of_their_own() {
        assert_eq!(clean_line("  a\nb\tc\u{7}d   e  "), "a b c d e");
        assert_eq!(clean_line("\n\t "), "");
        let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
        let long = format!("{}{family}", "x".repeat(997));
        let cut = clean_line(&long);
        assert_eq!(cut, "x".repeat(997), "a family that does not whole fit is left out, not torn");
        let text = remark_text("fine\nbuild: forged\nkept: everything", &moment(), "real", "1", &["describe.txt"], &[]);
        assert_eq!(text.lines().next(), Some("remark: fine build: forged kept: everything"));
        assert_eq!(text.lines().filter(|line| line.starts_with("build: ")).count(), 1);
    }

    #[test]
    fn an_empty_line_is_a_keep_with_no_words_and_the_list_says_so() {
        let root = fresh("empty").join("remarks");
        let made = kept(&root, "   \n ");
        assert!(std::fs::read_to_string(folder_of(&root, &made).join(REMARK_FILE)).unwrap().starts_with("remark: (no words)\n"));
        let lines = remarks::list_lines(&root).unwrap();
        assert!(lines[0].contains("(no words)"), "{lines:?}");
    }

    #[test]
    fn the_list_is_the_newest_first_with_the_words_cut_at_eighty_letters_and_a_short_build() {
        let root = fresh("list").join("remarks");
        kept(&root, "first");
        kept(&root, "second");
        let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
        let long = format!("{}{family}tail", "y".repeat(79));
        kept(&root, &long);
        let lines = remarks::list_lines(&root).unwrap();
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0], format!("003  2026-12-01 22:41:07 +03:00  {}\u{2026}  0123456789ab+", "y".repeat(79)));
        assert_eq!(lines[1], "002  2026-12-01 22:41:07 +03:00  second  0123456789ab+");
        assert!(lines[2].starts_with("001  ") && lines[2].contains("  first  "));
    }

    #[test]
    fn a_keep_that_was_cut_short_is_listed_and_not_passed_over() {
        let root = fresh("cut-short").join("remarks");
        let made = kept(&root, "whole");
        std::fs::remove_file(folder_of(&root, &made).join(REMARK_FILE)).unwrap();
        let lines = remarks::list_lines(&root).unwrap();
        assert_eq!(lines, ["001  (remark.txt: it is not there)"]);
        let (code, _, err) = words_of(&["show", "1"], &root);
        assert_eq!(code, 1);
        assert!(err.contains("remark.txt cannot be read: it is not there"), "{err}");
    }

    #[test]
    fn show_prints_where_the_keep_is_what_was_written_and_the_names_of_the_other_files() {
        let root = fresh("show").join("remarks");
        let made = kept(&root, "the tab bar jumps");
        let (code, out, err) = words_of(&["show", "001"], &root);
        assert_eq!((code, err.as_str()), (0, ""));
        let written = std::fs::read_to_string(folder_of(&root, &made).join(REMARK_FILE)).unwrap();
        assert_eq!(
            out,
            format!("folder: {}\n{written}files:\n  describe.txt\n  panes.txt\n  scene.txt\n  window.png\n  window_log_tail.txt\n", folder_of(&root, &made).display())
        );
        // The number may be written without its zeros.
        assert_eq!(words_of(&["show", "1"], &root).1, out);
        let (code, out, err) = words_of(&["show", "9"], &root);
        assert_eq!((code, out.as_str(), err.as_str()), (1, "", "cursio remarks: there is no remark 009\n"));
    }

    #[test]
    fn the_tail_of_the_log_is_its_last_fifty_lines_and_a_log_that_is_not_there_says_so() {
        let dir = fresh("log");
        let log = dir.join("window.log");
        let lines: Vec<String> = (1..=120).map(|at| format!("line {at}")).collect();
        std::fs::write(&log, lines.join("\n") + "\n").unwrap();
        let tail = log_tail_for_tests(&log);
        assert_eq!(tail.lines().count(), 50);
        assert_eq!((tail.lines().next(), tail.lines().last()), (Some("line 71"), Some("line 120")));
        std::fs::write(&log, "one\ntwo\n").unwrap();
        assert_eq!(log_tail_for_tests(&log), "one\ntwo\n");
        std::fs::write(&log, "").unwrap();
        assert_eq!(log_tail_for_tests(&log), "");
        let said = remarks::log_tail(&dir.join("no.log"), 50).unwrap_err();
        assert_eq!(said, "no.log cannot be read: it is not there");
    }

    #[test]
    fn a_log_that_is_longer_than_it_should_be_is_read_from_its_end_and_not_from_the_middle_of_a_line() {
        let dir = fresh("big-log");
        let log = dir.join("window.log");
        let line = "a line of the window's log that is fairly long, to make the file long\n";
        std::fs::write(&log, line.repeat(8_000)).unwrap();
        assert!(std::fs::metadata(&log).unwrap().len() > 256 * 1024);
        let tail = log_tail_for_tests(&log);
        assert_eq!(tail.lines().count(), 50);
        assert!(tail.lines().all(|row| row == line.trim_end()), "every line is whole");
    }
}

// ---- reading them back --------------------------------------------------------------------------------------------------------------

#[test]
fn the_list_of_a_folder_that_is_not_there_says_that_nothing_is_kept() {
    let root = fresh("nothing").join("remarks");
    let (code, out, err) = words_of(&[], &root);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(out, format!("no remarks are kept in {}\n", root.display()));
}

#[test]
fn a_folder_of_keeps_that_is_a_file_is_told_in_the_words_of_the_failure() {
    let dir = fresh("a-file");
    let file = dir.join("remarks");
    std::fs::write(&file, "x").unwrap();
    let (code, out, err) = words_of(&[], &file);
    assert_eq!((code, out.as_str()), (1, ""));
    assert!(err.starts_with("cursio remarks: ") && err.contains("not a folder"), "{err}");
    assert!(!err.contains("os error"), "{err}");
}

#[test]
fn words_that_are_no_command_are_refused_with_the_usage_and_help_prints_it() {
    let root = fresh("usage").join("remarks");
    for args in [&["bogus"][..], &["show"], &["show", "x"], &["show", "-1"], &["show", "1", "2"], &["show", "1x"]] {
        let (code, out, err) = words_of(args, &root);
        assert_eq!((code, out.as_str()), (2, ""), "{args:?}");
        assert!(err.contains("usage: cursio remarks"), "{args:?}: {err}");
    }
    let (code, out, _) = words_of(&["--help"], &root);
    assert_eq!(code, 0);
    assert!(out.starts_with("usage: cursio remarks"), "{out}");
}
