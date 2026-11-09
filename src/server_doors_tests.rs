//! The socket of the session server as a door (the read of the doors that open inward, `fix102_security_inbound`, s1): the file is the user's
//! alone the moment the server has it, whatever the umask says, and a link that somebody put at its name is replaced and never followed.
//!
//! What these use is the claim itself, with a real socket in a folder of the test's own; the folder of the server (`run_daemon` shuts it to
//! 0700 whatever it was) is not tested here for `run_daemon` runs the loops of a server and ends the process by itself.

#[cfg(unix)]
use super::claim::{Claim, claim_within};
use super::*;
#[cfg(unix)]
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use std::os::unix::fs::{FileTypeExt as _, MetadataExt as _};

/// The claim at `path`, or none where the place does not let a program listen on a socket (said as `SKIPPED`).
#[cfg(unix)]
fn claimed(path: &std::path::Path) -> Option<(UnixListener, Option<std::fs::File>)> {
    match claim_within(path, Duration::from_millis(100)) {
        Ok(Claim::Mine { listener, _turn }) => Some((listener, _turn)),
        Ok(Claim::Theirs) => panic!("another server answers at {}", path.display()),
        Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
            println!("SKIPPED: this place does not let a program listen on a socket ({error})");
            None
        }
        Err(error) => panic!("{error}"),
    }
}

#[cfg(unix)]
#[test]
fn the_socket_and_the_turn_of_a_session_server_are_the_users_alone() {
    let scratch = Scratch::new("claim-mode");
    let path = scratch.create().join("c.sock");
    let Some((_listener, _turn)) = claimed(&path) else { return };
    let socket = std::fs::symlink_metadata(&path).unwrap();
    assert!(socket.file_type().is_socket());
    assert_eq!(socket.mode() & 0o777, 0o600, "the socket of a session server is a shell: mode {:o}", socket.mode() & 0o777);
    let turn = std::fs::symlink_metadata(path.with_extension("lock")).unwrap();
    assert_eq!(turn.mode() & 0o777, 0o600, "the file of the turn: mode {:o}", turn.mode() & 0o777);
}

#[cfg(unix)]
#[test]
fn a_link_put_at_the_name_of_the_socket_is_replaced_and_never_followed() {
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt as _;
    let scratch = Scratch::new("claim-link");
    let dir = scratch.create();
    let decoy = dir.join("decoy");
    std::fs::write(&decoy, b"keep").unwrap();
    std::fs::set_permissions(&decoy, std::fs::Permissions::from_mode(0o644)).unwrap();
    let path = dir.join("c.sock");
    std::os::unix::fs::symlink(&decoy, &path).unwrap();
    let Some((_listener, _turn)) = claimed(&path) else { return };
    let at_the_name = std::fs::symlink_metadata(&path).unwrap();
    assert!(at_the_name.file_type().is_socket(), "what stands at the name now is the socket, and not the link");
    assert_eq!(at_the_name.mode() & 0o777, 0o600);
    assert_eq!(std::fs::read(&decoy).unwrap(), b"keep", "what the link led to was not written");
    assert_eq!(std::fs::metadata(&decoy).unwrap().mode() & 0o777, 0o644, "what the link led to was not made private either");
}

/// What the server keeps as the title of a pane after the program printed `bytes` (fix102 s5): the way the server really does it, the parser
/// first and then what it collected (`answer`).
fn title_after(bytes: &[u8]) -> Option<String> {
    let server = Server::new_test_server();
    let _input = server.add_test_pane(1, None, "zsh", None);
    let pane = server.pane(1).expect("the test pane");
    {
        let mut inner = lock(&pane.inner);
        let PaneInner { parser, term, .. } = &mut *inner;
        parser.advance(term, bytes);
        answer(&server, &pane, &mut inner);
    }
    pane.info().title
}

#[test]
fn a_title_that_a_program_sets_is_kept_on_one_short_line_of_text_that_reads_the_way_it_is_written() {
    // One escape sequence sets a title of any size, and the server keeps it for as long as the pane lives and gives it to every window
    // and to `cursio ps`: it is cut as the window cuts it (the window's `tabs::MAX_TITLE` is 200).
    let long = title_after(format!("\x1b]2;{}\x07", "A".repeat(1 << 20)).as_bytes()).expect("a title was set");
    assert!(long.chars().count() <= 200, "the title is {} characters", long.chars().count());
    assert!(long.starts_with("AAAA"), "{long}");
    // A character that turns the line round is not kept, so that a title does not read as another one.
    let turned = title_after("\x1b]2;pay \u{202e}gpj.exe\u{2066}\x07".as_bytes()).expect("a title was set");
    assert_eq!(turned, "pay gpj.exe");
    // What is there to read is read as it was written, and nothing at all is no title.
    assert_eq!(title_after(b"\x1b]2;vim notes.txt\x07").as_deref(), Some("vim notes.txt"));
    assert_eq!(title_after(b"\x1b]2;\x07"), None);
}
