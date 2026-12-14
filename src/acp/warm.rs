//! A warm adapter (`build226`): the adapter of an agent that was started and asked `initialize` BEFORE a Thread wanted it, kept by a process of its own
//! until one does, and the way that Thread takes it.
//!
//! A switch to a Thread pays for the agent's start after the press: the program, then its answer to `initialize` (Claude Code's adapter 0.5 s, OpenCode
//! 2.5 s). While the person looks at the agent's own screen that wait can be paid in advance, and only that wait. The holder (`cursio acp --warm ... -- AGENT`,
//! started by the window, `workspace/warm_watch.rs`) runs the adapter exactly as a Thread would (`cli::agent_command` is the one place that says how), says it
//! `initialize` and nothing else (never a session, a load or a prompt, and no session file is read), and waits on a socket of this user's. The Thread that is
//! to take it (`cursio acp --warm-take SOCKET ...`: the window puts the word on the line it types) asks `claim` at the start of its adapter in place of a spawn.
//! It says the line it is about to say to its agent and the recipe of the spawn it would have made, and the holder checks both against what it did: the same
//! `initialize` line, byte for byte, and the same program, arguments, folder and every variable that Cursio puts in the environment (`recipe_of`). Anything
//! else is `no`, and the Thread starts cold as if there had been no holder.
//!
//! After a yes the holder is a relay. What the Thread writes goes to the adapter's input; what the adapter prints and what it says on its error output come
//! back in frames (`o`, `e`, and `x` for its end), so that the Thread reads them from two pipes of its own and the engine goes on exactly as after a cold
//! start: its own `initialize` line is not written (the adapter has it, `Taken::skip`), the answer to it is given when the engine has said the line, and from
//! there the lines are the adapter's. A Thread that ends closes the socket, and the holder ends the adapter's group and itself.
//!
//! What a warm adapter is NOT, and what that costs. It is started by the window in the person's login shell, as a pane's program is, so the person's own files
//! have set its environment; but it has no pane, so it has none of the variables a pane gives its program (`CURSIO_PANE`, `CURSIO_SOCK` of a standalone
//! server). A cold adapter has them for the commands that the agent runs in its shell; Cursio's own tools reach the Thread by the session (`mcpServers` of
//! `session/new`, which the Thread's own engine sends) and are not changed.
//!
//! On Windows it is the same holder over the same two names of `os_socket` (`Stream`, and the listener that `peer::bind_private` makes): the socket is the loopback
//! connection with a key whose file, with the port, stands in the `warm` folder of the data folder (`warm_folder`). A pane's program is run there by the system and not by a
//! login shell, so is the holder (`login_command`), and it and its adapter have a console with no window (`os_exec::command`). The adapter's group is a job that the holder
//! holds: the system ends every program in it when the holder is gone, however it went, so a window that is killed outright leaves no adapter behind. The window that started
//! the holder is watched by the handle of its process (`os_process::ParentWatch`), and a holder whose window is gone, or that nobody takes, ends by `HOLD_AT_MOST` at the latest.
//! The key file of a holder that is gone is not trusted: `os_socket` asks after the process that wrote it, and `held_in` takes it away.

mod holder {
    use super::super::cli::{self, Built, Start};
    use super::super::engine::first_request;
    use super::super::{Options, Value, json};
    use crate::os_socket::{Stream, connect_quickly};
    use std::io::{self, BufRead, BufReader, Read, Write};
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex, mpsc};
    use std::time::{Duration, Instant};

    /// How long a Thread waits for the holder's word on its offer: a holder that does not answer is not one to wait for, and the Thread starts cold.
    const HELLO_WITHIN: Duration = Duration::from_secs(2);
    /// How long the holder gives the adapter to answer `initialize`.
    const INIT_WITHIN: Duration = Duration::from_secs(30);
    /// The longest an adapter is held with nobody taking it, whatever the window says (it says at 3 minutes; this is for a window that is gone and left the
    /// holder to itself).
    const HOLD_AT_MOST: Duration = Duration::from_secs(600);
    /// An adapter that ends within this long of being taken ended in the first second of the Thread that took it.
    const FIRST_SECOND: Duration = Duration::from_secs(1);
    /// How long the holder waits for what the adapter said last, after its end, to be passed on.
    const LAST_WORDS: Duration = Duration::from_millis(500);
    /// How long an adapter is given to end by itself when the Thread that took it is gone, before its group is ended; the holder asks it to end, and gives it as long
    /// again before it kills what is left (`end_adapter`). The tests that judge how long a group of an adapter may stand after its program is gone read it from here.
    pub(crate) const LET_GO_FOR: Duration = Duration::from_secs(2);
    /// What is kept of what the adapter prints before anybody takes it: the first of it is the one that says why a start failed.
    const KEEP_BEFORE_TAKE: usize = 64 << 10;
    /// The most that the holder keeps of what the adapter says BEFORE it answers `initialize`, to give it to the Thread that takes it: an adapter that says a
    /// banner says a few lines, and one that floods its output while it starts is not one to hold, for the holder keeps every line of it for as long as the
    /// answer is not there (up to `INIT_WITHIN`, which is a flood of gigabytes). The start is cold then, as it was before an adapter was held.
    const MOST_BEFORE_ANSWER: usize = 1 << 20;
    /// The most that one line of the holder's talk with the adapter or with a Thread may be.
    const MOST_LINE: usize = 1 << 20;
    /// What the holder reads of the adapter at a time, and the most that one frame carries.
    const CHUNK: usize = 16 << 10;
    /// How long the Thread's reader of a taken adapter waits for the engine to say its first line before it passes on what the adapter says.
    const GO_WITHIN: Duration = Duration::from_secs(10);
    /// How long the holder waits for what the Thread says before it looks again: a read that ran out of this is no end. The end of the Thread is a read that gives nothing,
    /// and a reader that is already asleep when the Thread's end is shut is, now and then, not woken by macOS 15 (b2797: 8 of 3,000 Threads that ended at once, 30 at a time;
    /// the other end's `recv` with `MSG_PEEK` said end of file the whole time). Without a look the holder, and the agent it held, waited for an end that had long been told.
    const LOOK_AGAIN_AFTER: Duration = Duration::from_secs(1);

    /// Why the holder ended (the code it exits with), so that the window can tell an adapter that went wrong from one that was let go of.
    pub(crate) mod code {
        /// A Thread took the adapter and ended, and the holder ended with it.
        pub const TAKER_LEFT: i32 = 0;
        /// What was asked is never held (a Codex adapter, omp's own protocol, an adapter that would be fetched, an agent whose card gives no time).
        pub const REFUSED: i32 = 3;
        /// The adapter could not be started, or did not answer `initialize` in time, or answered with an error or another protocol.
        pub const NO_START: i32 = 4;
        /// The adapter ended within a second of being taken.
        pub const DIED_AT_ONCE: i32 = 5;
        /// The adapter ended later, while a Thread had it.
        pub const DIED_TAKEN: i32 = 6;
        /// A Thread offered a start that is not the one that was held: what is held is stale.
        pub const STALE: i32 = 7;
        /// The adapter ended while it was held.
        pub const DIED_HELD: i32 = 8;
        /// Nobody took it for as long as a holder may wait.
        pub const UNUSED: i32 = 9;
        /// The window that started it let go.
        pub const LET_GO: i32 = 10;
        /// A Thread took the adapter and it answered a request for a session back (`session/load`, `session/resume`) with an error.
        pub const LOAD_FAILED: i32 = 11;

        /// Whether a holder that ended so leaves the agent cold for a while: it did not work, which is not what a person's own change of mind is.
        pub fn cools(code: i32) -> bool {
            matches!(code, REFUSED | NO_START | DIED_AT_ONCE | DIED_HELD | STALE | LOAD_FAILED)
        }
    }

    // ---- where it lives

    /// Where the socket called `name` of a holder stands: in `cursio-warm-UID` in the temporary folder, or under `/tmp` where the whole path of a socket would not
    /// fit an address (a `TMPDIR` of 75 bytes or more, as a sandbox makes), and in either case in a folder that this user alone can enter.
    #[cfg(unix)]
    pub(crate) fn socket_in(temp: &Path, uid: u32, name: &str) -> PathBuf {
        let own = format!("cursio-warm-{uid}");
        let first = temp.join(&own).join(name);
        for folder in [temp.join(&own), Path::new("/tmp").join(&own)] {
            let socket = folder.join(name);
            if crate::config::socket_path_problem(&socket).is_none() && crate::peer::private_folder(&folder).is_ok() {
                return socket;
            }
        }
        first
    }

    /// Where the holder with this process number, of the agent whose card key this is, listens.
    #[cfg(unix)]
    pub(crate) fn socket_for(key: &str, pid: u32) -> PathBuf {
        // SAFETY: geteuid cannot fail.
        let uid = unsafe { libc::geteuid() };
        socket_in(&std::env::temp_dir(), uid, &format!("{key}-{pid}.sock"))
    }

    /// The folder of the person's own where the key files of the holders stand on Windows, beside the other files of the data folder (a loopback socket has no place
    /// in the system's temporary folder to be told from the others by, and a key file that is left by a holder that was killed is no worse off here than there: it
    /// names the process that wrote it, and one whose process is gone is not trusted, `held_in`).
    #[cfg(windows)]
    pub(crate) fn warm_folder() -> PathBuf {
        crate::config::data_dir().join("warm")
    }

    /// Where the socket called `name` of a holder stands: in `folder`, which is made where it is not there, as a folder that is a folder and no link (`peer::private_folder`).
    #[cfg(windows)]
    pub(crate) fn socket_in(folder: &Path, name: &str) -> PathBuf {
        if let Some(parent) = folder.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = crate::peer::private_folder(folder);
        folder.join(name)
    }

    /// Where the holder with this process number, of the agent whose card key this is, listens.
    #[cfg(windows)]
    pub(crate) fn socket_for(key: &str, pid: u32) -> PathBuf {
        socket_in(&warm_folder(), &format!("{key}-{pid}.sock"))
    }

    /// The place that a `--warm-take` word names: the path it says, as it always was.
    #[cfg(unix)]
    pub(crate) fn socket_named(word: &Path) -> PathBuf {
        word.to_path_buf()
    }

    /// The place that a `--warm-take` word names: where the word is a file name alone (the way that the window writes it, `take_word`, so that no shell has the quote or the
    /// blank of a path to read) it is one in the folder of the holders; any other is the path it says.
    #[cfg(windows)]
    pub(crate) fn socket_named(word: &Path) -> PathBuf {
        if word.is_relative() && word.components().count() == 1 {
            return warm_folder().join(word);
        }
        word.to_path_buf()
    }

    /// The word that the line of a Thread has after `--warm-take` for the holder that listens at `socket`: the path in single quotes, which a shell of a Unix reads as one
    /// word, and none for one that has a quote in it.
    #[cfg(unix)]
    pub(crate) fn take_word(socket: &Path) -> Option<String> {
        let path = socket.to_string_lossy();
        (!path.contains('\'')).then(|| format!("'{path}'"))
    }

    /// The word that the line of a Thread has after `--warm-take` for the holder that listens at `socket`: the file name alone. A path of Windows holds a blank where the
    /// person's name does, and the three shells of a PC read the quotes round it three ways (`cmd` reads a `'` as a letter of the word), so none is put round it: the Thread
    /// resolves the name against the folder of the holders (`socket_named`). None for a socket that is not in that folder, or whose name is not plain letters.
    #[cfg(windows)]
    pub(crate) fn take_word(socket: &Path) -> Option<String> {
        let name = socket.file_name()?.to_str()?;
        let alone = !name.is_empty() && name.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'));
        (alone && socket.parent() == Some(warm_folder().as_path())).then(|| name.to_string())
    }

    /// The adapters that are held in `folder`, for `cursio doctor`: the card key and the process number of each holder that is still there. A socket whose
    /// holder is gone is taken away.
    pub(crate) fn held_in(folder: &Path) -> Vec<(String, u32)> {
        let mut held = Vec::new();
        let Ok(entries) = std::fs::read_dir(folder) else { return held };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some((key, pid)) = name.strip_suffix(".sock").and_then(|stem| stem.rsplit_once('-')) else { continue };
            let Ok(pid) = pid.parse::<u32>() else { continue };
            if crate::os_process::is_alive(pid as crate::os_process::Pid) {
                held.push((key.to_string(), pid));
            } else {
                let _ = std::fs::remove_file(entry.path());
            }
        }
        held.sort();
        held
    }

    /// The adapters that are held now by this user's holders.
    pub(crate) fn held_now() -> Vec<(String, u32)> {
        match socket_for("x", 0).parent() {
            Some(folder) => held_in(folder),
            None => Vec::new(),
        }
    }

    // ---- what makes two starts the same

    /// What a start comes to, as a number: the program, its arguments, the folder and every variable that was set or taken out, in the order of their names.
    /// What the process inherits from the one that starts it is not in it, and neither are the two variables that only say where the process was started from
    /// (`PATH`, which a pane's shell and a login shell run by the window may make unlike, and `CURSIO_BIN`, which a pane is given and a holder finds for itself):
    /// the program, the folder, the account, the tools and the other variables that Cursio decides are what make an adapter another one.
    pub(crate) fn recipe_of(cmd: &std::process::Command) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        cmd.get_program().hash(&mut hasher);
        for arg in cmd.get_args() {
            arg.hash(&mut hasher);
        }
        cmd.get_current_dir().hash(&mut hasher);
        let mut envs: Vec<_> = cmd.get_envs().filter(|(name, _)| !matches!(name.to_str(), Some("PATH" | "CURSIO_BIN"))).collect();
        envs.sort();
        envs.hash(&mut hasher);
        hasher.finish()
    }

    /// Why an agent's adapter is never held, in words, or none where it may be.
    pub(crate) fn never_warm(command: &[String], omp_rpc: bool) -> Option<String> {
        if omp_rpc {
            return Some("omp talks in a way of its own, and that is not held".to_string());
        }
        if crate::codex_bridge::is_codex_adapter(command) {
            return Some("a Codex adapter has an address of its own for each start".to_string());
        }
        let Some(card) = crate::vendors::acp_vendor(command, "", false) else {
            return Some("no card names this agent".to_string());
        };
        if card.acp_quirks.warm_initialize().is_none() {
            return Some(format!("{} answers at once, or no time of its answer is written down", card.display_name));
        }
        // An adapter that is not installed would be fetched by `npx`, which is the network and a first start of its own (the Thread says so while it waits).
        if crate::adapters::adapter_for(command).is_some() && matches!(crate::adapters::start_of(command), crate::adapters::Start::AsGiven { .. }) {
            return Some(format!("{} would be fetched by npx", card.display_name));
        }
        None
    }

    /// The program that the window runs to start a holder: `program args` through the person's login shell, as a pane's program is run, so that the files that
    /// set its environment have set the adapter's as well. Its input, output and error output are nothing, it is a session of its own, and its folder is `folder`.
    /// On Windows a pane's program is run by the system and no shell reads its words (`os_shell::command_line` gives them alone), so the holder is the program itself, in a
    /// console with no window (`os_exec::command`) and a group of its own (`lead_session`), and its environment is the window's.
    pub(crate) fn login_command(program: &Path, args: &[String], folder: &Path) -> Option<std::process::Command> {
        let shell = crate::os_shell::default_shell();
        let mut words = crate::os_shell::command_line(&shell, &program.to_string_lossy(), args).into_iter();
        let first = if cfg!(windows) { std::ffi::OsString::from(words.next()?) } else { shell.into_os_string() };
        let mut command = crate::os_exec::command(first);
        command
            .args(words)
            .current_dir(folder)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        crate::os_process::lead_session(&mut command);
        Some(command)
    }

    // ---- the frames

    /// What goes back to the Thread: `o` what the adapter prints, `e` what it says on its error output, `x` its end.
    fn write_frame(out: &mut impl Write, tag: u8, bytes: &[u8]) -> io::Result<()> {
        out.write_all(format!("{}{}\n", tag as char, bytes.len()).as_bytes())?;
        out.write_all(bytes)?;
        out.flush()
    }

    /// Where what the adapter says goes: kept (up to `KEEP_BEFORE_TAKE`) until a Thread takes it, then to the Thread. One lock, so that two readers never break
    /// each other's frames.
    struct Link {
        state: Mutex<LinkState>,
    }

    enum LinkState {
        Waiting { kept: Vec<(u8, Vec<u8>)>, bytes: usize },
        Taken(Stream),
        Closed,
    }

    impl Link {
        fn new() -> Link {
            Link { state: Mutex::new(LinkState::Waiting { kept: Vec::new(), bytes: 0 }) }
        }

        /// Says `bytes` as `tag`. False when nobody can hear it any more (the Thread's end of the socket is gone).
        fn say(&self, tag: u8, bytes: &[u8]) -> bool {
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            match &mut *state {
                LinkState::Waiting { kept, bytes: held } => {
                    // What is past the room is let go of: the first words are the ones that tell why a start failed.
                    if *held + bytes.len() <= KEEP_BEFORE_TAKE {
                        *held += bytes.len();
                        kept.push((tag, bytes.to_vec()));
                    }
                    true
                }
                LinkState::Taken(stream) => {
                    if write_frame(stream, tag, bytes).is_err() {
                        *state = LinkState::Closed;
                        return false;
                    }
                    true
                }
                LinkState::Closed => false,
            }
        }

        /// A Thread has taken it: what was kept comes first, in the order it was said, and then what is said from now.
        fn hand_over(&self, mut stream: Stream) -> io::Result<()> {
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if let LinkState::Waiting { kept, .. } = &mut *state {
                for (tag, bytes) in kept.drain(..) {
                    write_frame(&mut stream, tag, &bytes)?;
                }
            }
            *state = LinkState::Taken(stream);
            Ok(())
        }

        fn close(&self) {
            *self.state.lock().unwrap_or_else(|e| e.into_inner()) = LinkState::Closed;
        }
    }

    // ---- what the holder hears of the talk

    /// What the holder learns of the talk that it relays, a line at a time and only as much as it needs: which requests asked for a session back
    /// (`session/load`, `session/resume`) and whether the adapter answered one with an error. An adapter that was held, was taken and could not bring a session
    /// back is not one to hold again at once: the next start is cold, as it would be where nothing had been held. Nothing of what is said is kept.
    #[derive(Default)]
    pub(crate) struct Talk {
        /// The numbers of the requests for a session that are not answered yet, as the lines wrote them.
        asked: Vec<Value>,
        /// One of them was answered with an error.
        refused: bool,
        /// What the Thread said that is not a whole line yet, and what the adapter said.
        said: Vec<u8>,
        heard: Vec<u8>,
    }

    /// Adds `bytes` to what is held of a line and gives back the lines that this completes. What is held never grows past `MOST_LINE`: a line that long is
    /// nobody's request.
    fn complete_lines(held: &mut Vec<u8>, bytes: &[u8]) -> Vec<Vec<u8>> {
        held.extend_from_slice(bytes);
        let mut lines = Vec::new();
        // One pass, and what is left is moved once: taking each line from the front of what is held moves all that is left for each of them, which for a
        // chunk that is all line ends is the square of its size.
        let mut from = 0;
        while let Some(at) = held[from..].iter().position(|byte| *byte == b'\n') {
            lines.push(held[from..from + at].to_vec());
            from += at + 1;
        }
        held.drain(..from);
        if held.len() > MOST_LINE {
            held.clear();
        }
        lines
    }

    fn has(line: &[u8], word: &[u8]) -> bool {
        line.windows(word.len()).any(|window| window == word)
    }

    impl Talk {
        /// The Thread said `bytes` to the adapter.
        pub(crate) fn say(&mut self, bytes: &[u8]) {
            for line in complete_lines(&mut self.said, bytes) {
                if !has(&line, b"session/load") && !has(&line, b"session/resume") {
                    continue;
                }
                let Ok(value) = serde_json::from_slice::<Value>(&line) else { continue };
                if matches!(value.get("method").and_then(Value::as_str), Some("session/load" | "session/resume"))
                    && let Some(id) = value.get("id")
                {
                    self.asked.push(id.clone());
                }
            }
        }

        /// The adapter said `bytes` to the Thread.
        pub(crate) fn hear(&mut self, bytes: &[u8]) {
            if self.asked.is_empty() {
                self.heard.clear();
                return;
            }
            for line in complete_lines(&mut self.heard, bytes) {
                if !has(&line, b"\"id\"") {
                    continue;
                }
                let Ok(value) = serde_json::from_slice::<Value>(&line) else { continue };
                // A request or a note of the adapter's own is no answer.
                if value.get("method").is_some() {
                    continue;
                }
                if let Some(at) = value.get("id").and_then(|id| self.asked.iter().position(|asked| asked == id)) {
                    self.asked.remove(at);
                    self.refused |= value.get("error").is_some();
                }
            }
        }

        /// Whether an answer to a request for a session was an error.
        pub(crate) fn refused(&self) -> bool {
            self.refused
        }
    }

    // ---- the holder

    /// What a holder is asked to hold, and where it listens. The tests give their own.
    pub(crate) struct Hold {
        pub(crate) options: Options,
        pub(crate) socket: PathBuf,
    }

    /// `cursio acp --warm`: holds the adapter that `options` names until a Thread takes it, and ends with the code of what happened (`code`). The window that
    /// started this program is watched: when it is gone the adapter is let go of.
    pub(crate) fn hold(options: Options) -> i32 {
        if let Some(why) = never_warm(&options.command, options.omp_rpc) {
            eprintln!("cursio: acp: --warm: {why}");
            return code::REFUSED;
        }
        let key = crate::vendors::acp_vendor(&options.command, "", false).map_or("agent", |card| card.key);
        let socket = socket_for(key, std::process::id());
        // The key file of a holder that was killed with its window stays where it was made on Windows, in the person's folder (a socket of a Unix is in the temporary folder, which
        // the system clears); the ones that name a process that is gone are taken away.
        #[cfg(windows)]
        if let Some(folder) = socket.parent() {
            held_in(folder);
        }
        hold_with(Hold { options, socket }, watch_window(crate::os_process::ParentWatch::of_this_program()), true)
    }

    /// The word to let go, said once `window` is gone: the window that started a holder is watched every quarter of a second. A program whose parent is gone is the child of
    /// another on a Unix, and the handle of its process says so on Windows, where the parent's number never changes.
    pub(crate) fn watch_window(window: crate::os_process::ParentWatch) -> mpsc::Receiver<()> {
        let (done_tx, done_rx) = mpsc::channel::<()>();
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(Duration::from_millis(250));
                if window.is_gone() {
                    let _ = done_tx.send(());
                    return;
                }
            }
        });
        done_rx
    }

    /// `hold`, with the word to let go as a channel and the signals of the program (`signals`: only the program installs them, a test does not). What is held is
    /// what `options` names, whatever the card says of it: whether it may be held is `never_warm`'s to say, and `hold` asks it first.
    pub(crate) fn hold_with(hold: Hold, let_go: mpsc::Receiver<()>, signals: bool) -> i32 {
        let Hold { options, socket } = hold;
        let command = options.command.clone();
        let accounts = crate::accounts::accounts_dir();
        let own = |name: &str| std::env::var_os(name).is_some();
        let start = Start { command: &command, cwd: &options.cwd, omp_rpc: false, accounts: &accounts, own: &own, direct: true };
        let Built { mut cmd, .. } = cli::agent_command(&start);
        let recipe = recipe_of(&cmd);
        // The line a Thread of this agent says first, as that Thread would say it: in a pane, so a person is there (`interactive`).
        let request = first_request(&command, options.name.as_deref(), false, true, options.client_terminal);
        let mut child = match crate::catalogue::spawn_until(&mut cmd, Instant::now() + Duration::from_millis(500)) {
            Ok(child) => child,
            Err(error) => {
                eprintln!("cursio: acp: --warm: the adapter did not start: {}", crate::io_words::why(&error));
                return code::NO_START;
            }
        };
        let pid = child.id() as i32;
        // The adapter's group is held to this program: when it is killed outright, nothing else ends what the adapter started (`os_process::guard_group_gently`).
        // A Thread that takes the adapter holds nothing of its group, which is this program's to hold for as long as the adapter lives.
        // The holder is a member of the group, so it is let go of before anything here asks after the group or signals it (`end_adapter`, the wait for the
        // Thread's own end of it) and at every end of this function.
        let held = crate::os_process::SharedGuard::new(crate::os_process::guard_group_gently(pid as crate::os_process::Pid).ok());
        let _let_go = held.let_go_at_end();
        // A Windows program has no signals to be told by: a holder that is ended is ended by `TerminateProcess`, which nothing of it answers, and the job that holds the adapter's
        // group (`guard_group_gently`) is what ends the adapter then.
        #[cfg(windows)]
        let _ = signals;
        #[cfg(unix)]
        if signals {
            cli::AGENT.store(pid, Ordering::Relaxed);
            for signal in [libc::SIGTERM, libc::SIGHUP, libc::SIGINT] {
                // SAFETY: the handler only calls what is safe in one.
                unsafe {
                    libc::signal(signal, cli::ended_by as *const () as libc::sighandler_t);
                }
            }
        }
        let mut stdin = child.stdin.take().expect("piped");
        let stdout = child.stdout.take().expect("piped");
        let stderr = child.stderr.take().expect("piped");
        let link = Arc::new(Link::new());
        let talk = Arc::new(Mutex::new(Talk::default()));
        // How many of the adapter's two readers have ended: its end is told after its last words, which are what they pass on.
        let readers_done = Arc::new(AtomicUsize::new(0));
        // What the adapter ended with, once it has and its end is told: the thread that waits for it says so.
        type EndedAt = (Option<i32>, Instant);
        let ended: Arc<Mutex<Option<EndedAt>>> = Arc::new(Mutex::new(None));
        {
            let (ended, link, readers_done) = (ended.clone(), link.clone(), readers_done.clone());
            std::thread::spawn(move || {
                // The code of a program that a signal ended is 128 and the signal, as `cli` tells it (a held adapter that is killed is ended in the same words as one that was started for the Thread).
                let status = child.wait().ok().map(crate::pty::exit_code);
                let at = Instant::now();
                // Its last words are passed on first, then its end.
                while readers_done.load(Ordering::Acquire) < 2 && at.elapsed() < LAST_WORDS {
                    std::thread::sleep(Duration::from_millis(10));
                }
                let tell = format!("{}\n", status.map_or_else(|| "-".to_string(), |code| code.to_string()));
                let _ = link.say(b'x', tell.as_bytes());
                *ended.lock().unwrap_or_else(|e| e.into_inner()) = Some((status, at));
            });
        }
        // The adapter's error output is read from the start: a pipe that nobody empties stops the adapter, and what it printed first says why it failed.
        {
            let (link, readers_done) = (link.clone(), readers_done.clone());
            std::thread::spawn(move || {
                pump(stderr, b'e', &link, None);
                readers_done.fetch_add(1, Ordering::AcqRel);
            });
        }
        // The handshake: `initialize` and nothing else. What the adapter prints before its answer is kept, in order, for the Thread that takes it.
        if writeln!(stdin, "{request}").and_then(|()| stdin.flush()).is_err() {
            end_adapter(pid, &held);
            return code::NO_START;
        }
        let (answered_tx, answered_rx) = mpsc::channel::<Result<Vec<String>, String>>();
        {
            let (link, readers_done, talk) = (link.clone(), readers_done.clone(), talk.clone());
            std::thread::spawn(move || {
                let mut reader = BufReader::new(stdout);
                let mut said: Vec<String> = Vec::new();
                let mut kept = 0_usize;
                loop {
                    let mut line = Vec::new();
                    let read = (&mut reader).take(MOST_LINE as u64).read_until(b'\n', &mut line);
                    match read {
                        Ok(0) | Err(_) => {
                            let _ = answered_tx.send(Err("the adapter's output ended before it answered".to_string()));
                            readers_done.fetch_add(1, Ordering::AcqRel);
                            return;
                        }
                        Ok(_) if !line.ends_with(b"\n") => {
                            let _ = answered_tx.send(Err("a line of the adapter was too long".to_string()));
                            readers_done.fetch_add(1, Ordering::AcqRel);
                            return;
                        }
                        Ok(_) => {}
                    }
                    let text = String::from_utf8_lossy(&line).trim_end().to_string();
                    let value: Option<Value> = serde_json::from_str(&text).ok();
                    // A line of any size is a line here, and so is one for each byte of a flood: what is kept is the number of bytes, and an empty line counts for its place.
                    kept = kept.saturating_add(text.len() + 24);
                    if kept > MOST_BEFORE_ANSWER && !value.as_ref().is_some_and(|value| value.get("id") == Some(&json!(1))) {
                        let _ = answered_tx.send(Err(format!("the adapter said more than {} bytes before it answered", MOST_BEFORE_ANSWER)));
                        readers_done.fetch_add(1, Ordering::AcqRel);
                        return;
                    }
                    said.push(text);
                    let Some(value) = value.filter(|value| value.get("id") == Some(&json!(1)) && (value.get("result").is_some() || value.get("error").is_some())) else {
                        continue;
                    };
                    let _ = answered_tx.send(answer_of(&value).map(|()| said));
                    break;
                }
                // What it says after that is for the Thread that takes it.
                pump(reader, b'o', &link, Some(talk.as_ref()));
                readers_done.fetch_add(1, Ordering::AcqRel);
            });
        }
        let replay = match answered_rx.recv_timeout(INIT_WITHIN) {
            Ok(Ok(replay)) => replay,
            Ok(Err(why)) => {
                eprintln!("cursio: acp: --warm: {why}");
                end_adapter(pid, &held);
                return code::NO_START;
            }
            Err(_) => {
                eprintln!("cursio: acp: --warm: the adapter did not answer initialize in {} seconds", INIT_WITHIN.as_secs());
                end_adapter(pid, &held);
                return code::NO_START;
            }
        };
        let listener = match crate::peer::bind_private(&socket).and_then(|listener| listener.set_nonblocking(true).map(|()| listener)) {
            Ok(listener) => listener,
            Err(error) => {
                eprintln!("cursio: acp: --warm: no socket: {}", crate::io_words::why(&error));
                end_adapter(pid, &held);
                return code::NO_START;
            }
        };
        let finish = |code: i32| {
            let _ = std::fs::remove_file(&socket);
            link.close();
            code
        };
        let ready = Instant::now();
        // Held: it is taken, or it is let go of.
        let (stream, hello) = loop {
            if ended.lock().unwrap_or_else(|e| e.into_inner()).is_some() {
                return finish(code::DIED_HELD);
            }
            match let_go.try_recv() {
                Ok(()) | Err(mpsc::TryRecvError::Disconnected) => {
                    end_adapter(pid, &held);
                    return finish(code::LET_GO);
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
            if ready.elapsed() >= HOLD_AT_MOST {
                end_adapter(pid, &held);
                return finish(code::UNUSED);
            }
            match listener.accept() {
                Ok((stream, _)) => {
                    if !crate::peer::same_user(&stream) {
                        continue;
                    }
                    if let Some(hello) = read_hello(&stream) {
                        break (stream, hello);
                    }
                }
                Err(_) => std::thread::sleep(Duration::from_millis(20)),
            }
        };
        // Nobody else is let in: a second Thread that offers finds no socket and starts cold, and one that already stands in the queue of the door is sent away.
        let _ = std::fs::remove_file(&socket);
        drop(listener);
        let mut stream = stream;
        if hello.recipe != recipe || hello.request != request {
            let why = if hello.request != request {
                "the first line it would say is not the one that was held for"
            } else {
                "the program, the folder or the environment it would start with are not what this was started with"
            };
            let _ = writeln!(stream, "{}", json!({"ok": false, "why": why}));
            end_adapter(pid, &held);
            return finish(code::STALE);
        }
        let taken_at = Instant::now();
        let reply = json!({"ok": true, "pid": pid, "replay": replay});
        if writeln!(stream, "{reply}").and_then(|()| stream.flush()).is_err() {
            end_adapter(pid, &held);
            return finish(code::TAKER_LEFT);
        }
        let Ok(writer) = stream.try_clone() else {
            end_adapter(pid, &held);
            return finish(code::TAKER_LEFT);
        };
        if link.hand_over(writer).is_err() {
            end_adapter(pid, &held);
            return finish(code::TAKER_LEFT);
        }
        // What the Thread says goes to the adapter, as it comes. Its end is the Thread's end.
        let (left_tx, left_rx) = mpsc::channel::<Instant>();
        let said = talk.clone();
        let relay_held = held.clone();
        std::thread::spawn(move || {
            let mut stream = stream;
            // The read waits for a while and then looks again (`LOOK_AGAIN_AFTER`); the stream is made one that waits, whatever the door left it as.
            let _ = stream.set_nonblocking(false);
            let _ = stream.set_read_timeout(Some(LOOK_AGAIN_AFTER));
            let mut buf = vec![0u8; CHUNK];
            while let Some(n) = read_said(&mut stream, &mut buf) {
                said.lock().unwrap_or_else(|e| e.into_inner()).say(&buf[..n]);
                if stdin.write_all(&buf[..n]).and_then(|()| stdin.flush()).is_err() {
                    break;
                }
            }
            // The adapter's input is shut: an adapter that reads it is told that the Thread is over. The Thread asks the adapter's group to end then, and
            // asks after it: the holder is let go of first, or it would be found in it.
            let at = Instant::now();
            let_go_of_holder(&relay_held);
            drop(stdin);
            let _ = left_tx.send(at);
        });
        // Taken: it ends when the Thread does, or when the adapter does. An adapter that could not bring a session back says so in how it ends, whatever else did.
        let ending = |code: i32| finish(if talk.lock().unwrap_or_else(|e| e.into_inner()).refused() { code::LOAD_FAILED } else { code });
        loop {
            let left = match left_rx.try_recv() {
                Ok(at) => Some(at),
                Err(mpsc::TryRecvError::Disconnected) => Some(Instant::now()),
                Err(mpsc::TryRecvError::Empty) => None,
            };
            if let Some((_, at)) = *ended.lock().unwrap_or_else(|e| e.into_inner()) {
                // An adapter that ends because the Thread shut its input has not died: the Thread left first, and that is how it is told.
                if !left.is_some_and(|left| left <= at) {
                    return ending(if at.saturating_duration_since(taken_at) < FIRST_SECOND { code::DIED_AT_ONCE } else { code::DIED_TAKEN });
                }
            }
            if left.is_some() {
                // The Thread asks the adapter's group to end itself; what is left of it after a moment is ours to end. The holder is let go of before the group is
                // asked after (it is a member of it).
                let_go_of_holder(&held);
                let until = Instant::now() + LET_GO_FOR;
                while Instant::now() < until && crate::os_process::is_group_alive(pid as crate::os_process::Pid) {
                    std::thread::sleep(Duration::from_millis(20));
                }
                end_adapter(pid, &held);
                // How the adapter ended is told before the socket is shut: the thread that waits for it says so after its last words, with a pause of its own, and a
                // socket shut at once loses it, so the Thread heard an end with no code where a cold start hears the adapter's own.
                let until = Instant::now() + LAST_WORDS * 2;
                while ended.lock().unwrap_or_else(|e| e.into_inner()).is_none() && Instant::now() < until {
                    std::thread::sleep(Duration::from_millis(5));
                }
                return ending(code::TAKER_LEFT);
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    }

    /// One read of what the Thread says: the bytes of it, or None where the Thread is over (its end is shut, or the socket failed). A read that ran out of its time
    /// (`LOOK_AGAIN_AFTER`) or was cut by a signal is no end: it asks again, and a Thread that has ended is found by that read as the first one would have found it.
    pub(crate) fn read_said(stream: &mut impl Read, buf: &mut [u8]) -> Option<usize> {
        loop {
            match stream.read(buf) {
                Ok(0) => return None,
                Ok(n) => return Some(n),
                Err(error) if matches!(error.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut | io::ErrorKind::Interrupted) => continue,
                Err(_) => return None,
            }
        }
    }

    /// Whether the answer to `initialize` is one that a Thread would go on with, in the words of why not. The Thread's own engine ends a conversation whose
    /// agent speaks another protocol than this one (`PROTOCOL`), and an agent that answers with an error is not started: a holder that kept such an adapter
    /// would hand the Thread the same failure after the wait that was to be saved, so it does not keep it, and the Thread that starts cold says what it says.
    fn answer_of(value: &Value) -> Result<(), String> {
        if value.get("error").is_some() {
            return Err("the adapter answered its first message with an error".to_string());
        }
        match value.pointer("/result/protocolVersion").and_then(Value::as_u64) {
            Some(version) if version != super::super::PROTOCOL => Err(format!("the adapter speaks another version of the way agents talk ({version}, and this speaks {})", super::super::PROTOCOL)),
            _ => Ok(()),
        }
    }

    /// Passes what `reader` yields to the Thread as frames of `tag` (or keeps it until one takes the adapter), until the reader ends. What the adapter prints
    /// is also heard by `talk`, which learns what it needs of it.
    fn pump(mut reader: impl Read, tag: u8, link: &Link, talk: Option<&Mutex<Talk>>) {
        let mut buf = vec![0u8; CHUNK];
        loop {
            match reader.read(&mut buf) {
                Ok(0) | Err(_) => return,
                // Where nobody hears it the reader goes on emptying the pipe, so that the adapter is not stopped by one that is full.
                Ok(n) => {
                    if let Some(talk) = talk {
                        talk.lock().unwrap_or_else(|e| e.into_inner()).hear(&buf[..n]);
                    }
                    link.say(tag, &buf[..n]);
                }
            }
        }
    }

    /// Lets go of what holds the adapter's group to this program, where that holder is a member of the group: a Unix holder is a shell that joined it, and the group would be
    /// found alive for as long as it stood, so it is let go of before anything asks after the group or signals it. A Windows holder is the job that has the adapter and
    /// everything that it starts, and it is not in the job itself, so it stays: it is what ends the group whole (`os_process::terminate_group` ends by it, with the programs
    /// that a walk of the parents does not reach), and what ends it if this program is killed in the meantime.
    fn let_go_of_holder(held: &crate::os_process::SharedGuard) {
        #[cfg(unix)]
        held.stand_down();
        #[cfg(windows)]
        let _ = held;
    }

    /// Ends the adapter and what it started: asked, and killed a moment later if it does not. The holder of its group is let go of first (`held`): it is a member of
    /// the group, and the group would be found alive for as long as it stood.
    fn end_adapter(pid: i32, held: &crate::os_process::SharedGuard) {
        let_go_of_holder(held);
        let pid = pid as crate::os_process::Pid;
        let _ = crate::os_process::terminate_group(pid);
        let until = Instant::now() + LET_GO_FOR;
        while Instant::now() < until && crate::os_process::is_group_alive(pid) {
            std::thread::sleep(Duration::from_millis(20));
        }
        if crate::os_process::is_group_alive(pid) {
            let _ = crate::os_process::kill_hard_group(pid);
        }
    }

    /// What a Thread says when it offers to take the adapter: the line it would say first, and the number of the recipe of the start it would make.
    struct Hello {
        request: String,
        recipe: u64,
    }

    /// Reads the one line that a Thread begins with, and none where it is not one (a stranger, a half line, a slow hand): the holder goes on waiting.
    fn read_hello(stream: &Stream) -> Option<Hello> {
        stream.set_nonblocking(false).ok()?;
        stream.set_read_timeout(Some(HELLO_WITHIN)).ok()?;
        let mut reader = BufReader::new(stream);
        let mut line = Vec::new();
        (&mut reader).take(MOST_LINE as u64).read_until(b'\n', &mut line).ok()?;
        stream.set_read_timeout(None).ok()?;
        let value: Value = serde_json::from_slice(&line).ok()?;
        // Whatever the reader buffered beyond the line is nothing: the Thread waits for the answer before it says more.
        Some(Hello { request: value.get("request")?.as_str()?.to_string(), recipe: value.get("recipe")?.as_str()?.parse().ok()? })
    }

    // ---- the Thread that takes it

    /// What a Thread that is to take an adapter holds until its first start: the socket it was told, and the line it will say first.
    pub(crate) struct Offer {
        pub(crate) socket: PathBuf,
        pub(crate) request: Option<String>,
    }

    thread_local! {
        /// The Thread of this program has at most one offer, made by `command` from the line it was typed with and completed by `arm` once its options are
        /// final. The first start takes it; a later start (a restart, a wake) never does.
        static OFFER: std::cell::RefCell<Option<Offer>> = const { std::cell::RefCell::new(None) };
    }

    /// `--warm-take SOCKET` was on the line: the first start of this program's agent may take the adapter held there (a word that is a file name alone is one in the folder of
    /// the holders, `socket_named`).
    pub(crate) fn offer(socket: PathBuf) {
        OFFER.with(|slot| *slot.borrow_mut() = Some(Offer { socket: socket_named(&socket), request: None }));
    }

    /// Completes the offer with the first line this Thread will say to its agent, from its final options. A start that is not a Thread of a person, or is
    /// omp's own protocol, makes the offer void.
    pub(crate) fn arm(options: &Options) {
        OFFER.with(|slot| {
            let mut slot = slot.borrow_mut();
            let Some(offer) = slot.as_mut() else { return };
            if !(options.chat && options.interactive) || options.omp_rpc || options.list {
                *slot = None;
                return;
            }
            offer.request = Some(first_request(&options.command, options.name.as_deref(), options.omp_rpc, options.interactive, options.client_terminal));
        });
    }

    /// The adapter that a start has taken, in the shape that the pipes of a spawned one are in.
    pub(crate) struct Taken {
        pub(crate) pid: i32,
        pub(crate) stdin: Box<dyn Write + Send>,
        pub(crate) from_agent: Box<dyn Read + Send>,
        pub(crate) errors: Box<dyn Read + Send>,
        /// Waits for the adapter's end and says its code.
        pub(crate) wait: Box<dyn FnOnce() -> Option<i32> + Send>,
        /// The line the engine says first: the adapter has it already, so it is not written.
        pub(crate) skip: String,
        /// Said when the first line of the engine is at the door of the adapter: `true` where it is the line that was skipped, and what the adapter answered
        /// is given from then on; `false` where it is not, and the adapter is left to answer what it is written.
        pub(crate) answer: Box<dyn FnOnce(bool) + Send>,
    }

    /// The Thread's end of the adapter's input: closing it shuts the socket's way to the holder, which is what tells the adapter that its input is over.
    struct HalfClose(Stream);

    impl Write for HalfClose {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0.write(buf)
        }
        fn flush(&mut self) -> io::Result<()> {
            self.0.flush()
        }
    }

    impl Drop for HalfClose {
        fn drop(&mut self) {
            let _ = self.0.shutdown(std::net::Shutdown::Write);
        }
    }

    /// Takes the adapter that the offer names, for the start whose spawn would be `built`: the holder says yes only to the same `initialize` line and the same
    /// recipe. None, and nothing changed, in every other case: the start is cold.
    pub(in crate::acp) fn claim(built: &Built, start: &Start) -> Option<Taken> {
        let offer = OFFER.with(|slot| slot.borrow_mut().take())?;
        let request = offer.request?;
        if start.omp_rpc || built.steer_sock.is_some() {
            return None;
        }
        let taken = take_from(&offer.socket, &request, recipe_of(&built.cmd)).ok()?;
        if let Some(pane) = crate::control::current_pane() {
            crate::switch_timeline::note_how(pane, "warm");
        }
        Some(taken)
    }

    /// `claim`, with the socket, the line and the recipe given. The error is why it was not taken, in words.
    pub(crate) fn take_from(socket: &Path, request: &str, recipe: u64) -> Result<Taken, String> {
        let said = |error: io::Error| crate::io_words::why(&error);
        if !crate::peer::own_socket(socket) {
            return Err("the address is not this user's own".to_string());
        }
        // A key file whose holder is gone is refused at once by `os_socket`, and a port that nobody takes a connection at within half a second is refused too: a
        // Thread that was told of a holder that is not there does not wait for it (a Unix socket is answered or refused at once, so there it is a plain connect).
        let mut stream = connect_quickly(socket).map_err(said)?;
        if !crate::peer::same_user(&stream) {
            return Err("the other end is not this user's".to_string());
        }
        stream.set_read_timeout(Some(HELLO_WITHIN)).map_err(said)?;
        let hello = json!({"take": 1, "recipe": recipe.to_string(), "request": request});
        writeln!(stream, "{hello}").and_then(|()| stream.flush()).map_err(said)?;
        let mut reader = BufReader::new(stream.try_clone().map_err(said)?);
        let mut line = Vec::new();
        (&mut reader).take(MOST_LINE as u64).read_until(b'\n', &mut line).map_err(said)?;
        stream.set_read_timeout(None).map_err(said)?;
        let reply: Value = serde_json::from_slice(&line).map_err(|_| "the holder did not answer".to_string())?;
        if reply.get("ok") != Some(&json!(true)) {
            return Err(reply.get("why").and_then(Value::as_str).unwrap_or("the holder said no").to_string());
        }
        let pid = reply.get("pid").and_then(Value::as_i64).ok_or("the holder gave no process number")? as i32;
        let replay: Vec<String> = reply
            .get("replay")
            .and_then(Value::as_array)
            .map(|lines| lines.iter().filter_map(|line| line.as_str().map(str::to_string)).collect())
            .unwrap_or_default();
        // The two things the adapter says come back as one stream each, so that the readers of a spawned adapter read them unchanged.
        let (out_read, mut out_write) = std::io::pipe().map_err(said)?;
        let (err_read, mut err_write) = std::io::pipe().map_err(said)?;
        let (go_tx, go_rx) = mpsc::channel::<bool>();
        let demux = std::thread::spawn(move || {
            // Nothing is passed on before the engine has said its first line: an answer that came before it was waiting for one would be lost.
            if go_rx.recv_timeout(GO_WITHIN).unwrap_or(false) {
                for line in &replay {
                    if writeln!(out_write, "{line}").is_err() {
                        return None;
                    }
                }
            }
            let mut head = Vec::new();
            let mut body = Vec::new();
            loop {
                head.clear();
                match (&mut reader).take(32).read_until(b'\n', &mut head) {
                    Ok(0) | Err(_) => return None,
                    Ok(_) => {}
                }
                let text = String::from_utf8_lossy(&head).trim_end().to_string();
                let tag = text.bytes().next()?;
                let size = text.get(1..)?.parse::<usize>().ok()?;
                if size > CHUNK * 4 {
                    return None;
                }
                body.resize(size, 0);
                reader.read_exact(&mut body).ok()?;
                match tag {
                    b'o' => out_write.write_all(&body).ok()?,
                    b'e' => err_write.write_all(&body).ok()?,
                    // The code, or `-` where the adapter had none.
                    b'x' => return String::from_utf8_lossy(&body).trim().parse::<i32>().ok(),
                    _ => return None,
                }
            }
        });
        let wait: Box<dyn FnOnce() -> Option<i32> + Send> = Box::new(move || demux.join().ok().flatten());
        Ok(Taken {
            pid,
            stdin: Box::new(HalfClose(stream)),
            from_agent: Box::new(out_read),
            errors: Box::new(err_read),
            wait,
            skip: request.to_string(),
            answer: Box::new(move |same| {
                let _ = go_tx.send(same);
            }),
        })
    }
}

pub(crate) use self::holder::*;
