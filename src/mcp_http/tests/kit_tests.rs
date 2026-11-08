//! The small client of these tests meets the door as it is, and a door that turns a client away lets go of it with a reset and no end of file
//! (`fix139`, i1, b418: the gate failed `a_door_with_every_place_taken_...` once at a load of forty, and a crowd of its own runs showed `EINVAL`
//! from the setting of the read timeout on such a connection, which `read_answer_within` had made a panic with an `unwrap`). A Mac refuses to
//! set an option on a socket that the other end has reset; the answer that such a client reads is nothing, and the test that wanted one says
//! so by what it got.

use std::net::{TcpListener, TcpStream};
#[cfg(unix)]
use std::os::fd::AsRawFd;
use std::time::Duration;

use super::kit::read_answer_within;

/// A connection that the other end has reset: a server took it in and let go of it with its linger set to nothing, which sends a reset in
/// place of an end of file. It returns when the reset is on this side (the socket reports an event), so the test never races it.
#[cfg(unix)]
fn reset_by_the_other_end() -> TcpStream {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port of this computer");
    let client = TcpStream::connect(listener.local_addr().expect("its address")).expect("this computer connects to itself");
    let (server, _) = listener.accept().expect("the connection is taken in");
    let linger = libc::linger { l_onoff: 1, l_linger: 0 };
    // SAFETY: a valid descriptor that this test owns and a `linger` of the size that is said.
    let set = unsafe {
        libc::setsockopt(server.as_raw_fd(), libc::SOL_SOCKET, libc::SO_LINGER, (&linger as *const libc::linger).cast(), size_of::<libc::linger>() as libc::socklen_t)
    };
    assert_eq!(set, 0, "the linger of the server's end is set");
    drop(server);
    let mut event = libc::pollfd { fd: client.as_raw_fd(), events: libc::POLLIN, revents: 0 };
    // SAFETY: one `pollfd` that lives through the call.
    let ready = unsafe { libc::poll(&mut event, 1, 10_000) };
    assert_eq!(ready, 1, "the reset came to the client's end within ten seconds");
    client
}

#[cfg(unix)]
#[test]
fn an_answer_is_read_from_a_connection_that_the_other_end_reset_and_it_is_nothing_and_no_panic() {
    let mut client = reset_by_the_other_end();
    let said = read_answer_within(&mut client, Duration::from_secs(5));
    assert_eq!(said.status, 0, "nothing came before the reset: {said:?}");
    assert!(said.body.is_empty() && said.headers.is_empty(), "{said:?}");
}

#[test]
fn an_answer_that_came_before_a_reset_is_still_read() {
    use std::io::Write;
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port of this computer");
    let mut client = TcpStream::connect(listener.local_addr().expect("its address")).expect("this computer connects to itself");
    let (mut server, _) = listener.accept().expect("the connection is taken in");
    server.write_all(b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 4\r\n\r\nbusy").expect("the server says its say");
    // An end of file, as a door that reads what it was sent and answers does; the line is read to its end and the answer is whole.
    drop(server);
    let said = read_answer_within(&mut client, Duration::from_secs(5));
    assert_eq!((said.status, said.body.as_str()), (503, "busy"), "{said:?}");
}
