//! A look at a Unix socket of Windows: a connection that is made and let go of at once, to know that a server listens at the place before anything is run for it (`check_socket`).
//!
//! Windows has such sockets (Windows 10, build 17063 and later), and the Codex of Windows keeps the one of its shared server in `%CODEX_HOME%\app-server-control`. The file at its address is a reparse point
//! of no bytes that only the system's own socket can use: `os_socket`, the loopback connection with a key that Cursio's own servers use, reads a file at an address as the key file of one of them, and the system
//! does not let it read this one (error 1920). The standard library has no Unix socket here, so the calls are the system's own, declared by hand.

use std::ffi::c_int;
use std::io;
use std::path::Path;
use std::sync::OnceLock;

/// The address of a Unix socket (`sockaddr_un`): its family and the name as bytes, with a zero after them.
#[repr(C)]
struct SockaddrUn {
    family: u16,
    path: [u8; NAME_LEN],
}

/// What the name of a socket may hold, with the zero that ends it.
const NAME_LEN: usize = 108;
const AF_UNIX: u16 = 1;
const SOCK_STREAM: c_int = 1;
const INVALID_SOCKET: usize = usize::MAX;
/// Version 2.2 of the sockets of Windows, which is the one that has Unix sockets.
const VERSION: u16 = 0x0202;
/// Room for what `WSAStartup` writes (`WSADATA`, which is smaller than this).
const DATA_LEN: usize = 512;

#[link(name = "ws2_32")]
unsafe extern "system" {
    fn WSAStartup(version: u16, data: *mut u8) -> c_int;
    fn socket(family: c_int, kind: c_int, protocol: c_int) -> usize;
    fn connect(socket: usize, name: *const SockaddrUn, len: c_int) -> c_int;
    fn closesocket(socket: usize) -> c_int;
    fn WSAGetLastError() -> c_int;
}

/// The sockets of Windows are made ready once for the program, and this says whether they could be.
fn ready() -> io::Result<()> {
    static STARTED: OnceLock<c_int> = OnceLock::new();
    let code = *STARTED.get_or_init(|| {
        let mut data = [0u8; DATA_LEN];
        // SAFETY: `data` is larger than the `WSADATA` that is written into it.
        unsafe { WSAStartup(VERSION, data.as_mut_ptr()) }
    });
    if code == 0 { Ok(()) } else { Err(io::Error::from_raw_os_error(code)) }
}

/// Connects to the Unix socket at `path` and lets go of it at once: it is `Ok` when a server listens there and takes the connection. A place with no file, a file that no server listens at
/// (one that a server which was killed left behind, or a file that is no socket) and a place with nobody to take the connection are all `ErrorKind::ConnectionRefused`, as the system says
/// (10061); a name that a socket's address cannot hold is `InvalidInput`, and a Windows that has no Unix sockets says so in the error of `socket`.
pub fn connects(path: &Path) -> io::Result<()> {
    let name = path.to_str().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "its name is not text that the address of a local connection can hold"))?.as_bytes();
    if name.len() >= NAME_LEN {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, format!("its name is {} bytes long, and the address of a local connection holds {}", name.len(), NAME_LEN - 1)));
    }
    ready()?;
    let mut address = SockaddrUn { family: AF_UNIX, path: [0; NAME_LEN] };
    address.path[..name.len()].copy_from_slice(name);
    // SAFETY: the socket is made and closed here and no other call has it; `address` is a whole `sockaddr_un` and its size is what is given.
    unsafe {
        let made = socket(c_int::from(AF_UNIX), SOCK_STREAM, 0);
        if made == INVALID_SOCKET {
            return Err(io::Error::from_raw_os_error(WSAGetLastError()));
        }
        let failed = connect(made, &raw const address, size_of::<SockaddrUn>() as c_int) != 0;
        let why = if failed { Some(io::Error::from_raw_os_error(WSAGetLastError())) } else { None };
        closesocket(made);
        why.map_or(Ok(()), Err)
    }
}
