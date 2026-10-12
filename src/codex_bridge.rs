//! Codex's chat on the shared server, so that a pane goes from its own screen to a chat at once.
//!
//! Since Codex 0.157 every `codex` screen runs its sessions on one shared background server (the daemon), and the daemon
//! keeps a session loaded, with the lock on its file held, for about a minute after the last screen is gone. The chat
//! of Codex is the adapter of the ACP registry (`@agentclientprotocol/codex-acp`), and the adapter starts a server of
//! its own (`$CODEX_PATH app-server`, JSON lines on its output and input) whose `thread/resume` has to take that
//! lock: it waits out the minute (see `acp::held_by_another`).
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
//! says that the proxy speaks JSON lines instead, and `CURSIO_CODEX_SOCK` is the socket for `--sock`.

use serde_json::{json, Value};
use std::io::{self, BufRead, Read, Write};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How long the daemon is given to answer the upgrade of a connection.
const UPGRADE_WITHIN: Duration = Duration::from_secs(4);
/// How long all the asking may take before the chat goes the way it always went.
const ASK_WITHIN: Duration = Duration::from_secs(8);

// ---- WebSocket, the client's half --------------------------------------------------------------

mod ws {
    pub const TEXT: u8 = 0x1;
    pub const CLOSE: u8 = 0x8;
    pub const PONG: u8 = 0xA;

    /// The most that a frame may say it holds: a thread read in full is large, a lie about the size is not believed.
    const MOST_IN_A_FRAME: u64 = 512 << 20;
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
                    let said: String = status.chars().take(120).collect();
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
    writer: Arc<Mutex<Box<dyn Write + Send>>>,
    framing: Framing,
}

impl Out {
    fn write(&self, bytes: &[u8]) -> io::Result<()> {
        let mut writer = self.writer.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        writer.write_all(bytes)?;
        writer.flush()
    }

    fn send(&self, text: &str) -> io::Result<()> {
        match self.framing {
            Framing::Socket => self.write(&ws::encode(ws::TEXT, text.as_bytes(), ws::mask())),
            Framing::Lines => self.write(format!("{text}\n").as_bytes()),
        }
    }

    /// Says goodbye the way each framing does it: a close frame, or the end of the input.
    fn close(&self) {
        if self.framing == Framing::Socket {
            let _ = self.write(&ws::encode(ws::CLOSE, &1000u16.to_be_bytes(), ws::mask()));
        }
    }
}

/// The proxy, for as long as the connection is wanted.
struct Proxy(Option<Child>);

impl Drop for Proxy {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

struct Link {
    out: Out,
    incoming: Receiver<Incoming>,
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
                Err(error) => return ended(Some(format!("reading from the Codex server: {error}"))),
            };
            if out.framing == Framing::Lines {
                rest.extend_from_slice(&chunk[..n]);
                while let Some(end) = rest.iter().position(|byte| *byte == b'\n') {
                    let line: Vec<u8> = rest.drain(..=end).collect();
                    let line = String::from_utf8_lossy(&line).trim().to_string();
                    if !line.is_empty() && tx.send(Incoming::Message(line)).is_err() {
                        return;
                    }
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
    /// A connection over a reader and a writer (the proxy's output and input), upgraded and ready to speak.
    fn connect(
        reader: impl Read + Send + 'static,
        writer: impl Write + Send + 'static,
        framing: Framing,
        proxy: Proxy,
    ) -> Result<Link, String> {
        let out = Out { writer: Arc::new(Mutex::new(Box::new(writer))), framing };
        let (tx, incoming) = mpsc::channel();
        listen(reader, out.clone(), tx).map_err(|error| format!("no thread to listen with: {error}"))?;
        if framing == Framing::Socket {
            out.write(ws::upgrade_request().as_bytes()).map_err(|error| format!("writing to the Codex server: {error}"))?;
            match incoming.recv_timeout(UPGRADE_WITHIN) {
                Ok(Incoming::Ready) => {}
                Ok(Incoming::Closed(why)) => {
                    return Err(why.unwrap_or_else(|| "the Codex server closed the connection at once".to_string()));
                }
                Ok(Incoming::Message(_)) => return Err("the Codex server spoke before the upgrade".to_string()),
                Err(_) => return Err("the Codex server did not answer the upgrade in time".to_string()),
            }
        }
        Ok(Link { out, incoming, _proxy: proxy })
    }

    /// Asks the daemon something and waits for the answer to that one, leaving what else it says (it says some)
    /// alone.
    fn ask(&self, id: u64, method: &str, params: Value, until: Instant) -> Result<Value, String> {
        let request = json!({"id": id, "method": method, "params": params});
        self.out.send(&request.to_string()).map_err(|error| format!("writing to the Codex server: {error}"))?;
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
fn codex_program() -> String {
    ["CURSIO_CODEX", "CODEX_PATH"]
        .iter()
        .find_map(|name| std::env::var(name).ok().filter(|value| !value.is_empty()))
        .unwrap_or_else(|| "codex".to_string())
}

/// Starts `codex app-server proxy` and speaks to the daemon through it. The proxy finds the control socket itself.
fn open(framing: Framing) -> Result<Link, String> {
    let program = codex_program();
    if std::env::current_exe().ok().zip(std::fs::canonicalize(&program).ok()).is_some_and(|(this, that)| this == that) {
        return Err(format!("{program} is this program: it is not the Codex to ask"));
    }
    let mut command = Command::new(&program);
    command.args(["app-server", "proxy"]);
    if let Some(socket) = std::env::var_os("CURSIO_CODEX_SOCK").filter(|socket| !socket.is_empty()) {
        command.arg("--sock").arg(socket);
    }
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|error| format!("cannot run {program}: {error}"))?;
    let (stdin, stdout) = (child.stdin.take(), child.stdout.take());
    let proxy = Proxy(Some(child));
    match (stdout, stdin) {
        (Some(stdout), Some(stdin)) => Link::connect(stdout, stdin, framing, proxy),
        _ => Err("the proxy has no input or output".to_string()),
    }
}

// ---- does the daemon hold the session ----------------------------------------------------------

/// Whether the daemon has the thread loaded: `initialize`, then the list of the threads it has in memory, a page at a
/// time. This is the state a session is in for the minute after its screen was closed.
fn holds(link: &Link, thread: &str, until: Instant) -> Result<bool, String> {
    let client = json!({"clientInfo": {"name": "cursio", "title": "Cursio", "version": env!("CARGO_PKG_VERSION")}});
    link.ask(1, "initialize", client, until)?;
    link.out.send(&json!({"method": "initialized"}).to_string()).map_err(|error| format!("writing to the Codex server: {error}"))?;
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
    let adapter = command
        .iter()
        .any(|word| word.contains("@agentclientprotocol/codex-acp") || word.rsplit('/').next() == Some("codex-acp"));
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

/// Whether the daemon holds the session, asked through a connection that is let go of at once.
fn daemon_holds(thread: &str) -> Result<bool, String> {
    let link = open(framing_from_env())?;
    holds(&link, thread, Instant::now() + ASK_WITHIN)
}

/// `cursio codex-bridge [--resume ID] -- ADAPTER...`: runs the adapter of Codex, as the daemon's client when the daemon
/// holds the session it is to go back to, and as it always was otherwise.
pub fn command(args: &[String]) -> i32 {
    let (resume, adapter) = match parse(args) {
        Ok(parsed) => parsed,
        Err(why) => {
            eprintln!("cursio: codex-bridge: {why}\nusage: cursio codex-bridge [--resume ID] -- ADAPTER...");
            return 2;
        }
    };
    let mut run = Command::new(&adapter[0]);
    run.args(&adapter[1..]);
    if let Some(id) = resume {
        match (daemon_holds(&id), std::env::current_exe()) {
            (Ok(true), Ok(this)) => {
                eprintln!("cursio: codex-bridge: the shared Codex server has {id} loaded: the chat joins it");
                run.env("CURSIO_CODEX", codex_program()).env("CODEX_PATH", this);
            }
            (Ok(_), _) => {}
            (Err(why), _) => eprintln!("cursio: codex-bridge: not asking the shared Codex server ({why})"),
        }
    }
    let error = run.exec();
    eprintln!("cursio: codex-bridge: cannot run {}: {error}", adapter[0]);
    if error.kind() == io::ErrorKind::NotFound { 127 } else { 126 }
}

/// Carries what comes in on `input` (a line each) to the daemon, and what the daemon says (a message each) to
/// `output`, until one of them ends: 0 when it is the input, which is the adapter being done with us, 1 when it is the
/// daemon.
fn pump(input: impl BufRead + Send + 'static, mut output: impl Write, link: Link) -> i32 {
    let hung_up = Arc::new(AtomicBool::new(false));
    let (out, flag) = (link.out.clone(), hung_up.clone());
    let reader = std::thread::Builder::new().name("codex relay".into()).spawn(move || {
        for line in input.lines() {
            let Ok(line) = line else { break };
            if !line.trim().is_empty() && out.send(&line).is_err() {
                break;
            }
        }
        // The adapter is done: the relay ends within a moment, and the link says goodbye as it is let go of.
        flag.store(true, Ordering::Relaxed);
    });
    if reader.is_err() {
        return 1;
    }
    loop {
        match link.incoming.recv_timeout(Duration::from_millis(200)) {
            Ok(Incoming::Message(text)) => {
                // A line each: a message that is spread over lines is said again on one.
                let line = match text.contains('\n') {
                    true => serde_json::from_str::<Value>(&text).map_or(text, |value| value.to_string()),
                    false => text,
                };
                if output.write_all(line.as_bytes()).and_then(|()| output.write_all(b"\n")).and_then(|()| output.flush()).is_err() {
                    return 0;
                }
            }
            Ok(Incoming::Ready) => {}
            Ok(Incoming::Closed(why)) => {
                if hung_up.load(Ordering::Relaxed) {
                    return 0;
                }
                eprintln!("cursio: app-server: {}", why.unwrap_or_else(|| "the shared Codex server closed the connection".to_string()));
                return 1;
            }
            Err(RecvTimeoutError::Timeout) if hung_up.load(Ordering::Relaxed) => return 0,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return if hung_up.load(Ordering::Relaxed) { 0 } else { 1 },
        }
    }
}

/// `cursio app-server`: the adapter's server, which is the daemon.
pub fn relay(_args: &[String]) -> i32 {
    let link = match open(framing_from_env()) {
        Ok(link) => link,
        Err(why) => {
            eprintln!("cursio: app-server: {why}");
            return 1;
        }
    };
    pump(io::BufReader::new(io::stdin()), io::stdout(), link)
}

#[cfg(test)]
mod tests {
    use super::*;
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
        let (from_daemon_reader, mut from_daemon) = pipe();
        let heard = Arc::new(Mutex::new(Heard::default()));
        let loaded: Vec<String> = loaded.iter().map(|id| id.to_string()).collect();
        let note = heard.clone();
        let thread = std::thread::spawn(move || {
            let mut input = to_daemon_reader;
            let mut buffer = Vec::new();
            let mut chunk = [0u8; 4096];
            let mut upgraded = false;
            loop {
                let n = input.read(&mut chunk).unwrap();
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
                    from_daemon.write_all(head.as_bytes()).unwrap();
                    from_daemon.write_all(&from_server(0x9, true, b"are you there")).unwrap();
                }
                while let Some((_, opcode, payload, used)) = ws::frame(&buffer).unwrap() {
                    buffer.drain(..used);
                    if opcode == ws::CLOSE {
                        note.lock().unwrap().closed = true;
                        from_daemon.write_all(&from_server(ws::CLOSE, true, &payload)).unwrap();
                        return;
                    }
                    if opcode != ws::TEXT {
                        continue;
                    }
                    let message: Value = serde_json::from_slice(&payload).unwrap();
                    note.lock().unwrap().messages.push(message.clone());
                    let (Some(id), true) = (message.get("id").cloned(), answers) else { continue };
                    let say = |out: &mut PipeWriter, value: Value| out.write_all(&from_server(ws::TEXT, true, value.to_string().as_bytes())).unwrap();
                    say(&mut from_daemon, json!({"method": "remoteControl/status/changed", "params": {}}));
                    match message["method"].as_str().unwrap_or_default() {
                        "initialize" => {
                            let whole = json!({"id": id, "result": {"userAgent": "stand-in"}}).to_string();
                            let (first, second) = whole.split_at(9);
                            from_daemon.write_all(&from_server(ws::TEXT, false, first.as_bytes())).unwrap();
                            from_daemon.write_all(&from_server(0x9, true, b"between")).unwrap();
                            from_daemon.write_all(&from_server(0x0, true, second.as_bytes())).unwrap();
                        }
                        "thread/loaded/list" => {
                            let from = message["params"]["cursor"].as_str().and_then(|cursor| cursor.parse::<usize>().ok()).unwrap_or(0);
                            let upto = (from + page).min(loaded.len());
                            let next = if upto < loaded.len() { json!(upto.to_string()) } else { Value::Null };
                            say(&mut from_daemon, json!({"id": id, "result": {"data": loaded[from..upto], "nextCursor": next}}));
                        }
                        other => say(&mut from_daemon, json!({"id": id, "error": {"code": -32601, "message": format!("no {other}")}})),
                    }
                }
            }
        });
        let link = Link::connect(from_daemon_reader, to_daemon, Framing::Socket, Proxy(None)).unwrap();
        (link, StandIn { heard, thread })
    }

    fn soon() -> Instant {
        Instant::now() + Duration::from_secs(5)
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
        let ended = Link::connect(reader, to_daemon, Framing::Socket, Proxy(None)).err().unwrap();
        assert!(ended.contains("ended"), "{ended}");
        let (reader, mut writer) = pipe();
        let (_unused, to_daemon) = pipe();
        writer.write_all(b"HTTP/1.1 404 Not Found\r\n\r\n").unwrap();
        let refused = Link::connect(reader, to_daemon, Framing::Socket, Proxy(None)).err().unwrap();
        assert!(refused.contains("404"), "{refused}");
    }

    #[test]
    fn a_proxy_that_speaks_lines_is_asked_in_lines() {
        let (to_proxy_reader, to_proxy) = pipe();
        let (from_proxy_reader, mut from_proxy) = pipe();
        let link = Link::connect(from_proxy_reader, to_proxy, Framing::Lines, Proxy(None)).unwrap();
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
        let link = Link::connect(reader, to_daemon, Framing::Socket, Proxy(None)).unwrap();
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
}
