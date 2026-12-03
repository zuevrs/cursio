//! A line is added to a plugin's log with no read of the whole file, and a host that does not answer is not a list of no plugins (b4915).

use super::*;
use crate::testkit::scratch::Scratch;

fn log_in(name: &str) -> (Scratch, PathBuf) {
    let data = Scratch::new(name);
    data.create();
    let path = plugin_log_path(&data, "demo");
    (data, path)
}

#[test]
fn a_line_that_fits_is_added_at_the_end_of_the_log_with_no_new_file_made() {
    let (data, path) = log_in("plugin-log-append");
    append_plugin_log(&data, "demo", "first");
    append_plugin_log(&data, "demo", "second");
    #[cfg(unix)]
    let file_before = std::os::unix::fs::MetadataExt::ino(&std::fs::metadata(&path).unwrap());
    for n in 0..200 {
        append_plugin_log(&data, "demo", &format!("line {n}"));
    }
    #[cfg(unix)]
    assert_eq!(std::os::unix::fs::MetadataExt::ino(&std::fs::metadata(&path).unwrap()), file_before, "every line made the file again: it was read and written whole, as it was, for each");
    let kept = std::fs::read_to_string(&path).unwrap();
    assert_eq!(kept.lines().count(), 202);
    assert!(kept.starts_with("first\nsecond\nline 0\n") && kept.ends_with("line 198\nline 199\n"), "in the order that they were written: {kept:?}");
}

#[test]
fn a_log_whose_last_line_has_no_end_gets_one_before_the_next_line() {
    let (data, path) = log_in("plugin-log-no-end");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "an old line with no end").unwrap();
    append_plugin_log(&data, "demo", "new line\n");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "an old line with no end\nnew line\n");
}

#[test]
fn a_line_that_would_take_the_log_over_its_bound_cuts_the_log_as_it_did_and_the_next_is_added_to_what_stays() {
    let (data, path) = log_in("plugin-log-bound");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let line = |n: usize| format!("line {n:05} {}\n", "x".repeat(90));
    let old: String = (0..(MAX_LOG_BYTES - 100) / line(0).len()).map(line).collect();
    assert!(old.len() < MAX_LOG_BYTES && old.len() + 300 > MAX_LOG_BYTES, "the log is within its bound and the next line would take it over: {}", old.len());
    std::fs::write(&path, &old).unwrap();

    append_plugin_log(&data, "demo", &format!("big {}", "y".repeat(200)));
    let cut = std::fs::read_to_string(&path).unwrap();
    assert!(cut.len() <= MAX_LOG_BYTES * 3 / 4, "{} bytes", cut.len());
    assert!(cut.ends_with(&format!("big {}\n", "y".repeat(200))) && cut.starts_with("line "), "the end stays, from a whole line");
    append_plugin_log(&data, "demo", "after");
    let after = std::fs::read_to_string(&path).unwrap();
    assert!(after.starts_with(&cut) && after.ends_with("after\n") && after.len() == cut.len() + "after\n".len(), "the next line is added to what stayed");
}

#[test]
fn a_host_that_does_not_answer_gives_no_list_and_a_host_with_no_plugin_gives_an_empty_one() {
    // A host that has ended: the request cannot even be sent.
    let (gone, sent) = Handle::recording();
    drop(sent);
    assert_eq!(gone.try_list(), None, "a host that is gone has said nothing");
    assert!(gone.list().is_empty(), "`list` keeps its word for the callers that have nothing to do with the difference");
    // A host that is there and says nothing: the request waits and is given up.
    let (busy, _unread) = Handle::recording();
    let asked = Instant::now();
    assert_eq!(busy.try_list_within(Duration::from_millis(60)), None);
    assert!(asked.elapsed() >= Duration::from_millis(50), "it waited for the answer: {:?}", asked.elapsed());
    // A host that answers with no plugin has answered: that is a list of none, and a different thing from no list.
    let running = super::wait_tests::run_host("bounds-list", &[], super::wait_tests::budgets(Duration::from_millis(300)));
    assert_eq!(running.host.try_list(), Some(Vec::new()));
    running.stop();
}
