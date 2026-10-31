//! The local socket of Cursio, in one place, so that Windows can have it too (Windows milestone M1, `build113`).
//!
//! The window, the session server, the hooks of an agent in a pane and the command line all talk over ONE local socket: the name that
//! `config::socket_path()` gives. On macOS and Linux that is a Unix socket, and `Listener` and `Stream` ARE `UnixListener` and
//! `UnixStream` of the standard library: nothing in this file stands between a Unix program and its socket, and the 150 places that
//! name those two types keep naming them.
//!
//! On Windows the same two names are a LOOPBACK connection with a key (`loopback`, built from `std::net` alone). The standard library
//! of Rust 1.95 has no Unix socket that a program may use there: `std::os::windows::net::UnixStream` exists but is behind the unstable
//! feature `windows_unix_domain_sockets` (rust-lang/rust#150487; the compiler says so for `x86_64-pc-windows-msvc`), and
//! `std::os::unix` is not there at all. When it is stable the Windows side can become a thin wrapper too, and the key goes with it.
//!
//! The way it works, which is the one of the agent door in `mcp_http/access.rs` carried to the whole socket:
//! - The server listens on `127.0.0.1` at a port the system chooses (never `localhost`, never another address), makes a key of 32 random
//!   bytes, and writes the port and the key to the file that is the socket's NAME (`config::socket_path()`). That file is in the folder
//!   of the person alone, as the socket file is on Unix.
//! - A client reads the file, connects to the port and sends the key before anything else.
//! - The server reads those 32 bytes within a second and compares them in constant time. A key that is wrong, short or missing closes
//!   the connection with no word at all, and the server goes on to the next. A key that is right is let in, and from then on the
//!   connection is the plain stream of bytes that a Unix socket was: no program on either end knows the difference.
//!
//! What this keeps out and what it does not: see the transport paragraph of `report.md` of `build113`. In short, a program of another
//! account cannot read the key file (its folder is the person's own), so it is turned away at the key; a program of the SAME account can
//! read it and is let in, as the same user is let in by `same_user` on Unix. The port itself is open to every program of the computer, so
//! such a program can connect and keep a place for up to a second without a key, which Unix refuses by the mode of the socket file.

#[cfg(any(windows, test))]
use std::io;

/// On Unix these are the types of the standard library under the names that Windows has to give its own. A Unix file keeps its own
/// `use std::os::unix::net::UnixStream`, which is the same type; a line that has to change anyway (a path written out in full, where
/// no `use` can be gated) names `crate::os_socket::Stream` and means the same on both. Only the tests take `Listener` by this name.
#[cfg(unix)]
pub use std::os::unix::net::UnixStream as Stream;
#[cfg(all(unix, test))]
pub use std::os::unix::net::UnixListener as Listener;
#[cfg(windows)]
pub use loopback::{Listener, Stream};

/// What a program that holds a connection can ask of it, the same on both systems.
#[cfg(any(windows, test))]
pub trait StreamExt {
    /// Whether the program on the other end runs as the user who runs this one. On Unix the system says who it is (`peer::same_user`).
    /// On Windows there is no such number to ask for a loopback connection, and the key is the proof: a connection that was handed out
    /// has said it, and only a program that could read the file of the person's own folder knows it.
    fn peer_is_same_user(&self) -> bool;
}

/// What a program that listens can say of the place it listens at, the same on both systems.
#[cfg(any(windows, test))]
pub trait ListenerExt {
    /// The name that this listener was made at, as a person would read it: the path of the socket on Unix, and the path of the key file
    /// on Windows (its port is what that file holds).
    fn local_name(&self) -> io::Result<String>;
}

#[cfg(all(unix, test))]
impl StreamExt for Stream {
    fn peer_is_same_user(&self) -> bool {
        crate::peer::same_user(self)
    }
}

#[cfg(all(unix, test))]
impl ListenerExt for Listener {
    fn local_name(&self) -> io::Result<String> {
        let address = self.local_addr()?;
        address
            .as_pathname()
            .map(|path| path.display().to_string())
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "this socket has no name"))
    }
}

/// What the try for a turn on a file came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lock {
    /// The file is locked by this process now.
    Taken,
    /// Another process has it.
    Busy,
    /// The place does not know locks (some network disks), or the system said no in a way that waiting does not mend.
    Unknown,
}

/// Locks `file` for this process without waiting: the turn that one session server holds on its folder and that one refresh of the
/// index of sessions holds on its own. The lock belongs to the open file, so the system lets go of it when the process ends, however
/// it ends. The file is one that only holds the lock: on Windows the lock is of the whole file and the others cannot read it meanwhile.
#[cfg(unix)]
pub fn try_lock(file: &std::fs::File) -> Lock {
    use std::os::fd::AsRawFd as _;
    // SAFETY: the descriptor is owned by `file`, which is there for the whole call.
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
        return Lock::Taken;
    }
    let busy = matches!(std::io::Error::last_os_error().raw_os_error(), Some(libc::EWOULDBLOCK | libc::EINTR));
    if busy { Lock::Busy } else { Lock::Unknown }
}

/// The same on Windows: `File::try_lock` (stable since Rust 1.89), which is `LockFileEx` for the whole file.
#[cfg(windows)]
pub fn try_lock(file: &std::fs::File) -> Lock {
    match file.try_lock() {
        Ok(()) => Lock::Taken,
        Err(std::fs::TryLockError::WouldBlock) => Lock::Busy,
        Err(std::fs::TryLockError::Error(_)) => Lock::Unknown,
    }
}

/// Lets go of a lock of `try_lock` by name. Windows lets go of the lock of a file when it is closed too, but when it does depends on what it has
/// to spare, so a holder that must be free for the next try at once (the refresh of the index of sessions) says it. (On Unix the places that
/// hold a `flock` do that with their own `LOCK_UN`, which is the same thing.)
#[cfg(windows)]
pub fn unlock(file: &std::fs::File) {
    let _ = file.unlock();
}

/// The socket as loopback with a key. It is built from `std::net` alone, so that it compiles and runs on every system: it is the socket
/// on Windows, and on the other two it is only what the tests of this file run, which is how it is tried here (the Windows build
/// is only checked by the compiler on this Mac).
#[cfg(any(windows, test))]
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) mod loopback {
    use super::{ListenerExt, StreamExt};
    use std::fmt;
    use std::io::{self, Read, Write};
    use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    /// How many bytes the key has.
    pub const KEY_LEN: usize = 32;

    /// How long a connection is given to say its key. A client sends it in the same breath as it connects, so a second is a great deal; a
    /// connection that has not said it by then is let go of, and the one that is slow must not hold up the server for more.
    pub const KEY_WAIT: Duration = Duration::from_secs(1);

    /// How long a client waits for the port to answer. A port that nothing listens on is refused at once on macOS and Linux and after
    /// about two seconds on Windows (the system tries three times), which is inside this, so the kind of the error is the right one.
    const CONNECT_WITHIN: Duration = Duration::from_secs(5);

    /// What the file at the socket's name says: the version of this layout (so that a later one can be told from it), the port, the key
    /// as 64 hex digits, and the process that made it.
    const LAYOUT: u64 = 1;

    /// The 32 bytes that a program has to say to be let in. They are never shown: not by `Debug`, not in an error, not in a log.
    #[derive(Clone)]
    pub struct Key([u8; KEY_LEN]);

    impl fmt::Debug for Key {
        fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
            out.write_str("Key(..)")
        }
    }

    impl Key {
        /// A key no one can guess. The standard library draws the seeds of its hash maps from the system's own source of random bytes
        /// (`BCryptGenRandom` on Windows, `getrandom` elsewhere) once for each thread, 128 bits at a time, so a second thread is a second
        /// draw and the key has up to 256 bits that are the system's. No dependency is added for this: a call to the system's source
        /// itself would be one (`windows-sys`) or an `extern` of our own, and is a question for the owner (`report.md`, `Listed for the
        /// owner`).
        pub fn fresh() -> Key {
            use std::hash::{BuildHasher as _, Hasher as _};
            fn draw() -> [u8; 16] {
                let mut part = [0_u8; 16];
                for half in part.chunks_mut(8) {
                    let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
                    hasher.write_u32(std::process::id());
                    half.copy_from_slice(&hasher.finish().to_le_bytes());
                }
                part
            }
            // A thread that cannot be made leaves the second draw to this one, with the same 128 bits behind it: a key that is still far
            // more than anyone can try.
            let other = std::thread::Builder::new().name("socket key".into()).spawn(draw).ok().and_then(|handle| handle.join().ok());
            let (first, second) = (draw(), other.unwrap_or_else(draw));
            let mut key = [0_u8; KEY_LEN];
            key[..16].copy_from_slice(&first);
            key[16..].copy_from_slice(&second);
            Key(key)
        }

        /// The bytes, for a test that compares two keys (nothing else is given them).
        #[cfg(test)]
        pub fn bytes(&self) -> [u8; KEY_LEN] {
            self.0
        }

        /// Whether `said` is this key, taking the same time for any `said` of the same length (what differs is not found by how soon the
        /// answer comes). A `said` of another length is not the key.
        pub fn is(&self, said: &[u8]) -> bool {
            said.len() == KEY_LEN && self.0.iter().zip(said).fold(0_u8, |difference, (a, b)| difference | (a ^ b)) == 0
        }

        /// The key as 64 hex digits, for the file.
        fn hex(&self) -> String {
            self.0.iter().map(|byte| format!("{byte:02x}")).collect()
        }

        /// The key that 64 hex digits say, or none for anything else.
        fn from_hex(text: &str) -> Option<Key> {
            if text.len() != KEY_LEN * 2 || !text.is_ascii() {
                return None;
            }
            let mut bytes = [0_u8; KEY_LEN];
            for (at, byte) in bytes.iter_mut().enumerate() {
                *byte = u8::from_str_radix(&text[at * 2..at * 2 + 2], 16).ok()?;
            }
            Some(Key(bytes))
        }
    }

    /// The error for a file at the socket's name that is not what a server writes. It names the file and nothing of what it holds.
    fn not_a_key_file(path: &Path) -> io::Error {
        io::Error::new(io::ErrorKind::InvalidData, format!("{} is not the key file of a session server", path.display()))
    }

    /// The port and the key that the file at `path` holds. A file that is not there is `NotFound`, as a socket that is not there is.
    fn read_key_file(path: &Path) -> io::Result<(u16, Key)> {
        let text = std::fs::read_to_string(path).map_err(|error| match error.kind() {
            // Bytes that are not text are not a key file either.
            io::ErrorKind::InvalidData => not_a_key_file(path),
            _ => error,
        })?;
        let said: serde_json::Value = serde_json::from_str(&text).map_err(|_| not_a_key_file(path))?;
        if said.get("layout").and_then(serde_json::Value::as_u64) != Some(LAYOUT) {
            return Err(not_a_key_file(path));
        }
        let port = said
            .get("port")
            .and_then(serde_json::Value::as_u64)
            .and_then(|port| u16::try_from(port).ok())
            .filter(|port| *port != 0)
            .ok_or_else(|| not_a_key_file(path))?;
        let key = said.get("key").and_then(serde_json::Value::as_str).and_then(Key::from_hex).ok_or_else(|| not_a_key_file(path))?;
        Ok((port, key))
    }

    /// Writes the key file whole or not at all, for the person alone (`atomic_file`: no other writer of Cursio's own files is its own).
    fn write_key_file(path: &Path, port: u16, key: &Key) -> io::Result<()> {
        let text = serde_json::json!({ "layout": LAYOUT, "port": port, "key": key.hex(), "pid": std::process::id() }).to_string();
        crate::atomic_file::write(path, text.as_bytes(), crate::atomic_file::PRIVATE)
    }

    /// A server's listening place: a port on the loopback address and the key that it asks for.
    #[derive(Debug)]
    pub struct Listener {
        tcp: TcpListener,
        name: PathBuf,
        key: Key,
        /// How long a connection is given to say its key (`KEY_WAIT`; a test gives itself less).
        key_wait: Duration,
    }

    impl Listener {
        /// Listens on a port that the system chooses, and writes the port and a new key to the file at `path`, in place of what was there
        /// (a file of a server that is gone). The file is the name that clients find the server by.
        pub fn bind<P: AsRef<Path>>(path: P) -> io::Result<Listener> {
            let tcp = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
            let key = Key::fresh();
            write_key_file(path.as_ref(), tcp.local_addr()?.port(), &key)?;
            Ok(Listener { tcp, name: path.as_ref().to_path_buf(), key, key_wait: KEY_WAIT })
        }

        /// The next connection that has said the right key, with where it came from. A connection that has not, or has said another one,
        /// or has said none, is closed with no word and the next is waited for. Where the listener is not blocking, a call with no
        /// connection waiting is `WouldBlock`; a connection that is waiting is looked at to the end (a second at most) and the stream
        /// that comes out of it is blocking, as it is from a Unix listener on Linux.
        pub fn accept(&self) -> io::Result<(Stream, SocketAddr)> {
            loop {
                let (tcp, from) = self.tcp.accept()?;
                if let Some(stream) = self.let_in(tcp) {
                    return Ok((stream, from));
                }
            }
        }

        /// The connections as they come, one after another and for ever, as `UnixListener::incoming` gives them.
        pub fn incoming(&self) -> Incoming<'_> {
            Incoming { listener: self }
        }

        /// Whether `accept` waits for a connection (the default) or says `WouldBlock`.
        pub fn set_nonblocking(&self, nonblocking: bool) -> io::Result<()> {
            self.tcp.set_nonblocking(nonblocking)
        }

        /// The port that clients are sent to, for a test.
        #[cfg(test)]
        pub fn port(&self) -> u16 {
            self.tcp.local_addr().map(|address| address.port()).unwrap_or(0)
        }

        /// The listener that gives a connection less than a second to say its key, for a test that waits for one that never does.
        #[cfg(test)]
        pub fn with_key_wait(mut self, wait: Duration) -> Listener {
            self.key_wait = wait;
            self
        }

        /// Reads the key from `tcp` and compares it. None for a connection that says another, says none, ends before it has said all of it or
        /// is slow; the connection is then dropped, which closes it.
        fn let_in(&self, tcp: TcpStream) -> Option<Stream> {
            // A connection that comes out of a listener that does not block may not block either on Windows and the BSDs, and the read
            // below is meant to wait for the key.
            tcp.set_nonblocking(false).ok()?;
            let started = Instant::now();
            let mut said = [0_u8; KEY_LEN];
            let mut have = 0;
            while have < KEY_LEN {
                let left = self.key_wait.checked_sub(started.elapsed())?;
                // A timeout of nothing is an error and not no wait.
                tcp.set_read_timeout(Some(left.max(Duration::from_millis(1)))).ok()?;
                match (&tcp).read(&mut said[have..]) {
                    Ok(0) => return None,
                    Ok(count) => have += count,
                    Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                    Err(_) => return None,
                }
            }
            if !self.key.is(&said) {
                return None;
            }
            tcp.set_read_timeout(None).ok()?;
            tcp.set_nodelay(true).ok()?;
            Some(Stream { tcp })
        }
    }

    impl ListenerExt for Listener {
        fn local_name(&self) -> io::Result<String> {
            Ok(self.name.display().to_string())
        }
    }

    /// The connections of a listener, as they come.
    pub struct Incoming<'a> {
        listener: &'a Listener,
    }

    impl Iterator for Incoming<'_> {
        type Item = io::Result<Stream>;

        fn next(&mut self) -> Option<io::Result<Stream>> {
            Some(self.listener.accept().map(|(stream, _)| stream))
        }
    }

    /// One end of a connection that has said the key (or is about to, for a client that has just connected).
    #[derive(Debug)]
    pub struct Stream {
        tcp: TcpStream,
    }

    impl Stream {
        /// Connects to the server whose key file is at `path` and says the key. A file that is not there is `NotFound`; a file that is
        /// not a key file is `InvalidData`; a port that nothing listens on (a file that a server left when it was killed) is
        /// `ConnectionRefused`: the three are what a Unix socket says, and the callers that start a server look at those kinds.
        pub fn connect<P: AsRef<Path>>(path: P) -> io::Result<Stream> {
            let (port, key) = read_key_file(path.as_ref())?;
            let tcp = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, port)), CONNECT_WITHIN)?;
            tcp.set_nodelay(true)?;
            (&tcp).write_all(&key.0)?;
            Ok(Stream { tcp })
        }

        /// Two ends of one connection that no key is asked of, for a program that talks to itself (the server that runs in the window's own
        /// process): made on the loopback address with a port of the system's choosing, and only the connection that this call made is taken
        /// in, whatever else may have come to the port between the two steps.
        pub fn pair() -> io::Result<(Stream, Stream)> {
            let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
            let ours = TcpStream::connect(listener.local_addr()?)?;
            let wanted = ours.local_addr()?;
            loop {
                let (theirs, from) = listener.accept()?;
                if from == wanted {
                    ours.set_nodelay(true)?;
                    theirs.set_nodelay(true)?;
                    return Ok((Stream { tcp: ours }, Stream { tcp: theirs }));
                }
            }
        }

        /// Another handle to the same connection.
        pub fn try_clone(&self) -> io::Result<Stream> {
            Ok(Stream { tcp: self.tcp.try_clone()? })
        }

        /// How long a read waits for bytes (`None` is for ever).
        pub fn set_read_timeout(&self, wait: Option<Duration>) -> io::Result<()> {
            self.tcp.set_read_timeout(wait)
        }

        /// How long a write waits for room (`None` is for ever).
        pub fn set_write_timeout(&self, wait: Option<Duration>) -> io::Result<()> {
            self.tcp.set_write_timeout(wait)
        }

        /// Whether a read or a write that cannot go on says `WouldBlock` at once.
        pub fn set_nonblocking(&self, nonblocking: bool) -> io::Result<()> {
            self.tcp.set_nonblocking(nonblocking)
        }

        /// Ends the reading, the writing or both, for every handle of the connection.
        pub fn shutdown(&self, how: Shutdown) -> io::Result<()> {
            self.tcp.shutdown(how)
        }
    }

    impl StreamExt for Stream {
        fn peer_is_same_user(&self) -> bool {
            // The other end is a program of this computer by the address it is on; that it knows the key is why it is the same account.
            self.tcp.peer_addr().is_ok_and(|address| address.ip().is_loopback())
        }
    }

    impl Stream {
        /// `StreamExt::peer_is_same_user`, for a caller that has not the trait in scope (the Windows twin of `peer::same_user`).
        pub fn peer_is_same_user(&self) -> bool {
            StreamExt::peer_is_same_user(self)
        }
    }

    impl Read for Stream {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.tcp.read(buf)
        }
    }

    impl Read for &Stream {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            (&self.tcp).read(buf)
        }
    }

    impl Write for Stream {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.tcp.write(buf)
        }

        fn flush(&mut self) -> io::Result<()> {
            self.tcp.flush()
        }
    }

    impl Write for &Stream {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            (&self.tcp).write(buf)
        }

        fn flush(&mut self) -> io::Result<()> {
            (&self.tcp).flush()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::loopback::{self, KEY_LEN};
    use super::*;
    use crate::testkit::scratch::Scratch;
    use std::io::{Read, Write};
    use std::net::{Shutdown, TcpStream};
    use std::time::{Duration, Instant};

    /// A listener at `name`, or none where the place does not let a program listen (said as `SKIPPED`, as the tests of `peer` do).
    fn bound(name: &std::path::Path) -> Option<loopback::Listener> {
        match loopback::Listener::bind(name) {
            Ok(listener) => Some(listener),
            Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
                println!("SKIPPED: this place does not let a program listen on a port ({error})");
                None
            }
            other => Some(other.expect("a listener can be made in a test's folder")),
        }
    }

    /// The port and the key of the file a listener wrote, as a program that wants to cheat would read them.
    fn read_file(path: &std::path::Path) -> (u16, String) {
        let said: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        (said["port"].as_u64().unwrap() as u16, said["key"].as_str().unwrap().to_string())
    }

    /// What a raw connection to the port is told after it said `first`: the bytes that come before it is closed (none is what is wanted).
    fn what_comes_back(port: u16, first: &[u8]) -> Vec<u8> {
        let mut tcp = TcpStream::connect((std::net::Ipv4Addr::LOCALHOST, port)).unwrap();
        tcp.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        // A write to a connection that the server has closed already may fail: the close is the answer then.
        let _ = tcp.write_all(first);
        let mut got = Vec::new();
        // A reset is a close too.
        let _ = tcp.read_to_end(&mut got);
        got
    }

    #[test]
    fn a_client_with_the_right_key_is_let_in_and_the_stream_is_the_plain_bytes_of_a_socket() {
        let scratch = Scratch::new("os-socket-right");
        let name = scratch.create().join("server.json");
        let Some(listener) = bound(&name) else { return };
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            assert!(loopback::Stream::peer_is_same_user(&stream), "a connection that said the key is the same user's");
            let mut said = [0_u8; 5];
            stream.read_exact(&mut said).unwrap();
            assert_eq!(&said, b"hello");
            stream.write_all(b"world").unwrap();
        });
        let mut client = loopback::Stream::connect(&name).unwrap();
        client.write_all(b"hello").unwrap();
        let mut answer = [0_u8; 5];
        client.read_exact(&mut answer).unwrap();
        assert_eq!(&answer, b"world");
        server.join().unwrap();
    }

    #[test]
    fn the_key_file_is_for_the_person_alone_and_says_the_port_and_a_key_of_32_bytes() {
        let scratch = Scratch::new("os-socket-file");
        let name = scratch.create().join("server.json");
        let Some(listener) = bound(&name) else { return };
        let (port, key) = read_file(&name);
        assert_eq!(port, listener.port());
        assert_eq!(key.len(), KEY_LEN * 2);
        assert!(key.bytes().all(|byte| byte.is_ascii_hexdigit()));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            assert_eq!(std::fs::metadata(&name).unwrap().permissions().mode() & 0o777, 0o600, "the person alone reads the key");
        }
        assert_eq!(listener.local_name().unwrap(), name.display().to_string());
    }

    #[test]
    fn a_wrong_key_is_closed_with_no_word_and_the_server_goes_on_to_the_next() {
        let scratch = Scratch::new("os-socket-wrong");
        let name = scratch.create().join("server.json");
        let Some(listener) = bound(&name) else { return };
        let port = listener.port();
        let server = std::thread::spawn(move || {
            // The wrong ones are never handed out: the first stream that comes out is the right client's.
            let (mut stream, _) = listener.accept().unwrap();
            let mut said = [0_u8; 3];
            stream.read_exact(&mut said).unwrap();
            said
        });
        assert!(what_comes_back(port, &[7_u8; KEY_LEN]).is_empty(), "a wrong key is told nothing");
        // The right key with one bit changed is wrong too.
        let (_, hex) = read_file(&name);
        let mut changed: Vec<u8> = (0..KEY_LEN).map(|at| u8::from_str_radix(&hex[at * 2..at * 2 + 2], 16).unwrap()).collect();
        changed[KEY_LEN - 1] ^= 1;
        assert!(what_comes_back(port, &changed).is_empty(), "a key that is one bit off is told nothing");
        assert!(what_comes_back(port, &[1_u8; 5]).is_empty(), "a short key is told nothing");
        let mut client = loopback::Stream::connect(&name).unwrap();
        client.write_all(b"abc").unwrap();
        assert_eq!(&server.join().unwrap(), b"abc");
    }

    #[test]
    fn an_empty_key_is_closed_and_so_is_a_connection_that_says_nothing_for_too_long() {
        let scratch = Scratch::new("os-socket-empty");
        let name = scratch.create().join("server.json");
        let Some(listener) = bound(&name) else { return };
        let listener = listener.with_key_wait(Duration::from_millis(300));
        let port = listener.port();
        let server = std::thread::spawn(move || listener.accept().map(|_| ()).is_ok());
        // Says nothing and closes: nothing comes back, and the server has not been given a stream.
        let mut tcp = TcpStream::connect((std::net::Ipv4Addr::LOCALHOST, port)).unwrap();
        tcp.shutdown(Shutdown::Write).unwrap();
        tcp.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        let mut got = Vec::new();
        let _ = tcp.read_to_end(&mut got);
        assert!(got.is_empty());
        // Says nothing and keeps the connection: it is let go of after the wait, not held for ever.
        let began = Instant::now();
        let mut silent = TcpStream::connect((std::net::Ipv4Addr::LOCALHOST, port)).unwrap();
        silent.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        let mut got = Vec::new();
        let _ = silent.read_to_end(&mut got);
        assert!(got.is_empty());
        assert!(began.elapsed() < Duration::from_secs(5), "the silent one was let go of after the wait: {:?}", began.elapsed());
        // The server is still there for a right client.
        let _client = loopback::Stream::connect(&name).unwrap();
        assert!(server.join().unwrap());
    }

    #[test]
    fn two_clients_at_once_are_both_served() {
        let scratch = Scratch::new("os-socket-two");
        let name = scratch.create().join("server.json");
        let Some(listener) = bound(&name) else { return };
        let server = std::thread::spawn(move || {
            let mut handlers = Vec::new();
            for stream in listener.incoming().take(2) {
                let mut stream = stream.unwrap();
                handlers.push(std::thread::spawn(move || {
                    let mut one = [0_u8; 1];
                    stream.read_exact(&mut one).unwrap();
                    stream.write_all(&[one[0] + 1]).unwrap();
                }));
            }
            handlers.into_iter().for_each(|handler| handler.join().unwrap());
        });
        let clients: Vec<_> = [10_u8, 20]
            .into_iter()
            .map(|number| {
                let name = name.clone();
                std::thread::spawn(move || {
                    let mut client = loopback::Stream::connect(&name).unwrap();
                    client.write_all(&[number]).unwrap();
                    let mut answer = [0_u8; 1];
                    client.read_exact(&mut answer).unwrap();
                    answer[0]
                })
            })
            .collect();
        let answers: Vec<u8> = clients.into_iter().map(|client| client.join().unwrap()).collect();
        assert_eq!(answers, vec![11, 21]);
        server.join().unwrap();
    }

    #[test]
    fn a_clone_a_timeout_and_a_shutdown_work_as_they_do_on_a_unix_socket() {
        let scratch = Scratch::new("os-socket-methods");
        let name = scratch.create().join("server.json");
        let Some(listener) = bound(&name) else { return };
        let client = loopback::Stream::connect(&name).unwrap();
        let (mut served, _) = listener.accept().unwrap();
        let mut copy = client.try_clone().unwrap();
        // A read with a timeout and nothing to read is a timeout, on the clone as on the first.
        client.set_read_timeout(Some(Duration::from_millis(50))).unwrap();
        client.set_write_timeout(Some(Duration::from_secs(5))).unwrap();
        let mut one = [0_u8; 1];
        let error = (&copy).read(&mut one).unwrap_err();
        assert!(matches!(error.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut), "{error:?}");
        // What is written on the clone is read at the other end; what is written there is read on the first.
        copy.write_all(b"x").unwrap();
        served.read_exact(&mut one).unwrap();
        served.write_all(b"y").unwrap();
        client.set_read_timeout(None).unwrap();
        (&client).read_exact(&mut one).unwrap();
        assert_eq!(&one, b"y");
        // A shutdown of one handle ends the connection for the other end, which reads the end of the stream.
        client.shutdown(Shutdown::Both).unwrap();
        assert_eq!(served.read(&mut one).unwrap(), 0);
        // A listener that does not block says so when nothing waits, and a stream out of a connection that waited blocks.
        listener.set_nonblocking(true).unwrap();
        assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
        let late = loopback::Stream::connect(&name).unwrap();
        let mut got = None;
        for _ in 0..200 {
            match listener.accept() {
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(10)),
                other => {
                    got = Some(other.expect("a connection that waits is handed out or not yet").0);
                    break;
                }
            }
        }
        let got = got.expect("the connection that waited is handed out");
        late.set_nonblocking(true).unwrap();
        got.set_read_timeout(Some(Duration::from_millis(50))).unwrap();
        assert!(loopback::Stream::peer_is_same_user(&got));
    }

    #[test]
    fn a_pair_is_two_ends_of_one_connection() {
        let (mut a, mut b) = loopback::Stream::pair().unwrap();
        a.write_all(b"ping").unwrap();
        let mut got = [0_u8; 4];
        b.read_exact(&mut got).unwrap();
        assert_eq!(&got, b"ping");
        b.write_all(b"pong").unwrap();
        a.read_exact(&mut got).unwrap();
        assert_eq!(&got, b"pong");
        drop(b);
        assert_eq!(a.read(&mut got).unwrap(), 0, "the end that is dropped is the end of the stream");
    }

    #[test]
    fn the_errors_of_a_connect_are_the_kinds_that_the_callers_that_start_a_server_look_at() {
        let scratch = Scratch::new("os-socket-errors");
        let dir = scratch.create();
        let name = dir.join("server.json");
        assert_eq!(loopback::Stream::connect(&name).unwrap_err().kind(), std::io::ErrorKind::NotFound, "no file is no server");
        std::fs::write(&name, b"not json").unwrap();
        let error = loopback::Stream::connect(&name).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
        assert!(error.to_string().contains("server.json"), "{error}");
        // A file that a server left behind: its port answers nobody now.
        let Some(listener) = bound(&name) else { return };
        let (_, key) = read_file(&name);
        drop(listener);
        let error = loopback::Stream::connect(&name).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::ConnectionRefused, "{error:?}");
        assert!(!error.to_string().contains(&key), "the key is never in the words of an error");
        // A key file that is cut short or has a port of no use is not one.
        for bad in [r#"{"layout":1,"port":0,"key":"00"}"#, r#"{"layout":2,"port":9,"key":"ab"}"#, r#"{"port":9}"#, "[]", ""] {
            std::fs::write(&name, bad).unwrap();
            assert_eq!(loopback::Stream::connect(&name).unwrap_err().kind(), std::io::ErrorKind::InvalidData, "{bad}");
        }
    }

    #[test]
    fn a_key_is_never_shown_and_two_keys_are_not_the_same() {
        let (one, two) = (loopback::Key::fresh(), loopback::Key::fresh());
        assert_eq!(format!("{one:?}"), "Key(..)");
        let scratch = Scratch::new("os-socket-debug");
        let name = scratch.create().join("server.json");
        let Some(listener) = bound(&name) else { return };
        let shown = format!("{listener:?}");
        assert!(shown.contains("Key(..)"), "a listener shows no key: {shown}");
        let (_, hex) = read_file(&name);
        assert!(!shown.contains(&hex));
        assert!(!one.is(&[0_u8; KEY_LEN]) && !two.is(&[0_u8; KEY_LEN]), "a key is not all zeros");
        assert_ne!(one.bytes(), two.bytes(), "two draws differ");
        assert_ne!(&one.bytes()[..16], &one.bytes()[16..], "the two halves of a key are two draws");
        assert!(one.is(&one.bytes()), "a key is itself");
        assert!(!one.is(&one.bytes()[..KEY_LEN - 1]) && !one.is(&[]) && !one.is(&[0_u8; KEY_LEN + 1]), "no other length is a key");
    }

    #[cfg(unix)]
    #[test]
    fn on_unix_the_socket_is_the_one_of_the_standard_library_and_knows_its_peer_and_its_name() {
        let scratch = Scratch::new("os-socket-unix");
        let name = scratch.create().join("s.sock");
        let listener = match crate::peer::bind_private(&name) {
            Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
                println!("SKIPPED: this place does not let a program listen on a socket ({error})");
                return;
            }
            other => other.expect("a socket can be made in a test's folder"),
        };
        let client = Stream::connect(&name).unwrap();
        let (served, _) = listener.accept().unwrap();
        assert!(client.peer_is_same_user() && served.peer_is_same_user());
        assert_eq!(listener.local_name().unwrap(), name.display().to_string());
        let (mut a, mut b) = Stream::pair().unwrap();
        a.write_all(b"u").unwrap();
        let mut one = [0_u8; 1];
        b.read_exact(&mut one).unwrap();
        assert_eq!(&one, b"u");
    }

    #[test]
    fn a_turn_on_a_file_is_taken_by_one_and_busy_for_the_next_and_free_when_its_holder_lets_go() {
        let scratch = Scratch::new("os-socket-lock");
        let path = scratch.create().join("turn.lock");
        let open = || std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(&path).unwrap();
        let (first, second) = (open(), open());
        assert_eq!(try_lock(&first), Lock::Taken);
        assert_eq!(try_lock(&second), Lock::Busy, "the second has to wait for the first");
        // Closing the file lets go of the lock at once on Unix; Windows is told by name, as `session_index` does it.
        #[cfg(windows)]
        unlock(&first);
        drop(first);
        assert_eq!(try_lock(&second), Lock::Taken, "a turn that its holder let go of is free");
    }

    /// The text of this file above its tests, without its comment lines: what the two claims below are read from. (`inbound_doors_tests` leaves
    /// this file to them: it is the listener that every door is given on Windows, so it cannot ask `peer::same_user` and is shut by the key.)
    fn the_code_of_the_seam() -> String {
        let text = include_str!("os_socket.rs");
        let end = text.find("#[cfg(test)]\nmod tests {").expect("the tests are the end of the file");
        text[..end].lines().filter(|line| !line.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn the_seam_listens_on_the_loopback_address_and_a_port_of_the_systems_pick_and_on_nothing_wider() {
        let code = the_code_of_the_seam();
        let binds = code.matches("TcpListener::bind(").count();
        assert!(binds >= 2, "the seam no longer listens on a port of its own: this test is out of date");
        assert_eq!(
            code.matches("TcpListener::bind((Ipv4Addr::LOCALHOST, 0))").count(),
            binds,
            "a port is listened on at an address that is not the loopback one, or at a port that was chosen by us"
        );
        for wide in ["0.0.0.0", "UNSPECIFIED", "Ipv6Addr", "\"localhost\"", "UnixListener::bind("] {
            assert!(!code.contains(wide), "the seam names `{wide}`: the way in must be the loopback address by its number and nothing wider");
        }
    }

    #[test]
    fn a_stream_comes_out_of_a_listener_only_after_its_key_was_compared_and_the_key_is_written_in_one_place_for_the_person_alone() {
        let code = the_code_of_the_seam();
        let at = |word: &str| {
            assert!(code.contains(word), "the seam no longer has `{word}`");
            code.find(word).unwrap_or(0)
        };
        // `accept` takes what `let_in` gives, and `let_in` compares the key whole, in the time of the length, before it makes a stream.
        assert!(code[at("pub fn accept(")..at("pub fn incoming(")].contains("self.let_in(tcp)"), "accept hands out a stream that `let_in` did not look at");
        let let_in = &code[at("fn let_in(")..at("impl ListenerExt for Listener")];
        assert!(let_in.find("self.key.is(&said)").unwrap() < let_in.find("Some(Stream { tcp })").unwrap(), "the key is compared after the stream is made");
        assert_eq!(
            code.matches("Stream { tcp }").count(),
            2,
            "a stream is made in a new place: the two are `let_in`, after the key, and `connect`, a client's own; read it, and say here how it is shut"
        );
        // The key is shown by no one (`Debug` says `Key(..)`, nothing else prints it), and put in words in ONE line: the one that writes the file.
        assert!(code.contains("#[derive(Clone)]\n    pub struct Key"), "the key takes a `derive` that may show it");
        assert_eq!(code.matches("key.hex()").count(), 1, "the key is put in words in more than the one line that writes its file");
        assert!(code.contains("crate::atomic_file::write(path, text.as_bytes(), crate::atomic_file::PRIVATE)"), "the key file is not written for the person alone");
    }
}
