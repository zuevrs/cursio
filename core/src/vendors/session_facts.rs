//! What the rest of Cursio asks of an agent's card about its sessions (`build121_one_card_per_agent`, C3): the words that go back to one, how its
//! file is written, how its own screen forks one, whose folders it reads its skills from, and what it is called in the JSON of a list of
//! sessions. They were a `match` on the agent in six files; a new agent says them here, in its own card, and no other table.

use crate::library::NativeSource;
use crate::sessions::SessionFormat;
use std::path::Path;
use std::time::{Duration, SystemTime};

/// How an agent forks a session in its own screen (`handoff::fork_route`; a Thread forks over ACP where the agent says it can).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForkOnScreen {
    /// Nothing that is known of its own screen forks.
    No,
    /// Words after its name, with `{id}` where the session goes: `claude --resume {id} --fork-session`.
    ResumeFlag(&'static [&'static str]),
    /// The words of a command of its own, with `{id}` where the session goes: `codex fork {id}`.
    Subcommand(&'static [&'static str]),
    /// Over ACP (`session/fork`), in a Thread: its own screen has no flag for it.
    Acp,
}

/// What a Thread of an agent that is already up can do when a person asks it for another session (`fix198_resume_where_it_was_made`). It says what
/// Cursio's Thread does, not what the agent's protocol could: `sessions::Past::opening_from` asks it before the window sends a request that the Thread's
/// engine refuses, and a session that the Thread cannot take opens in a new tab, in the folder it was made in, as the Sessions panel's row does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InAThread {
    /// None: the Thread that is up stays in its own session and every other session opens in a tab of its own. What `NONE` says and what a new card
    /// says until it is known otherwise: a new tab is never wrong.
    Never,
    /// A session of the folder the Thread works in, and no other: omp's `switch_session` takes the session's file and answers `cancelled` for one of
    /// another folder (`acp::omp_rpc::way_not_to_open`).
    SameFolder,
}

/// Whether the conversation of an agent can go on in another folder than the one it was begun in: the same session, opened with the new folder, and working there
/// (`workspace::thread_attach`, `Continue in project`). It says what was CHECKED of the agent and never what it might do: a Thread of an agent that this does not
/// clear is refused before anything is changed, in the words of what is known, and is not tried to see what comes of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InAnotherFolder {
    /// Not checked: what a new card says until it is known otherwise, and what `NONE` says.
    Unchecked,
    /// Its history is filed by the folder it was made in (a place of its own in the agent's home that the folder names, or a header of the session that says it), so another folder does not
    /// find the session, or finds it and works where it was made. Cursio does not move such a file.
    FiledByFolder,
    /// It opens the session it is asked for with the folder it is asked for, and its tools work in that folder.
    Follows,
}

/// The facts of one card about its sessions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SessionFacts {
    /// The words typed before a session's id to go back to it in the agent's own screen (`claude --resume`, `codex resume`,
    /// `dsh --profile tui --resume`): `Product::resume` puts the id after them. None where the agent keeps no session to go back to.
    pub resume_words: &'static [&'static str],
    /// How its session file is written, where it has files of its own that Cursio reads (`sessions::SessionFormat`: the readers of a file
    /// ask the format, never the agent); none where it keeps none, or says what it has when it is asked.
    pub format: Option<SessionFormat>,
    /// How its own screen forks a session.
    pub fork: ForkOnScreen,
    /// Whose folders it reads its own skills from, where that is a convention of its own (`chat_offer::own_source`).
    pub native_source: Option<NativeSource>,
    /// What it is called in the JSON of a list of sessions, which a Cursio on another computer reads too: its key, except that OpenCode has
    /// been `open_code` since the first list was written, and a list that an older Cursio wrote or reads says so.
    pub wire: &'static str,
    /// Which sessions a Thread of it that is up can be sent to (`fix198`); `opening_from` is the one reader.
    pub in_a_thread: InAThread,
    /// Whether a Thread of it can go on in a project folder that it was not begun in (`InAnotherFolder`).
    pub in_another_folder: InAnotherFolder,
    /// Whether its ACP bridge forks a session at one message of it (`_meta.jetbrains.air.fork` of `session/fork`: the history up to that message and no more). A bridge that does not read the key forks the WHOLE
    /// session, which is what a person who cut it at an earlier answer must never be given, so a Thread asks this before it makes a fork at a message (`handoff::Route::AcpForkAt`) and the others keep the
    /// brief that starts a new session.
    pub fork_at_a_message: bool,
}

/// What a file name begins and ends with: `state_` and `.sqlite` is `state_5.sqlite`, and the number may change with the agent's version.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NameShape {
    pub begins: &'static str,
    pub ends: &'static str,
}

impl NameShape {
    fn fits(&self, name: &str) -> bool {
        name.len() > self.begins.len() + self.ends.len() && name.starts_with(self.begins) && name.ends_with(self.ends)
    }
}

/// A store that an agent may keep its sessions in, beside the files that Cursio reads or in their place (Codex's thread store: `codex migrate-rollouts`
/// moves the sessions it calls legacy into it). Cursio reads NOTHING out of it. It only knows that the store is there, by the names of its files in the
/// agent's home, and the doctor compares the time of the newest write to it with the time of a session's own file: a session whose file is behind the
/// store is how the day that sessions are written there and not to their files looks from outside, and the Sessions panel, which reads the files, is
/// then showing rows that are behind. A canary, not a reader.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThreadStore {
    /// The files, directly in the agent's home, that are the store; their newest write is the store's.
    pub files: &'static [NameShape],
    /// How far behind the store a session's file may be and still be written along with it: a store is written as a turn ends, and a clock of a
    /// file system is a second at best.
    pub slack_secs: u64,
    /// Where the names were read, and what is not known of them.
    pub source: &'static str,
}

impl ThreadStore {
    /// The name of the file of the store in `home` that was written last, and when: none where the home has none (a folder, or a link to nothing,
    /// with such a name is none).
    pub fn newest(&self, home: &Path) -> Option<(String, SystemTime)> {
        let mut newest: Option<(String, SystemTime)> = None;
        for entry in std::fs::read_dir(home).ok()?.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !self.files.iter().any(|shape| shape.fits(&name)) {
                continue;
            }
            // Through a link: a person may keep the database elsewhere and link it into the home, and a link to nothing is no file.
            let Some(written) = std::fs::metadata(entry.path()).ok().filter(std::fs::Metadata::is_file).and_then(|meta| meta.modified().ok()) else { continue };
            if newest.as_ref().is_none_or(|(_, seen)| written > *seen) {
                newest = Some((name, written));
            }
        }
        newest
    }

    /// The one line to say of a session of the agent `key` whose file is `file` (none: no file was found for it), when the agent's `home` has the store and
    /// the sessions that Cursio reads are behind it. The agent says the session exists, so a home whose store was written after the newest file of its
    /// sessions (this one's and the newest of the newest day, by more than the slack) is a home where something is written and not to the files; and a
    /// session with no file at all, beside a store, is not shown by the Sessions panel whatever the other files are doing. None where the home has no
    /// store, or its files are as new as the store (every session written as it ever was, though an idle one is older than the store that another one
    /// wrote to). The words are of a file system's own times and names: nothing of what is in a file, and no path.
    pub fn behind(&self, key: &str, home: &Path, file: Option<&Path>) -> Option<String> {
        let (store, written) = self.newest(home)?;
        let modified = |path: &Path| std::fs::metadata(path).ok().and_then(|meta| meta.modified().ok());
        let Some(own) = file.and_then(modified) else {
            return Some(format!(
                "{key}: its home has a thread store ({store}) and no file of this session is in its sessions folder, so the Sessions panel cannot show it"
            ));
        };
        let slack = Duration::from_secs(self.slack_secs);
        let files = newest_session_write(&home.join("sessions")).map_or(own, |newest| newest.max(own));
        let gap = written.duration_since(files).ok().filter(|gap| *gap > slack)?;
        Some(format!(
            "{key}: its home has a thread store ({store}) that was written {} after the newest of its session files, so the Sessions panel, which reads the files, may be showing rows that are behind it",
            gap_words(gap)
        ))
    }
}

/// When the newest file of the newest day of `sessions` was written, where the sessions are filed by year, month and day as Codex files them
/// (`sessions/2026/11/12/rollout-...jsonl`): the highest year, then month, then day by name, and the newest write among the files in it. None where
/// there is no such folder or it holds no file. A session that began on an earlier day and is written to still is in a folder of its own day, and the
/// session that is asked about is looked at by its own file besides.
fn newest_session_write(sessions: &Path) -> Option<SystemTime> {
    let mut dir = sessions.to_path_buf();
    for _ in 0..3 {
        dir = std::fs::read_dir(&dir)
            .ok()?
            .flatten()
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()) && entry.file_name().to_string_lossy().bytes().all(|byte| byte.is_ascii_digit()))
            .max_by_key(|entry| entry.file_name())?
            .path();
    }
    std::fs::read_dir(&dir)
        .ok()?
        .flatten()
        .filter_map(|entry| entry.metadata().ok().filter(std::fs::Metadata::is_file).and_then(|meta| meta.modified().ok()))
        .max()
}

/// A gap in time as a person says it: seconds under two minutes, then minutes, hours and days.
fn gap_words(gap: Duration) -> String {
    let secs = gap.as_secs();
    match secs {
        0..=119 => format!("{secs} s"),
        120..=7199 => format!("{} min", secs / 60),
        7200..=172_799 => format!("{} h", secs / 3600),
        _ => format!("{} days", secs / 86_400),
    }
}

impl SessionFacts {
    /// An agent that keeps no session Cursio can go back to.
    pub const NONE: SessionFacts = SessionFacts {
        resume_words: &[],
        format: None,
        fork: ForkOnScreen::No,
        native_source: None,
        wire: "",
        in_a_thread: InAThread::Never,
        in_another_folder: InAnotherFolder::Unchecked,
        fork_at_a_message: false,
    };
}
