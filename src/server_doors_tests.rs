//! The socket of the session server as a door (the read of the doors that open inward, `fix102_security_inbound`, s1): the file is the user's
//! alone the moment the server has it, whatever the umask says, and a link that somebody put at its name is replaced and never followed.
//!
//! What these use is the claim itself, with a real socket in a folder of the test's own; the folder of the server (`run_daemon` shuts it to
//! 0700 whatever it was) is not tested here for `run_daemon` runs the loops of a server and ends the process by itself.

use super::claim::{Claim, claim_within};
use super::*;
use crate::testkit::scratch::Scratch;
use std::os::unix::fs::{FileTypeExt as _, MetadataExt as _};

/// The claim at `path`, or none where the place does not let a program listen on a socket (said as `SKIPPED`).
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

#[test]
fn a_link_put_at_the_name_of_the_socket_is_replaced_and_never_followed() {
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
