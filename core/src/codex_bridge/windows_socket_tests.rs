//! The shared server of Codex on Windows. Codex keeps the control socket of its server in `%CODEX_HOME%\app-server-control`, a Unix socket of Windows (a file of no bytes there, which only
//! a connection to it tells from a file that a server that was killed left). The relay looks at that place, connects to the socket and lets go of it, and only then runs
//! `codex app-server proxy --sock PATH` for that path and no other: with no file, a file that nothing listens at, or a file that is no socket, `codex` is not run at all.
//! The side that listens is made here by the same calls of the system that the relay connects with, and `codex` is a batch file that writes down what it was run with.

use super::*;
use crate::testkit::scratch::Scratch;
use crate::testkit::stage_windows;

/// A Unix socket of Windows that listens: what a server of Codex has, so that the relay has something to connect to.
mod listening {
    use std::ffi::c_int;
    use std::io;
    use std::path::Path;

    /// The address that `bind` takes for a Unix socket: the family and the path, as bytes with a zero after them.
    #[repr(C)]
    struct SockaddrUn {
        family: u16,
        path: [u8; 108],
    }

    #[link(name = "ws2_32")]
    unsafe extern "system" {
        fn WSAStartup(version: u16, data: *mut u8) -> c_int;
        fn WSASocketW(family: c_int, kind: c_int, protocol: c_int, info: *const u8, group: u32, flags: u32) -> usize;
        fn bind(socket: usize, name: *const SockaddrUn, len: c_int) -> c_int;
        fn listen(socket: usize, backlog: c_int) -> c_int;
        fn closesocket(socket: usize) -> c_int;
        fn WSAGetLastError() -> c_int;
    }

    /// What `socket` makes by itself (a socket that overlapped calls may use), and a socket that no program started later holds: a program that another test starts while this one listens would
    /// otherwise keep the listener after this one let go of it, and the file that is left would be one that a server still listens at.
    const OVERLAPPED: u32 = 0x01;
    const NO_HANDLE_INHERIT: u32 = 0x80;

    /// A socket that listens at a path, and stops when it is dropped. The file stays where it was made, as the file of a server that was killed does.
    pub struct Listening(usize);

    impl Listening {
        pub fn at(path: &Path) -> io::Result<Listening> {
            let text = path.to_str().ok_or_else(|| io::Error::other("the path is not text"))?;
            if text.len() >= 108 {
                return Err(io::Error::other(format!("the path is {} bytes, and a Unix socket's has 107 at the most", text.len())));
            }
            let mut data = [0u8; 1024];
            // SAFETY: `data` is larger than the record that the call fills in (408 bytes at the most), and lives through the call.
            let started = unsafe { WSAStartup(0x0202, data.as_mut_ptr()) };
            if started != 0 {
                return Err(io::Error::from_raw_os_error(started));
            }
            let mut address = SockaddrUn { family: 1, path: [0; 108] };
            address.path[..text.len()].copy_from_slice(text.as_bytes());
            // SAFETY: the socket made here is closed here or by `drop`, and nothing else holds it; `address` is a record of the shape that `bind` takes, with the length of it, and lives through the call.
            unsafe {
                let made = WSASocketW(1, 1, 0, std::ptr::null(), 0, OVERLAPPED | NO_HANDLE_INHERIT);
                if made == usize::MAX {
                    return Err(io::Error::from_raw_os_error(WSAGetLastError()));
                }
                if bind(made, &address, size_of::<SockaddrUn>() as c_int) != 0 || listen(made, 8) != 0 {
                    let why = WSAGetLastError();
                    closesocket(made);
                    return Err(io::Error::from_raw_os_error(why));
                }
                Ok(Listening(made))
            }
        }
    }

    impl Drop for Listening {
        fn drop(&mut self) {
            // SAFETY: the socket is this one's alone, and is not used again.
            unsafe { closesocket(self.0) };
        }
    }
}

/// A home of Codex in a folder of the test's own, and a `codex` that is not one: a batch file that adds what it was run with to `started`.
struct Place(Scratch);

impl Place {
    fn new() -> Place {
        // A short name: the path of a Unix socket is 107 bytes at the most, and the home of Codex is in this folder.
        let place = Scratch::new("cb");
        place.create();
        Place(place)
    }

    /// Where Codex keeps the control socket of its server for the home in here.
    fn socket(&self) -> PathBuf {
        self.0.path().join("home").join("app-server-control").join("app-server-control.sock")
    }

    /// Listens at the socket, in its folder. Where the path is too long for a Unix socket, or the system gives none, that is said as `SKIPPED` and the answer is `None`.
    fn listen(&self) -> Option<listening::Listening> {
        let socket = self.socket();
        std::fs::create_dir_all(socket.parent().unwrap()).unwrap();
        match listening::Listening::at(&socket) {
            Ok(listener) => Some(listener),
            Err(error) => {
                println!("SKIPPED: {}: no Unix socket to listen at here ({error})", std::thread::current().name().unwrap_or("a test"));
                None
            }
        }
    }

    /// The stand-in `codex`: it writes its arguments, one line for each time it was run, and says nothing.
    fn codex(&self) -> PathBuf {
        stage_windows::batch(self.0.path(), "codex", ">>\"%~dp0started\" echo %*")
    }

    fn target(&self) -> Target {
        Target {
            sockets: vec![self.socket()],
            codex: self.codex().to_string_lossy().into_owned(),
            path: None,
            framing: Framing::Socket,
            upgrade_within: Duration::from_secs(60),
            ask_within: Duration::from_secs(120),
        }
    }

    /// What the stand-in `codex` was run with, a line for each time it was run.
    fn started(&self) -> Vec<String> {
        let text = std::fs::read_to_string(self.0.path().join("started")).unwrap_or_default();
        text.lines().map(|line| line.trim().replace('"', "")).filter(|line| !line.is_empty()).collect()
    }
}

#[test]
fn a_socket_that_takes_a_connection_is_found_and_codex_is_run_for_its_path_and_no_other() {
    let place = Place::new();
    let target = place.target();
    let Some(_listener) = place.listen() else { return };
    let socket = place.socket();
    assert_eq!(find_socket(std::slice::from_ref(&socket), CONNECT_WITHIN).unwrap(), socket, "it takes the connection");
    assert!(place.started().is_empty(), "looking is not running codex");
    // The stand-in says nothing, so nothing is learned; but the proxy was run, for that socket and no other.
    let why = daemon_holds(&target, "t").unwrap_err();
    assert_eq!(place.started(), [format!("app-server proxy --sock {}", socket.display())], "asking said: {why}");
}

#[test]
fn with_no_file_there_nothing_is_asked_and_codex_is_not_run() {
    let place = Place::new();
    let target = place.target();
    let why = daemon_holds(&target, "t").unwrap_err();
    assert!(why.contains("no control socket") && why.contains(&place.socket().display().to_string()), "{why}");
    assert!(why.ends_with(NONE_RUNNING), "the window tells a server that is not running from one that could not be asked by this: {why}");
    assert!(!place.socket().parent().unwrap().exists(), "nothing was made");
    assert!(place.started().is_empty(), "codex was run: {:?}", place.started());
}

#[test]
fn a_file_that_a_server_left_is_a_socket_that_nothing_listens_on_and_codex_is_not_run() {
    let place = Place::new();
    let target = place.target();
    let Some(listener) = place.listen() else { return };
    // A server that was killed leaves its file, and a connection to it is refused.
    drop(listener);
    assert!(place.socket().exists());
    let why = daemon_holds(&target, "t").unwrap_err();
    assert!(why.contains("nothing listens"), "{why}");
    assert!(place.started().is_empty(), "codex was run: {:?}", place.started());
}

#[test]
fn a_file_that_is_no_socket_is_not_spoken_to_and_codex_is_not_run() {
    let place = Place::new();
    let target = place.target();
    std::fs::create_dir_all(place.socket().parent().unwrap()).unwrap();
    std::fs::write(place.socket(), "left over").unwrap();
    let why = daemon_holds(&target, "t").unwrap_err();
    assert!(why.contains("is not a socket"), "{why}");
    assert!(place.started().is_empty(), "codex was run: {:?}", place.started());
}

#[test]
fn the_only_place_that_is_looked_at_is_the_one_where_codex_keeps_its_socket_in_its_home() {
    let here = sockets_of(Path::new(r"C:\Users\ann\.codex"));
    assert_eq!(here.to_vec(), [PathBuf::from(r"C:\Users\ann\.codex\app-server-control\app-server-control.sock")], "no `codex-daemon` folder of a Unix's `/tmp`: Windows has none");
}
