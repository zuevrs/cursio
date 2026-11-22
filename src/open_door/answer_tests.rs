//! How much of an answer the command line reads from the door of the window (`open_door::ask_at`): a line of words, and not whatever a program that stands at the door goes on saying.

use super::*;
use std::io::BufRead as _;

/// A listener that takes one question and then says `most` bytes of `x` (fewer where the one that asked has gone away).
fn says_a_great_deal(path: &Path, most: usize) -> std::thread::JoinHandle<()> {
    let listener = crate::os_socket::Listener::bind(path).unwrap();
    std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut line = String::new();
        let _ = std::io::BufReader::new(&stream).read_line(&mut line);
        let chunk = [b'x'; 8192];
        let mut said = 0;
        while said < most && (&stream).write_all(&chunk).is_ok() {
            said += chunk.len();
        }
    })
}

#[test]
fn a_door_that_goes_on_saying_more_than_a_line_of_words_is_not_read_to_its_end() {
    let path = crate::testkit::scratch::socket_folder("door-says-much", "w.sock").join("w.sock");
    let server = says_a_great_deal(&path, 64 << 20);
    let said = ask_at(&path, "open /x");
    let _ = server.join();
    let shown = match &said {
        Door::Answered(text) => format!("answered {} bytes", text.len()),
        other => format!("{other:?}"),
    };
    assert!(matches!(&said, Door::Failed(why) if why.contains("more than")), "a door that says 64 MiB is no window: it {shown}");
}
