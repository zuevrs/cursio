//! A stand-in for an agent's adapter, for the tests of a Thread that goes on in another folder (`thread_attach`, `thread_scratch`): no program is run. The window makes its panes as it
//! always does and the stand-in reads what it asked of them (the folder and the session of the line), tells the window what a real engine tells when it comes up (`chat::Event`s,
//! as the engine would write them), keeps what each session of it heard as an agent keeps it under the session's id, and leaves a marker file in the folder it works in for every
//! message it is sent. So a test can say where the work of a message went by a file on the disk, and whether the agent had the earlier talk by what the session heard.

use super::*;
use crate::chat::{self, Event, How};
use crate::wire::Request;
use gpui_kit::{Entity, TestAppContext};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

/// The name of the file that the stand-in leaves in the folder it works in, one line for each message it was sent.
pub(super) const MARKER: &str = "stand-in-marker.txt";

/// How the stand-in answers the folder and the session that its pane was started with.
#[derive(Clone, Debug)]
pub(super) enum Way {
    /// It opens the session it is asked for, in the folder it is asked for.
    Follows,
    /// It works in the folder given here whatever it is asked, and says so: the folder of the start is not heeded.
    Ignores(PathBuf),
    /// It cannot open the session it is asked for there: it begins a new one, in the folder it is asked for.
    BeginsAnew,
    /// It opens the session and tells nothing of what was said in it.
    Silent,
    /// It ends as soon as it is started.
    Ends,
}

/// What the window asked of a program when it made a pane for it: where the pane was told to start and what its line asks of the agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Launch {
    pub pane: PaneId,
    pub folder: Option<PathBuf>,
    /// The session that the line asks the agent to go on from, when it does.
    pub resumes: Option<String>,
    pub line: String,
}

/// What the stand-in said it is: the folder it works in and the session it is in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Up {
    pub folder: PathBuf,
    pub session: String,
}

/// What a message that reached the stand-in found: the pane it came to, where the stand-in works, the session it is in, and everything that session has heard, this message last.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Reached {
    pub pane: PaneId,
    pub folder: PathBuf,
    pub session: String,
    pub heard: Vec<String>,
}

/// The word after `flag` on a line, as the line gives it to the agent.
pub(super) fn word_after<'a>(line: &'a str, flag: &str) -> Option<&'a str> {
    let at = line.find(&format!(" {flag} "))? + flag.len() + 2;
    line[at..].split_whitespace().next()
}

/// What a session heard of the person at one message: the words, the answer that was given, and the files that went along.
type Heard = (String, String, Vec<String>);

pub(super) struct StandIn {
    who: &'static str,
    /// What each session heard, by the session's id: the person's messages in the order they were sent, each with the answer it was given and the files that went along with it.
    memory: RefCell<HashMap<String, Vec<Heard>>>,
    /// Where each pane's stand-in works and the session it is in, once it came up.
    up: RefCell<HashMap<PaneId, Up>>,
    next: Cell<u32>,
}

impl StandIn {
    pub fn new(who: &'static str) -> StandIn {
        StandIn::numbered_from(who, 0)
    }

    /// A stand-in whose sessions are numbered after `first`: two stand-ins of one agent in one window (two Threads) do not hand out the same session id.
    pub fn numbered_from(who: &'static str, first: u32) -> StandIn {
        StandIn { who, memory: RefCell::new(HashMap::new()), up: RefCell::new(HashMap::new()), next: Cell::new(first) }
    }

    /// What the window asked when it made `pane`, a pane of the window.
    pub fn launch_of(&self, cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Launch {
        let terminal = cx.update(|cx| workspace.read(cx).panes[&pane].terminal.clone());
        self.launch_in(cx, &terminal, pane)
    }

    /// What the window asked when it made the program `terminal`, which has the number `pane` and need not be a pane of the window yet.
    pub fn launch_in(&self, cx: &mut TestAppContext, terminal: &Entity<Terminal>, pane: PaneId) -> Launch {
        cx.update(|cx| {
            let terminal = terminal.read(cx);
            let line = terminal.initial_command().unwrap_or_default().to_string();
            Launch { pane, folder: terminal.asked_in.clone(), resumes: word_after(&line, "--resume").map(str::to_string), line }
        })
    }

    /// A session id of its own, as an agent hands one out for a conversation that begins.
    fn new_session(&self) -> String {
        self.next.set(self.next.get() + 1);
        format!("{}-session-{}", self.who.to_lowercase().replace(' ', "-"), self.next.get())
    }

    /// What the engine of `pane`, a pane of the window, tells when it comes up, by `way`.
    pub fn comes_up(&self, cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, way: &Way) -> Option<Up> {
        let terminal = cx.update(|cx| workspace.read(cx).panes[&pane].terminal.clone());
        self.comes_up_in(cx, &terminal, pane, way)
    }

    /// What the engine of the program `terminal` (number `pane`) tells when it comes up, by `way`: the session it opens (told again, row by row, where it has heard it), and where it
    /// works. Nothing is told for a way that ends but the end. What it said of itself, or None where it ended.
    pub fn comes_up_in(&self, cx: &mut TestAppContext, terminal: &Entity<Terminal>, pane: PaneId, way: &Way) -> Option<Up> {
        let launch = self.launch_in(cx, terminal, pane);
        let asked_folder = launch.folder.clone().unwrap_or_default();
        let (folder, session) = match way {
            // A program that ends while it comes up has begun to tell first: an end that is the first word of a pane is a program that was here before the window (`Next::Ask`).
            Way::Ends => {
                let cwd = asked_folder.to_string_lossy().into_owned();
                self.tell_in(cx, terminal, &[Event::Reset, Event::Hello { who: self.who.into(), cwd, ready: false, session: None }, Event::Over]);
                return None;
            }
            Way::Follows | Way::Silent => (asked_folder, launch.resumes.clone().unwrap_or_else(|| self.new_session())),
            Way::Ignores(works_in) => (works_in.clone(), launch.resumes.clone().unwrap_or_else(|| self.new_session())),
            Way::BeginsAnew => (asked_folder, self.new_session()),
        };
        let up = Up { folder, session };
        let mut events = vec![Event::Reset, Event::Hello { who: self.who.into(), cwd: up.folder.to_string_lossy().into_owned(), ready: false, session: None }];
        // A session that it has heard is told again, as an agent that loads a session does.
        if !matches!(way, Way::Silent) {
            for (words, answer, files) in self.memory.borrow().get(&up.session).cloned().unwrap_or_default() {
                events.extend(Self::turn(&words, &answer, &files));
            }
        }
        events.push(Event::Hello { who: self.who.into(), cwd: up.folder.to_string_lossy().into_owned(), ready: true, session: Some(up.session.clone()) });
        self.tell_in(cx, terminal, &events);
        self.up.borrow_mut().insert(pane, up.clone());
        Some(up)
    }

    /// One whole turn as the engine tells it: the person's words with the files that went along, the agent starting, its answer, and the end.
    fn turn(said: &str, answer: &str, files: &[String]) -> Vec<Event> {
        vec![
            Event::User { text: said.into(), queued: false, files: files.to_vec() },
            Event::Started,
            Event::Said { text: answer.into(), fresh: true },
            Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
        ]
    }

    /// The person says `words` in the Thread of `pane` and the stand-in answers `answer`: the turn is told, and the session of the pane has heard the words.
    pub fn talks(&self, cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, words: &str, answer: &str) {
        self.talks_with(cx, workspace, pane, words, answer, &[]);
    }

    /// The same, for a message that had the files `files` (their paths) with it.
    pub fn talks_with(&self, cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, words: &str, answer: &str, files: &[String]) {
        let session = self.up.borrow().get(&pane).expect("the stand-in is up in the pane").session.clone();
        self.memory.borrow_mut().entry(session).or_default().push((words.to_string(), answer.to_string(), files.to_vec()));
        let terminal = cx.update(|cx| workspace.read(cx).panes[&pane].terminal.clone());
        self.tell_in(cx, &terminal, &Self::turn(words, answer, files));
    }

    /// The person's `words` are said in the Thread of `pane` and the agent starts on them: a turn that is going on and is not over.
    pub fn begins_turn(&self, cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, words: &str) {
        let terminal = cx.update(|cx| workspace.read(cx).panes[&pane].terminal.clone());
        self.tell_in(cx, &terminal, &[Event::User { text: words.into(), queued: false, files: Vec::new() }, Event::Started]);
    }

    /// The person's `words` are said in the Thread of `pane` while the agent is at work, so that they wait their turn in its queue.
    pub fn queues(&self, cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, words: &str) {
        let terminal = cx.update(|cx| workspace.read(cx).panes[&pane].terminal.clone());
        self.tell_in(cx, &terminal, &[Event::User { text: words.into(), queued: true, files: Vec::new() }]);
    }

    /// A message that the window sent to the pane `pane`: the session hears it, and a line goes to the marker file of the folder that the stand-in works in. What the stand-in knew at that
    /// moment; None where nothing is up in the pane.
    pub fn receives(&self, pane: PaneId, words: &str) -> Option<Reached> {
        let up = self.up.borrow().get(&pane).cloned()?;
        let heard = {
            let mut memory = self.memory.borrow_mut();
            let session = memory.entry(up.session.clone()).or_default();
            session.push((words.to_string(), format!("worked on: {words}"), Vec::new()));
            session.iter().map(|(said, _, _)| said.clone()).collect::<Vec<_>>()
        };
        let marker = up.folder.join(MARKER);
        let mut kept = std::fs::read_to_string(&marker).unwrap_or_default();
        kept.push_str(&format!("{}: {words}\n", up.session));
        std::fs::write(&marker, kept).expect("the marker is written");
        Some(Reached { pane, folder: up.folder, session: up.session, heard })
    }

    /// `receives` for an agent that answers with the history it has behind it: the answer says how many messages its session had heard before this one, which was the first of them, and the
    /// folder it works in. It is told in the Thread of `pane` and kept in the session, so that a program that opens the session again tells it again, as an agent does. What the stand-in
    /// knew at that moment; None where nothing is up in the pane.
    pub fn answers(&self, cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, words: &str) -> Option<Reached> {
        let reached = self.receives(pane, words)?;
        let answer = Self::echo(&reached);
        if let Some(turns) = self.memory.borrow_mut().get_mut(&reached.session)
            && let Some(last) = turns.last_mut()
        {
            last.1 = answer.clone();
        }
        let terminal = cx.update(|cx| workspace.read(cx).panes[&pane].terminal.clone());
        self.tell_in(cx, &terminal, &Self::turn(words, &answer, &[]));
        Some(reached)
    }

    /// What an answer of `answers` says of the history behind it.
    pub fn echo(reached: &Reached) -> String {
        let before = &reached.heard[..reached.heard.len().saturating_sub(1)];
        format!("history: {} before, the first was {:?}, working in {}", before.len(), before.first().map(String::as_str).unwrap_or(""), reached.folder.display())
    }

    /// The events are told to the program as its engine would tell them.
    fn tell_in(&self, cx: &mut TestAppContext, terminal: &Entity<Terminal>, events: &[Event]) {
        cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(events, cx)));
        cx.run_until_parked();
    }

    /// The lines of the marker file of `folder`, as the stand-in wrote them.
    pub fn marked_in(folder: &Path) -> Vec<String> {
        std::fs::read_to_string(folder.join(MARKER)).unwrap_or_default().lines().map(str::to_string).collect()
    }
}

/// What the windows of this test asked of their servers since the last call: the numbers of the panes that were started, the pairs that were put in place of one another, and the panes
/// that were ended, oldest first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Asked {
    pub started: Vec<PaneId>,
    pub replaced: Vec<(PaneId, Option<PaneId>)>,
    pub closed: Vec<PaneId>,
}

/// The requests that the windows of this test made since the last call, as `Asked` tells them.
pub(super) fn asked_since_last() -> Asked {
    let mut asked = Asked::default();
    for request in crate::session::Session::take_said_for_test() {
        match request {
            Request::Spawn(spawn) => asked.started.push(spawn.pane),
            Request::ReplacePane { pane, into } => asked.replaced.push((pane, into)),
            Request::Close { pane } => asked.closed.push(pane),
            _ => {}
        }
    }
    asked
}

/// What a Thread says in a window: its conversation, as the chat rows say it, the person's messages and the agent's answers in the order they stand.
pub(super) fn words_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Vec<String> {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.read(cx);
        terminal
            .chat()
            .map(|log| {
                log.items
                    .iter()
                    .filter_map(|item| match item {
                        chat::Item::User { text, .. } => Some(format!("you: {text}")),
                        chat::Item::Said(text) => Some(format!("agent: {text}")),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default()
    })
}
