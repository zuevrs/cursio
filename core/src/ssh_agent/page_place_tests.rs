//! What the line under the field of a custom agent takes a place for (`place_of`): on a Unix a socket is the place of an agent, and a file, a folder and nothing are not. A Windows has
//! the same four words for other things: its agent listens on a named pipe, which is no file and has a name of its own in the system's places; a Unix socket is a file of no bytes that is
//! a reparse point there; and a file and a folder are what they are. The two functions that tell them apart are pure, so they are read on every system; the places themselves are made
//! on Windows only, since only there is a pipe or a socket of that kind.

use super::*;

#[test]
fn a_name_in_the_place_of_the_pipes_is_a_pipe_and_no_other_name_is() {
    for pipe in [r"\\.\pipe\openssh-ssh-agent", "//./pipe/openssh-ssh-agent", r"\\.\PIPE\Agent", r"\\?\pipe\agent", r"\\.\pipe\a\b", "//./Pipe/x"] {
        assert!(names_a_pipe(pipe), "{pipe}");
    }
    for other in ["", r"\\.\pipe\", r"\\.\pipe", "//./pipe/", r"C:\Users\me\pipe\agent", r"\\server\share\pipe\agent", r"\\.\C:\agent", r"\\.\pipes\x", "/tmp/pipe/agent.sock", "pipe", r"pipe\agent"] {
        assert!(!names_a_pipe(other), "{other:?}: not a name that a pipe has");
    }
}

#[test]
fn a_file_of_no_bytes_that_is_a_reparse_point_is_a_unix_socket_and_no_other_file_is() {
    assert!(is_a_socket_file(0x420, 0, false), "what a socket that was bound says of itself");
    assert!(!is_a_socket_file(0x20, 0, false), "a plain file with nothing in it");
    assert!(!is_a_socket_file(0x80, 0, false), "a pipe is known by its name and not by what it says of itself");
    assert!(!is_a_socket_file(0x420, 4096, false), "a file in the cloud that is not on the disk has its size");
    assert!(!is_a_socket_file(0x410, 0, true), "a folder, whatever it is marked with");
}

/// The pipe and the socket that a Windows test needs, as the system is asked for them: the standard library makes neither.
#[cfg(windows)]
mod system {
    use std::ffi::c_void;
    use std::os::raw::c_int;
    use std::path::Path;

    /// `PIPE_ACCESS_DUPLEX` and `PIPE_REJECT_REMOTE_CLIENTS` of `winbase.h`, and the count that leaves the number of instances of a pipe's name to the calls that make them.
    const DUPLEX: u32 = 3;
    const REJECT_REMOTE: u32 = 8;
    const MANY: u32 = 255;
    /// `AF_UNIX` and `SOCK_STREAM` of `winsock2.h`.
    const UNIX: c_int = 1;
    const STREAM: c_int = 1;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateNamedPipeW(name: *const u16, open_mode: u32, pipe_mode: u32, instances: u32, out_size: u32, in_size: u32, timeout: u32, security: *const c_void) -> *mut c_void;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }

    #[link(name = "ws2_32")]
    unsafe extern "system" {
        fn WSAStartup(version: u16, data: *mut u8) -> c_int;
        fn socket(family: c_int, kind: c_int, protocol: c_int) -> usize;
        fn bind(socket: usize, name: *const SockaddrUn, len: c_int) -> c_int;
        fn closesocket(socket: usize) -> c_int;
        fn WSAGetLastError() -> c_int;
    }

    /// The address that `bind` takes for a Unix socket: the family and the path, as bytes with a zero after them.
    #[repr(C)]
    struct SockaddrUn {
        family: u16,
        path: [u8; 108],
    }

    /// The pipes of one name that listen, as many as were asked for: a look at the name by a program takes one of them, and a name with none left answers that it is busy.
    pub struct Pipes(Vec<*mut c_void>);

    impl Pipes {
        pub fn named(name: &str, instances: usize) -> Pipes {
            let wide: Vec<u16> = format!(r"\\.\pipe\{name}").encode_utf16().chain([0]).collect();
            let handles = (0..instances)
                .map(|_| {
                    // SAFETY: `wide` ends in a zero and outlives the call, which copies it; the buffer sizes and the timeout are the ones that the system takes as they are, and no security record is
                    // given, which is the system's default.
                    let handle = unsafe { CreateNamedPipeW(wide.as_ptr(), DUPLEX, REJECT_REMOTE, MANY, 4096, 4096, 0, std::ptr::null()) };
                    assert_ne!(handle as isize, -1, "the system made no pipe called {name}");
                    handle
                })
                .collect();
            Pipes(handles)
        }
    }

    impl Drop for Pipes {
        fn drop(&mut self) {
            for handle in &self.0 {
                // SAFETY: each handle is one that `named` was given by the system and that nothing else closes.
                unsafe { CloseHandle(*handle) };
            }
        }
    }

    /// A Unix socket made at `path`: the file stays when the socket is closed, as a program that listened and ended leaves it. The reason, where the system gives none.
    pub fn socket_file(path: &Path) -> Result<(), String> {
        let text = path.to_str().ok_or("its name is not text")?;
        if text.len() >= 108 {
            return Err(format!("its path is {} bytes long, and the address of a socket holds 107", text.len()));
        }
        let mut data = [0u8; 1024];
        // SAFETY: `data` is larger than the record that the call fills in (408 bytes at the most), and lives through the call.
        let started = unsafe { WSAStartup(0x0202, data.as_mut_ptr()) };
        if started != 0 {
            return Err(format!("the system's sockets did not start (error {started})"));
        }
        let mut address = SockaddrUn { family: UNIX as u16, path: [0; 108] };
        address.path[..text.len()].copy_from_slice(text.as_bytes());
        // SAFETY: the socket made here is closed here, and nothing else holds it; `address` is a record of the shape that `bind` takes, with the length of it, and lives through the call.
        unsafe {
            let made = socket(UNIX, STREAM, 0);
            if made == usize::MAX {
                return Err(format!("this system gives no Unix socket (error {})", WSAGetLastError()));
            }
            let bound = bind(made, &address, size_of::<SockaddrUn>() as c_int);
            let why = WSAGetLastError();
            closesocket(made);
            if bound != 0 {
                return Err(format!("the system would not bind it (error {why})"));
            }
        }
        Ok(())
    }
}

#[cfg(windows)]
#[test]
fn on_windows_a_named_pipe_and_a_unix_socket_are_what_an_agent_listens_on_and_a_file_and_a_folder_are_not() {
    let folder = std::env::temp_dir().join(format!("cursio-place-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("a folder");
    let said = |path: &std::path::Path| place_of(&path.display().to_string());
    let (plain, empty) = (folder.join("plain.txt"), folder.join("empty.txt"));
    std::fs::write(&plain, "x").expect("a file");
    std::fs::write(&empty, "").expect("a file with nothing in it");
    assert_eq!(said(&plain), Place::NotASocket, "a file with something in it");
    assert_eq!(said(&empty), Place::NotASocket, "a file with nothing in it: it has no bytes, and it is no reparse point");
    assert_eq!(said(&folder), Place::NotASocket, "a folder");
    assert_eq!(said(&folder.join("nothing.sock")), Place::Nothing);

    // A named pipe is found by its name in the place of the pipes, written with either slash and with spaces round it, and a name that no pipe has is nothing. Each look takes one of the pipes
    // of the name that listen, so there are more than the looks.
    let name = format!("cursio-place-{}", std::process::id());
    let _listening = system::Pipes::named(&name, 4);
    assert_eq!(place_of(&format!(r"\\.\pipe\{name}")), Place::Socket, "a pipe, as the agent of Windows is one");
    assert_eq!(place_of(&format!("//./pipe/{name}")), Place::Socket, "the same name with the other slash");
    assert_eq!(place_of(&format!(r"  \\.\pipe\{name}  ")), Place::Socket, "the spaces round a typed path are not part of it");
    assert_eq!(place_of(&format!(r"\\.\pipe\{name}-not-made")), Place::Nothing, "no pipe has that name");

    // A Unix socket is a file that the system makes at `bind`: it is told as a socket, where the system makes one.
    let socket = folder.join("a.sock");
    match system::socket_file(&socket) {
        Ok(()) => assert_eq!(said(&socket), Place::Socket, "a socket file, which a Windows has as a file of no bytes that is a reparse point"),
        Err(why) => println!("SKIPPED: the socket file of a Unix: {why}"),
    }
    let _ = std::fs::remove_dir_all(&folder);
}
