//! The names that the far end says. What it says a file is called is a name here only where it is one name of this system: where a backslash or a colon makes the name of a file more than
//! one name (Windows: the `\` parts the names of a place, `C:` is a drive, `a:b` is a stream of the file `a`) it is a place and not a file, as a name with a `/` is everywhere, while a Mac or
//! a Linux keeps every such name as a name, for it is one there. And what it prints of a place is read to the last letter of the path, for a blank at the end of a name is a letter of it.

use super::*;
use crate::testkit::scratch::Scratch;

/// A far end that answers every question as if the file asked about were `path`.
struct Says(&'static str);

impl Ssh for Says {
    fn run(&self, _: &str) -> Result<Executed, String> {
        Ok(Executed { code: 0, stdout: format!("file 5\nparent folder\npath {}\n", self.0), stderr: String::new() })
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
