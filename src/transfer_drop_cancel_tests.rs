//! Files dropped on a tab of another computer, and the person ending the sending (`upload_dropped`): the file that was on its way is ended, and the files that come after it are not
//! started, for each would end the same way after a look at the far end. What was sent before is still told.

use super::*;
use crate::testkit::scratch::Scratch;
use std::sync::atomic::AtomicUsize;

/// A far end with the folder `/srv/in`, empty, that takes every file. The person ends the sending as the file number `ends_at` is put (`cancel` is set, and what ssh was doing is cut short,
/// which a `put` says as an error); it counts the files that it was asked to take.
struct Far<'a> {
    cancel: &'a AtomicBool,
    ends_at: usize,
    puts: AtomicUsize,
}

impl Ssh for Far<'_> {
    fn run(&self, script: &str) -> Result<Executed, String> {
        let path = script.strip_prefix("p='").and_then(|rest| rest.split_once("'; ")).map_or("", |(path, _)| path);
        let kind = if path.trim_end_matches('/') == "/srv/in" { "folder" } else { "nothing" };
        Ok(Executed { code: 0, stdout: format!("{kind}\nparent folder\npath {path}\n{FAR_FACTS}"), stderr: String::new() })
    }

    fn put(&self, _: &str, body: &mut dyn Read) -> Result<Executed, String> {
        let this = self.puts.fetch_add(1, Ordering::SeqCst) + 1;
        if this == self.ends_at {
            self.cancel.store(true, Ordering::SeqCst);
        }
        // What ssh does with the body: it reads all of it, and a body that fails (the sending was ended) ends it. A flag that is set stays set, so every file after it fails at its first read.
        std::io::copy(body, &mut std::io::sink()).map_err(|error| error.to_string())?;
        Ok(Executed { code: 0, stdout: String::new(), stderr: String::new() })
    }

    fn get(&self, _: &str, _: &mut dyn Write) -> Result<Executed, String> {
        Ok(Executed { code: 0, stdout: String::new(), stderr: String::new() })
    }
}

/// Three small files in a folder of the test's own.
fn three_files(scratch: &Scratch) -> Vec<PathBuf> {
    let dir = scratch.create().to_path_buf();
    ["a.txt", "b.txt", "c.txt"]
        .iter()
        .map(|name| {
            let file = dir.join(name);
            std::fs::write(&file, name).unwrap();
            file
        })
        .collect()
}

#[test]
fn the_files_after_the_one_that_was_ended_are_not_sent_and_what_was_sent_before_it_is_told() {
    let scratch = Scratch::new("transfer-drop-ended");
    let files = three_files(&scratch);
    let ended = Failure::Cancelled.words();

    // Ended on the first of three: one file was taken in hand, and the other two were never started.
    let cancel = AtomicBool::new(false);
    let far = Far { cancel: &cancel, ends_at: 1, puts: AtomicUsize::new(0) };
    let said = upload_dropped(&far, "me@devbox", &files, "/srv/in", &cancel);
    assert_eq!(far.puts.load(Ordering::SeqCst), 1, "a file that comes after the one that was ended was sent (or tried): {said}");
    assert_eq!(said, format!("a.txt: {ended}"));

    // Ended on the second: the first is told as sent, the second as ended, and the third is not there at all.
    let cancel = AtomicBool::new(false);
    let far = Far { cancel: &cancel, ends_at: 2, puts: AtomicUsize::new(0) };
    let said = upload_dropped(&far, "me@devbox", &files, "/srv/in", &cancel);
    assert_eq!(far.puts.load(Ordering::SeqCst), 2, "{said}");
    assert_eq!(said, format!("Sent a.txt to me@devbox:/srv/in/ b.txt: {ended}"));
    assert!(!said.contains("c.txt"), "{said}");

    // Not ended at all: all three go, as they did.
    let cancel = AtomicBool::new(false);
    let far = Far { cancel: &cancel, ends_at: 0, puts: AtomicUsize::new(0) };
    let said = upload_dropped(&far, "me@devbox", &files, "/srv/in", &cancel);
    assert_eq!((far.puts.load(Ordering::SeqCst), said.as_str()), (3, "Sent a.txt, b.txt, c.txt to me@devbox:/srv/in/"));
}

#[cfg(feature = "gui")]
#[test]
fn letting_go_of_a_computer_ends_what_is_on_its_way_to_it_and_the_next_sending_is_given_a_flag_that_is_not_set() {
    use std::sync::Arc;
    let mut sendings = Sendings::default();
    let first = sendings.flag("devbox");
    let other = sendings.flag("buildbox");
    assert!(Arc::ptr_eq(&first, &sendings.flag("devbox")), "the sendings to one computer are ended together: they have the same flag");
    assert!(!Arc::ptr_eq(&first, &other));
    sendings.end("devbox");
    assert!(first.load(Ordering::SeqCst), "what was on its way to the computer is ended");
    assert!(!other.load(Ordering::SeqCst), "what goes to another computer is not");
    let next = sendings.flag("devbox");
    assert!(!next.load(Ordering::SeqCst) && !Arc::ptr_eq(&first, &next), "a sending that starts after that has a flag of its own");
    sendings.end("nowhere");
    assert!(!other.load(Ordering::SeqCst) && !next.load(Ordering::SeqCst), "a computer that nothing is on its way to has nothing to end");
}
