//! Who may knock on a socket of this program's (the read of the doors that open inward, `fix102_security_inbound`, s1).
//!
//! A socket is a door. The mode of its file keeps the other users of the computer out, and so does the folder it stands in, but the
//! first is set after the socket is made and the second is whatever the folder was made as, and the umask has a word in both. So a
//! socket that this program listens on is also asked who is on the other end of each connection (`same_user`), is made through
//! `bind_private` (what stood at its name is taken away and never followed, and the file is shut at once), and one that a program of this
//! one's is to speak to is looked at first (`own_socket`): it is a socket, it is this user's, and the folder it stands in is this user's
//! alone. A name in the temporary folder, which is anyone's, is never enough on its own (`private_folder` makes the one that is).

use std::io;
#[cfg(unix)]
use std::os::fd::AsRawFd as _;
#[cfg(unix)]
use crate::os_fs::{DirBuilderExt as _, FileTypeExt as _, MetadataExt as _, PermissionsExt as _};
#[cfg(unix)]
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
// Where there is no Unix socket the same two names are the loopback socket with a key (`os_socket`), so that the code below reads the same.
#[cfg(windows)]
use crate::os_socket::{Listener as UnixListener, Stream as UnixStream};

#[cfg(unix)]
fn me() -> u32 {
    // SAFETY: geteuid cannot fail.
    unsafe { libc::geteuid() }
}

/// Whether the program on the other end of `stream` runs as the user who runs this one: a socket that takes what it is told is a shell.
#[cfg(unix)]
#[cfg(not(target_os = "linux"))]
pub fn same_user(stream: &UnixStream) -> bool {
    let (mut uid, mut gid) = (0, 0);
    // SAFETY: out-pointers are valid for the call.
    let status = unsafe { libc::getpeereid(stream.as_raw_fd(), &mut uid, &mut gid) };
    status == 0 && uid == me()
}

/// Whether the program on the other end of `stream` runs as the user who runs this one: a socket that takes what it is told is a shell.
#[cfg(unix)]
#[cfg(target_os = "linux")]
pub fn same_user(stream: &UnixStream) -> bool {
    // SAFETY: a zeroed credentials struct is a valid value, and the kernel fills it in through pointers that are valid for the call.
    unsafe {
        let mut credentials: libc::ucred = std::mem::zeroed();
        let mut size = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
        let status =
            libc::getsockopt(stream.as_raw_fd(), libc::SOL_SOCKET, libc::SO_PEERCRED, (&raw mut credentials).cast(), &mut size);
        status == 0 && credentials.uid == me()
    }
}

/// Whether the program on the other end of `stream` runs as the user who runs this one. A loopback connection has no number of its other
/// end to ask for; a stream that was handed out has said the key that a server keeps in the person's own folder (`os_socket`), and only a
/// program that could read that file knows it, which is the same account.
#[cfg(windows)]
pub fn same_user(stream: &UnixStream) -> bool {
    stream.peer_is_same_user()
}

/// The program on the other end of `stream`, as the system says it and never as that program says it: its process number, or none where the system does not say. What a program says
/// of itself in what it sends proves nothing about who it is; this is the one word of it that cannot be said wrongly.
#[cfg(target_os = "macos")]
pub fn pid(stream: &UnixStream) -> Option<u32> {
    // `SOL_LOCAL` and `LOCAL_PEERPID` of the system's `sys/un.h`.
    const SOL_LOCAL: libc::c_int = 0;
    const LOCAL_PEERPID: libc::c_int = 2;
    let mut pid: libc::pid_t = 0;
    let mut size = std::mem::size_of::<libc::pid_t>() as libc::socklen_t;
    // SAFETY: the out-pointers are valid for the call and are as large as they say.
    let status = unsafe { libc::getsockopt(stream.as_raw_fd(), SOL_LOCAL, LOCAL_PEERPID, (&raw mut pid).cast(), &mut size) };
    (status == 0 && pid > 0).then_some(pid as u32)
}

/// The program on the other end of `stream`, as the system says it and never as that program says it.
#[cfg(target_os = "linux")]
pub fn pid(stream: &UnixStream) -> Option<u32> {
    // SAFETY: a zeroed credentials struct is a valid value, and the kernel fills it in through pointers that are valid for the call.
    unsafe {
        let mut credentials: libc::ucred = std::mem::zeroed();
        let mut size = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
        let status = libc::getsockopt(stream.as_raw_fd(), libc::SOL_SOCKET, libc::SO_PEERCRED, (&raw mut credentials).cast(), &mut size);
        (status == 0 && credentials.pid > 0).then_some(credentials.pid as u32)
    }
}

/// Where the system does not say who is on the other end, nobody is named.
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub fn pid(_stream: &UnixStream) -> Option<u32> {
    None
}

/// Listens at `path` on a socket that only this user can reach. What stood at the name is taken away first (a stale socket; a link is
/// taken away itself and never followed), and the file is made 0600 the moment it is there, in the words of the error when it cannot be.
#[cfg(unix)]
pub fn bind_private(path: &Path) -> io::Result<UnixListener> {
    let _ = std::fs::remove_file(path);
    let listener = UnixListener::bind(path)?;
    if let Err(error) = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)) {
        let _ = std::fs::remove_file(path);
        return Err(error);
    }
    Ok(listener)
}

/// Listens at `path` on a port that only programs that know a key can use. What stood at the name is taken away first, as on Unix, and the
/// file that takes its place (the port and the key) is written whole and for the person alone by `os_socket`, which is what the mode of the
/// socket file is on Unix.
#[cfg(windows)]
pub fn bind_private(path: &Path) -> io::Result<UnixListener> {
    let _ = std::fs::remove_file(path);
    UnixListener::bind(path)
}

/// A folder that this user alone can enter: made (0700) when it is not there. One that is there must be this user's own and a folder, not a
/// link, and is shut to the others if it was open; one that is somebody else's, or a link, is refused, for what is put in it is not safe.
#[cfg(unix)]
pub fn private_folder(dir: &Path) -> io::Result<()> {
    match std::fs::DirBuilder::new().mode(0o700).create(dir) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error),
    }
    let meta = std::fs::symlink_metadata(dir)?;
    if !meta.is_dir() || meta.uid() != me() {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, format!("{} is not a folder of this user's", dir.display())));
    }
    if meta.mode() & 0o077 != 0 {
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

/// A folder that this user alone can enter: made when it is not there; one that is there must be a folder and not a link (a symbolic link or a
/// junction, which lead anywhere), or it is refused. The standard library cannot read who owns a folder or who may enter it, so what keeps the
/// other accounts out is where it is made: the folders that Cursio makes are under the person's own profile (`%LOCALAPPDATA%`, the temporary
/// folder), which every other account is shut out of by the access list that they inherit. A folder that someone made elsewhere is as
/// open as the place it is in.
#[cfg(windows)]
pub fn private_folder(dir: &Path) -> io::Result<()> {
    match std::fs::create_dir(dir) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error),
    }
    if !std::fs::symlink_metadata(dir)?.is_dir() {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, format!("{} is not a folder of this user's", dir.display())));
    }
    Ok(())
}

/// Whether `path` is a socket of this user's (not a link to one) in a folder of this user's that no one else can enter: the one kind of
/// socket that a program of this one's is told what a person typed on.
#[cfg(unix)]
pub fn own_socket(path: &Path) -> bool {
    let Ok(meta) = std::fs::symlink_metadata(path) else { return false };
    let private_folder = path
        .parent()
        .and_then(|dir| std::fs::symlink_metadata(dir).ok())
        .is_some_and(|dir| dir.is_dir() && dir.uid() == me() && dir.mode() & 0o077 == 0);
    meta.file_type().is_socket() && meta.uid() == me() && private_folder
}

/// Whether `path` is the key file of a socket of this program's (a plain file, not a link) in a folder (not a link) that this program's own
/// folders are made in: the one kind of socket that a program of this one's is told what a person typed on. The owner of the file is not
/// looked at, for the standard library cannot read it; the folders that these files are made in are the person's own (`private_folder`).
#[cfg(windows)]
pub fn own_socket(path: &Path) -> bool {
    let Ok(meta) = std::fs::symlink_metadata(path) else { return false };
    let folder = path.parent().and_then(|dir| std::fs::symlink_metadata(dir).ok()).is_some_and(|dir| dir.is_dir());
    meta.is_file() && folder
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::testkit::scratch::Scratch;

    fn mode_of(path: &Path) -> u32 {
        std::fs::symlink_metadata(path).unwrap().mode() & 0o777
    }

    /// A listener in the folder of a test, or none where the place does not let a program listen on a socket (said as `SKIPPED`).
    fn listening(path: &Path) -> Option<UnixListener> {
        match bind_private(path) {
            Ok(listener) => Some(listener),
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
                println!("SKIPPED: this place does not let a program listen on a socket ({error})");
                None
            }
            Err(error) => panic!("{error}"),
        }
    }

    #[test]
    fn the_system_names_the_program_that_connected_and_it_is_not_a_word_of_the_connection() {
        let scratch = Scratch::new("peer-pid");
        let path = scratch.create().join("p.sock");
        let Some(listener) = listening(&path) else { return };
        let client = UnixStream::connect(&path).unwrap();
        let (served, _) = listener.accept().unwrap();
        // Both ends are this test's own program, and the system says so for the one that connected.
        assert_eq!(pid(&served), Some(std::process::id()), "the end that accepts is told which program connected");
        assert_eq!(pid(&client), Some(std::process::id()), "the end that connects is told which program listens");
    }

    #[test]
    fn a_program_of_the_same_user_is_let_in_at_both_ends_of_a_connection() {
        let scratch = Scratch::new("peer-same");
        let path = scratch.create().join("p.sock");
        let Some(listener) = listening(&path) else { return };
        let client = UnixStream::connect(&path).unwrap();
        let (served, _) = listener.accept().unwrap();
        assert!(same_user(&served), "the end that accepts is told who connected");
        assert!(same_user(&client), "the end that connects is told who listens");
    }

    #[test]
    fn a_socket_is_made_for_the_user_alone_and_a_link_at_its_name_is_replaced_and_never_followed() {
        let scratch = Scratch::new("peer-bind");
        let dir = scratch.create();
        let decoy = dir.join("decoy");
        std::fs::write(&decoy, b"keep").unwrap();
        std::fs::set_permissions(&decoy, std::fs::Permissions::from_mode(0o644)).unwrap();
        let path = dir.join("p.sock");
        std::os::unix::fs::symlink(&decoy, &path).unwrap();
        let Some(_listener) = listening(&path) else { return };
        assert!(std::fs::symlink_metadata(&path).unwrap().file_type().is_socket(), "the link is gone and the socket is there");
        assert_eq!(mode_of(&path), 0o600);
        assert_eq!((std::fs::read(&decoy).unwrap(), mode_of(&decoy)), (b"keep".to_vec(), 0o644), "what the link led to is as it was");
    }

    #[test]
    fn a_folder_is_made_for_the_user_alone_and_one_of_the_users_that_was_open_is_shut() {
        let scratch = Scratch::new("peer-folder");
        let dir = scratch.create();
        let made = dir.join("made");
        private_folder(&made).unwrap();
        assert_eq!(mode_of(&made), 0o700);
        let open = dir.join("open");
        std::fs::create_dir(&open).unwrap();
        std::fs::set_permissions(&open, std::fs::Permissions::from_mode(0o777)).unwrap();
        private_folder(&open).unwrap();
        assert_eq!(mode_of(&open), 0o700, "a folder of this user's that others could enter is shut to them");
    }

    #[test]
    fn a_link_is_not_a_folder_and_a_file_is_not_one_either() {
        let scratch = Scratch::new("peer-link");
        let dir = scratch.create();
        let real = dir.join("real");
        std::fs::create_dir(&real).unwrap();
        let link = dir.join("link");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        assert!(private_folder(&link).is_err(), "a link may lead anywhere, and what is put in it goes there");
        let file = dir.join("file");
        std::fs::write(&file, b"x").unwrap();
        assert!(private_folder(&file).is_err());
    }

    #[test]
    fn only_a_socket_of_the_user_in_a_folder_of_the_user_alone_is_one_to_speak_to() {
        let scratch = Scratch::new("peer-own");
        let dir = scratch.create();
        let path = dir.join("p.sock");
        assert!(!own_socket(&path), "nothing there");
        let Some(_listener) = listening(&path) else { return };
        assert!(own_socket(&path));
        // A link to it is not it: it may be put there by anybody who can write in the folder.
        let link = dir.join("l.sock");
        std::os::unix::fs::symlink(&path, &link).unwrap();
        assert!(!own_socket(&link));
        // A file that is not a socket is not one.
        let file = dir.join("f.sock");
        std::fs::write(&file, b"x").unwrap();
        assert!(!own_socket(&file));
        // The same socket in a folder that others can enter is not one to speak to: they could have put it there.
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(!own_socket(&path));
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o710)).unwrap();
        assert!(!own_socket(&path), "no more may a group enter");
    }
}

/// The tests of the Windows twins. They are compiled on Windows only; `cargo test` on macOS and Linux does not see them.
#[cfg(all(test, windows))]
mod windows_tests {
    use super::*;
    use crate::testkit::scratch::Scratch;

    #[test]
    fn a_program_that_connects_with_the_key_is_the_same_user_at_both_ends() {
        let scratch = Scratch::new("peer-win-same");
        let path = scratch.create().join("server.json");
        let listener = bind_private(&path).unwrap();
        let client = UnixStream::connect(&path).unwrap();
        let (served, _) = listener.accept().unwrap();
        assert!(same_user(&served) && same_user(&client));
    }

    #[test]
    fn a_name_that_was_left_is_replaced_and_a_folder_at_it_is_not_a_key_file() {
        let scratch = Scratch::new("peer-win-bind");
        let dir = scratch.create();
        let path = dir.join("server.json");
        std::fs::write(&path, b"left behind").unwrap();
        let _listener = bind_private(&path).unwrap();
        assert!(own_socket(&path), "the key file of a listener is one to speak to");
        assert!(!own_socket(&dir.join("nothing.json")), "nothing there");
        assert!(!own_socket(dir), "a folder is not a key file");
    }

    #[test]
    fn a_folder_is_made_and_a_file_is_not_one() {
        let scratch = Scratch::new("peer-win-folder");
        let dir = scratch.create();
        let made = dir.join("made");
        private_folder(&made).unwrap();
        private_folder(&made).unwrap();
        let file = dir.join("file");
        std::fs::write(&file, b"x").unwrap();
        assert!(private_folder(&file).is_err());
    }
}
