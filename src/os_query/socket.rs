//! Whether the far end of a connection has gone.

use std::os::windows::io::RawSocket;

/// `WSAPOLLFD`: a socket, what is asked of it and what is found.
#[repr(C)]
struct PollFd {
    socket: usize,
    events: i16,
    revents: i16,
}

#[link(name = "ws2_32")]
unsafe extern "system" {
    fn WSAPoll(sockets: *mut PollFd, count: u32, milliseconds: i32) -> i32;
    fn ioctlsocket(socket: usize, command: i32, argument: *mut u32) -> i32;
}

/// `POLLRDNORM`: what is asked of a socket (that it can be read), and `POLLERR` and `POLLHUP`: what it says when its connection is broken or hung up.
const POLL_READ: i16 = 0x0100;
const POLL_ERROR: i16 = 0x0001;
const POLL_HUNG_UP: i16 = 0x0002;
/// `FIONREAD`: how many bytes wait to be read on a socket.
const FIONREAD: i32 = 0x4004_667F;

/// Whether the far end of the connection on `socket` has gone: a look that takes nothing off the line and never waits, as `recv` with `MSG_PEEK | MSG_DONTWAIT` is on a Unix. A line that is quiet, or that has something to read, has
/// not. Windows has no flag of that kind and a socket is not turned to one that does not wait for the look (what is set on a socket is every handle's, and a reader that waits on it would be told `WouldBlock`), so the system is asked
/// whether the socket can be read (`WSAPoll`, no time given) and how many bytes it has (`FIONREAD`): readable with none is the end of the line. A reader on another handle may take the bytes between the two questions and
/// leave a socket that is no longer readable, which the second look sees, so a line is said to be gone only when it was readable with nothing in it twice.
pub fn socket_has_hung_up(socket: RawSocket) -> bool {
    for _ in 0..2 {
        let mut watch = PollFd { socket: socket as usize, events: POLL_READ, revents: 0 };
        // SAFETY: one `WSAPOLLFD` of ours that lives through the call, with no time to wait.
        if unsafe { WSAPoll(&mut watch, 1, 0) } <= 0 {
            return false;
        }
        let mut waiting = 0_u32;
        // SAFETY: the socket is open for the call, and `waiting` is memory of ours that the call fills in.
        let asked = unsafe { ioctlsocket(socket as usize, FIONREAD, &mut waiting) };
        if asked == 0 && waiting > 0 {
            return false;
        }
        if asked != 0 || watch.revents & (POLL_HUNG_UP | POLL_ERROR) != 0 {
            return true;
        }
    }
    true
}
