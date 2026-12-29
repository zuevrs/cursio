//! Drafts that are written by a thread of their own.
//!
//! A pause in the typing (`ChatView::draft_touch`, the prompt bar's) saves the words of the field. The save is a read of the folder of drafts (up to `DRAFT_MAX_FILES` of them, each
//! asked about), a file made beside the draft and a rename, for each key the pane has a draft under, and it came while the window's thread held the next key: where the disk was busy with
//! something else (a build, a copy), each of those waited and so did the person's typing, for as long as half a second. Here the words are taken on the window's thread, and written by
//! another, in the order they were asked; a draft that is asked again for the same keys before the first was written takes its place, so that a slow disk is not given a line of
//! words that are out of date.
//!
//! Everything else in `scrollsave` that reads, writes or takes away a draft first waits for what was asked (`settle`), so that it never sees a draft that is older than one it asked
//! for, and the save that is made when a field is let go of, a tab is closed or the window ends (`ChatView::draft_save_now`) finds the words on the disk when it returns.

use super::{write_chat_draft_now, write_draft_now, ChatDraft};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock, PoisonError};

/// What is to be written.
enum Words {
    Chat(ChatDraft),
    Plain(String),
}

/// One ask: the folder, the keys the draft goes under, and the words.
struct Asked {
    state: PathBuf,
    keys: Vec<String>,
    words: Words,
}

impl Asked {
    fn write(self) {
        // A draft that cannot be written is as it always was: nothing is said, and the next one for its keys is tried when it comes.
        let _ = match &self.words {
            Words::Chat(draft) => write_chat_draft_now(&self.state, &self.keys, draft),
            Words::Plain(text) => write_draft_now(&self.state, &self.keys, text),
        };
    }

    fn same_place(&self, other: &Asked) -> bool {
        self.state == other.state && self.keys == other.keys
    }
}

#[derive(Default)]
struct Line {
    /// The asks that have not been taken up, the oldest first.
    waiting: VecDeque<Asked>,
    /// Whether the writer is in the middle of one.
    writing: bool,
}

struct Writer {
    line: Mutex<Line>,
    changed: Condvar,
    /// What a test takes to keep the writer from its next ask (`hold_back`).
    #[cfg(any(test, test_support))]
    gate: Mutex<()>,
}

impl Writer {
    fn locked(&self) -> MutexGuard<'_, Line> {
        self.line.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn run(&self) {
        loop {
            let asked = {
                let mut line = self.locked();
                loop {
                    if let Some(asked) = line.waiting.pop_front() {
                        line.writing = true;
                        break asked;
                    }
                    line = self.changed.wait(line).unwrap_or_else(PoisonError::into_inner);
                }
            };
            #[cfg(any(test, test_support))]
            let _gate = self.gate.lock().unwrap_or_else(PoisonError::into_inner);
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| asked.write()));
            self.locked().writing = false;
            self.changed.notify_all();
        }
    }
}

/// The one writer, made when the first draft is asked for; none when the system would not give a thread (the drafts are then written where they are asked for, as before).
static WRITER: OnceLock<Option<&'static Writer>> = OnceLock::new();

fn writer() -> Option<&'static Writer> {
    *WRITER.get_or_init(|| {
        let writer: &'static Writer = Box::leak(Box::new(Writer {
            line: Mutex::new(Line::default()),
            changed: Condvar::new(),
            #[cfg(any(test, test_support))]
            gate: Mutex::new(()),
        }));
        std::thread::Builder::new().name("drafts".into()).spawn(move || writer.run()).ok().map(|_| writer)
    })
}

/// Whether drafts are written where they are asked for, as the build before did: the bench turns it on to put the two ways beside each other.
static ON_THE_ASKING_THREAD: AtomicBool = AtomicBool::new(false);

/// Says whether drafts are written on the thread that asks (the bench's way of timing what the writer takes off it; nothing in the app says it).
#[allow(dead_code)]
pub fn write_where_asked(yes: bool) {
    ON_THE_ASKING_THREAD.store(yes, Ordering::Relaxed);
}

fn ask(asked: Asked) {
    if ON_THE_ASKING_THREAD.load(Ordering::Relaxed) {
        return asked.write();
    }
    let Some(writer) = writer() else {
        return asked.write();
    };
    {
        let mut line = writer.locked();
        line.waiting.retain(|older| !older.same_place(&asked));
        line.waiting.push_back(asked);
    }
    writer.changed.notify_all();
}

/// Writes a structured draft for each key in `keys`, as `write_chat_draft_in` does, on the writer's thread. It returns at once.
pub fn write_chat_draft_later(state: PathBuf, keys: Vec<String>, draft: ChatDraft) {
    ask(Asked { state, keys, words: Words::Chat(draft) });
}

/// Writes a composer draft for each key in `keys`, as `write_draft_in` does, on the writer's thread. It returns at once.
pub fn write_draft_later(state: PathBuf, keys: Vec<String>, text: String) {
    ask(Asked { state, keys, words: Words::Plain(text) });
}

/// Waits until every draft that was asked for is written. Nothing is waited for when none was ever asked for.
pub(super) fn settle() {
    let Some(Some(writer)) = WRITER.get() else {
        return;
    };
    let mut line = writer.locked();
    while !line.waiting.is_empty() || line.writing {
        line = writer.changed.wait(line).unwrap_or_else(PoisonError::into_inner);
    }
}

/// Keeps the writer from taking up its next ask for as long as the guard lives: a test that must see what the thread that asks does while a draft is still to be written.
#[cfg(any(test, test_support))]
pub(super) fn hold_back() -> MutexGuard<'static, ()> {
    let writer = writer().expect("a thread for the writer");
    writer.gate.lock().unwrap_or_else(PoisonError::into_inner)
}
