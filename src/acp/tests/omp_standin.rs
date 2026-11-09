//! A stand-in for omp's own protocol (`omp --mode rpc`) that answers the way omp 18.14.0 answered when it was measured by hand
//! (the real checks of 2026-11-02, C53), joined to the engine through the bridge of `omp_rpc.rs`, so that a test goes the whole way
//! that a Thread goes when it is asked to go back to a session: the engine's lines, the bridge, the commands that reach omp, omp's answers, the
//! bridge again, the engine. No real omp is run; this plays what was measured, with its old mistake in it:
//! - `switch_session` with a bare id takes the id for a RELATIVE PATH: it answers `success`, begins a new empty session, and leaves a file
//!   named by the id and a hidden `.<id>.lock.os` IN THE FOLDER IT RUNS IN;
//! - `switch_session` with the file of a session of the same folder works;
//! - `switch_session` with the file of a session of ANOTHER folder answers `success` with `cancelled`, and leaves a lock file;
//! - `--resume <id, the start of an id, or a file>` at the start opens that session from any folder; a session that is not there ends omp with
//!   code 1 and a line on its error output;
//! - where it is told which folder it files its sessions in (`files_in_folder`, fix174: omp started in `~` moves to `/tmp` and files under
//!   `--private-tmp--`), a `switch_session` to a real file of THAT folder opens it (its header's id, its messages), and one to a real file of another
//!   folder answers `cancelled`, as C54 measured.

use super::*;
use crate::acp::omp_rpc::OmpRpcBridge;
use std::collections::VecDeque;

/// A session that omp keeps: what it says, and where it was made.
#[derive(Clone, Debug)]
pub(super) struct OmpSession {
    pub(super) id: String,
    /// The folder it was made in.
    pub(super) folder: PathBuf,
    /// The file that omp keeps it in: `<sessions>/<omp's name for the folder>/<time>_<id>.jsonl`.
    pub(super) file: String,
    /// What was said in it, in order: a role and the words.
    pub(super) said: Vec<(&'static str, String)>,
}

impl OmpSession {
    pub(super) fn new(id: &str, folder: &Path, said: &[(&'static str, &str)]) -> OmpSession {
        OmpSession {
            id: id.to_string(),
            folder: folder.to_path_buf(),
            file: format!("/home/p/.omp/agent/sessions/{}/2026-11-02T10-00-00-000Z_{id}.jsonl", crate::sessions::omp_folder(folder)),
            said: said.iter().map(|(role, words)| (*role, words.to_string())).collect(),
        }
    }
}

/// The words that omp says on its error output when it is started in a session that it does not have.
pub(super) fn not_found_line(asked: &str) -> String {
    format!("Error: Session \"{asked}\" not found. Run `omp --resume` without an argument to pick from recent sessions, or `omp` to start a new one.")
}

/// omp, as it answers the bridge.
pub(super) struct FakeOmp {
    /// The folder it runs in.
    pub(super) folder: PathBuf,
    pub(super) kept: Vec<OmpSession>,
    current: OmpSession,
    /// Every command that reached it, as the frame was written.
    pub(super) got: Vec<Value>,
    /// The code it ended with at its start, and what it said on its error output.
    pub(super) ended: Option<(i32, String)>,
    /// Whether something in omp (an extension that is asked before a session is left) says no to every switch of session: it answers
    /// `success` with `cancelled`, and the session stays the one it was.
    pub(super) cancels: bool,
    /// The folder it files its sessions in, where a test says it (`files_in_folder`): a real file that is in it can be switched to.
    files_in: Option<PathBuf>,
    /// Whether it reads the folder of a session from the header of its file (omp 18.14.0 does): a `switch_session` to a real file whose header says
    /// another folder than the one it works in is `cancelled` (C54), and one whose header says its own is opened.
    pub(super) reads_headers: bool,
    /// The words that `get_messages` fails with, where a test says it: `success: false` and these as `error`. A session whose messages are over what
    /// protocol 1 sends in one frame (1 MiB, the `maxFrameBytes` of omp's `ready` frame) fails with `TRANSPORT_LIMIT`, the words that omp's own program
    /// holds for it (read from omp 18.16.0 with `strings`, not run). The frame is made here, in the shape of every failed response of the recorded
    /// wires (`id`, `type`, `command`, `success`, `error`); no recorded wire holds one for `get_messages`.
    pub(super) messages_fail: Option<String>,
    /// The sessions that another omp holds, each with how many questions are answered `held` before the holder lets go of it: `get_session_lease` of omp 18.14.1
    /// answers `{held, unknown}` (read from omp 18.16.0's program with `strings`, not run; no recorded wire holds one).
    pub(super) holders: Vec<(String, u32)>,
    /// An omp before 18.14.1, which has no `get_session_lease`: it answers an unknown command with `success: false` and the command's own name.
    pub(super) no_lease: bool,
    begun: u32,
    /// What it lists for `get_available_models` and `get_available_commands` (fix209: none, as it always answered here).
    pub(super) models: Vec<Value>,
    pub(super) commands: Vec<Value>,
    /// The commands whose answers it keeps back (fix209: omp that is slow to list its models or its commands), and the answers kept back, in the order that
    /// they were asked for. `Wired::release_held` says them.
    holds: Vec<&'static str>,
    held: Vec<String>,
}

/// What omp 18.16.0 answers in place of a frame that is over the 1 MiB of protocol 1 (the text of its program, read with `strings`).
pub(super) const TRANSPORT_LIMIT: &str = "RPC response exceeded the transport limit";

impl FakeOmp {
    /// omp started with `argv` in `folder`: in the session that `--resume` names, or in a new empty one.
    pub(super) fn start(started_in: &Path, kept: Vec<OmpSession>, argv: &[String]) -> FakeOmp {
        let folder = Self::runs_in(started_in, argv);
        let folder = folder.as_path();
        let asked = argv.windows(2).find(|pair| pair[0] == "--resume").map(|pair| pair[1].clone());
        let mut omp = FakeOmp {
            folder: folder.to_path_buf(),
            kept,
            current: OmpSession::new("fresh-0", folder, &[]),
            got: Vec::new(),
            ended: None,
            cancels: false,
            files_in: None,
            reads_headers: false,
            messages_fail: None,
            holders: Vec::new(),
            no_lease: false,
            begun: 0,
            models: Vec::new(),
            commands: Vec::new(),
            holds: Vec::new(),
            held: Vec::new(),
        };
        if let Some(asked) = asked {
            match omp.kept.iter().find(|one| one.id == asked || one.id.starts_with(&asked) || one.file == asked) {
                Some(found) => omp.current = found.clone(),
                None => omp.ended = Some((1, not_found_line(&asked))),
            }
        }
        omp
    }

    /// The folder omp works in once it has started (omp 18.14.0, C54 of the real checks of 2026-11-02): the one its own flag `--cwd` names, in
    /// either spelling, and else the folder it was started in, except that omp started in the HOME folder moves itself to `/tmp` before it does anything.
    fn runs_in(started_in: &Path, argv: &[String]) -> PathBuf {
        let named = argv.iter().enumerate().find_map(|(at, word)| match word.strip_prefix("--cwd=") {
            Some(folder) => Some(folder.to_string()),
            None if word == "--cwd" => argv.get(at + 1).cloned(),
            None => None,
        });
        match named {
            Some(folder) => PathBuf::from(folder),
            None if Self::is_home(started_in) => PathBuf::from("/tmp"),
            None => started_in.to_path_buf(),
        }
    }

    /// Whether `folder` is the person's home folder, by its real path (omp asks the system where it is, which names the real folder).
    fn is_home(folder: &Path) -> bool {
        crate::procinfo::home().is_some_and(|home| home == folder || matches!((crate::os_fs::canonical(&home), crate::os_fs::canonical(folder)), (Ok(home), Ok(folder)) if home == folder))
    }

    /// omp files its sessions in `folder` (`<sessions>/--private-tmp--`): the session that it is in now is filed there, and a file of that folder
    /// is one that it can open.
    pub(super) fn files_in_folder(&mut self, folder: &Path) {
        self.files_in = Some(folder.to_path_buf());
        self.current.file = folder.join(format!("2026-11-02T10-00-00-000Z_{}.jsonl", self.current.id)).to_string_lossy().into_owned();
    }

    /// The session that a real file holds: the id of its header and what was said in it.
    fn read_file(&self, path: &str) -> Option<OmpSession> {
        let text = std::fs::read_to_string(path).ok()?;
        let (mut id, mut said, mut made_in) = (None, Vec::new(), None);
        for row in text.lines().filter_map(|line| serde_json::from_str::<Value>(line).ok()) {
            match row["type"].as_str() {
                Some("session") => {
                    id = row["id"].as_str().map(str::to_string);
                    made_in = row["cwd"].as_str().map(PathBuf::from);
                }
                Some("message") => {
                    let role = match row["message"]["role"].as_str() {
                        Some("user") => "user",
                        Some("assistant") => "assistant",
                        _ => continue,
                    };
                    said.push((role, row["message"]["content"][0]["text"].as_str().unwrap_or_default().to_string()));
                }
                _ => {}
            }
        }
        let folder = made_in.filter(|_| self.reads_headers).unwrap_or_else(|| self.folder.clone());
        Some(OmpSession { id: id?, folder, file: path.to_string(), said })
    }

    /// omp is slow to answer these commands: each answer is kept until `Wired::release_held`, and every other command is answered at once.
    pub(super) fn hold(&mut self, kinds: &[&'static str]) {
        self.holds.extend_from_slice(kinds);
    }

    /// Another omp holds the session `id` for the next `asks` questions of who holds what.
    #[cfg(unix)]
    pub(super) fn holds(&mut self, id: &str, asks: u32) {
        self.holders.push((id.to_string(), asks));
    }

    /// The `type` of every command that reached it.
    pub(super) fn types(&self) -> Vec<String> {
        self.got.iter().filter_map(|frame| frame["type"].as_str().map(str::to_string)).collect()
    }

    /// What was named by a `switch_session` that reached it.
    pub(super) fn switched_to(&self) -> Vec<String> {
        self.got.iter().filter(|frame| frame["type"] == "switch_session").filter_map(|frame| frame["sessionPath"].as_str().map(str::to_string)).collect()
    }

    fn reply(id: &Value, command: &str, success: bool, data: Value) -> String {
        json!({"id": id, "type": "response", "command": command, "success": success, "data": data}).to_string()
    }

    /// What omp writes into its folder for a session that it takes by a path that is not a session's file.
    fn the_old_mistake(&mut self, name: &str) {
        let _ = std::fs::write(self.folder.join(name), vec![b' '; 403]);
        let _ = std::fs::write(self.folder.join(format!(".{name}.lock.os")), b"");
    }

    /// The answers to one command of the bridge, as lines.
    pub(super) fn answer(&mut self, line: &str) -> Vec<String> {
        if self.ended.is_some() {
            return Vec::new();
        }
        let Ok(frame) = serde_json::from_str::<Value>(line) else { return Vec::new() };
        self.got.push(frame.clone());
        let (id, kind) = (frame["id"].clone(), frame["type"].as_str().unwrap_or_default().to_string());
        let data = match kind.as_str() {
            "get_available_models" => json!({"models": self.models}),
            "get_available_thinking_levels" => json!({"levels": ["low", "high"]}),
            "get_available_commands" => json!({"commands": self.commands}),
            "get_state" => {
                let mut state = json!({
                    "sessionId": self.current.id,
                    "sessionFile": self.current.file,
                    "messageCount": self.current.said.len(),
                    "isStreaming": false,
                });
                // Where omp lists models, the first is the one it is in (the real `get_state` says its model).
                if let Some(model) = self.models.first() {
                    state["model"] = model.clone();
                }
                state
            }
            "get_session_lease" if self.no_lease => {
                return vec![json!({"id": id, "type": "response", "command": kind, "success": false, "error": "Unknown command: get_session_lease"}).to_string()];
            }
            "get_session_lease" => {
                let asked: Vec<String> = frame["sessionIds"].as_array().into_iter().flatten().filter_map(|session| session.as_str().map(str::to_string)).collect();
                let mut held = Vec::new();
                for session in asked {
                    if let Some((_, left)) = self.holders.iter_mut().find(|(holder, left)| *holder == session && *left > 0) {
                        *left -= 1;
                        held.push(session);
                    }
                }
                json!({"held": held, "unknown": []})
            }
            "get_messages" if self.messages_fail.is_some() => {
                return vec![json!({"id": id, "type": "response", "command": kind, "success": false, "error": self.messages_fail}).to_string()];
            }
            "get_messages" => json!({
                "messages": self.current.said.iter().map(|(role, words)| json!({"role": role, "content": words})).collect::<Vec<_>>(),
            }),
            "switch_session" => {
                let path = frame["sessionPath"].as_str().unwrap_or_default().to_string();
                if !path.starts_with('/') {
                    // The id is taken for a path under the folder: a new session is begun, and its files are made.
                    self.the_old_mistake(&path);
                    self.begun += 1;
                    self.current = OmpSession::new(&format!("fresh-{}", self.begun), &self.folder.clone(), &[]);
                    self.current.file = self.folder.join(&path).to_string_lossy().into_owned();
                    return vec![Self::reply(&id, &kind, true, json!({"cancelled": false}))];
                }
                match self.kept.iter().find(|one| one.file == path).cloned() {
                    Some(found) if found.folder == self.folder && !self.cancels => {
                        self.current = found;
                        json!({"cancelled": false})
                    }
                    Some(found) if found.folder == self.folder => json!({"cancelled": true}),
                    Some(found) => {
                        let _ = std::fs::write(self.folder.join(format!(".{}.lock.os", found.id)), b"");
                        json!({"cancelled": true})
                    }
                    None if Path::new(&path).is_file() => {
                        // A file that no test has put in the memory of the stand-in, but that is on the disk: omp opens it if it files in that folder.
                        let of_its_folder = self.files_in.as_deref().is_some() && Path::new(&path).parent() == self.files_in.as_deref();
                        let found = self.read_file(&path);
                        // Where omp reads the header, a file is its own when the header says the folder omp works in; else when it is in its folder.
                        let opens = found.as_ref().is_some_and(|found| if self.reads_headers { found.folder == self.folder } else { of_its_folder });
                        match found {
                            Some(found) if opens && !self.cancels => {
                                self.current = found;
                                json!({"cancelled": false})
                            }
                            Some(_) => json!({"cancelled": true}),
                            None => return vec![json!({"id": id, "type": "response", "command": kind, "success": false, "error": "not a session file"}).to_string()],
                        }
                    }
                    None => return vec![json!({"id": id, "type": "response", "command": kind, "success": false, "error": "no such session file"}).to_string()],
                }
            }
            _ => json!({}),
        };
        let reply = Self::reply(&id, &kind, true, data);
        if self.holds.iter().any(|held| *held == kind) {
            self.held.push(reply);
            return Vec::new();
        }
        vec![reply]
    }
}

/// The engine of a Thread, the bridge and omp, joined: what one says goes to the next until nothing is said.
pub(super) struct Wired {
    pub(super) talk: Talk,
    pub(super) bridge: OmpRpcBridge,
    pub(super) omp: FakeOmp,
    /// How many of the lines that the engine wrote have gone through the bridge.
    fed: usize,
}

impl Wired {
    /// A Thread of `options` begun the way `cursio acp` begins it: the line that is started is the one that `cli` makes of the options, the
    /// bridge is told it, omp is started with it in `folder`, and what the engine says first is said. If omp ends at its start, the engine
    /// hears the lines it printed, and then that it is gone, as the program's own threads tell it.
    pub(super) fn start(options: Options, kept: Vec<OmpSession>) -> Wired {
        Wired::start_with(options, kept, |_| {})
    }

    /// `start`, with omp set up by `setup` before the engine says anything (where it files its sessions, whether it cancels a switch).
    pub(super) fn start_with(options: Options, kept: Vec<OmpSession>, setup: impl FnOnce(&mut FakeOmp)) -> Wired {
        let folder = options.cwd.clone();
        let started = crate::acp::cli::command_to_start(&options);
        let mut omp = FakeOmp::start(&folder, kept, &started);
        setup(&mut omp);
        let bridge = OmpRpcBridge::for_command(&started);
        let mut wired = Wired { talk: Talk::new(options), bridge, omp, fed: 0 };
        wired.talk.ev(Ev::Start);
        wired.run();
        if let Some((code, words)) = wired.omp.ended.clone() {
            wired.talk.ev(Ev::Log(words));
            wired.talk.ev(Ev::Gone(Some(code)));
            wired.run();
        }
        wired
    }

    /// What the engine said and was not yet carried goes through the bridge to omp, and what omp answers comes back through it, until
    /// nothing moves.
    pub(super) fn run(&mut self) {
        while self.fed < self.talk.sent.len() {
            let line = self.talk.sent[self.fed].to_string();
            self.fed += 1;
            let (to_rpc, told) = self.bridge.from_engine(&line);
            self.deliver(to_rpc, told);
        }
    }

    /// What the bridge made of one line of the engine: told to the engine, and written to omp, whose answers go back through the bridge.
    fn deliver(&mut self, to_rpc: Vec<String>, told: Vec<Message>) {
        for message in told {
            self.talk.ev(Ev::Agent(message));
        }
        let mut waiting: VecDeque<String> = to_rpc.into();
        while let Some(line) = waiting.pop_front() {
            for answer in self.omp.answer(&line) {
                let (more, told) = self.bridge.from_rpc(&answer);
                waiting.extend(more);
                for message in told {
                    self.talk.ev(Ev::Agent(message));
                }
            }
        }
    }

    /// What the window has been told, taken.
    pub(super) fn heard(&mut self) -> Vec<chat::Event> {
        self.talk.heard()
    }

    /// What omp kept back (`FakeOmp::hold`) is said now, in the order that it was asked for: the answers go through the bridge as they would have, late,
    /// and what the engine says of them goes back through it.
    pub(super) fn release_held(&mut self) {
        for answer in std::mem::take(&mut self.omp.held) {
            let (more, told) = self.bridge.from_rpc(&answer);
            self.deliver(more, told);
        }
        self.run();
    }
}

/// What a folder holds, by name, so that a test can say that nothing was left in it.
pub(super) fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder).map(|entries| entries.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    names.sort();
    names
}

/// A folder that is the working folder of one test, as omp names it (its real path).
pub(super) fn work_folder(name: &str) -> PathBuf {
    let folder = crate::testkit::scratch::fresh(name);
    crate::os_fs::canonical(&folder).unwrap_or(folder)
}

/// The options of a Thread of omp's own protocol in `folder`: one that goes back to `session`, or begins anew.
pub(super) fn omp_rpc_options(folder: &Path, session: Option<&str>) -> Options {
    Options {
        omp_rpc: true,
        resume: session.map(str::to_string),
        cwd: folder.to_path_buf(),
        command: ["omp", "--mode", "rpc"].map(String::from).to_vec(),
        ..chatty()
    }
}

/// The notes that a Thread is told as failures, in order.
pub(super) fn failure_notes(told: &[chat::Event]) -> Vec<String> {
    told.iter().filter_map(|event| match event { chat::Event::Note { text, bad: true } => Some(text.clone()), _ => None }).collect()
}

/// Every note that a Thread is told, failures or not, in order.
pub(super) fn every_note(told: &[chat::Event]) -> Vec<String> {
    told.iter().filter_map(|event| match event { chat::Event::Note { text, .. } => Some(text.clone()), _ => None }).collect()
}

/// Whether what a Thread was told is the Thread of a session that was opened: its rows, or the start of it again.
pub(super) fn tells_a_session(told: &[chat::Event]) -> bool {
    told.iter().any(|event| matches!(event, chat::Event::Reset | chat::Event::Hello { .. } | chat::Event::Resumed { .. } | chat::Event::User { .. } | chat::Event::Said { .. }))
}
