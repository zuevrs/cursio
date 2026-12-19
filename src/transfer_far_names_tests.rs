//! The names that the far end says. What it says a file is called is a name here only where it is one name of this system: where a backslash or a colon makes the name of a file more than
//! one name (Windows: the `\` parts the names of a place, `C:` is a drive, `a:b` is a stream of the file `a`) it is a place and not a file, as a name with a `/` is everywhere, while a Mac or
//! a Linux keeps every such name as a name, for it is one there. And what it prints of a place is read to the last letter of the path, for a blank at the end of a name is a letter of it.

use super::*;
use crate::testkit::scratch::{Scratch, names_in};

/// A far end that answers every question as if the file asked about were `path`.
struct Says(&'static str);

impl Ssh for Says {
    fn run(&self, _: &str) -> Result<Executed, String> {
        Ok(Executed { code: 0, stdout: format!("file 5\nparent folder\npath {}\n{FAR_FACTS}", self.0), stderr: String::new() })
    }

    fn put(&self, _: &str, _: &mut dyn Read) -> Result<Executed, String> {
        Ok(Executed { code: 0, stdout: String::new(), stderr: String::new() })
    }

    fn get(&self, _: &str, _: &mut dyn Write) -> Result<Executed, String> {
        Ok(Executed { code: 0, stdout: String::new(), stderr: String::new() })
    }
}

#[test]
fn a_name_with_a_backslash_or_a_colon_is_one_name_on_a_mac_and_a_place_or_a_stream_on_windows() {
    let windows = cfg!(windows);
    for name in [r"..\..\evil.txt", r"a\b", r"\\host\share\x", "C:x", "a.txt:stream", "12:30 meeting.txt"] {
        assert_eq!(is_file_name(name), !windows, "{name}");
    }
    // What was a name before still is, and what was a place still is.
    for name in ["a.txt", "My Photo (1).png", ".env", "\u{fc}.txt"] {
        assert!(is_file_name(name), "{name}");
    }
    for not in ["", ".", "..", "a/b", "a\nb"] {
        assert!(!is_file_name(not), "{not:?}");
    }
}

#[test]
fn a_name_that_ends_in_a_dot_or_a_blank_is_one_name_on_a_mac_and_the_name_of_another_file_on_windows() {
    // Windows takes the dots and the blanks off the end of a name (`a.` is `a`), so a file put in place under such a name would be another file, at a place that was not said.
    let windows = cfg!(windows);
    for name in ["report.", "report ", "x.y.", "...", "a. ", "\u{6570}."] {
        assert_eq!(is_file_name(name), !windows, "{name:?}");
    }
    // A dot or a blank anywhere else in a name is one of its letters on both.
    for name in ["report.txt", ".env", "a b", "a .b", " a", "\u{6570}.bin"] {
        assert!(is_file_name(name), "{name:?}");
    }
}

#[test]
fn a_file_whose_name_is_a_place_here_is_not_fetched_and_one_whose_name_is_one_name_here_is() {
    let scratch = Scratch::new("transfer-far-names");
    let folder = scratch.create().to_path_buf();
    for (typed, answer) in [(r"..\..\evil.txt", r"/home/me/..\..\evil.txt"), ("12:30 notes.txt", "/home/me/12:30 notes.txt")] {
        let plan = prepare_fetch(&Says(answer), "me@devbox", typed, &folder);
        if cfg!(windows) {
            assert!(plan.is_err(), "{typed}: a plan was made for a name that is a place here: {plan:?}");
        } else {
            let plan = plan.unwrap_or_else(|why| panic!("{typed}: {why}"));
            assert_eq!(plan.to, folder.join(typed).to_string_lossy(), "{typed}");
        }
    }
}

#[test]
fn a_far_name_that_windows_keeps_for_a_device_is_refused_there_and_is_a_name_on_a_mac_or_a_linux_and_a_name_that_only_looks_like_one_is_fetched_everywhere() {
    // Windows makes no file under the name of a device (`nul.txt` is `nul`), so the file is refused as the one whose name is a place is, before anything is made. A Mac or a Linux keeps no such names.
    // The folder is named by its long spelling, in which no name is read as a device: this test reaches none, whatever a plan comes to.
    let scratch = Scratch::new("transfer-far-devices");
    let folder = std::fs::canonicalize(scratch.create()).unwrap();
    let before = names_in(&folder);
    let devices = [
        "/home/me/nul", "/home/me/NUL", "/home/me/Nul.txt", "/home/me/nul.tar.gz", "/home/me/con", "/home/me/CON.log", "/home/me/prn.md", "/home/me/aux", "/home/me/AUX.c", "/home/me/COM1", "/home/me/com9.log",
        "/home/me/LPT1", "/home/me/lpt0.x", "/home/me/COM0",
    ];
    let looking_alike = [
        "/home/me/nullable", "/home/me/console.log", "/home/me/com10", "/home/me/COM10.txt", "/home/me/lpt", "/home/me/LPT10", "/home/me/aux1", "/home/me/my.nul", "/home/me/.nul", "/home/me/x.con.txt",
        "/home/me/prnt", "/home/me/unul", "/home/me/nul_",
    ];
    for answer in devices {
        let planned = prepare_fetch(&Says(answer), "me@devbox", answer, &folder);
        if cfg!(windows) {
            assert!(planned.is_err(), "{answer}: a plan was made for a name that Windows keeps for a device: {planned:?}");
        } else {
            let plan = planned.unwrap_or_else(|why| panic!("{answer}: {why}"));
            assert_eq!(Path::new(&plan.to), folder.join(base_of(answer)), "{answer}");
        }
    }
    for answer in looking_alike {
        let plan = prepare_fetch(&Says(answer), "me@devbox", answer, &folder).unwrap_or_else(|why| panic!("{answer}: {why}"));
        assert_eq!(Path::new(&plan.to), folder.join(base_of(answer)), "{answer}");
        assert!(plan.confirm.is_empty(), "{answer}");
    }
    assert_eq!(names_in(&folder), before, "a plan makes nothing in the folder");
}

#[test]
fn a_path_is_kept_to_its_last_letter_and_a_blank_at_its_end_is_one_of_the_name() {
    let path = |said: &str| Stat::parse(said).map(|stat| stat.path);
    assert_eq!(path("Welcome\nnothing\nparent folder\npath /srv/in/a \n").as_deref(), Some("/srv/in/a "));
    assert_eq!(path("nothing\r\nparent folder\r\npath /srv/in/a \r\n").as_deref(), Some("/srv/in/a "), "the line end of a terminal is none of the name");
    assert_eq!(path("nothing\nparent folder\npath /srv/in/ a\n").as_deref(), Some("/srv/in/ a"));
    // The words before it are read as they were, with the blanks round them let go.
    assert_eq!(Stat::parse("  file 12 \n parent folder \npath /x\n"), Some(Stat { kind: Kind::File(12), parent_is_folder: true, path: "/x".into(), link: false, who: None, ident: None, real: None, sum: None }));
    assert_eq!(Stat::parse("folder \nparent none\npath /x\n").map(|stat| stat.kind), Some(Kind::Folder));
}

/// A far end that answers as the real one does: what is at the place asked about, and `path` as the script has it.
#[cfg(unix)]
struct Echo;

#[cfg(unix)]
impl Ssh for Echo {
    fn run(&self, script: &str) -> Result<Executed, String> {
        let path = script.strip_prefix("p='").and_then(|rest| rest.split_once("'; ")).map_or("", |(path, _)| path);
        let first = if path == "/srv/in" { "folder" } else { "nothing" };
        Ok(Executed { code: 0, stdout: format!("{first}\nparent folder\npath {path}\n{FAR_FACTS}"), stderr: String::new() })
    }

    fn put(&self, _: &str, _: &mut dyn Read) -> Result<Executed, String> {
        Ok(Executed { code: 0, stdout: String::new(), stderr: String::new() })
    }

    fn get(&self, _: &str, _: &mut dyn Write) -> Result<Executed, String> {
        Ok(Executed { code: 0, stdout: String::new(), stderr: String::new() })
    }
}

#[cfg(unix)]
#[test]
fn a_file_with_a_blank_at_the_end_of_its_name_is_sent_under_that_name_and_not_over_the_one_without_it() {
    let scratch = Scratch::new("transfer-far-blank");
    let local = scratch.create().join("a ");
    std::fs::write(&local, b"x").unwrap();
    let plan = prepare_send(&Echo, "me@devbox", &local, "/srv/in").unwrap();
    assert_eq!(plan.to, "/srv/in/a ");
    assert!(plan.confirm.is_empty());
}
