//! The files that a report is made of and how they are got: a zip that a report made in the same second replaces, the end of a log that is read to its bound while the log grows,
//! the logs that a folder with many of them gives, the names in a folder that has a link in it, and a file that takes the place of the one before it whole.

use super::*;
use crate::testkit::odd::Odd;
use crate::testkit::scratch::Scratch;
use std::time::{Duration, SystemTime};

fn parts_of(files: &[(&str, &str)]) -> Parts {
    Parts { files: files.iter().map(|(name, text)| (name.to_string(), text.to_string())).collect() }
}

#[test]
fn a_report_made_in_the_same_second_replaces_the_zip_that_was_there_and_is_not_added_to_it() {
    let scratch = Scratch::new("report-same-second");
    let out = scratch.create().to_path_buf();
    let first = write(&out, "cursio-report-same", &parts_of(&[("README.txt", "the first\n"), ("only-in-the-first.txt", "from the first report\n")]), true).unwrap();
    if !first.zipped {
        println!("SKIPPED: no zip can be made here");
        return;
    }
    let second = write(&out, "cursio-report-same", &parts_of(&[("README.txt", "the second\n")]), true).unwrap();
    assert!(second.zipped && second.path == first.path, "{second:?}");
    let bytes = std::fs::read(&second.path).unwrap();
    let holds = |name: &[u8]| bytes.windows(name.len()).any(|part| part == name);
    assert!(holds(b"cursio-report-same/README.txt"), "the second report is in the zip");
    assert!(!holds(b"only-in-the-first.txt"), "a file of the first report is still in the zip of the second");
}

/// A log that is written to while it is read: what comes from it is lines, `left` bytes of them, however long the file was when it was looked at.
struct Growing {
    at: usize,
    left: usize,
}

const LINE: &[u8] = b"a line of a log\n";

impl std::io::Read for Growing {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let size = buf.len().min(self.left);
        for (place, byte) in buf[..size].iter_mut().enumerate() {
            *byte = LINE[(self.at + place) % LINE.len()];
        }
        self.at += size;
        self.left -= size;
        Ok(size)
    }
}

impl std::io::Seek for Growing {
    fn seek(&mut self, to: std::io::SeekFrom) -> std::io::Result<u64> {
        if let std::io::SeekFrom::Start(at) = to {
            self.at = at as usize;
        }
        Ok(self.at as u64)
    }
}

#[test]
fn the_end_of_a_log_that_grows_while_it_is_read_is_read_to_the_bound_and_no_further() {
    // The log was 10,000 bytes when it was looked at, and what comes from it as it is read is 5 MiB.
    let tail = tail_from(&mut Growing { at: 0, left: 5 << 20 }, 10_000, 4_096).expect("a tail");
    assert!(tail.len() <= 4_096, "{} bytes were read to a bound of 4096", tail.len());
    assert!(tail.starts_with("a line of a log\n"), "the tail begins at the start of a line: {:?}", tail.chars().take(20).collect::<String>());
}

#[test]
fn a_folder_with_many_logs_gives_the_report_the_log_of_the_server_and_the_newest_of_the_rest_and_no_more() {
    let scratch = Scratch::new("report-many-logs");
    let folder = scratch.create().to_path_buf();
    let main = folder.join("server.log");
    std::fs::write(&main, "the log of the server\n").unwrap();
    let now = SystemTime::now();
    for number in 0..60u64 {
        let file = std::fs::File::create(folder.join(format!("run-{number:02}.log"))).unwrap();
        // The higher the number the later it was written.
        file.set_modified(now - Duration::from_secs(1_000_000 - 100 * number)).unwrap();
    }
    std::fs::write(folder.join("notes.txt"), "no log\n").unwrap();
    let found = logs_in(&folder, &main);
    let names: Vec<&str> = found.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names.len(), LOGS_MOST, "{names:?}");
    assert_eq!(names[0], "logs/server.log");
    let oldest_kept = 60 - (LOGS_MOST - 1);
    let wanted: Vec<String> = (oldest_kept..60).map(|number| format!("logs/run-{number:02}.log")).collect();
    let others: Vec<&str> = names[1..].to_vec();
    assert_eq!(others, wanted, "the newest of the others, by name");
    assert_eq!(found[0].1, "the log of the server\n");
}

#[test]
fn a_link_in_a_folder_is_a_name_in_it_and_is_not_gone_into() {
    let odd = Odd::new("report-names-link");
    let folder = odd.path().join("report");
    std::fs::create_dir_all(folder.join("logs")).unwrap();
    odd.file(&folder, "README.txt", "read me\n");
    odd.file(&folder.join("logs"), "server.log", "a log\n");
    let Some((_link, outside)) = odd.link_to_outside(&folder) else { return };
    assert!(outside.join("outside.txt").is_file());
    let names: Vec<String> = names_in(&folder).iter().map(|name| crate::testkit::spelled_as_unix(name)).collect();
    assert_eq!(names, ["README.txt", "logs/server.log", "to-outside"], "what a link leads to is not in the folder");
}

#[test]
fn a_file_of_a_report_takes_the_place_of_the_one_before_it_whole_and_is_not_written_over_it() {
    let scratch = Scratch::new("report-private-whole");
    let dir = scratch.create().to_path_buf();
    let path = dir.join("about.txt");
    let held = dir.join("held.txt");
    write_private(&path, "the first, whole\n").unwrap();
    if std::fs::hard_link(&path, &held).is_err() {
        println!("SKIPPED: no hard link can be made here");
        return;
    }
    write_private(&path, "the second\n").unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "the second\n");
    assert_eq!(
        std::fs::read_to_string(&held).unwrap(),
        "the first, whole\n",
        "the file that was there was written over: a write that stops half way leaves half of each"
    );
}
