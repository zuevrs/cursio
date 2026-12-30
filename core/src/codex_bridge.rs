//! Codex's chat on the shared server, so that a pane goes from its own screen to a chat at once.
//!
//! Since Codex 0.157 every `codex` screen runs its sessions on one shared background server (the daemon), and the daemon
//! keeps a session loaded, with the lock on its file held, for about a minute after the last screen is gone. The chat
//! of Codex is the adapter of the ACP registry (`@agentclientprotocol/codex-acp`), and the adapter starts a server of
//! its own (`$CODEX_PATH app-server`, JSON lines on its output and input) whose `thread/resume` has to take that
//! lock: it waits out the minute (see `acp::engine::held_by_another`).
//!
//! The protocol of the server lets a second client join a thread that is loaded (`thread/resume`: "if thread_id
//! identifies a running thread, app-server rejoins that thread"), and the daemon is the one process that holds the
//! lock, so there is nothing to wait for if the adapter's server is the daemon. Two commands do that, and the adapter
//! itself, with everything it does for a chat (models, modes, approvals, changes to files), stays as it is:
//!
//! - `cursio codex-bridge --resume ID -- ADAPTER...` is what `cursio acp` runs in the place of the adapter for a
//!   session that is gone back to (`wrap`). It asks the daemon whether it holds ID. If it does, the adapter is run
//!   with `CODEX_PATH` set to this program; if it does not (it is not loaded, there is no daemon, nothing answers in
//!   time), the adapter is run exactly as it always was.
//! - `cursio app-server` is what the adapter then starts in the place of `codex app-server`: its input and output are
//!   the same messages, carried to and from the daemon through `codex app-server proxy`.
//!
//! The daemon's control socket speaks WebSocket (an HTTP upgrade, then one JSON message in a text frame), and the
//! proxy hands the bytes on as they are, so the WebSocket here is the client's half of it. `CURSIO_CODEX_PROXY=lines`
//! says that the proxy speaks JSON lines instead.
//!
//! Neither command may start, install or wake anything: they only ever ask a server that is already running, and
//! `codex app-server proxy` left to itself starts one (and installs a copy of Codex to start it from) when there is
//! none. So they look for the control socket themselves (`find_socket`), connect to it and let go, and only then run
//! `codex app-server proxy --sock PATH` with exactly that path, which leaves the proxy nothing to look for and nothing
//! to start. With no socket, a socket that refuses or a stale file, `codex` is not run at all: the answer is "not
//! held" and the adapter is run as it always was. `cursio app-server` does the same, and exits with an error when the
//! socket is gone by then. `CURSIO_CODEX_SOCK` names the socket outright; the bridge sets it for the relay, so that
//! both go to the one it found.
//!
//! On Windows the socket is the Unix socket of Windows that Codex keeps in its home (`%CODEX_HOME%\app-server-control\app-server-control.sock`, and in no other place: there is no
//! `/tmp` there), and the connection that looks at it is the system's own (`afunix`); the proxy, and everything after it, is as on a Unix.

#[cfg(unix)]
use crate::sha256;
use serde_json::{json, Value};
use std::ffi::OsString;
use std::io::{self, BufRead, Read, Write};
#[cfg(unix)]
use crate::os_fs::OsStrExt;
#[cfg(unix)]
use crate::os_fs::{FileTypeExt, MetadataExt};
#[cfg(unix)]
use std::os::unix::net::UnixStream;
#[cfg(unix)]
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
// Where the standard library has no Unix socket the same name is the loopback socket with a key (`os_socket`).
#[cfg(windows)]
use crate::os_socket::Stream as UnixStream;
// What a Unix socket of Windows is looked at with: a connection that is let go of at once (`connects`).
#[cfg(windows)]
mod afunix;

/// How long the daemon is given to answer the upgrade of a connection.
const UPGRADE_WITHIN: Duration = Duration::from_secs(4);
/// How long all the asking may take before the chat goes the way it always went.
const ASK_WITHIN: Duration = Duration::from_secs(8);
/// How long a socket is given to take a connection: one that is there answers at once, and one that does not is not
/// waited for.
const CONNECT_WITHIN: Duration = Duration::from_secs(2);
/// How long the proxy is given to end by itself once its input is closed, before it is killed.
const END_WITHIN: Duration = Duration::from_millis(500);
/// The most that a line from a proxy speaking lines may grow to before it is cut off.
const MOST_IN_A_LINE: usize = 16 << 20;
/// How long a client of the steering socket is given to send its line: `cursio acp` sends it the moment it connects.
const STEER_LINE_WITHIN: Duration = Duration::from_secs(2);

/// Adapter and steering inputs stay separate from the private voice controls.
mod live;
mod owner;
pub mod presets;
pub use owner::{ConfirmedThread, confirmed_thread, refresh_catalog};

/// The pinned adapter passes this option to each private Thread. Never read or replace a supplied override.
pub fn catalog_config(command: &mut Command, own: &dyn Fn(&str) -> bool) {
    if !own("CODEX_CONFIG") && !command.get_envs().any(|(key, _)| key == "CODEX_CONFIG") {
        command.env("CODEX_CONFIG", r#"{"features":{"mcp_tool_list_changed":true}}"#);
    }
}

/// A fresh correlation id for one read. It never grants authority.
pub fn thread_request() -> Option<String> {
    owner::nonce()
}
#[cfg(any(target_os = "macos", windows))]
pub mod subscription;

// ---- WebSocket, the client's half --------------------------------------------------------------

pub mod ws {
    pub const TEXT: u8 = 0x1;
    pub const CLOSE: u8 = 0x8;
    pub const PONG: u8 = 0xA;

    /// The most that a frame may say it holds: a thread read in full is large, a lie about the size is not believed.
    const MOST_IN_A_FRAME: u64 = 512 << 20;
    pub const MOST_IN_A_MESSAGE: usize = 64 << 20;
    const MOST_IN_A_HEAD: usize = 16 << 10;

    /// What turns the connection to the control socket into a WebSocket. The key is the one in RFC 6455: the server
    /// only hashes it, and nothing here checks what it answers with (it is a socket of this user's, in a folder of
    /// this user's).
    pub fn upgrade_request() -> &'static str {
        "GET / HTTP/1.1\r\nHost: localhost\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
         Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n"
    }

    /// Four bytes to hide a frame behind (a client must; nothing depends on their being hard to guess).
    pub fn mask() -> [u8; 4] {
        use std::sync::atomic::{AtomicU64, Ordering};
        static STATE: AtomicU64 = AtomicU64::new(0);
        let mut x = STATE.load(Ordering::Relaxed);
        if x == 0 {
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(1, |since| since.as_nanos() as u64);
            x = nanos ^ (u64::from(std::process::id()) << 32) | 1;
        }
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        STATE.store(x, Ordering::Relaxed);
        ((x >> 16) as u32).to_le_bytes()
    }

    /// A whole frame, from the client: always masked.
    pub fn encode(opcode: u8, payload: &[u8], mask: [u8; 4]) -> Vec<u8> {
        let mut out = Vec::with_capacity(payload.len() + 14);
        out.push(0x80 | opcode);
        match payload.len() {
            n if n < 126 => out.push(0x80 | n as u8),
            n if n <= 0xffff => {
                out.push(0x80 | 126);
                out.extend((n as u16).to_be_bytes());
            }
            n => {
                out.push(0x80 | 127);
                out.extend((n as u64).to_be_bytes());
            }
        }
        out.extend(mask);
        out.extend(payload.iter().enumerate().map(|(at, byte)| byte ^ mask[at % 4]));
        out
    }

    /// A frame that was cut from the front of some bytes: whether it ends its message, its opcode, what it carries,
    /// and how many bytes it took.
    pub type Cut = (bool, u8, Vec<u8>, usize);

    /// One frame from the front of some bytes: `None` when it is not all there yet.
    pub fn frame(bytes: &[u8]) -> Result<Option<Cut>, String> {
        if bytes.len() < 2 {
            return Ok(None);
        }
        let (fin, opcode, masked) = (bytes[0] & 0x80 != 0, bytes[0] & 0x0f, bytes[1] & 0x80 != 0);
        let (len, mut at) = match bytes[1] & 0x7f {
            126 if bytes.len() >= 4 => (u64::from(u16::from_be_bytes([bytes[2], bytes[3]])), 4),
            127 if bytes.len() >= 10 => (u64::from_be_bytes(bytes[2..10].try_into().expect("eight bytes")), 10),
            126 | 127 => return Ok(None),
            short => (u64::from(short), 2),
        };
        if len > MOST_IN_A_FRAME {
            return Err(format!("a frame of {len} bytes is more than is taken"));
        }
        let mask = if masked {
            if bytes.len() < at + 4 {
                return Ok(None);
            }
            at += 4;
            Some([bytes[at - 4], bytes[at - 3], bytes[at - 2], bytes[at - 1]])
        } else {
            None
        };
        let end = at + len as usize;
        if bytes.len() < end {
            return Ok(None);
        }
        let mut payload = bytes[at..end].to_vec();
        if let Some(mask) = mask {
            payload.iter_mut().enumerate().for_each(|(i, byte)| *byte ^= mask[i % 4]);
        }
        Ok(Some((fin, opcode, payload, end)))
    }

    #[derive(Debug, PartialEq)]
    pub enum Event {
        /// The server upgraded the connection.
        Ready,
        Message(String),
        Ping(Vec<u8>),
        Close,
    }

    /// What the server says, in whatever pieces it comes: the answer to the upgrade, then frames.
    #[derive(Default)]
    pub struct Decoder {
        upgraded: bool,
        buffer: Vec<u8>,
        partial: Vec<u8>,
    }

    impl Decoder {
        pub fn push(&mut self, bytes: &[u8]) -> Result<Vec<Event>, String> {
            self.buffer.extend_from_slice(bytes);
            let mut events = Vec::new();
            let mut at = 0;
            if !self.upgraded {
                let Some(end) = self.buffer.windows(4).position(|window| window == b"\r\n\r\n") else {
                    if self.buffer.len() > MOST_IN_A_HEAD {
                        return Err("the answer to the upgrade does not end".to_string());
                    }
                    return Ok(events);
                };
                let head = String::from_utf8_lossy(&self.buffer[..end]).into_owned();
                let status = head.lines().next().unwrap_or_default();
                if status.split_whitespace().nth(1) != Some("101") {
                    let said = crate::graphemes::head(status, 120);
                    return Err(format!("the control socket did not take the upgrade to WebSocket: {said}"));
                }
                self.upgraded = true;
                at = end + 4;
                events.push(Event::Ready);
            }
            while let Some((fin, opcode, payload, used)) = frame(&self.buffer[at..])? {
                at += used;
                match opcode {
                    0x0..=0x2 => {
                        if opcode != 0 {
                            self.partial.clear();
                        }
                        if self.partial.len() + payload.len() > MOST_IN_A_MESSAGE {
                            return Err("a message from the Codex server is larger than is taken".to_string());
                        }
                        self.partial.extend(payload);
                        if fin {
                            let text = String::from_utf8(std::mem::take(&mut self.partial))
                                .map_err(|_| "a message that is not text".to_string())?;
                            events.push(Event::Message(text));
                        }
                    }
                    0x8 => {
                        events.push(Event::Close);
                        break;
                    }
                    0x9 => events.push(Event::Ping(payload)),
                    0xA => {}
                    other => return Err(format!("a frame of kind {other:#x} was not expected")),
                }
            }
            self.buffer.drain(..at);
            Ok(events)
        }
    }
}

// ---- the connection to the daemon -------------------------------------------------------------

/// How the proxy's bytes are framed: the daemon's WebSocket, or (if the proxy turns out to do that itself) lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Framing {
    Socket,
    Lines,
}

fn framing_from_env() -> Framing {
    match std::env::var("CURSIO_CODEX_PROXY").as_deref() {
        Ok("lines") => Framing::Lines,
        _ => Framing::Socket,
    }
}

/// What comes in from the daemon.
#[derive(Debug)]
enum Incoming {
    Ready,
    Message(String),
    /// The daemon ended the connection, with what it said when that was not an orderly close.
    Closed(Option<String>),
}

/// What a message to the daemon is written to, from any thread.
#[derive(Clone)]
struct Out {
    /// `None` once the connection is let go of: the thread that listens holds a copy of this until the proxy's output
    /// ends, so it is dropping the writer itself, and not the copies, that closes the proxy's input.
    writer: Arc<Mutex<Option<Box<dyn Write + Send>>>>,
    framing: Framing,
}

impl Out {
    fn write(&self, bytes: &[u8]) -> io::Result<()> {
        let mut writer = self.writer.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let writer = writer.as_mut().ok_or_else(|| io::Error::from(io::ErrorKind::BrokenPipe))?;
        writer.write_all(bytes)?;
        writer.flush()
    }

    fn send(&self, text: &str) -> io::Result<()> {
        match self.framing {
            Framing::Socket => self.write(&ws::encode(ws::TEXT, text.as_bytes(), ws::mask())),
            Framing::Lines => self.write(format!("{text}\n").as_bytes()),
        }
    }

    /// Lets go of the proxy's input: the proxy ends when its input does, and it is that, and not a signal, that ends
    /// whatever the proxy started in its turn (the `codex` of an npm install is a program that runs the real one).
    fn let_go(&self) {
        self.writer.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).take();
    }

    /// Says goodbye the way each framing does it (a close frame, or only the end of the input) and lets go.
    fn close(&self) {
        if self.framing == Framing::Socket {
            let _ = self.write(&ws::encode(ws::CLOSE, &1000u16.to_be_bytes(), ws::mask()));
        }
        self.let_go();
    }
}

/// The proxy, for as long as the connection is wanted. Nothing it was run for outlives it: it is given a moment to end
/// by itself once its input is closed (`Link` closes that first), and is killed and waited for if it does not.
struct Proxy(Option<Child>);

impl Drop for Proxy {
    fn drop(&mut self) {
        let Some(mut child) = self.0.take() else { return };
        let until = Instant::now() + END_WITHIN;
        while matches!(child.try_wait(), Ok(None)) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        let _ = child.kill();
        let _ = child.wait();
    }
}

struct Link {
    out: Out,
    incoming: Receiver<Incoming>,
    /// A way into `incoming` for what is not the daemon: the end of the adapter wakes the relay that waits for the daemon's next word (`Incoming::Ready`).
    knock: Sender<Incoming>,
    _proxy: Proxy,
}

impl Drop for Link {
    /// A connection that is let go of says goodbye to the daemon, which lets go of what it has for it.
    fn drop(&mut self) {
        self.out.close();
    }
}

/// Reads what the daemon says, on a thread of its own, and tells it as `Incoming`.
fn listen(mut reader: impl Read + Send + 'static, out: Out, tx: Sender<Incoming>) -> io::Result<()> {
    std::thread::Builder::new().name("codex link".into()).spawn(move || {
        let mut decoder = ws::Decoder::default();
        let mut rest = Vec::new();
        let mut chunk = vec![0u8; 64 << 10];
        let ended = |why: Option<String>| {
            let _ = tx.send(Incoming::Closed(why));
        };
        loop {
            let n = match reader.read(&mut chunk) {
                Ok(0) => return ended(Some("the connection to the Codex server ended".to_string())),
                Ok(n) => n,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return ended(Some(format!("reading from the Codex server: {}", crate::io_words::why(&error)))),
            };
            if out.framing == Framing::Lines {
                // What is in `rest` already has no line end in it, so only the new bytes are looked through: a line that is
                // long would otherwise be gone over again at every read.
                let mut from = rest.len();
                rest.extend_from_slice(&chunk[..n]);
                while let Some(at) = rest[from..].iter().position(|byte| *byte == b'\n') {
                    let end = from + at;
                    if end > MOST_IN_A_LINE {
                        return ended(Some("a line from the Codex server is longer than is taken".to_string()));
                    }
                    let line: Vec<u8> = rest.drain(..=end).collect();
                    let line = String::from_utf8_lossy(&line).trim().to_string();
                    if !line.is_empty() && tx.send(Incoming::Message(line)).is_err() {
                        return;
                    }
                    from = 0;
                }
                if rest.len() > MOST_IN_A_LINE {
                    return ended(Some("a line from the Codex server is longer than is taken".to_string()));
                }
                continue;
            }
            match decoder.push(&chunk[..n]) {
                Err(why) => return ended(Some(why)),
                Ok(events) => {
                    for event in events {
                        let sent = match event {
                            ws::Event::Ready => tx.send(Incoming::Ready),
                            ws::Event::Message(text) => tx.send(Incoming::Message(text)),
                            ws::Event::Ping(payload) => {
                                let _ = out.write(&ws::encode(ws::PONG, &payload, ws::mask()));
                                Ok(())
                            }
                            ws::Event::Close => return ended(None),
                        };
                        if sent.is_err() {
                            return;
                        }
                    }
                }
            }
        }
    })?;
    Ok(())
}

impl Link {
    /// A connection over a reader and a writer (the proxy's output and input), upgraded and ready to speak, the daemon being given
    /// `upgrade_within` to answer the upgrade.
    fn connect_within(
        reader: impl Read + Send + 'static,
        writer: impl Write + Send + 'static,
        framing: Framing,
        proxy: Proxy,
        upgrade_within: Duration,
    ) -> Result<Link, String> {
        let out = Out { writer: Arc::new(Mutex::new(Some(Box::new(writer)))), framing };
        let (tx, incoming) = mpsc::channel();
        let knock = tx.clone();
        listen(reader, out.clone(), tx).map_err(|error| format!("no thread to listen with: {}", crate::io_words::why(&error)))?;
        // A connection that does not come to be is let go of before the proxy is: no goodbye, nothing was said yet.
        let failed = |why: String| {
            out.let_go();
            Err(why)
        };
        if framing == Framing::Socket {
            if let Err(error) = out.write(ws::upgrade_request().as_bytes()) {
                return failed(format!("writing to the Codex server: {}", crate::io_words::why(&error)));
            }
            match incoming.recv_timeout(upgrade_within) {
                Ok(Incoming::Ready) => {}
                Ok(Incoming::Closed(why)) => {
                    return failed(why.unwrap_or_else(|| "the Codex server closed the connection at once".to_string()));
                }
                Ok(Incoming::Message(_)) => return failed("the Codex server spoke before the upgrade".to_string()),
                Err(_) => return failed("the Codex server did not answer the upgrade in time".to_string()),
            }
        }
        Ok(Link { out, incoming, knock, _proxy: proxy })
    }

    /// Asks the daemon something and waits for the answer to that one, leaving what else it says (it says some)
    /// alone.
    fn ask(&self, id: u64, method: &str, params: Value, until: Instant) -> Result<Value, String> {
        let request = json!({"id": id, "method": method, "params": params});
        self.out.send(&request.to_string()).map_err(|error| format!("writing to the Codex server: {}", crate::io_words::why(&error)))?;
        loop {
            match self.incoming.recv_timeout(until.saturating_duration_since(Instant::now())) {
                Ok(Incoming::Message(text)) => {
                    let Ok(message) = serde_json::from_str::<Value>(&text) else { continue };
                    if message.get("id") != Some(&json!(id)) || message.get("method").is_some() {
                        continue;
                    }
                    if let Some(error) = message.get("error") {
                        let said = error.get("message").and_then(Value::as_str).unwrap_or("it refused");
                        return Err(format!("{method}: {said}"));
                    }
                    return Ok(message.get("result").cloned().unwrap_or(Value::Null));
                }
                Ok(Incoming::Ready) => {}
                Ok(Incoming::Closed(why)) => {
                    return Err(why.unwrap_or_else(|| "the Codex server closed the connection".to_string()));
                }
                Err(RecvTimeoutError::Timeout) => return Err(format!("{method}: no answer in time")),
                Err(RecvTimeoutError::Disconnected) => return Err("the connection to the Codex server ended".to_string()),
            }
        }
    }
}

/// The program that is Codex here: the one that was asked for, else what `CODEX_PATH` names (the adapter's own way of
/// saying it), else `codex` from the PATH.
pub fn codex_program() -> String {
    program_among(named_codex(), &[])
}

/// What the person's own environment names as Codex: `CURSIO_CODEX`, else `CODEX_PATH`; an empty word names none.
fn named_codex() -> Option<String> {
    ["CURSIO_CODEX", "CODEX_PATH"].iter().find_map(|name| std::env::var(name).ok().filter(|value| !value.is_empty()))
}

/// The `codex` that the relay of a Thread is told to run (`CURSIO_CODEX` on the adapter's environment, `acp::cli::agent_command`): what the person named, else the `codex` that `dirs` have,
/// as a way from the root, else the bare name. The relay runs in the adapter's environment, which puts the adapter's own `node_modules/.bin` FIRST in the PATH, so a bare `codex` goes
/// to the script of the adapter's package; and the lean first install (`adapters::own`) leaves out the program that script runs (`Missing optional dependency @openai/codex-darwin-arm64`,
/// exit 1, no Thread). A way from the root is run as it is (`agents::way_to`), whatever the PATH of the relay says.
pub fn codex_program_in(dirs: &[PathBuf]) -> String {
    program_among(named_codex(), dirs)
}

/// The rule of `codex_program_in` with the person's word handed in. A way that is not text is left to the bare name: the relay reads the word as text (`codex_program`).
fn program_among(named: Option<String>, dirs: &[PathBuf]) -> String {
    named
        .or_else(|| crate::agents::find("codex", dirs).and_then(|program| program.to_str().map(str::to_string)))
        .unwrap_or_else(|| "codex".to_string())
}

/// Whether the Codex adapter of a Thread runs a `codex` other than the one that its own package brings: the person named one (`CODEX_PATH`), or this program is Cursio's own file and
/// `acp::cli::agent_command` puts its relay (`cursio app-server`) in the adapter's place, AND the relay has a program to run: one that the person named (`CURSIO_CODEX`) or a `codex`
/// that `dirs` have. Where it is so the 400 MB `codex` that `@openai/codex` carries as an optional package is never run, and the first Thread does not fetch it (`adapters::own`);
/// where the person has no `codex` the relay would run the adapter's own, so the package comes whole. A build that is not named `cursio` (a test binary) is none: the adapter runs its own.
pub fn adapter_runs_another_codex(dirs: &[PathBuf]) -> bool {
    runs_another_codex(
        std::env::var_os("CODEX_PATH").is_some(),
        is_cursio_itself(),
        std::env::var_os("CURSIO_CODEX").is_some_and(|word| !word.is_empty()),
        crate::agents::find("codex", dirs).is_some(),
    )
}

/// The rule of `adapter_runs_another_codex`, the four facts handed in: the person's `CODEX_PATH`; this program is Cursio's own file (the relay stands in the adapter's place);
/// the person named the relay's program; a `codex` is found for it.
fn runs_another_codex(path_named: bool, is_cursio: bool, relay_named: bool, found: bool) -> bool {
    path_named || (is_cursio && (relay_named || found))
}

/// Whether the file that runs is Cursio's own (`remote_update::is_cursio_path`).
pub fn is_cursio_itself() -> bool {
    #[cfg(any(test, test_support))]
    if AS_CURSIO.with(std::cell::Cell::get) {
        return true;
    }
    std::env::current_exe().is_ok_and(|exe| crate::remote_update::is_cursio_path(&exe))
}

#[cfg(any(test, test_support))]
thread_local! {
    static AS_CURSIO: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// What a test holds while it says, for its own thread, that the file that runs is Cursio's: the test binary is `cursio-<digits>`, which is none.
#[cfg(all(any(test, test_support), unix))]
pub struct AsCursio;

#[cfg(all(any(test, test_support), unix))]
impl AsCursio {
    pub fn begin() -> AsCursio {
        AS_CURSIO.with(|cell| cell.set(true));
        AsCursio
    }
}

#[cfg(all(any(test, test_support), unix))]
impl Drop for AsCursio {
    fn drop(&mut self) {
        AS_CURSIO.with(|cell| cell.set(false));
    }
}

/// The environment variable naming the side-channel Unix socket through which `cursio acp` sends `turn/steer` to the
/// `cursio app-server` relay of this Codex Thread.
pub const STEER_SOCK_ENV: &str = "CURSIO_CODEX_STEER_SOCK";

/// Whether `command` runs the Codex adapter from its npm package (`@agentclientprotocol/codex-acp`): the one line whose adapter gets Cursio's relay in its `codex`'s place (`acp::cli::agent_command`), and
/// the one rule that the update of Codex asks of a Thread's line to know which `codex` it runs (`update_check::thread_program`).
pub fn is_registry_adapter(command: &[String]) -> bool {
    command.iter().any(|word| word.contains("@agentclientprotocol/codex-acp"))
}

/// Whether `command` launches the Codex ACP adapter (`@agentclientprotocol/codex-acp` or `codex-acp`).
pub fn is_codex_adapter(command: &[String]) -> bool {
    // The program is named with the ending of a program taken off, as npm makes it on Windows (`codex-acp.cmd`, build228 t6).
    command
        .iter()
        .any(|word| word.contains("@agentclientprotocol/codex-acp") || crate::vendors::without_program_extension(crate::os_paths::last_part(word)).eq_ignore_ascii_case("codex-acp"))
}

/// A fresh Unix socket path for steering one `cursio app-server` relay. It is in a folder of this user's alone (`cursio-steer-UID` in the
/// temporary folder, made here) and not in the temporary folder itself: that is anyone's, and a name made of a process id and a count is
/// one that anyone can work out and make first, so that what a person typed to steer a Thread would be taken to their socket.
pub fn steer_socket_for_child() -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    // SAFETY: geteuid cannot fail.
    #[cfg(unix)]
    let uid = unsafe { libc::geteuid() };
    // Windows has no user numbers: the temporary folder is the person's own there, which is all the number was for.
    #[cfg(windows)]
    let uid = 0;
    steer_socket_in(&std::env::temp_dir(), uid, &format!("{}-{n}.sock", std::process::id()))
}

/// Where the steering socket called `name` goes: in `cursio-steer-UID` in `temp` when the whole path is one that a socket's address can hold
/// (`config::socket_path_problem`: about a hundred bytes, which a `TMPDIR` of 75 bytes or more, as a sandbox or a test makes, leaves no room
/// for, and a relay that cannot listen steers nothing), else in the same folder name under `/tmp`, which is looked at in the same way and is
/// nobody's but this user's once it is made. Where neither can be made private the first is still the answer: the relay and the sender look
/// at the folder again before they use it, so a folder that cannot be made private here is no loss.
#[cfg(unix)]
fn steer_socket_in(temp: &Path, uid: u32, name: &str) -> PathBuf {
    let own = format!("cursio-steer-{uid}");
    let first = temp.join(&own).join(name);
    for folder in [temp.join(&own), Path::new("/tmp").join(&own)] {
        let socket = folder.join(name);
        if crate::config::socket_path_problem(&socket).is_none() && crate::peer::private_folder(&folder).is_ok() {
            return socket;
        }
    }
    first
}

/// Windows: the name is a file with a key in it and not an address, so it has no length to fit, and there is no `/tmp` to try instead: the
/// folder is `cursio-steer-0` in the temporary folder, which is under the person's own profile.
#[cfg(windows)]
fn steer_socket_in(temp: &Path, uid: u32, name: &str) -> PathBuf {
    let folder = temp.join(format!("cursio-steer-{uid}"));
    // A folder that cannot be made private is still the answer, as on Unix: the relay and the sender look at it again before they use it.
    let _ = crate::peer::private_folder(&folder);
    folder.join(name)
}

/// Whether a JSON-RPC line from `Engine` is a `turn/steer` request.
pub fn is_steer_request(line: &str) -> bool {
    line.contains("\"turn/steer\"")
        && serde_json::from_str::<Value>(line)
            .ok()
            .and_then(|v| v.get("method").and_then(Value::as_str).map(|m| m == "turn/steer"))
            .unwrap_or(false)
}

/// A local failure after dispatch. The engine must not replay a possibly accepted request as another turn.
pub const STEER_UNCONFIRMED: i64 = -32097;

/// Once a write has been attempted, even a lost reply must produce a response. Returning None would make the
/// adapter send the same message a second time. Accept only the answer to this request, in a form ACP can read.
fn connected_steer(mut stream: impl Read + Write, line: &str, id: u64) -> String {
    let exchange = || -> Option<String> {
        writeln!(stream, "{line}").and_then(|()| stream.flush()).ok()?;
        let mut reader = io::BufReader::new(stream.take(MOST_IN_A_LINE as u64 + 1));
        let mut reply = String::new();
        if reader.read_line(&mut reply).ok()? > MOST_IN_A_LINE {
            return None;
        }
        let answer: Value = serde_json::from_str(&reply).ok()?;
        if answer.get("method").is_some() || answer.get("id")?.as_u64() != Some(id) {
            return None;
        }
        let response = match (answer.get("result"), answer.get("error").filter(|e| !e.is_null())) {
            (Some(result), None) => {
                let turn = result.get("turnId")?.as_str()?.trim();
                if turn.is_empty() {
                    return None;
                }
                json!({"jsonrpc": "2.0", "id": id, "result": {"turnId": turn}})
            }
            (None, Some(error)) => {
                let code = error.get("code")?.as_i64()?;
                let message = error.get("message")?.as_str()?;
                json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
            }
            _ => return None,
        };
        Some(response.to_string())
    };
    exchange().unwrap_or_else(|| {
        json!({"jsonrpc": "2.0", "id": id, "error": {"code": STEER_UNCONFIRMED, "message": "Delivery could not be confirmed"}}).to_string()
    })
}

/// Sends a `turn/steer` JSON-RPC line over the side-channel socket to `cursio app-server` and reads its one-line reply.
pub fn send_steer_via_socket(socket: &Path, line: &str) -> Option<String> {
    // What a person typed goes only to a socket that this user's own relay made: one of this user's, in a folder of this user's alone, and
    // one whose other end is this user's too once it is connected. Anything else is not told, and the line goes the way it went before.
    if !crate::peer::own_socket(socket) {
        return None;
    }
    let id = serde_json::from_str::<Value>(line).ok()?.get("id")?.as_u64()?;
    let stream = UnixStream::connect(socket).ok()?;
    if !crate::peer::same_user(&stream) {
        return None;
    }
    stream.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    stream.set_write_timeout(Some(Duration::from_secs(5))).ok()?;
    Some(connected_steer(stream, line, id))
}

// ---- the control socket of the shared server ---------------------------------------------------

/// The places where the shared server of a Codex home may be listening, most likely first. Codex names its socket by
/// the SHA-256 of the place the socket would have in the home (`app-server-control/app-server-control.sock`), in a
/// folder of this user's in `tmp` (`codex-daemon-UID`): that is what the log of a real server says (the socket was
/// `/private/tmp/codex-daemon-501/7d3410a0...`, and that is the hash of `/Users/.../.codex/app-server-control/...`).
/// The place in the home itself is the other, in case a server was ever run with the socket there.
#[cfg(unix)]
fn sockets_of(home: &Path, tmp: &Path, uid: u32) -> [PathBuf; 2] {
    let natural = home.join("app-server-control").join("app-server-control.sock");
    let named = tmp.join(format!("codex-daemon-{uid}")).join(sha256::hex(natural.as_os_str().as_bytes()));
    [named, natural]
}

/// Windows: the one place, in the home of Codex (`%CODEX_HOME%\app-server-control\app-server-control.sock`). A Unix has a second, a name made of the hash of this one in a folder of the user's
/// number in `/tmp`; there is no such place on Windows, and its temporary folder is not looked in.
#[cfg(windows)]
fn sockets_of(home: &Path) -> [PathBuf; 1] {
    [home.join("app-server-control").join("app-server-control.sock")]
}

/// The places of the shared server in a home of Codex, as this system has them.
#[cfg(unix)]
fn sockets_here(home: &Path) -> Vec<PathBuf> {
    // SAFETY: getuid cannot fail.
    sockets_of(home, Path::new("/tmp"), unsafe { libc::getuid() }).to_vec()
}

/// The places of the shared server in a home of Codex, as this system has them.
#[cfg(windows)]
fn sockets_here(home: &Path) -> Vec<PathBuf> {
    sockets_of(home).to_vec()
}

/// The home of Codex as Codex finds it: `$CODEX_HOME` when it is set and not empty, else `.codex` in the home of the
/// user. Codex resolves `$CODEX_HOME` to the path it really is (a temporary folder on a Mac is under `/var`, which is
/// `/private/var`), and the hash is of that, so a home that is a link is given as it is and as it resolves.
fn homes(codex_home: Option<OsString>, home: Option<OsString>) -> Vec<PathBuf> {
    let given = codex_home.filter(|dir| !dir.is_empty()).map(PathBuf::from);
    let Some(given) = given.or_else(|| home.filter(|dir| !dir.is_empty()).map(|home| PathBuf::from(home).join(".codex"))) else {
        return Vec::new();
    };
    let resolved = crate::os_fs::canonical(&given).ok().filter(|resolved| *resolved != given);
    std::iter::once(given).chain(resolved).collect()
}

/// What is asked of the machine to find the shared server, as plain values: `Target::here` takes them from the
/// environment, and a test gives its own and so has no need to change the environment that all the tests share.
struct Target {
    /// Where its control socket may be, most likely first.
    sockets: Vec<PathBuf>,
    /// The Codex to speak to it through, and the `PATH` that it is looked for in (`None`: the one this program has). Only the folders of it
    /// that are named from the root are handed on (`proxy_command`).
    codex: String,
    path: Option<OsString>,
    framing: Framing,
    /// How long the daemon is given to answer the upgrade, and how long all the asking may take. The program's own are
    /// `UPGRADE_WITHIN` and `ASK_WITHIN`; a test that runs a stand-in for `codex` gives itself ceilings that a loaded machine
    /// does not reach, for what it waits for is the stand-in's answer and not a time.
    upgrade_within: Duration,
    ask_within: Duration,
}

impl Target {
    fn here() -> Target {
        let var = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty());
        let sockets = match var("CURSIO_CODEX_SOCK") {
            Some(socket) => vec![PathBuf::from(socket)],
            None => homes(var("CODEX_HOME"), crate::os_paths::home_var()).iter().flat_map(|home| sockets_here(home)).collect(),
        };
        Target {
            sockets,
            codex: codex_program(),
            path: var("PATH"),
            framing: framing_from_env(),
            upgrade_within: UPGRADE_WITHIN,
            ask_within: ASK_WITHIN,
        }
    }
}

/// Why a place has no socket to go to.
enum Missing {
    /// Nothing is there: no server is running (or it is not the kind that listens here).
    Nothing,
    /// Something is there that cannot be gone to.
    Because(String),
}

/// A connection to the socket, let go of at once.
#[cfg(unix)]
fn connects(socket: &Path) -> io::Result<()> {
    UnixStream::connect(socket).map(drop)
}

/// Windows: the Unix socket of the system, which is not the one `UnixStream` is here (`afunix`).
#[cfg(windows)]
fn connects(socket: &Path) -> io::Result<()> {
    afunix::connects(socket)
}

/// Connects to the socket and lets go of it at once, giving up after `within`: asking nothing, and starting nothing
/// either (a connection is all a socket is asked for here).
fn connects_within(socket: &Path, within: Duration) -> io::Result<()> {
    let (tx, rx) = mpsc::channel();
    let socket = socket.to_path_buf();
    std::thread::Builder::new().name("codex socket".into()).spawn(move || {
        let _ = tx.send(connects(&socket));
    })?;
    rx.recv_timeout(within).unwrap_or_else(|_| Err(io::ErrorKind::TimedOut.into()))
}

/// Why this socket is not one that only `uid` could have made, in one plain line, or nothing when it is: it is a socket, it is
/// `uid`'s, and it lies in a folder that is `uid`'s (or root's) and that no one else can write in. The shared server's socket is spoken to
/// only when this says nothing (the side channel of a relay asks `peer::own_socket`, the same look and a look at who is connected).
#[cfg(unix)]
fn not_this_users_socket(place: &Path, meta: &std::fs::Metadata, uid: u32) -> Option<String> {
    let shown = place.display();
    if !meta.file_type().is_socket() {
        return Some(not_a_socket(place));
    }
    let parent = place.parent().and_then(|parent| std::fs::metadata(parent).ok());
    if meta.uid() != uid {
        return Some(format!("{shown} is not this user's"));
    }
    if !parent.is_some_and(|parent| (parent.uid() == uid || parent.uid() == 0) && parent.mode() & 0o022 == 0) {
        return Some(format!("{shown} is in a folder that others could put a socket in"));
    }
    None
}

/// What is at the place of a socket, looked at: a link is followed to the socket (a Unix).
#[cfg(unix)]
fn place_meta(place: &Path) -> io::Result<std::fs::Metadata> {
    std::fs::metadata(place)
}

/// Windows: the file of a Unix socket is a reparse point, which is looked at and not gone through.
#[cfg(windows)]
fn place_meta(place: &Path) -> io::Result<std::fs::Metadata> {
    std::fs::symlink_metadata(place)
}

/// Why what is at the place is not a socket that this user's server made, in one plain line, or nothing when it may be one (`not_this_users_socket`).
#[cfg(unix)]
fn unsuitable(place: &Path, meta: &std::fs::Metadata) -> Option<String> {
    // SAFETY: getuid cannot fail.
    not_this_users_socket(place, meta, unsafe { libc::getuid() })
}

/// Windows: the file of a Unix socket is a reparse point of no bytes, and a folder, a file with bytes in it or any other file is none. Whose it is is not asked, as a Unix asks: the place is in
/// the home of Codex, and a folder that anyone could put a socket in is the other system's `/tmp`, which this system has no use of here.
#[cfg(windows)]
fn unsuitable(place: &Path, meta: &std::fs::Metadata) -> Option<String> {
    use std::os::windows::fs::MetadataExt;
    const REPARSE_POINT: u32 = 0x400;
    (meta.is_dir() || meta.len() != 0 || meta.file_attributes() & REPARSE_POINT == 0).then(|| not_a_socket(place))
}

/// What is said of a file that stands where the shared server's socket should and is none: it was left there. One sentence for the Unix and the Windows look alike.
fn not_a_socket(place: &Path) -> String {
    format!("{} is not a socket (a file that was left)", place.display())
}

/// Whether this place has a socket that this user's server listens on. On a Unix the socket has to be this user's, in a folder
/// that is this user's (or root's) and that no one else can write in: `/tmp` is anyone's, and the name of the socket
/// can be worked out by anyone, so a socket that someone else left there is not spoken to (Codex's own server
/// refuses to listen in such a folder, for the same reason).
fn check_socket(place: &Path, within: Duration) -> Result<(), Missing> {
    let shown = place.display();
    let meta = match place_meta(place) {
        Ok(meta) => meta,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Err(Missing::Nothing),
        Err(error) => return Err(Missing::Because(format!("{shown}: {}", crate::io_words::why_at(place, &error)))),
    };
    if let Some(why) = unsuitable(place, &meta) {
        return Err(Missing::Because(why));
    }
    match connects_within(place, within) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::ConnectionRefused => {
            Err(Missing::Because(format!("{shown} is a socket that nothing listens on any more")))
        }
        Err(error) => Err(Missing::Because(format!("cannot connect to {shown}: {}", crate::io_words::why(&error)))),
    }
}

/// The first of these places that has a socket which takes a connection, or what is the matter with them. This is the
/// only thing that stands between the bridge and `codex`: the proxy is run for a socket found here and for none other.
fn find_socket(places: &[PathBuf], within: Duration) -> Result<PathBuf, String> {
    let (mut nothing, mut wrong) = (Vec::new(), Vec::new());
    for place in places {
        match check_socket(place, within) {
            Ok(()) => return Ok(place.clone()),
            Err(Missing::Nothing) => nothing.push(place.display().to_string()),
            Err(Missing::Because(why)) => wrong.push(why),
        }
    }
    if wrong.is_empty() {
        let places = if nothing.is_empty() { "a place to look at".to_string() } else { nothing.join(" or ") };
        return Err(format!("no control socket of the shared Codex server at {places}: {NONE_RUNNING}"));
    }
    Err(wrong.join("; "))
}

/// The end of what `find_socket` says when no place has a socket at all: no shared server runs, so there is nobody to ask. The window's `Join a session...` tells it from the
/// other reasons that a server could not be asked (`sessions::join::held_answer`), and it is told by these words, so they are said once.
pub const NONE_RUNNING: &str = "none is running";
/// What runs the proxy. It is always told the socket to go to: it has none to look for, and so has nothing to start.
fn proxy_command(target: &Target, socket: &Path) -> Command {
    let mut command = crate::os_exec::command(&target.codex);
    command.args(["app-server", "proxy", "--sock"]).arg(socket);
    if let Some(path) = &target.path {
        // Only the folders named from the root: an empty or relative entry is searched in the folder that this program is in (a project's, once
        // it was started from one), where a file called `codex` would be run in place of the person's (fix107 s6, as every other lookup does).
        command.env("PATH", std::env::join_paths(crate::agents::path_dirs(path)).unwrap_or_default());
    }
    command
}

/// Whether `program` is `this` program (the path that `current_exe` gave). Both are made canonical: `current_exe` is the path that was run
/// and is not, so on a Mac Computer it is the link `~/.cursio/bin/current` and `program` is the file a link points to, which are never
/// equal as paths. A path that cannot be made canonical (not there, a link that leads nowhere) claims nothing, and the guard lets it go.
fn is_this_program(this: &Path, program: &str) -> bool {
    match (crate::os_fs::canonical(this), crate::os_fs::canonical(program)) {
        (Ok(this), Ok(that)) => this == that,
        _ => false,
    }
}

#[cfg(test)]
mod this_program_tests;

/// Speaks to the daemon through `codex app-server proxy --sock SOCKET`, with the socket that was found, and says
/// which. Nothing is run when there is no socket.
fn open(target: &Target) -> Result<(Link, PathBuf), String> {
    let socket = find_socket(&target.sockets, CONNECT_WITHIN)?;
    let program = &target.codex;
    if std::env::current_exe().ok().is_some_and(|this| is_this_program(&this, program)) {
        return Err(format!("{program} is this program: it is not the Codex to ask"));
    }
    let mut child = proxy_command(target, &socket)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|error| format!("cannot run {program}: {}", crate::io_words::why(&error)))?;
    let (stdin, stdout) = (child.stdin.take(), child.stdout.take());
    let proxy = Proxy(Some(child));
    match (stdout, stdin) {
        (Some(stdout), Some(stdin)) => Ok((Link::connect_within(stdout, stdin, target.framing, proxy, target.upgrade_within)?, socket)),
        _ => Err("the proxy has no input or output".to_string()),
    }
}

// ---- does the daemon hold the session ----------------------------------------------------------

/// Whether the daemon has the thread loaded: `initialize`, then the list of the threads it has in memory, a page at a
/// time. This is the state a session is in for the minute after its screen was closed.
fn holds(link: &Link, thread: &str, until: Instant) -> Result<bool, String> {
    let client = json!({"clientInfo": {"name": "cursio", "title": "Cursio", "version": env!("CURSIO_VERSION")}});
    link.ask(1, "initialize", client, until)?;
    link.out.send(&json!({"method": "initialized"}).to_string()).map_err(|error| format!("writing to the Codex server: {}", crate::io_words::why(&error)))?;
    let mut cursor = Value::Null;
    for id in 2..60 {
        let page = link.ask(id, "thread/loaded/list", json!({"cursor": cursor}), until)?;
        let loaded = page.get("data").and_then(Value::as_array);
        if loaded.is_some_and(|loaded| loaded.iter().any(|one| one.as_str() == Some(thread))) {
            return Ok(true);
        }
        match page.get("nextCursor").filter(|next| next.is_string()) {
            Some(next) => cursor = next.clone(),
            None => return Ok(false),
        }
    }
    Ok(false)
}

// ---- the commands ------------------------------------------------------------------------------

/// What `cursio acp` runs for an agent. The adapter of Codex, for a session that is gone back to, is run through
/// `cursio codex-bridge`; anything else (another agent, a new session) is run as it was given.
pub fn wrap(command: &[String], resume: Option<&str>) -> Vec<String> {
    let Some(id) = resume else { return command.to_vec() };
    let adapter = is_codex_adapter(command);
    let Ok(this) = std::env::current_exe() else { return command.to_vec() };
    if !adapter || command.get(1).map(String::as_str) == Some("codex-bridge") {
        return command.to_vec();
    }
    let mut wrapped = vec![this.to_string_lossy().into_owned(), "codex-bridge".into(), "--resume".into(), id.into(), "--".into()];
    wrapped.extend(command.iter().cloned());
    wrapped
}

/// `[--resume ID] -- ADAPTER...`
fn parse(args: &[String]) -> Result<(Option<String>, Vec<String>), String> {
    let mut resume = None;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--resume" => {
                let id = rest.next().ok_or("--resume wants an id")?;
                if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':')) {
                    return Err(format!("`{id}` is not an id of a session"));
                }
                resume = Some(id.clone());
            }
            "--" => {
                let adapter: Vec<String> = rest.cloned().collect();
                if adapter.is_empty() {
                    break;
                }
                return Ok((resume, adapter));
            }
            other => return Err(format!("no option {other}")),
        }
    }
    Err("which adapter? it follows `--`".to_string())
}

/// The socket of the daemon when it holds the session, `None` when it does not, and why not when there is no daemon to
/// ask. The question is put through a connection that is let go of at once; when there is no socket, `codex` is not
/// run.
fn daemon_holds(target: &Target, thread: &str) -> Result<Option<PathBuf>, String> {
    let (link, socket) = open(target)?;
    Ok(holds(&link, thread, Instant::now() + target.ask_within)?.then_some(socket))
}

/// Whether the shared server holds the thread right now, asked as the bridge asks it before it goes back to a session, for the window's `Join a session...` (build273): a
/// second screen of a thread that the server holds rejoins it, and on a thread that it does not hold a screen begins a program of its own, which is what a join never does.
/// Nothing is started: a connection to a socket that is there, and then `codex app-server proxy` through it, which begins no agent. `Err` says why there is nobody to ask
/// (`NONE_RUNNING`, or what else was the matter, in one line). It waits for the server, so the window asks it off its own thread.
pub fn shared_server_holds(thread: &str) -> Result<bool, String> {
    daemon_holds(&Target::here(), thread).map(|socket| socket.is_some())
}

/// The command that runs the adapter, with what the bridge adds to its environment. An adapter that is started from its folder (`bin_dir`)
/// has that folder first on its `PATH`, the compile cache of Node and the roots of the system (`adapters::direct_env`, build89 s1: this is the start that Codex has,
/// for its adapter goes through the bridge; `own` says whether the person has set the variable of their own); the line that was given gets no cache, and the roots of the system
/// when its program is Node's (`npx`), as every other start of such a line gets them.
///
/// The program is looked for as every other start of an agent looks for it (`agents::way_to`: a bare name in the folders of `search_dirs`, and in each of them a
/// file that has an ending of a program). A name that is handed over as it stands finds `npx.exe` and no other file on Windows, where `npx` is `npx.cmd`, so the
/// start of an adapter by `npx -y ...` ended with `cannot run npx` and 127 on a computer that has it. A name that no folder has is left as it was given, and
/// starting it fails in the words that a missing program always failed in (the card of the Thread reads them as an agent that is not installed); a way is the
/// caller's own, as the one of an adapter that starts from its folder is.
fn adapter_command(argv: &[String], bin_dir: Option<&Path>, env: &[(&str, OsString)], cache_home: &Path, own: &dyn Fn(&str) -> bool) -> Command {
    let program = crate::agents::way_to(&argv[0], &crate::agents::search_dirs()).unwrap_or_else(|| PathBuf::from(&argv[0]));
    let mut run = crate::os_exec::command(&program);
    run.args(&argv[1..]);
    for (name, value) in env {
        run.env(name, value);
    }
    if let Some(joined) = bin_dir.and_then(crate::adapters::path_with) {
        run.env("PATH", joined);
    } else if bin_dir.is_none()
        && let Some(joined) = crate::adapters::path_for_launcher(&program)
    {
        // `npx` asks `env` for the `node` beside it, in a folder that the PATH of this process may lack (the app opened from the Dock): the folder it was found in is added last.
        run.env("PATH", joined);
    }
    for (name, value) in crate::adapters::direct_env(bin_dir.is_some(), cache_home, own) {
        run.env(name, value);
    }
    // The line that was given (`npx -y PACKAGE`, or the fall back from the folder) is no start from the folder, so `direct_env` gave it nothing. When its program is Node's it is given the roots of
    // the system, as every other start of such a line is (`acp::cli::agent_env`): Node believes only the roots it carries otherwise, and refuses the certificate of a network that re-signs what
    // it carries. What the person set is theirs, `0` as well, and a program that is not Node's has a way of its own to trust a network.
    if bin_dir.is_none() && crate::adapters::runs_on_node(&argv[0]) && !own(crate::adapters::SYSTEM_CA_VAR) {
        run.env(crate::adapters::SYSTEM_CA_VAR, "1");
    }
    run
}

/// Windows has no `exec`, which makes a program into another in its own place. Its twin is to run the other as a child that has this one's
/// standard input, output and error, wait for it, and end with its code. Like `exec` it comes back only when the program could not be run.
#[cfg(windows)]
trait CommandExec {
    fn exec(&mut self) -> io::Error;
}

#[cfg(windows)]
impl CommandExec for Command {
    fn exec(&mut self) -> io::Error {
        let mut child = match self.spawn() {
            Ok(child) => child,
            Err(error) => return error,
        };
        // It runs now, and it is the program that runs: this one ends with it, whatever the way it ended.
        let code = child.wait().ok().and_then(|status| status.code()).unwrap_or(1);
        std::process::exit(code)
    }
}

/// `cursio codex-bridge [--resume ID] -- ADAPTER...`: runs the adapter of Codex, as the daemon's client when the daemon
/// holds the session it is to go back to, and as it always was otherwise.
pub fn command(args: &[String]) -> i32 {
    #[cfg(any(target_os = "macos", windows))]
    if args == ["--voice-check"] || args == ["--voice-call"] {
        return subscription::run(args[0] == "--voice-call");
    }
    let (resume, adapter) = match parse(args) {
        Ok(parsed) => parsed,
        Err(why) => {
            eprintln!("cursio: codex-bridge: {why}\nusage: cursio codex-bridge [--resume ID] -- ADAPTER...");
            return 2;
        }
    };
    // What is added to the adapter's environment, whichever way it is run.
    let mut env: Vec<(&str, std::ffi::OsString)> = Vec::new();
    if let Some(id) = resume {
        match (daemon_holds(&Target::here(), &id), std::env::current_exe()) {
            (Ok(Some(socket)), Ok(this)) => {
                eprintln!("cursio: codex-bridge: the shared Codex server has {id} loaded: the chat joins it");
                // The relay goes to the socket that was found, and to no other.
                env.push(("CURSIO_CODEX", codex_program().into()));
                env.push(("CURSIO_CODEX_SOCK", socket.into_os_string()));
                env.push(("CODEX_PATH", this.into_os_string()));
            }
            (Ok(_), _) => {}
            (Err(why), _) => eprintln!("cursio: codex-bridge: not asking the shared Codex server ({why})"),
        }
    }
    let make = |argv: &[String], bin_dir: Option<&Path>| {
        adapter_command(argv, bin_dir, &env, &crate::adapters::home(), &|name| std::env::var_os(name).is_some())
    };
    // The adapter that is installed on this computer is started from its folder, as `node FILE`: `npx` asks the registry at every start
    // (`adapters`, fix105). `exec` comes back only when it could not run it, and the line that was given is run then.
    if let crate::adapters::Start::Direct { argv, bin_dir, .. } = crate::adapters::start_of(&adapter) {
        let error = make(&argv, Some(&bin_dir)).exec();
        eprintln!("cursio: codex-bridge: the installed adapter did not start ({}): running the line that was given", crate::io_words::why(&error));
    }
    let error = make(&adapter, None).exec();
    eprintln!("cursio: codex-bridge: cannot run {}: {}", adapter[0], crate::io_words::why(&error));
    if error.kind() == io::ErrorKind::NotFound { 127 } else { 126 }
}

/// How many ephemeral threads, and requests for a turn in one, the relay keeps in mind at once: a chat that goes on for days may be given a good many.
const MOST_REMEMBERED: usize = 64;

/// Adds to what the relay keeps in mind about threads that it does not follow, and lets the oldest go when there is too much.
fn remember<T>(list: &mut Vec<T>, item: T) {
    if list.len() >= MOST_REMEMBERED {
        list.remove(0);
    }
    list.push(item);
}

/// What the relay knows of the active thread and turn on the app-server connection, so a `turn/steer` request can
/// supply the server's own thread and turn identifiers even when the caller only knows the ACP prompt number.
///
/// Only a thread that lasts is followed. The adapter also makes an ephemeral thread beside the chat, to write its title, a moment after the first
/// turn begins: a turn begins and ends in it while the chat's own goes on, and followed, it took the place of the chat's thread and turn, its end
/// cleared the turn, and a steer of the chat named a thread that has no turn that runs (the server refused it: "no active turn to steer").
#[derive(Default)]
struct ActiveTurn {
    #[cfg(any(target_os = "macos", windows))]
    voice: Option<live::lane::Lane>,
    owner: Option<owner::Owner>,
    thread_id: Option<String>,
    turn_id: Option<String>,
    /// Once the adapter has addressed a thread, notifications about other threads cannot redirect a steer.
    bound: bool,
    /// The adapter and ACP count independently. Give a side request its own wire id and translate only its answer.
    steer_serial: u64,
    /// Replies to private inventory reads never reach the adapter, even after the Thread was changed.
    catalog_queries: Vec<owner::CatalogRead>,
    steer_replies: Vec<(Value, Value, UnixStream)>,
    /// The threads that the server called ephemeral, which nothing is followed from.
    ephemeral: Vec<String>,
    /// The answer to a start names a turn but no thread. Track which thread asked even across a switch.
    start_threads: Vec<(Value, String)>,
}

impl ActiveTurn {
    fn foreign(&self, thread: &str) -> bool {
        self.bound && self.thread_id.as_deref() != Some(thread)
    }

    fn is_ephemeral(&self, thread: &str) -> bool {
        self.ephemeral.iter().any(|known| known == thread)
    }

    /// Takes in a thread as the server describes it (`thread/started`, or the answer to a `thread/start` or a `thread/resume`): one that lasts becomes the
    /// thread that is followed, an ephemeral one is only remembered.
    fn note_thread(&mut self, thread: &Value) {
        let Some(id) = thread.get("id").and_then(Value::as_str).filter(|id| !id.is_empty()) else { return };
        if thread.get("ephemeral").and_then(Value::as_bool).unwrap_or(false) {
            if !self.is_ephemeral(id) {
                remember(&mut self.ephemeral, id.to_string());
            }
        } else if !self.foreign(id) {
            self.thread_id = Some(id.to_string());
        }
    }

    /// A delayed answer to a start for an earlier thread still belongs to the adapter but not to this turn.
    fn other_start(&mut self, answer_to: &Value) -> bool {
        let Some(at) = self.start_threads.iter().position(|(asked, _)| asked == answer_to) else { return false };
        let (_, thread) = self.start_threads.remove(at);
        self.is_ephemeral(&thread) || self.foreign(&thread)
    }
}

/// Inspects a line going to the app-server, records any thread or turn identifier it carries, and normalises a
/// `turn/steer` request to the app-server wire format (no `jsonrpc` field, and `threadId` / `expectedTurnId` filled in
/// from the active turn when needed).
fn note_client_line(active: &Mutex<ActiveTurn>, line: &str, reply_to: Option<UnixStream>) -> String {
    let Ok(mut value) = serde_json::from_str::<Value>(line) else { return line.to_string() };
    let method = value.get("method").and_then(Value::as_str).unwrap_or_default().to_string();
    let mut state = active.lock().unwrap_or_else(|e| e.into_inner());
    if reply_to.is_none() && let ActiveTurn { owner: Some(owner), ephemeral, .. } = &mut *state {
        owner.adapter(&value, ephemeral);
        #[cfg(any(target_os = "macos", windows))]
        if let Some(lane) = &state.voice && (matches!(method.as_str(), "initialize" | "thread/resume" | "thread/fork"
            | "account/logout" | "account/login/start") || method == "thread/start" && value["params"]["ephemeral"] != true
            || method == "thread/unsubscribe" && value["params"]["threadId"].as_str() == state.thread_id.as_deref()) {
            lane.revoke();
        }
    }
    if matches!(method.as_str(), "thread/resume" | "thread/start" | "turn/start")
        && let Some(tid) = value.pointer("/params/threadId").and_then(Value::as_str).filter(|s| !s.is_empty())
    {
        if method == "turn/start"
            && let Some(id) = value.get("id")
        {
            remember(&mut state.start_threads, (id.clone(), tid.to_string()));
        }
        if !state.is_ephemeral(tid) {
            if state.thread_id.as_deref() != Some(tid) {
                state.turn_id = None;
            }
            state.bound = true;
            state.thread_id = Some(tid.to_string());
        }
    }
    if method == "turn/steer" {
        if let Some(obj) = value.as_object_mut() {
            obj.remove("jsonrpc");
        }
        if let (Some(stream), Some(id)) = (reply_to, value.get("id").cloned()) {
            let wire_id = json!(format!("cursio:steer:{}", state.steer_serial));
            state.steer_serial = state.steer_serial.wrapping_add(1);
            value["id"] = wire_id.clone();
            remember(&mut state.steer_replies, (wire_id, id, stream));
        }
        if let Some(params) = value.get_mut("params").and_then(Value::as_object_mut) {
            if let Some(ref tid) = state.thread_id {
                params.insert("threadId".to_string(), json!(tid));
            }
            if let Some(ref turn_id) = state.turn_id {
                let replace_turn = match params.get("expectedTurnId").and_then(Value::as_str) {
                    None | Some("") => true,
                    Some(given) => given != turn_id && given.chars().all(|c| c.is_ascii_digit()),
                };
                if replace_turn {
                    params.insert("expectedTurnId".to_string(), json!(turn_id));
                }
            }
        }
        return value.to_string();
    }
    line.to_string()
}

/// Inspects a line coming from the app-server, updates the active thread and turn identifiers, and if the message is
/// the answer to a side-channel `turn/steer` request, returns the socket stream and the JSON-RPC 2.0 response line for
/// `cursio acp`.
fn note_server_line(active: &Mutex<ActiveTurn>, line: &str) -> Option<(UnixStream, String)> {
    let Ok(mut value) = serde_json::from_str::<Value>(line) else { return None };
    let mut state = active.lock().unwrap_or_else(|e| e.into_inner());
    if let ActiveTurn { owner: Some(owner), ephemeral, .. } = &mut *state {
        owner.server(&value, ephemeral);
    }
    match value.get("method").and_then(Value::as_str) {
        Some("thread/started") => {
            if let Some(thread) = value.pointer("/params/thread") {
                state.note_thread(thread);
            }
        }
        Some("turn/started") => {
            let thread = value.pointer("/params/threadId").and_then(Value::as_str).filter(|s| !s.is_empty());
            // The turn of an ephemeral thread is not the one that a steer is for.
            if thread.is_some_and(|tid| state.is_ephemeral(tid) || state.foreign(tid)) {
                return None;
            }
            if let Some(tid) = thread {
                state.thread_id = Some(tid.to_string());
            }
            if let Some(turn_id) = value.pointer("/params/turn/id").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                state.turn_id = Some(turn_id.to_string());
            }
        }
        Some("turn/completed") => {
            // The end of an ephemeral thread's turn is no end of the chat's: it comes while the chat's turn runs.
            if value.pointer("/params/threadId").and_then(Value::as_str).is_some_and(|tid| state.is_ephemeral(tid) || state.foreign(tid)) {
                return None;
            }
            // The turn that ended is cleared only when it is the one held, or when the line names none: the completion of a turn that was
            // replaced by a newer one comes late, and clearing the newer turn then would make a steer carry the number of the prompt, which
            // the app-server refuses, while the turn that runs is the one it must name.
            let ended = value.pointer("/params/turn/id").and_then(Value::as_str).filter(|s| !s.is_empty());
            if ended.is_none_or(|ended| state.turn_id.as_deref() == Some(ended)) {
                state.turn_id = None;
            }
        }
        None => {
            if let Some(id) = value.get("id")
                && let Some(pos) = state.steer_replies.iter().position(|(waiting_id, _, _)| waiting_id == id)
            {
                let (_, original_id, stream) = state.steer_replies.remove(pos);
                value["id"] = original_id;
                if let Some(obj) = value.as_object_mut() {
                    obj.insert("jsonrpc".to_string(), json!("2.0"));
                }
                return Some((stream, value.to_string()));
            }
            let other_start = value.get("id").is_some_and(|id| state.other_start(id));
            if let Some(thread) = value.pointer("/result/thread") {
                state.note_thread(thread);
            }
            if !other_start
                && let Some(turn_id) = value.pointer("/result/turn/id").and_then(Value::as_str).filter(|s| !s.is_empty())
            {
                state.turn_id = Some(turn_id.to_string());
            }
        }
        _ => {}
    }
    None
}

/// Carries what comes in on `input` (a line each) to the daemon, and what the daemon says (a message each) to
/// `output`, until one of them ends: 0 when it is the input, which is the adapter being done with us, 1 when it is the
/// daemon.
fn pump(input: impl BufRead + Send + 'static, output: impl Write, link: Link) -> i32 {
    let steer_sock = std::env::var_os(STEER_SOCK_ENV).filter(|v| !v.is_empty()).map(PathBuf::from);
    pump_with_steer(input, output, link, steer_sock.as_deref())
}

fn pump_with_steer(input: impl BufRead + Send + 'static, output: impl Write, link: Link, steer_sock: Option<&Path>) -> i32 {
    pump_on(input, output, link, steer_sock, None)
}

fn pump_on(
    input: impl BufRead + Send + 'static,
    mut output: impl Write,
    link: Link,
    steer_sock: Option<&Path>,
    owner: Option<owner::Owner>,
) -> i32 {
    let hung_up = Arc::new(AtomicBool::new(false));
    let active = Arc::new(Mutex::new(ActiveTurn { owner, ..ActiveTurn::default() }));
    let (out, flag, reader_active, knock) = (link.out.clone(), hung_up.clone(), active.clone(), link.knock.clone());
    let reader = std::thread::Builder::new().name("codex relay".into()).spawn(move || {
        for line in input.lines() {
            let Ok(line) = line else { break };
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            // A request for a voice call goes no further and is answered, so that the adapter does not wait for it (`live::shut`).
            if let Some(answer) = live::shut(trimmed) {
                if let Some(answer) = answer {
                    let _ = knock.send(Incoming::Message(answer));
                }
                continue;
            }
            let forwarded = note_client_line(&reader_active, trimmed, None);
            if out.send(&forwarded).is_err() {
                break;
            }
        }
        // The adapter is done: the relay is knocked awake and ends, and the link says goodbye as it is let go of.
        flag.store(true, Ordering::Release);
        let _ = knock.send(Incoming::Ready);
    });
    if reader.is_err() {
        return 1;
    }
    if let Some(sock_path) = steer_sock {
        // What is read here goes to Codex as it is, so the socket is made only in a folder of this user's alone, with the file shut.
        let listener = sock_path
            .parent()
            .filter(|folder| crate::peer::private_folder(folder).is_ok())
            .and_then(|_| crate::peer::bind_private(sock_path).ok());
        if let Some(listener) = listener {
            let (steer_out, steer_active, steer_flag) = (link.out.clone(), active.clone(), hung_up.clone());
            let _ = std::thread::Builder::new().name("codex steer".into()).spawn(move || {
                for stream in listener.incoming().flatten() {
                    if steer_flag.load(Ordering::Relaxed) {
                        break;
                    }
                    // Not a program of another user, whatever the mode of the file says (a loose umask, a folder that was made open).
                    if !crate::peer::same_user(&stream) {
                        continue;
                    }
                    // A steer is one line that is sent at once: a client that sends none, or never ends it, is let go of and does not hold
                    // up the ones that come after it.
                    let _ = stream.set_read_timeout(Some(STEER_LINE_WITHIN));
                    let Ok(reply_copy) = stream.try_clone() else { continue };
                    let mut buf = io::BufReader::new((&stream).take(MOST_IN_A_LINE as u64 + 1));
                    let mut line = String::new();
                    if buf.read_line(&mut line).is_ok() && !line.trim().is_empty() && line.len() <= MOST_IN_A_LINE {
                        // This door is for a steer: a request for a voice call that comes through it is answered and goes no further (`live::shut`).
                        if let Some(answer) = live::shut(line.trim()) {
                            if let Some(answer) = answer {
                                let mut reply = reply_copy;
                                let _ = reply.write_all(answer.as_bytes()).and_then(|()| reply.write_all(b"\n")).and_then(|()| reply.flush());
                            }
                            continue;
                        }
                        if let Some(answer) = owner::answer(&steer_active, line.trim(), &steer_flag, &steer_out, &reply_copy) {
                            if !answer.is_null() {
                                #[cfg(any(target_os = "macos", windows))]
                                let _ = live::lane::offer(&steer_active, &steer_flag, &steer_out, line.trim(), &answer);
                                let mut reply = reply_copy;
                                let _ = writeln!(reply, "{answer}");
                            }
                            continue;
                        }
                        let forwarded = note_client_line(&steer_active, line.trim(), Some(reply_copy));
                        let _ = steer_out.send(&forwarded);
                    }
                }
            });
        }
    }
    // The wait for the daemon's next word has no clock: what else ends it is the adapter's end, which knocks (`Link::knock`).
    let code = loop {
        match link.incoming.recv() {
            Ok(Incoming::Message(text)) => {
                // A line each: a message that is spread over lines is said again on one.
                let line = match text.contains('\n') {
                    true => serde_json::from_str::<Value>(&text).map_or(text, |value| value.to_string()),
                    false => text,
                };
                #[cfg(any(target_os = "macos", windows))]
                if live::lane::route(&active, &line) { continue }
                if owner::catalog_reply(&active, &line) {
                    continue;
                }
                if let Some((mut reply_stream, reply_line)) = note_server_line(&active, &line) {
                    let _ = reply_stream
                        .write_all(reply_line.as_bytes())
                        .and_then(|()| reply_stream.write_all(b"\n"))
                        .and_then(|()| reply_stream.flush());
                    continue;
                }
                if output.write_all(line.as_bytes()).and_then(|()| output.write_all(b"\n")).and_then(|()| output.flush()).is_err() {
                    break 0;
                }
            }
            Ok(Incoming::Ready) if hung_up.load(Ordering::Relaxed) => break 0,
            Ok(Incoming::Ready) => {}
            Ok(Incoming::Closed(why)) => {
                if hung_up.load(Ordering::Relaxed) {
                    break 0;
                }
                eprintln!("cursio: app-server: {}", why.unwrap_or_else(|| "the shared Codex server closed the connection".to_string()));
                break 1;
            }
            Err(_) => break if hung_up.load(Ordering::Relaxed) { 0 } else { 1 },
        }
    };
    hung_up.store(true, Ordering::Release);
    if let Some(sock_path) = steer_sock {
        let _ = std::fs::remove_file(sock_path);
    }
    code
}

/// The command of the local `codex app-server` that a fresh Thread's relay runs: `codex` as the way that `crate::agents::way_to` finds in
/// `dirs`, and never the bare name (the system would look that up on the PATH that this program was started with, a relative entry of it in
/// the project that the child starts in). No way: it is told, and nothing is run (fix114 q1).
fn local_server_command(codex: &str, dirs: &[PathBuf], args: &[String]) -> Result<Command, String> {
    let program = crate::agents::way_to(codex, dirs).ok_or_else(|| format!("cannot run {codex}: it is not on this computer"))?;
    let mut command = crate::os_exec::command(program);
    command.arg("app-server").args(args);
    Ok(command)
}

/// `cursio app-server`: the adapter's server, which is the daemon when `CURSIO_CODEX_SOCK` names one, or a local
/// `codex app-server` child with steering relay when `CURSIO_CODEX_STEER_SOCK` is set for a fresh Thread.
pub fn relay(args: &[String]) -> i32 {
    if std::env::var_os("CURSIO_CODEX_SOCK").is_none() && std::env::var_os(STEER_SOCK_ENV).is_some() {
        let codex = codex_program();
        let mut command = match local_server_command(&codex, &crate::agents::search_dirs(), args) {
            Ok(command) => command,
            Err(why) => {
                eprintln!("cursio: app-server: {why}");
                return 127;
            }
        };
        let mut child = match command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::inherit()).spawn() {
            Ok(child) => child,
            Err(error) => {
                eprintln!("cursio: app-server: cannot run {codex}: {}", crate::io_words::why(&error));
                return if error.kind() == io::ErrorKind::NotFound { 127 } else { 126 };
            }
        };
        let ( Some(stdin), Some(stdout) ) = (child.stdin.take(), child.stdout.take()) else { return 1 };
        let Ok(link) = Link::connect_within(stdout, stdin, Framing::Lines, Proxy(Some(child)), Duration::ZERO) else {
            return 1;
        };
        let sock = std::env::var_os(STEER_SOCK_ENV).filter(|v| !v.is_empty()).map(PathBuf::from);
        let owner = owner::Owner::local(std::env::var_os("CODEX_HOME").is_some());
        return pump_on(io::BufReader::new(io::stdin()), io::stdout(), link, sock.as_deref(), Some(owner));
    }
    serve(&Target::here(), io::BufReader::new(io::stdin()), io::stdout())
}

/// The relay for a daemon at `target`. When its socket is gone (the minute that the daemon holds a session is a minute,
/// and the daemon can have ended in the time since the bridge asked) it is an error that the adapter reports: no
/// daemon is started in its place, and `codex` is not run.
fn serve(target: &Target, input: impl BufRead + Send + 'static, output: impl Write) -> i32 {
    match open(target) {
        Ok((link, _)) => pump(input, output, link),
        Err(why) => {
            eprintln!("cursio: app-server: not connecting to the shared Codex server ({why}); one is never started from here");
            1
        }
    }
}

#[cfg(test)]
mod hostile_tests;

/// Who can reach the steering socket of a Thread, and who is told what a person typed (the read of the doors that open inward, s1).
#[cfg(test)]
mod doors_tests;

/// The steering socket's name when the temporary folder is long (fix107 s3).
#[cfg(test)]
mod steer_socket_tests;

/// The PATH that the proxy's `codex` is looked for in (fix107 s6).
#[cfg(test)]
mod proxy_path_tests;

/// Which `codex` the local relay of a Thread starts (fix114 q1).
#[cfg(test)]
mod program_tests;

/// The person's `codex` that the adapter is told to run by its whole way, and when the relay has one to run at all (a fresh adapter folder).
#[cfg(test)]
mod own_codex_tests;

/// The compile cache of Node on the start of the adapter from its folder (build89 s1).
#[cfg(test)]
mod compile_cache_tests;

/// The program that the adapter is run as when it is given as a name (b1550).
#[cfg(test)]
mod adapter_program_tests;

/// The place that Codex keeps its socket in on Windows, and what is done with a file that stands there.
#[cfg(all(test, windows))]
mod windows_socket_tests;

/// The turn that the relay holds when a completion comes for a turn that was replaced (b2983).
#[cfg(test)]
mod late_completion_tests;

#[cfg(test)]
mod followup_tests;

/// The thread that the adapter makes beside a chat to write its title, which the relay leaves alone.
#[cfg(test)]
mod ephemeral_thread_tests;

/// The PATH of the line that was given when its `npx` was found in a folder that this process's PATH lacks (b5824).
#[cfg(test)]
mod launcher_path_tests;

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use crate::os_socket::Listener as UnixListener;

    /// A link made with the program's own time for the daemon to answer the upgrade.
    fn connect(reader: impl Read + Send + 'static, writer: impl Write + Send + 'static, framing: Framing, proxy: Proxy) -> Result<Link, String> {
        Link::connect_within(reader, writer, framing, proxy, UPGRADE_WITHIN)
    }
    use std::collections::VecDeque;
    use std::sync::Condvar;
    use std::thread::JoinHandle;

    // ---- a pipe in memory, so that no test needs a socket or a process

    /// What is in the pipe, and whether its writing end is closed.
    type Queue = (VecDeque<u8>, bool);

    #[derive(Clone, Default)]
    struct Pipe(Arc<(Mutex<Queue>, Condvar)>);
    struct PipeWriter(Pipe);
    struct PipeReader(Pipe);

    fn pipe() -> (PipeReader, PipeWriter) {
        let pipe = Pipe::default();
        (PipeReader(pipe.clone()), PipeWriter(pipe))
    }

    impl Write for PipeWriter {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            let (lock, wake) = &*(self.0).0;
            lock.lock().unwrap().0.extend(bytes);
            wake.notify_all();
            Ok(bytes.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl Drop for PipeWriter {
        fn drop(&mut self) {
            let (lock, wake) = &*(self.0).0;
            lock.lock().unwrap().1 = true;
            wake.notify_all();
        }
    }

    impl Read for PipeReader {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let (lock, wake) = &*(self.0).0;
            let mut state = lock.lock().unwrap();
            while state.0.is_empty() && !state.1 {
                state = wake.wait(state).unwrap();
            }
            let n = buf.len().min(state.0.len());
            for slot in buf.iter_mut().take(n) {
                *slot = state.0.pop_front().unwrap();
            }
            Ok(n)
        }
    }

    // ---- a daemon that is not one: it says what the real one is read to say

    /// A frame from the server: not masked.
    fn from_server(opcode: u8, fin: bool, payload: &[u8]) -> Vec<u8> {
        let mut out = vec![if fin { 0x80 } else { 0 } | opcode];
        match payload.len() {
            n if n < 126 => out.push(n as u8),
            n if n <= 0xffff => {
                out.push(126);
                out.extend((n as u16).to_be_bytes());
            }
            n => {
                out.push(127);
                out.extend((n as u64).to_be_bytes());
            }
        }
        out.extend(payload);
        out
    }

    /// What the daemon was told, and the head of the request that upgraded the connection.
    #[derive(Default)]
    struct Heard {
        head: String,
        messages: Vec<Value>,
        closed: bool,
    }

    struct StandIn {
        heard: Arc<Mutex<Heard>>,
        thread: JoinHandle<()>,
    }

    /// A daemon with these threads loaded, listed `page` at a time. It says something that is not an answer before
    /// each answer, splits the answer to `initialize` in two frames, pings once, and refuses what it does not know.
    /// `answers` is false for a daemon that listens and never says a word.
    fn stand_in(loaded: &[&str], page: usize, answers: bool) -> (Link, StandIn) {
        let (to_daemon_reader, to_daemon) = pipe();
        let (from_daemon_reader, from_daemon) = pipe();
        let heard = Arc::new(Mutex::new(Heard::default()));
        let loaded: Vec<String> = loaded.iter().map(|id| id.to_string()).collect();
        let note = heard.clone();
        let thread = std::thread::spawn(move || daemon(to_daemon_reader, from_daemon, &loaded, page, answers, &note));
        let link = connect(from_daemon_reader, to_daemon, Framing::Socket, Proxy(None)).unwrap();
        (link, StandIn { heard, thread })
    }

    /// What such a daemon does with one connection, whatever it is (a pipe in memory, or a socket). What it says to a
    /// client that has gone is said to no one.
    fn daemon(mut input: impl Read, mut from_daemon: impl Write, loaded: &[String], page: usize, answers: bool, note: &Mutex<Heard>) {
        fn put(out: &mut impl Write, bytes: &[u8]) {
            let _ = out.write_all(bytes);
        }
        fn say(out: &mut impl Write, value: Value) {
            put(out, &from_server(ws::TEXT, true, value.to_string().as_bytes()));
        }
        let mut buffer = Vec::new();
        let mut chunk = [0u8; 4096];
        let mut upgraded = false;
        let mut active_turn: Option<String> = None;
        // The threads it made ephemeral, which `thread/start` asks for with `"ephemeral": true`.
        let mut ephemeral: Vec<String> = Vec::new();
        loop {
            let Ok(n) = input.read(&mut chunk) else { return };
            if n == 0 {
                return;
            }
            buffer.extend_from_slice(&chunk[..n]);
            if !upgraded {
                let Some(end) = buffer.windows(4).position(|window| window == b"\r\n\r\n") else { continue };
                note.lock().unwrap().head = String::from_utf8_lossy(&buffer[..end]).into_owned();
                buffer.drain(..end + 4);
                upgraded = true;
                let head = "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: x\r\n\r\n";
                put(&mut from_daemon, head.as_bytes());
                put(&mut from_daemon, &from_server(0x9, true, b"are you there"));
            }
            while let Some((_, opcode, payload, used)) = ws::frame(&buffer).unwrap() {
                buffer.drain(..used);
                if opcode == ws::CLOSE {
                    note.lock().unwrap().closed = true;
                    put(&mut from_daemon, &from_server(ws::CLOSE, true, &payload));
                    return;
                }
                if opcode != ws::TEXT {
                    continue;
                }
                let message: Value = serde_json::from_slice(&payload).unwrap();
                note.lock().unwrap().messages.push(message.clone());
                let (Some(id), true) = (message.get("id").cloned(), answers) else { continue };
                say(&mut from_daemon, json!({"method": "remoteControl/status/changed", "params": {}}));
                match message["method"].as_str().unwrap_or_default() {
                    "initialize" => {
                        let whole = json!({"id": id, "result": {"userAgent": "stand-in"}}).to_string();
                        let (first, second) = whole.split_at(9);
                        put(&mut from_daemon, &from_server(ws::TEXT, false, first.as_bytes()));
                        put(&mut from_daemon, &from_server(0x9, true, b"between"));
                        put(&mut from_daemon, &from_server(0x0, true, second.as_bytes()));
                    }
                    "thread/loaded/list" => {
                        let from = message["params"]["cursor"].as_str().and_then(|cursor| cursor.parse::<usize>().ok()).unwrap_or(0);
                        let upto = (from + page).min(loaded.len());
                        let next = if upto < loaded.len() { json!(upto.to_string()) } else { Value::Null };
                        say(&mut from_daemon, json!({"id": id, "result": {"data": loaded[from..upto], "nextCursor": next}}));
                    }
                    // A thread that lasts for a moment beside the chat, as the adapter makes one to write the chat's title: the server calls it ephemeral
                    // in the answer and in the notice that follows it.
                    "thread/start" if message["params"]["ephemeral"] == true => {
                        let tid = format!("e-{}", ephemeral.len() + 1);
                        ephemeral.push(tid.clone());
                        let thread = json!({"id": tid, "ephemeral": true});
                        say(&mut from_daemon, json!({"id": id, "result": {"thread": thread}}));
                        say(&mut from_daemon, json!({"method": "thread/started", "params": {"thread": thread}}));
                    }
                    "thread/resume" | "thread/start" => {
                        let tid = message["params"]["threadId"]
                            .as_str()
                            .or_else(|| loaded.first().map(String::as_str))
                            .unwrap_or("t-1")
                            .to_string();
                        say(&mut from_daemon, json!({"id": id, "result": {"thread": {"id": tid}}}));
                    }
                    "turn/start" => {
                        let tid = message["params"]["threadId"].as_str().unwrap_or("t-1").to_string();
                        let turn_id = message["params"]["turnId"].as_str().unwrap_or("turn-1").to_string();
                        // The turn of an ephemeral thread is not the turn that a steer is for, and it ends at once here (on the real server, in seconds).
                        let beside = ephemeral.contains(&tid);
                        if !beside {
                            active_turn = Some(turn_id.clone());
                        }
                        say(&mut from_daemon, json!({"method": "turn/started", "params": {"threadId": tid, "turn": {"id": turn_id}}}));
                        say(&mut from_daemon, json!({"id": id, "result": {"turn": {"id": turn_id}}}));
                        if beside {
                            say(&mut from_daemon, json!({"method": "turn/completed", "params": {"threadId": tid, "turn": {"id": turn_id}}}));
                        }
                    }
                    "turn/steer" => {
                        let tid = message["params"]["threadId"].as_str().unwrap_or_default();
                        let expected = message["params"]["expectedTurnId"].as_str().unwrap_or_default();
                        let has_input = message["params"]["input"].as_array().is_some_and(|items| !items.is_empty());
                        let turn_matches = active_turn.as_deref().map_or(!expected.is_empty(), |active| active == expected);
                        if loaded.iter().any(|known| known == tid) && turn_matches && has_input {
                            say(&mut from_daemon, json!({"id": id, "result": {"turnId": expected}}));
                        } else {
                            say(&mut from_daemon, json!({"id": id, "error": {"code": -32600, "message": "no active turn to steer"}}));
                        }
                    }
                    other => say(&mut from_daemon, json!({"id": id, "error": {"code": -32601, "message": format!("no {other}")}})),
                }
            }
        }
    }

    fn soon() -> Instant {
        Instant::now() + crate::testkit::slack_for(Duration::from_secs(5))
    }

    // ---- the framing

    #[test]
    fn a_frame_is_masked_the_way_rfc_6455_says() {
        // The example of the RFC: "Hello", masked with 37 fa 21 3d.
        assert_eq!(ws::encode(ws::TEXT, b"Hello", [0x37, 0xfa, 0x21, 0x3d]), [0x81, 0x85, 0x37, 0xfa, 0x21, 0x3d, 0x7f, 0x9f, 0x4d, 0x51, 0x58]);
        for size in [0, 125, 126, 300, 65535, 65536, 70_000] {
            let payload: Vec<u8> = (0..size).map(|n| (n % 251) as u8).collect();
            let bytes = ws::encode(ws::TEXT, &payload, ws::mask());
            let (fin, opcode, back, used) = ws::frame(&bytes).unwrap().unwrap();
            assert_eq!((fin, opcode, used, back == payload), (true, ws::TEXT, bytes.len(), true), "size {size}");
            // Not all there yet: nothing is said until it is.
            assert_eq!(ws::frame(&bytes[..bytes.len() - 1]).unwrap(), None, "size {size}");
        }
        assert_ne!(ws::mask(), ws::mask(), "a mask is not the same twice");
    }

    #[test]
    fn what_the_server_says_is_read_in_whatever_pieces_it_comes() {
        let mut said = b"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\n\r\n".to_vec();
        said.extend(from_server(ws::TEXT, true, b"{\"a\":1}"));
        said.extend(from_server(ws::TEXT, false, b"{\"b\""));
        said.extend(from_server(0x9, true, b"?"));
        said.extend(from_server(0x0, false, b":2"));
        said.extend(from_server(0xA, true, b""));
        said.extend(from_server(0x0, true, b"}"));
        said.extend(from_server(ws::TEXT, true, &vec![b'x'; 70_000]));
        said.extend(from_server(ws::CLOSE, true, &[3, 232]));
        let expected = vec![
            ws::Event::Ready,
            ws::Event::Message("{\"a\":1}".into()),
            ws::Event::Ping(b"?".to_vec()),
            ws::Event::Message("{\"b\":2}".into()),
            ws::Event::Message("x".repeat(70_000)),
            ws::Event::Close,
        ];
        let mut whole = ws::Decoder::default();
        assert_eq!(whole.push(&said).unwrap(), expected);
        for size in [1, 2, 3, 7, 100, 4096] {
            let mut decoder = ws::Decoder::default();
            let got: Vec<ws::Event> = said.chunks(size).flat_map(|piece| decoder.push(piece).unwrap()).collect();
            assert_eq!(got, expected, "{size} bytes at a time");
        }
    }

    #[test]
    fn what_is_not_a_websocket_is_said_so() {
        let mut decoder = ws::Decoder::default();
        let refused = decoder.push(b"HTTP/1.1 400 Bad Request\r\n\r\n").unwrap_err();
        assert!(refused.contains("did not take the upgrade") && refused.contains("400"), "{refused}");
        // A proxy that spoke lines would have said JSON, or nothing that ends.
        assert!(ws::Decoder::default().push(b"{\"id\":1,\"error\":{}}\r\n\r\n").is_err());
        assert!(ws::Decoder::default().push(&vec![b'x'; 20_000]).is_err());
        let mut huge = ws::Decoder::default();
        assert!(huge.push(b"HTTP/1.1 101 x\r\n\r\n\x81\x7f\xff\xff\xff\xff\xff\xff\xff\xff").is_err(), "a frame that cannot be held");
        let mut odd = ws::Decoder::default();
        assert!(odd.push(b"HTTP/1.1 101 x\r\n\r\n\x83\x00").is_err(), "a kind of frame that is not one");

        // Continuation frames without `fin` are bounded by `MOST_IN_A_MESSAGE`.
        let mut fragments = ws::Decoder::default();
        fragments.push(b"HTTP/1.1 101 x\r\n\r\n").unwrap();
        let piece = vec![b'a'; 16 << 20];
        fragments.push(&from_server(ws::TEXT, false, &piece)).unwrap();
        for _ in 0..3 {
            fragments.push(&from_server(0x0, false, &piece)).unwrap();
        }
        assert!(fragments.push(&from_server(0x0, false, b"a")).is_err(), "a fragmented message past MOST_IN_A_MESSAGE is refused");

        // A line without a newline in `Framing::Lines` mode is bounded by `MOST_IN_A_LINE`.
        let (to_proxy_reader, to_proxy) = pipe();
        let (from_proxy_reader, mut from_proxy) = pipe();
        let link = connect(from_proxy_reader, to_proxy, Framing::Lines, Proxy(None)).unwrap();
        let _keep = to_proxy_reader;
        let chunk = vec![b'x'; 4 << 20];
        for _ in 0..4 {
            from_proxy.write_all(&chunk).unwrap();
        }
        from_proxy.write_all(b"x").unwrap();
        match link.incoming.recv_timeout(crate::testkit::slack_for(Duration::from_secs(10))) {
            Ok(Incoming::Closed(Some(why))) => assert!(why.contains("line"), "{why}"),
            other => panic!("expected Closed with line limit error, got {other:?}"),
        }
    }

    // ---- the question

    #[test]
    fn the_daemon_is_asked_in_its_own_words_and_says_what_it_holds() {
        let (link, daemon) = stand_in(&["t-1", "t-2"], 10, true);
        assert!(holds(&link, "t-2", soon()).unwrap());
        assert!(!holds(&stand_in(&["t-1"], 10, true).0, "t-2", soon()).unwrap(), "a thread that is not loaded");
        drop(link);
        daemon.thread.join().unwrap();
        let heard = daemon.heard.lock().unwrap();
        assert!(heard.head.starts_with("GET / HTTP/1.1\r\n"), "{}", heard.head);
        for line in ["Upgrade: websocket", "Connection: Upgrade", "Sec-WebSocket-Version: 13", "Sec-WebSocket-Key: "] {
            assert!(heard.head.contains(line), "{line} in {}", heard.head);
        }
        // `initialize` first, with who is asking; then `initialized`, which no one answers; then the list.
        let seen: Vec<&str> = heard.messages.iter().map(|message| message["method"].as_str().unwrap()).collect();
        assert_eq!(seen, ["initialize", "initialized", "thread/loaded/list"]);
        assert_eq!(heard.messages[0]["params"]["clientInfo"]["name"], "cursio");
        assert_eq!(heard.messages[1].get("id"), None, "a notification has no id");
        assert!(heard.messages.iter().all(|message| message.get("jsonrpc").is_none()), "the server's messages have no jsonrpc");
    }

    #[test]
    fn a_thread_on_a_later_page_of_the_list_is_found() {
        let ids: Vec<String> = (0..25).map(|n| format!("thread-{n}")).collect();
        let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
        let (link, _daemon) = stand_in(&ids, 10, true);
        assert!(holds(&link, "thread-24", soon()).unwrap());
        let (link, daemon) = stand_in(&ids, 10, true);
        assert!(!holds(&link, "thread-99", soon()).unwrap());
        drop(link);
        daemon.thread.join().unwrap();
        let asked = daemon.heard.lock().unwrap().messages.iter().filter(|message| message["method"] == "thread/loaded/list").count();
        assert_eq!(asked, 3, "all the pages, and no more");
    }

    #[test]
    fn a_daemon_that_does_not_answer_or_refuses_is_not_joined() {
        let (link, _daemon) = stand_in(&["t"], 10, false);
        let silent = holds(&link, "t", Instant::now() + Duration::from_millis(300)).unwrap_err();
        assert!(silent.contains("no answer in time"), "{silent}");
        // A daemon that is out of date, or one that has not the request, says no and that is not a yes.
        let (link, _daemon) = stand_in(&["t"], 10, true);
        let refused = link.ask(9, "thread/nope", json!({}), soon()).unwrap_err();
        assert!(refused.contains("no thread/nope"), "{refused}");
    }

    #[test]
    fn a_connection_that_ends_before_it_is_ready_says_why() {
        let (reader, writer) = pipe();
        let (_unused, to_daemon) = pipe();
        drop(writer);
        let ended = connect(reader, to_daemon, Framing::Socket, Proxy(None)).err().unwrap();
        assert!(ended.contains("ended"), "{ended}");
        let (reader, mut writer) = pipe();
        let (_unused, to_daemon) = pipe();
        writer.write_all(b"HTTP/1.1 404 Not Found\r\n\r\n").unwrap();
        let refused = connect(reader, to_daemon, Framing::Socket, Proxy(None)).err().unwrap();
        assert!(refused.contains("404"), "{refused}");
    }

    #[test]
    fn a_proxy_that_speaks_lines_is_asked_in_lines() {
        let (to_proxy_reader, to_proxy) = pipe();
        let (from_proxy_reader, mut from_proxy) = pipe();
        let link = connect(from_proxy_reader, to_proxy, Framing::Lines, Proxy(None)).unwrap();
        let answer = std::thread::spawn(move || {
            let mut said = String::new();
            let mut one = [0u8; 1];
            let mut input = to_proxy_reader;
            while !said.ends_with('\n') {
                input.read_exact(&mut one).unwrap();
                said.push(one[0] as char);
            }
            let request: Value = serde_json::from_str(&said).unwrap();
            from_proxy.write_all(format!("{{\"id\":{},\"result\":{{\"data\":[\"t\"]}}}}\n", request["id"]).as_bytes()).unwrap();
            said
        });
        let page = link.ask(5, "thread/loaded/list", json!({}), soon()).unwrap();
        assert_eq!(page["data"][0], "t");
        assert!(answer.join().unwrap().starts_with("{\"id\":5,\"method\":\"thread/loaded/list\""));
    }

    // ---- the relay

    /// A place to write that the test can read, for the output of the relay.
    #[derive(Clone, Default)]
    struct Sink(Arc<Mutex<Vec<u8>>>);

    impl Write for Sink {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn the_relay_carries_lines_to_the_daemon_and_its_messages_back_as_lines() {
        let (link, daemon) = stand_in(&["t-1"], 10, true);
        let sink = Sink::default();
        let input = "{\"id\":7,\"method\":\"thread/resume\",\"params\":{\"threadId\":\"t-1\"}}\n\n{\"id\":8,\"method\":\"thread/loaded/list\",\"params\":{}}\n";
        let code = pump(io::Cursor::new(input.as_bytes().to_vec()), sink.clone(), link);
        assert_eq!(code, 0, "the adapter was done: that is not a failure");
        daemon.thread.join().unwrap();
        let heard = daemon.heard.lock().unwrap();
        assert!(heard.closed, "the daemon is told goodbye");
        assert_eq!(heard.messages[0], json!({"id": 7, "method": "thread/resume", "params": {"threadId": "t-1"}}), "as it was said");
        assert_eq!(heard.messages.len(), 2, "the empty line is not a message");
        // The daemon's answers are lines; which of them arrived before the end is up to the timing, but each is one line of JSON.
        let said = String::from_utf8(sink.0.lock().unwrap().clone()).unwrap();
        assert!(said.lines().all(|line| serde_json::from_str::<Value>(line).is_ok()), "{said}");
    }

    #[test]
    fn a_message_that_spans_lines_goes_on_one_and_a_daemon_that_leaves_ends_the_relay() {
        let (reader, mut daemon) = pipe();
        let (_unused, to_daemon) = pipe();
        daemon.write_all(b"HTTP/1.1 101 Switching Protocols\r\n\r\n").unwrap();
        let link = connect(reader, to_daemon, Framing::Socket, Proxy(None)).unwrap();
        daemon.write_all(&from_server(ws::TEXT, true, b"{\"id\": 1,\n \"result\": {}}")).unwrap();
        daemon.write_all(&from_server(ws::CLOSE, true, &[3, 232])).unwrap();
        let sink = Sink::default();
        // An input that does not end: the daemon is what ends this.
        let (input, _keep_open) = pipe();
        let code = pump(io::BufReader::new(input), sink.clone(), link);
        assert_eq!(code, 1, "the daemon went and the adapter did not");
        assert_eq!(String::from_utf8(sink.0.lock().unwrap().clone()).unwrap(), "{\"id\":1,\"result\":{}}\n");
    }

    // ---- the commands

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_string).collect()
    }

    #[test]
    fn only_the_adapter_of_codex_that_goes_back_to_a_session_goes_through_the_bridge() {
        let this = std::env::current_exe().unwrap().to_string_lossy().into_owned();
        let adapter = words("npx -y @agentclientprotocol/codex-acp");
        let wrapped = wrap(&adapter, Some("abc-123"));
        assert_eq!(wrapped[1..], words("codex-bridge --resume abc-123 -- npx -y @agentclientprotocol/codex-acp")[..]);
        assert_eq!(wrapped[0], this);
        // A new session has nothing to wait for; another agent is not Codex; one that was wrapped is not again.
        assert_eq!(wrap(&adapter, None), adapter);
        let claude = words("npx -y @agentclientprotocol/claude-agent-acp");
        assert_eq!(wrap(&claude, Some("abc")), claude);
        assert_eq!(wrap(&words("omp acp"), Some("abc")), words("omp acp"));
        assert_eq!(wrap(&wrapped, Some("abc-123")), wrapped);
        // The adapter installed, or run by its own name.
        assert_eq!(wrap(&words("/usr/local/bin/codex-acp"), Some("x"))[1], "codex-bridge");
        assert_eq!(wrap(&words("codex-acp"), Some("x"))[1], "codex-bridge");
        assert_eq!(wrap(&words("codex-acp-fork"), Some("x")), words("codex-acp-fork"));
    }

    #[test]
    fn the_bridge_is_told_a_session_and_an_adapter() {
        assert_eq!(parse(&words("--resume a-1 -- npx -y x")).unwrap(), (Some("a-1".to_string()), words("npx -y x")));
        assert_eq!(parse(&words("-- npx")).unwrap(), (None, words("npx")));
        // What follows the second `--` is the adapter's.
        assert_eq!(parse(&words("--resume a -- npx -- b")).unwrap().1, words("npx -- b"));
        for bad in ["", "--resume", "--resume a;b -- x", "--resume $(x) -- x", "--resume a", "--resume a --", "--bogus -- x", "npx"] {
            assert!(parse(&words(bad)).is_err(), "{bad}");
        }
    }

    // ---- where the shared server is, and that `codex` is not run unless it is there

    /// Says, as `SKIPPED`, that the test that runs ended early because of the place it runs in.
    #[cfg(unix)]
    fn skipped(why: &str) {
        let test = std::thread::current();
        println!("SKIPPED: {}: {why}", test.name().unwrap_or("a test"));
    }

    /// Anything that the user id in the name of a folder could be.
    #[cfg(unix)]
    const UID: u32 = 7;

    /// A short folder of its own that stands for `/tmp` (the path of a socket has to stay under about a hundred bytes,
    /// and the name that Codex gives its own is 64), with a home of Codex and a `bin` in it. Gone when the test is.
    #[cfg(unix)]
    struct Place(PathBuf);

    #[cfg(unix)]
    impl Place {
        fn new() -> Option<Place> {
            static COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            let dir = PathBuf::from(format!("/tmp/cb{}-{}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed)));
            let _ = std::fs::remove_dir_all(&dir);
            match std::fs::create_dir_all(dir.join("bin")) {
                Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
                    skipped(&format!("this place does not let a program make a folder in /tmp ({error})"));
                    None
                }
                other => {
                    other.unwrap();
                    Some(Place(dir))
                }
            }
        }

        /// The socket that Codex would make for the home in here.
        fn socket(&self) -> PathBuf {
            sockets_of(&self.0.join("home"), &self.0, UID)[0].clone()
        }

        /// The folder for it, made with the permissions asked for (Codex makes it for this user alone).
        #[cfg(unix)]
        fn folder(&self, mode: u32) {
            #[cfg(unix)]
            use std::os::unix::fs::PermissionsExt;
            let folder = self.socket().parent().unwrap().to_path_buf();
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(mode)).unwrap();
        }

        /// Looking for the home in here, and a `codex` that is looked for in `bin` first. The stand-in is a program that is run
        /// fresh, and a machine that has a dozen builds on it is slow to run one for longer than the program's own time to
        /// answer (4 s for the upgrade): a test is given a ceiling that is not that, and ends when the stand-in has answered.
        fn target(&self) -> Target {
            let path = format!("{}:/usr/bin:/bin", self.0.join("bin").display());
            Target {
                sockets: sockets_of(&self.0.join("home"), &self.0, UID).to_vec(),
                codex: "codex".into(),
                path: Some(path.into()),
                framing: Framing::Socket,
                upgrade_within: Duration::from_secs(60),
                ask_within: Duration::from_secs(120),
            }
        }

        fn lines(&self, file: &str) -> Vec<String> {
            std::fs::read_to_string(self.0.join(file)).map(|text| text.lines().map(str::to_string).collect()).unwrap_or_default()
        }

        /// What the stand-in `codex` was run with, a line for each time it was run.
        fn started(&self) -> Vec<String> {
            self.lines("started")
        }
    }

    #[cfg(unix)]
    impl Drop for Place {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A `codex` that is not one. It adds what it was run with to `started` and its process id to `pids`, and when it is
    /// run as `app-server proxy --sock PATH` it carries bytes between its input and output and that socket, as the real
    /// proxy does (it is written in perl, which every computer these tests run on has, with sockets in it).
    #[cfg(unix)]
    fn stand_in_codex(place: &Place) -> bool {
        let perl = "my $s = IO::Socket::UNIX->new(Peer => $ARGV[0]) or exit 3; binmode STDIN; binmode STDOUT; binmode $s; $| = 1; \
                    my $sel = IO::Select->new(\\*STDIN, $s); \
                    while (my @ready = $sel->can_read) { for my $fh (@ready) { my $n = sysread($fh, my $buf, 65536); exit 0 unless $n; \
                    syswrite(($fh == $s ? \\*STDOUT : $s), $buf); } }";
        let script = "#!/bin/sh\necho \"$*\" >> DIR/started\necho $$ >> DIR/pids\n[ \"$1 $2 $3\" = \"app-server proxy --sock\" ] || exit 2\n\
                      exec perl -MIO::Socket::UNIX -MIO::Select -e 'PERL' \"$4\"\n";
        let script = script.replace("DIR", &place.0.display().to_string()).replace("PERL", perl);
        crate::testkit::stage::executable(&place.0.join("bin").join("codex"), script);
        let works = Command::new("perl").args(["-MIO::Socket::UNIX", "-MIO::Select", "-e", "1"]).stderr(Stdio::null()).status().is_ok_and(|status| status.success());
        if !works {
            skipped("no perl with sockets here, to stand in for the proxy");
        }
        works
    }

    /// Listens where Codex would make the socket, in a folder with these permissions. Where the place the tests run in
    /// does not let a program listen on a socket there is none to try: that is said, as `SKIPPED`, and the answer is `None`.
    #[cfg(unix)]
    fn listen(place: &Place, mode: u32) -> Option<UnixListener> {
        place.folder(mode);
        match UnixListener::bind(place.socket()) {
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
                skipped(&format!("this place does not let a program listen on a socket ({error})"));
                None
            }
            other => Some(other.unwrap()),
        }
    }

    /// A server that takes a connection and lets go of it.
    #[cfg(unix)]
    fn drops_connections(listener: UnixListener) {
        std::thread::spawn(move || listener.incoming().flatten().for_each(drop));
    }

    /// A server that answers each connection the way the stand-in daemon does, with these threads loaded.
    #[cfg(unix)]
    fn answers_connections(listener: UnixListener, loaded: &[&str]) {
        let loaded: Vec<String> = loaded.iter().map(|id| id.to_string()).collect();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let loaded = loaded.clone();
                std::thread::spawn(move || {
                    let writer = stream.try_clone().unwrap();
                    daemon(stream, writer, &loaded, 10, true, &Mutex::new(Heard::default()));
                });
            }
        });
    }

    /// Whether a process of this id is still there (one that has ended and been waited for is not).
    #[cfg(unix)]
    fn alive(pid: i32) -> bool {
        // SAFETY: signal 0 only asks.
        unsafe { libc::kill(pid, 0) == 0 }
    }

    // The name is the SHA-256 of the text of a Unix path that a real server logged, and a socket of Codex stands in `/tmp/codex-daemon-<uid>`
    // there; Windows has neither the folder nor that spelling of a path.
    #[cfg(unix)]
    #[test]
    fn the_socket_has_the_name_that_codex_gave_it() {
        // What the log of a real server showed (it listened at /private/tmp/codex-daemon-501/7d34...) is the SHA-256 of the text of the place that the
        // socket has in its home; the name below is that rule for the home of `ann`, in the place of the home that the log was of.
        let [named, natural] = sockets_of(Path::new("/Users/ann/.codex"), Path::new("/tmp"), 501);
        assert_eq!(named, Path::new("/tmp/codex-daemon-501/2a64508a291142e84ba3feaf2c1b984dbac03104bed1cbaab4661a5934b5753d"));
        assert_eq!(natural, Path::new("/Users/ann/.codex/app-server-control/app-server-control.sock"));
        assert!(named.as_os_str().len() < 104, "it has to fit in a socket's address on a Mac");
    }

    #[cfg(unix)]
    #[test]
    fn the_home_of_codex_is_found_the_way_codex_finds_it() {
        let os = |text: &str| Some(OsString::from(text));
        assert_eq!(homes(None, os("/Users/me")), [PathBuf::from("/Users/me/.codex")]);
        assert_eq!(homes(os("/where/codex"), os("/Users/me")), [PathBuf::from("/where/codex")]);
        assert_eq!(homes(os(""), os("/Users/me")), [PathBuf::from("/Users/me/.codex")], "set and empty is not set");
        assert!(homes(None, None).is_empty() && homes(None, os("")).is_empty(), "no home, no place to look");
        // A home that is a link is given as it is and as it resolves.
        let Some(place) = Place::new() else { return };
        std::fs::create_dir(place.0.join("real")).unwrap();
        crate::os_fs::symlink(place.0.join("real"), place.0.join("link")).unwrap();
        assert_eq!(homes(Some(place.0.join("link").into()), None), [place.0.join("link"), crate::os_fs::canonical(place.0.join("real")).unwrap()]);
    }

    #[cfg(unix)]
    #[test]
    fn with_no_socket_there_is_nothing_to_ask_and_codex_is_not_run() {
        let Some(place) = Place::new() else { return };
        stand_in_codex(&place);
        // Not even the folder that the sockets are in.
        let why = daemon_holds(&place.target(), "t").unwrap_err();
        assert!(why.contains("no control socket") && why.contains(&place.socket().display().to_string()), "{why}");
        assert!(!place.socket().parent().unwrap().exists(), "nothing was made");
        assert!(place.started().is_empty(), "codex was run: {:?}", place.started());
        // The relay is in the same case: an error, and no server started in its place.
        let (input, _kept_open) = pipe();
        let sink = Sink::default();
        assert_eq!(serve(&place.target(), io::BufReader::new(input), sink.clone()), 1);
        assert!(sink.0.lock().unwrap().is_empty());
        assert!(place.started().is_empty(), "codex was run: {:?}", place.started());
    }

    #[cfg(unix)]
    #[test]
    fn a_file_that_was_left_in_the_place_of_the_socket_is_not_one() {
        let Some(place) = Place::new() else { return };
        stand_in_codex(&place);
        place.folder(0o700);
        std::fs::write(place.socket(), "left over").unwrap();
        let why = daemon_holds(&place.target(), "t").unwrap_err();
        assert!(why.contains("is not a socket"), "{why}");
        assert!(place.started().is_empty(), "codex was run: {:?}", place.started());
    }

    #[cfg(unix)]
    #[test]
    fn a_socket_that_nothing_listens_on_any_more_refuses_and_codex_is_not_run() {
        let Some(place) = Place::new() else { return };
        stand_in_codex(&place);
        // A server that was killed leaves its socket, and the connection to it is refused.
        // Another test's `fork()` while `UnixListener::bind` is between `socket` and `FIOCLEX` on macOS can inherit the
        // listening descriptor until its `exec`, so if that happens we make a fresh one until the socket refuses at once.
        let mut ready = false;
        for _ in 0..8 {
            let _ = std::fs::remove_file(place.socket());
            let Some(listener) = listen(&place, 0o700) else { return };
            drop(listener);
            if matches!(UnixStream::connect(place.socket()), Err(ref err) if err.kind() == io::ErrorKind::ConnectionRefused) {
                ready = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(ready && place.socket().exists());
        let why = daemon_holds(&place.target(), "t").unwrap_err();
        assert!(why.contains("nothing listens"), "{why}");
        assert!(place.started().is_empty(), "codex was run: {:?}", place.started());
        assert_eq!(serve(&place.target(), io::BufReader::new(pipe().0), Sink::default()), 1);
        assert!(place.started().is_empty(), "codex was run: {:?}", place.started());
    }

    #[cfg(unix)]
    #[test]
    fn a_socket_in_a_folder_that_others_can_write_in_is_not_spoken_to() {
        let Some(place) = Place::new() else { return };
        stand_in_codex(&place);
        let Some(listener) = listen(&place, 0o777) else { return };
        drops_connections(listener);
        let why = daemon_holds(&place.target(), "t").unwrap_err();
        assert!(why.contains("others could put a socket"), "{why}");
        assert!(place.started().is_empty(), "codex was run: {:?}", place.started());
    }

    #[cfg(unix)]
    #[test]
    fn a_socket_that_takes_a_connection_and_drops_it_is_found_and_is_given_to_the_proxy_by_its_path() {
        let Some(place) = Place::new() else { return };
        if !stand_in_codex(&place) {
            return;
        }
        let Some(listener) = listen(&place, 0o700) else { return };
        drops_connections(listener);
        let socket = place.socket();
        assert_eq!(find_socket(std::slice::from_ref(&socket), CONNECT_WITHIN).unwrap(), socket, "it takes the connection");
        assert!(place.started().is_empty(), "looking is not running codex");
        // The server says nothing, so nothing is learned; but the proxy was run, for that socket and no other.
        let why = daemon_holds(&place.target(), "t").unwrap_err();
        assert_eq!(place.started(), [format!("app-server proxy --sock {}", socket.display())], "asking said: {why}");
    }

    #[cfg(unix)]
    #[test]
    fn a_socket_that_answers_is_asked_through_the_proxy_and_nothing_is_left_running() {
        let Some(place) = Place::new() else { return };
        if !stand_in_codex(&place) {
            return;
        }
        let Some(listener) = listen(&place, 0o700) else { return };
        answers_connections(listener, &["t-1"]);
        let (target, socket) = (place.target(), place.socket());
        assert_eq!(daemon_holds(&target, "t-1").unwrap(), Some(socket.clone()), "the socket it was held on");
        assert_eq!(daemon_holds(&target, "t-2").unwrap(), None, "a thread that is not loaded");
        let line = format!("app-server proxy --sock {}", socket.display());
        assert_eq!(place.started(), [line.clone(), line], "the proxy had the socket's own path, twice");
        let pids = place.lines("pids");
        assert_eq!(pids.len(), 2);
        for pid in pids {
            assert!(!alive(pid.parse().unwrap()), "the proxy {pid} is still running");
        }
    }

    #[cfg(unix)]
    #[test]
    fn the_time_to_answer_is_the_programs_own_unless_a_target_says_another() {
        let here = Target::here();
        assert_eq!((here.upgrade_within, here.ask_within), (UPGRADE_WITHIN, ASK_WITHIN), "what the program runs with");
        assert_eq!((UPGRADE_WITHIN, ASK_WITHIN), (Duration::from_secs(4), Duration::from_secs(8)), "and they are what they were");
        let Some(place) = Place::new() else { return };
        if !stand_in_codex(&place) {
            return;
        }
        let Some(listener) = listen(&place, 0o700) else { return };
        // A server that takes the connection and never says a word.
        std::thread::spawn(move || listener.incoming().flatten().for_each(std::mem::forget));
        // The stand-in has never been run, and the system holds the first run of such a program back, one at a time over the whole Mac
        // (seconds, when builds are linking): its 6 s below ran out before it had started, and its line was not there (`left: 0`). It is
        // run once here with no words, which it answers by ending, and what that run wrote is taken away: the 6 s are for the answer.
        crate::testkit::stage::first_run(&place.0.join("bin").join("codex"));
        for file in ["started", "pids"] {
            let _ = std::fs::remove_file(place.0.join(file));
        }
        // Long enough for the stand-in to be started and to write its line: 300 ms was not, on a Mac with other builds
        // going, and 2 s was not at a load average of 40.
        let target = Target { upgrade_within: Duration::from_secs(6), ..place.target() };
        let why = daemon_holds(&target, "t").unwrap_err();
        assert!(why.contains("did not answer the upgrade in time"), "{why}");
        assert_eq!(place.started().len(), 1, "the proxy was run once, and not left running");
        for pid in place.lines("pids") {
            assert!(!alive(pid.parse().unwrap()), "the proxy {pid} is still running");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_proxy_that_is_let_go_of_is_gone() {
        // One that does not end by itself is killed and waited for.
        let child = Command::new("sleep").arg("30").spawn().unwrap();
        let pid = child.id() as i32;
        let begun = Instant::now();
        drop(Proxy(Some(child)));
        assert!(!alive(pid), "still running");
        assert!(begun.elapsed() < crate::testkit::slack_below(Duration::from_secs(10), Duration::from_secs(30)));
    }

    #[test]
    fn letting_go_of_the_link_closes_the_proxys_input_though_the_listener_holds_a_copy() {
        // The proxy's output does not end, so the thread that listens keeps its copy of the writer: it is the link's own
        // letting go that has to close the input, for that is what ends a proxy that started another program.
        let (from_proxy, _proxy_output) = pipe();
        let (to_proxy_reader, to_proxy) = pipe();
        let link = connect(from_proxy, to_proxy, Framing::Lines, Proxy(None)).unwrap();
        drop(link);
        let (lock, _) = &*(to_proxy_reader.0).0;
        assert!(lock.lock().unwrap().1, "the input of the proxy is closed");
    }

    #[test]
    fn a_relay_that_waits_for_a_silent_daemon_has_no_clock_and_the_end_of_the_adapter_wakes_it() {
        // The daemon says nothing and does not end the connection: only the end of the adapter can end the relay.
        let (from_proxy, _proxy_output) = pipe();
        let (_to_proxy_reader, to_proxy) = pipe();
        let link = connect(from_proxy, to_proxy, Framing::Lines, Proxy(None)).unwrap();
        let knocks = link.knock.clone();
        let (adapter_reader, adapter_in) = pipe();
        let (_adapter_out, relay_out) = pipe();
        let relay = std::thread::spawn(move || pump_with_steer(io::BufReader::new(adapter_reader), relay_out, link, None));
        // A knock that is not the end of the adapter changes nothing: the relay is still there when the end comes.
        knocks.send(Incoming::Ready).unwrap();
        drop(adapter_in);
        assert_eq!(relay.join().unwrap(), 0, "it ended because the adapter did");
    }

    #[test]
    fn the_relay_forwards_turn_steer_and_fills_the_active_thread_and_turn_ids() {
        let (link, server) = stand_in(&["t-1"], 50, true);
        let (adapter_reader, mut adapter_in) = pipe();
        let (mut adapter_out, relay_out) = pipe();
        let steer_sock = steer_socket_for_child();
        let steer_copy = steer_sock.clone();
        let relay_thread = std::thread::spawn(move || {
            pump_with_steer(io::BufReader::new(adapter_reader), relay_out, link, Some(&steer_copy))
        });

        let mut out_lines = io::BufReader::new(&mut adapter_out);
        let next_json = |out_lines: &mut io::BufReader<&mut PipeReader>, want_id: u64| -> Value {
            loop {
                let mut line = String::new();
                out_lines.read_line(&mut line).unwrap();
                let value: Value = serde_json::from_str(&line).unwrap();
                if value.get("id") == Some(&json!(want_id)) {
                    return value;
                }
            }
        };

        writeln!(adapter_in, "{}", json!({"id": 1, "method": "thread/resume", "params": {"threadId": "t-1"}})).unwrap();
        assert_eq!(next_json(&mut out_lines, 1)["result"]["thread"]["id"], "t-1");

        writeln!(adapter_in, "{}", json!({"id": 2, "method": "turn/start", "params": {"threadId": "t-1", "turnId": "turn-live-7"}})).unwrap();
        assert_eq!(next_json(&mut out_lines, 2)["result"]["turn"]["id"], "turn-live-7");

        // Wait briefly for the steer socket listener to be ready, then steer via the side-channel socket with an ACP prompt number.
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(2));
        while !steer_sock.exists() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        let steer_req = json!({
            "jsonrpc": "2.0",
            "id": 9,
            "method": "turn/steer",
            "params": {
                "threadId": "s1",
                "expectedTurnId": "3",
                "input": [{"type": "text", "text": "also check Cargo.toml", "text_elements": []}],
            },
        })
        .to_string();
        let reply = send_steer_via_socket(&steer_sock, &steer_req).expect("steer reply");
        let reply_val: Value = serde_json::from_str(&reply).unwrap();
        assert_eq!(reply_val["id"], 9);
        assert_eq!(reply_val["result"]["turnId"], "turn-live-7");

        drop(adapter_in);
        assert_eq!(relay_thread.join().unwrap(), 0);
        server.thread.join().unwrap();
        let heard = server.heard.lock().unwrap();
        let steered = heard.messages.iter().find(|m| m["method"] == "turn/steer").expect("daemon heard turn/steer");
        assert!(steered.get("jsonrpc").is_none(), "codex app-server frames omit jsonrpc: {steered}");
        assert_eq!(steered["params"]["expectedTurnId"], "turn-live-7");
        assert_eq!(steered["params"]["input"][0]["text"], "also check Cargo.toml");
    }

    #[test]
    fn a_thread_made_beside_the_chat_to_write_its_title_does_not_take_the_steer_from_the_turn_that_runs() {
        let (link, server) = stand_in(&["t-1"], 50, true);
        let (adapter_reader, mut adapter_in) = pipe();
        let (mut adapter_out, relay_out) = pipe();
        let steer_sock = steer_socket_for_child();
        let steer_copy = steer_sock.clone();
        let relay_thread = std::thread::spawn(move || {
            pump_with_steer(io::BufReader::new(adapter_reader), relay_out, link, Some(&steer_copy))
        });

        let mut out_lines = io::BufReader::new(&mut adapter_out);
        // What the relay says, up to and with the first line that `wanted` takes.
        let mut next = |wanted: &dyn Fn(&Value) -> bool| -> Value {
            loop {
                let mut line = String::new();
                assert_ne!(out_lines.read_line(&mut line).unwrap(), 0, "the relay ended before it said what was waited for");
                let value: Value = serde_json::from_str(&line).unwrap();
                if wanted(&value) {
                    return value;
                }
            }
        };

        // The chat's own thread, and the turn that runs in it.
        writeln!(adapter_in, "{}", json!({"id": 1, "method": "thread/resume", "params": {"threadId": "t-1"}})).unwrap();
        assert_eq!(next(&|said| said["id"] == 1)["result"]["thread"]["id"], "t-1");
        writeln!(adapter_in, "{}", json!({"id": 2, "method": "turn/start", "params": {"threadId": "t-1", "turnId": "turn-live-7"}})).unwrap();
        assert_eq!(next(&|said| said["id"] == 2)["result"]["turn"]["id"], "turn-live-7");

        // A moment later the adapter makes a thread of its own for the title: the server calls it ephemeral, and one turn begins and ends in it
        // while the chat's turn goes on.
        writeln!(adapter_in, "{}", json!({"id": 3, "method": "thread/start", "params": {"ephemeral": true}})).unwrap();
        assert_eq!(next(&|said| said["id"] == 3)["result"]["thread"]["id"], "e-1");
        writeln!(adapter_in, "{}", json!({"id": 4, "method": "turn/start", "params": {"threadId": "e-1", "turnId": "turn-title-1"}})).unwrap();
        assert_eq!(next(&|said| said["id"] == 4)["result"]["turn"]["id"], "turn-title-1");
        // The relay passes a line on after it has read it, so with the end of the title's turn passed on it has read all that came before.
        next(&|said| said["method"] == "turn/completed");

        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(2));
        while !steer_sock.exists() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        // The Thread names the session ("s1") and the number of its prompt ("3"), as the engine does.
        let steer_req = json!({
            "jsonrpc": "2.0",
            "id": 9,
            "method": "turn/steer",
            "params": {
                "threadId": "s1",
                "expectedTurnId": "3",
                "input": [{"type": "text", "text": "also check Cargo.toml", "text_elements": []}],
            },
        })
        .to_string();
        let reply = send_steer_via_socket(&steer_sock, &steer_req).expect("steer reply");
        let reply_val: Value = serde_json::from_str(&reply).unwrap();
        assert_eq!(reply_val["id"], 9);
        assert_eq!(reply_val["result"]["turnId"], "turn-live-7", "the server did not take it for a steer of the chat's turn: {reply_val}");

        drop(adapter_in);
        assert_eq!(relay_thread.join().unwrap(), 0);
        server.thread.join().unwrap();
        let heard = server.heard.lock().unwrap();
        let steered = heard.messages.iter().find(|m| m["method"] == "turn/steer").expect("daemon heard turn/steer");
        assert_eq!(steered["params"]["threadId"], "t-1", "the chat's thread, and not the title's: {steered}");
        assert_eq!(steered["params"]["expectedTurnId"], "turn-live-7", "the chat's turn, and not the title's or the number of the prompt: {steered}");
    }
}
