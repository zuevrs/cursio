//! What the one search (the palette) is given by the window: which tabs were in front lately, the sessions of the projects, the
//! files of the project in front, the commands of its shell; and what going to a session does. The reading is done out of the way
//! of the window, and the palette is told when it has come.

use super::*;
use crate::palette::FilesRead;
use crate::palette::goto::Recent;
use crate::{config, session_index, sessions};
use std::time::{SystemTime, UNIX_EPOCH};

/// How long what was read of the sessions is believed, and the files that this search read for itself.
const SESSIONS_FRESH: Duration = Duration::from_secs(30);
const FILES_FRESH: Duration = Duration::from_secs(30);
/// How long the index of the words said in the Threads is believed before the sessions are looked at again (what has not changed is not
/// read again: `session_index::refresh` goes by the size and time of each file).
const WORDS_FRESH: Duration = Duration::from_secs(120);
/// The projects whose sessions are read one project at a time, a few of each: the one in front and the latest others. The sessions of the
/// rest of the projects that the window lists are looked for among the newest of every folder (`read_goto_sessions`).
const SESSION_PROJECTS: usize = 8;
/// How many sessions of a project are read, and how many are kept of all (a typed search lists no more than `fuzzy::NARROWED_MOST` rows).
const SESSIONS_EACH: usize = 12;
const SESSIONS_ALL: usize = 200;
/// How many tabs are remembered as visited.
const VISITED: usize = 64;
/// How many Threads that were opened from a message may be waiting to begin at once.
const WAITING_HITS: usize = 8;

/// A session of an agent, and the folder of the project it is in (what the project is called is told where the row is made, `session_entries_of`: the person may have named it since the sessions were read).
pub(super) struct Heard {
    pub(super) past: sessions::Past,
    pub(super) root: PathBuf,
}

/// A search result is valid only for the Room revision that was searched.
pub(super) struct RoomTurn {
    pub(super) id: crate::assistant_rooms::record::RoomId,
    pub(super) project: crate::assistants::id::ProjectId,
    pub(super) revision: u64,
    pub(super) turn: String,
    pub(super) entry: usize,
}

/// What the Sessions panel keeps of a session, which the one search says too: the name the person gave it, whether it is put away, and the
/// note they wrote on it (said in its row, and looked through).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Given {
    pub(super) name: Option<String>,
    pub(super) archived: bool,
    pub(super) note: Option<String>,
}

/// What the one search keeps between the times it is opened.
pub(super) struct Goto {
    /// What was picked in it, by `Choice::Key`, the latest first: kept in the layout.
    pub(super) recent: Recent,
    /// The ids of the tabs, the one that was in front last first.
    visited: Vec<u64>,
    /// The sessions of the projects as last read, and when.
    sessions: Option<(Instant, Arc<Vec<Heard>>)>,
    reading_sessions: Option<Task<()>>,
    /// The account in use of each agent as the store said it when the sessions were last read (`sessions_turned`), as `accounts_read` is for the words.
    sessions_accounts: Option<AccountsInUse>,
    /// The files of a project, when this search had to read them itself.
    files: Option<FilesIndex>,
    /// The read that is on its way, and the project it is for: one at a time, and a read of a project that is not asked about any more is let go of.
    reading_files: Option<(PathBuf, Task<()>)>,
    /// The last read of the files of a project that did not come back with a list: what is known of the project is not the list of a project that has no file, and is said so.
    files_failed: Option<files_read::IndexFailure>,
    /// Asks the palette to look again for what was not there yet (the commands of a shell are read on a thread of their own).
    again: Option<Task<()>>,
    /// The words that were said in the Threads, as last read (`session_index`): what the one search finds a message by; when it was
    /// brought up to date; and the read that is going on.
    words: Option<Arc<session_index::Index>>,
    words_at: Option<Instant>,
    reading_words: Option<Task<()>>,
    /// The account in use of each agent as the store of accounts said it when the Threads were last read: what the words that were read are for (`words_came` says when a read that found no files names it).
    /// A switch of account is told to no window, so the store is asked again while the search is open (`account_turned`), and words that were read for the account that was left are not listed.
    accounts_read: Option<AccountsInUse>,
    /// The account in use of each agent when the last read of the Threads came to no files (`words_came`), until the person looks at the search again or another account is in use: no read is begun for those
    /// meanwhile (`wants_a_read`), so that a Cursio that is at the files is not asked again by every look that the window makes by itself, once a second while the account is turned.
    words_failed: Option<AccountsInUse>,
    /// The Threads that were opened from a message that was found, and have not begun yet: what to look for in each, by its pane. A Thread
    /// is told when it begins (`chat_changed`), and the list is kept short, the oldest let go of.
    waiting_hits: Vec<(PaneId, session_index::Words, usize)>,
    /// How the message that such a Thread is to be shown at begins, and which of those that begin so it is (`Index::occurrence`), by its pane: what tells one of a phrase that was said again and again from
    /// the others, where the count of the messages that say the words is not what the Thread has.
    waiting_exact: Vec<(PaneId, u64, usize)>,
    /// Room, turn id and transcript offset for the Room host during a search jump.
    pub(super) room_turn: Option<RoomTurn>,
    /// Where the Threads may be looked through, as the last read of them found it (`Here`), and what the search of the words may look through, made of that and of the marks of the Threads that were put away
    /// (`words_scope`): the second is made again when the first or the marks change.
    here: Option<Arc<Here>>,
    /// How many times `here` was made: what the scope is kept by (an address would be another read's as soon as the first was let go of).
    here_made: u64,
    scope: Option<(u64, u64, Arc<session_index::Scope>)>,
    /// The pane that the Thread of the message that was picked last in the search is in: what Back asks before it brings the search back (`nav_history`).
    pub(super) found_in: Option<PaneId>,
    /// The search that a task is being picked in, for the length of the pick only: the door of the tasks answers after the search is put away, and `open_found_task` takes the page along to keep it for Back (`task_opened`).
    pub(super) task_search: Option<Entity<Palette>>,
    /// The lines of the files that the search listed when one of them was picked, and which of them that was (`text_hits.rs`).
    pub(super) text_hits: Option<super::text_hits::TextHits>,
    /// What was typed in the one search when it was put away last, for the palette that opens with it (`palette_keeps_text`, b3632). Only in the window's memory: nothing of it is written.
    pub(super) typed: String,
    /// The Threads that a link opened at a message of the person, and have not begun yet: the number of the message to show in each, by its pane (`message_waits`).
    waiting_messages: Vec<(PaneId, usize)>,
    /// The Threads that the chip of a quote opened (`open_quote_source`), and have not begun yet: the anchor of the passage to show in each, and the name the quote gave the Thread, by its pane.
    waiting_decisions: Vec<(PaneId, crate::workspace::assistant_proposal::Destination)>,
    waiting_passages: Vec<(PaneId, Box<crate::chat_ui::PassageAnchor>, String)>,
    /// Asks the open search to say how the agents of the tabs stand now, a few times a minute, for as long as it stays open (`keep_standings_fresh`).
    pub(super) standings: Option<Task<()>>,
    /// Asks the open search to look again whether the account in use was turned, once a second, for as long as it stays open (`words_follow_the_account`).
    pub(super) account_watch: Option<Task<()>>,
    /// The pages that the page in front was opened from, the one it came from last: they stand as they were left, with what was typed on each, the row it was on and how far it was
    /// scrolled, and Escape or a Backspace on an empty line brings the last back (`palette_back`). A pick that ends the search, or a click outside it, lets them all go.
    pub(super) pages: Vec<Entity<Palette>>,
    /// What the card that the keys of the Board were on offered, when the search was opened over the Board: the search puts the Board away as it opens, and `Fix CI`, `Merge` and `Bring back` stand for the
    /// buttons of that card for as long as the search is open and for the pick that ends it (`overview/acts_by_name.rs`).
    pub(super) board: Option<super::overview::Doors>,
    /// The one door by which the tasks of assistants are looked through and gone to (`=`): the rights of each task are judged again at every call of it (`task_find`). The window has none of its own yet.
    tasks: Option<Arc<dyn crate::task_find::port::Tasks>>,
}

#[cfg(test)]
impl Goto {
    /// How many tabs the search remembers having been in front, and how many it may remember: the walk of the window's model looks that
    /// the first never passes the second.
    pub(super) fn visited_kept(&self) -> (usize, usize) {
        (self.visited.len(), VISITED)
    }
}

impl Goto {
    pub(super) fn new(saved: &[String]) -> Goto {
        // What was picked lately is kept by a command's title: the commands' titles of today say which a kept one is.
        let titles: Vec<&str> = crate::palette::Command::ALL.iter().map(|command| command.title()).collect();
        Goto {
            recent: Recent::new(saved, &titles),
            visited: Vec::new(),
            sessions: None,
            reading_sessions: None,
            sessions_accounts: None,
            files: None,
            reading_files: None,
            files_failed: None,
            again: None,
            words: None,
            words_at: None,
            reading_words: None,
            accounts_read: None,
            words_failed: None,
            waiting_hits: Vec::new(),
            waiting_exact: Vec::new(),
            room_turn: None,
            here: None,
            here_made: 0,
            scope: None,
            found_in: None,
            task_search: None,
            text_hits: None,
            typed: String::new(),
            waiting_messages: Vec::new(),
            waiting_decisions: Vec::new(),
            waiting_passages: Vec::new(),
            standings: None,
            account_watch: None,
            pages: Vec::new(),
            board: None,
            // A window looks through the tasks of this Mac's assistants (`assistant_find`); a test looks through the stand-in that it puts in the place of the door (`set_test_tasks`).
            #[cfg(not(test))]
            tasks: Some(Arc::new(crate::assistant_find::library::Library::here())),
            #[cfg(test)]
            tasks: None,
        }
    }

    /// A Thread that is about to begin in the pane `pane` is to be shown at the message that says `words` (the `nth` of them).
    fn hit_waits(&mut self, pane: PaneId, words: session_index::Words, nth: usize) {
        self.waiting_exact.retain(|(waiting, ..)| *waiting != pane);
        self.waiting_hits.retain(|(waiting, ..)| *waiting != pane);
        self.waiting_hits.push((pane, words, nth));
        if self.waiting_hits.len() > WAITING_HITS {
            self.waiting_hits.remove(0);
        }
    }

    /// The Thread that is about to begin in `pane` is told how the message to show begins and which of those that begin so it is (`open_found_words`), after `hit_waits`.
    fn hit_exact(&mut self, pane: PaneId, anchor: u64, occurrence: usize) {
        self.waiting_exact.retain(|(waiting, ..)| *waiting != pane);
        self.waiting_exact.push((pane, anchor, occurrence));
        if self.waiting_exact.len() > WAITING_HITS {
            self.waiting_exact.remove(0);
        }
    }

    /// How the message begins that the Thread that began in `pane` is to be shown at, and which of those that begin so it is.
    pub(super) fn take_exact(&mut self, pane: PaneId) -> Option<(u64, usize)> {
        let at = self.waiting_exact.iter().position(|(waiting, ..)| *waiting == pane)?;
        let (_, anchor, occurrence) = self.waiting_exact.remove(at);
        Some((anchor, occurrence))
    }

    /// A Thread that is about to begin in the pane `pane` is to be shown at the person's `number`-th message (from 1), which a link named (`open_thread_link`).
    pub(super) fn message_waits(&mut self, pane: PaneId, number: usize) {
        self.waiting_messages.retain(|(waiting, _)| *waiting != pane);
        self.waiting_messages.push((pane, number));
        if self.waiting_messages.len() > WAITING_HITS {
            self.waiting_messages.remove(0);
        }
    }

    pub(super) fn decision_waits(&mut self, pane: PaneId, target: crate::workspace::assistant_proposal::Destination) {
        self.waiting_decisions.retain(|(waiting, _)| *waiting != pane);
        self.waiting_decisions.push((pane, target));
        if self.waiting_decisions.len() > WAITING_HITS {
            self.waiting_decisions.remove(0);
        }
    }

    pub(super) fn take_decision(&mut self, pane: PaneId) -> Option<crate::workspace::assistant_proposal::Destination> {
        let at = self.waiting_decisions.iter().position(|(waiting, _)| *waiting == pane)?;
        Some(self.waiting_decisions.remove(at).1)
    }

    /// A Thread that is about to begin in the pane `pane` is to be shown at the passage that a quote named (`open_quote_source`).
    pub(super) fn passage_waits(&mut self, pane: PaneId, anchor: Box<crate::chat_ui::PassageAnchor>, name: String) {
        self.waiting_passages.retain(|(waiting, ..)| *waiting != pane);
        self.waiting_passages.push((pane, anchor, name));
        if self.waiting_passages.len() > WAITING_HITS {
            self.waiting_passages.remove(0);
        }
    }

    /// Which passage the Thread that began in `pane` is to be shown at, when a quote opened it at one.
    pub(super) fn take_passage(&mut self, pane: PaneId) -> Option<(Box<crate::chat_ui::PassageAnchor>, String)> {
        let at = self.waiting_passages.iter().position(|(waiting, ..)| *waiting == pane)?;
        let (_, anchor, name) = self.waiting_passages.remove(at);
        Some((anchor, name))
    }

    /// Which message the Thread that began in `pane` is to be shown at, when a link opened it at one.
    pub(super) fn take_message(&mut self, pane: PaneId) -> Option<usize> {
        let at = self.waiting_messages.iter().position(|(waiting, _)| *waiting == pane)?;
        Some(self.waiting_messages.remove(at).1)
    }

    /// What the Thread that began in `pane` is to be shown at, when it was opened from a message that was found.
    pub(super) fn take_hit(&mut self, pane: PaneId) -> Option<(session_index::Words, usize)> {
        let at = self.waiting_hits.iter().position(|(waiting, ..)| *waiting == pane)?;
        let (_, words, nth) = self.waiting_hits.remove(at);
        Some((words, nth))
    }

    /// What a read of the Threads found out about where they are (`Here`): the scope of the search is made again from it.
    fn set_here(&mut self, here: Here) {
        self.here = Some(Arc::new(here));
        self.here_made += 1;
    }

    /// The index of the words of the Threads is looked at again the next time the search opens (the size that it may take was changed).
    pub(super) fn words_stale(&mut self) {
        self.words_at = None;
    }

    /// Whether the account in use was turned since the Threads were last read, as the store says it now: the words and the scope that the last read left are then the account of before's. False
    /// until a read has come, and where the store is not asked (a test that named none).
    pub(super) fn account_turned(&self) -> bool {
        self.accounts_read.as_ref().is_some_and(|read| *read != accounts_in_use())
    }

    /// `account_turned` for the sessions: the account in use moved since they were last read, so what was read lists the Threads of the account that was left.
    pub(super) fn sessions_turned(&self) -> bool {
        self.sessions_accounts.as_ref().is_some_and(|read| *read != accounts_in_use())
    }

    /// What was read of the sessions is let go of: none of it is offered, and the next look reads them again whatever its age.
    pub(super) fn forget_sessions(&mut self) {
        self.sessions = None;
        self.sessions_accounts = None;
    }

    /// Whether what the window holds of the words of the Threads is old enough to be read again (`WORDS_FRESH`), or was never read, or was let go of by a switch of account.
    fn words_are_stale(&self) -> bool {
        self.words_at.is_none_or(|at| at.elapsed() >= WORDS_FRESH)
    }

    /// Whether the Threads are to be read now: none is being read, what is held is not fresh or was let go of, and the last read did not come to no files with the accounts that are in use now.
    fn wants_a_read(&self) -> bool {
        self.reading_words.is_none() && self.words_are_stale() && self.words_failed.as_ref().is_none_or(|failed| *failed != accounts_in_use())
    }

    /// The person looks at the search again, opened or brought in front: a read that came to no files is no reason any more not to read the Threads (`wants_a_read`).
    pub(super) fn looks_again(&mut self) {
        self.words_failed = None;
    }

    /// A read of the Threads is over. `outcome` is what it found: how the index came out and where the Threads lie (`Here`), and None where the folders of the agents could not be asked; `in_use` is the
    /// account of each agent as the store said it when the read began, and `known` what the last run saved, which is held while nothing else is. A read that came to no files, because another Cursio was at
    /// them (`Refreshed::Busy`) or the folders could not be asked, is no look at the Threads and no empty answer: its time is not remembered (what is held stays as old as it was), and the Threads are read
    /// again when the person looks at the search again or turns to another account, and not by a look that the window makes by itself, which would ask the other Cursio over and over. Where the Threads lie
    /// is known to such a read as it is to the others, but the words that are held stay for the account that they were read for: it says where they lie only where nothing was read yet (what the last run
    /// saved is then looked through for the account in use alone, and a switch of account is seen) or for that same account, and never turns the words of the account that was left into the account in use's.
    /// Whether the search is to be made again now: it is where what it looks through changed.
    fn words_came(&mut self, in_use: AccountsInUse, outcome: Option<(session_index::Refreshed, Here)>, known: Option<Arc<session_index::Index>>) -> bool {
        use session_index::Refreshed;
        let Some((refreshed, here)) = outcome else {
            if self.words.is_none() {
                self.words = known;
            }
            self.words_failed = Some(in_use);
            return false;
        };
        let looked = !matches!(refreshed, Refreshed::Busy);
        let binds = looked || self.accounts_read.as_ref().is_none_or(|read| *read == in_use);
        if looked {
            self.words_at = Some(Instant::now());
            self.words_failed = None;
        } else {
            self.words_failed = Some(in_use.clone());
        }
        if binds {
            self.accounts_read = Some(in_use);
            self.set_here(here);
        }
        match refreshed {
            // What the new index replaces is handed to the thread that frees it (`session_index::let_go`), and not freed by the window: the one that was held here is the one that the read compared with (`known`), and whichever of the two lets go last frees it.
            Refreshed::New(index) => {
                session_index::let_go([self.words.replace(index), known]);
            }
            _ if self.words.is_none() => self.words = known,
            _ => {}
        }
        binds
    }

    /// The search of the words of the Threads is off (or Cursio was told to forget them): what was read is let go of, and the index that is
    /// kept on the disk is taken away, so that no word of any Thread stays there. The next time it is turned on it is built again.
    pub(super) fn forget_words(&mut self) {
        self.words = None;
        self.words_at = None;
        self.accounts_read = None;
        self.words_failed = None;
        session_index::forget(&session_index::path());
    }

    /// The sessions that the search lists, as if they had just been read.
    #[cfg(test)]
    pub(super) fn set_test_heard(&mut self, heard: Vec<Heard>) {
        self.sessions = Some((Instant::now(), Arc::new(heard)));
    }

    /// The index of the words that the search looks through, as if it had just been read.
    #[cfg(test)]
    pub(super) fn set_test_words(&mut self, index: Arc<session_index::Index>) {
        self.words = Some(index);
        self.words_at = Some(Instant::now());
    }

    /// The door that the tasks of assistants are looked through by, as if the window had been given it.
    #[cfg(test)]
    pub(super) fn set_test_tasks(&mut self, door: Option<Arc<dyn crate::task_find::port::Tasks>>) {
        self.tasks = door;
    }

    /// A tab is in front now.
    pub(super) fn visit(&mut self, tab: u64) {
        if self.visited.first() == Some(&tab) {
            return;
        }
        self.visited.retain(|id| *id != tab);
        self.visited.insert(0, tab);
        self.visited.truncate(VISITED);
    }

    /// How long ago, by the tabs that were in front since, a tab was: none was never.
    fn visit_rank(&self, tab: u64) -> usize {
        self.visited.iter().position(|id| *id == tab).unwrap_or(usize::MAX)
    }

    /// The tabs that were in front, the one in front last first, at most `VISITED` of them: closing the tab in front reads it for the tab
    /// the person came from (`tab_history`).
    pub(super) fn visited(&self) -> &[u64] {
        &self.visited
    }

    /// A tab is closed: it is no place to return to.
    pub(super) fn forget_tab(&mut self, tab: u64) {
        self.visited.retain(|id| *id != tab);
    }
}

impl Workspace {
    /// `Go to recent tab`: the tab that was in front before this one comes to the front. It is in front now, so the next press finds this one as the tab that
    /// was before it: two presses toggle between the last two tabs. With no other tab to go to nothing happens.
    pub(super) fn go_to_recent_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let before = self.tab_to_return_to(self.active);
        if let Some(at) = before.and_then(|id| self.tabs.iter().position(|tab| tab.id == id)) {
            self.select_tab_at(at, window, cx);
        }
    }

    // ---- what is looked through ------------------------------------------------

    /// The files and the commands the search looks through, as they are now; what is not read yet is being read, and the palette
    /// is told when it has come.
    pub(super) fn goto_sources(&mut self, cx: &mut Context<Self>) -> Sources {
        self.goto_sessions(cx);
        let (root, files, files_read, no_files) = self.goto_files(cx);
        let (history, no_history) = self.goto_history(cx);
        let (words, no_words) = self.goto_words(cx);
        // The text of the files (`%`) is looked through where the project is: here, or on the Computer, as the Files tree asks it for the names.
        let text_in = root.clone().map(|root| crate::palette::TextIn { root, far: self.far.clone() });
        // What the projects that were given a name or a logo are called, for the rows that name the project of a Thread (`Sources::project_name`).
        let labels = Arc::new(
            self.config
                .projects_given_words()
                .into_iter()
                .map(|folder| {
                    let label = self.config.project_label(&folder);
                    (folder, label)
                })
                .collect(),
        );
        // The sessions whose whole talk a tab of this window has are not found again by what was said in them (`Sources::carried`).
        let carried = Arc::new(self.sessions_carried(cx).into_iter().map(str::to_string).collect());
        // What is not all there yet, for the line that stands where nothing typed was found: the files first (a list that is not whole says nothing about a word that is not in it, and the list that did not come says why),
        // then the Threads.
        let reading = if root.is_some() && !files_read.is_whole() && !no_files.is_empty() {
            no_files.clone()
        } else if words.is_none() && self.goto.reading_words.is_some() {
            no_words.clone()
        } else {
            String::new()
        };
        Sources {
            files,
            root,
            files_read,
            no_files,
            history,
            no_history,
            words,
            no_words,
            text_in,
            labels,
            // What the assistants are called now, so that a Thread found in the folder of one of them says its name and not the leaf that the folder was made with (`Sources::project_name`).
            homes: self.home_names(),
            carried,
            reading,
            scope: self.words_scope(),
            // The assistants and their tasks are this Mac's: a window that shows another Computer looks through none.
            tasks: if self.machine.is_some() { None } else { self.goto.tasks.clone() },
            ..Sources::default()
        }
    }

    /// The lens reuses an existing task index only on its original account.
    /// Opening it must not start a scan of unrelated sessions.
    pub(super) fn bot_task_index(&self) -> Option<Arc<session_index::Index>> {
        if self.goto.account_turned() { return None }
        self.goto.words.clone()
    }

    /// The index of the words said in the Threads, as it is now, and why there is none when there is none. When it was never read or is old,
    /// the sessions of every folder are looked at out of the way of the window (what the last run saved is asked at once, while the files
    /// that changed are read), and the palette is told when it has come.
    fn goto_words(&mut self, cx: &mut Context<Self>) -> (Option<Arc<session_index::Index>>, String) {
        if self.machine.is_some() {
            return (None, tr!("The words of the Threads of another computer are not looked through from here.").to_string());
        }
        let Some(limit) = session_index::limit_of(self.config.search_threads_mb()) else {
            // No word of a Thread stays on the disk while this is off, whatever left it there (a file that an older run wrote, or a read that was
            // under way when the switch was pressed).
            self.forget_thread_words();
            return (None, tr!("Searching the words of Threads is off. Settings, Agents turns it on.").to_string());
        };
        // The person may have turned to another account since the Threads were read, and no window is told: what was read is the other account's, so none of it is listed until the Threads are read again.
        let turned = self.goto.account_turned();
        if turned {
            self.goto.words_stale();
        }
        // The tests of the window never read the sessions of the computer they run on (they are given an index: `set_test_words`).
        if self.goto.wants_a_read() && !cfg!(test) {
            let before = self.goto.words.clone();
            let projects = self.scope_projects(cx);
            // Asked before the read begins: a switch while it goes on is then seen by the next look, which reads again.
            let in_use = accounts_in_use();
            self.goto.reading_words = Some(cx.spawn(async move |this, cx| {
                let path = session_index::path();
                let known = match before {
                    Some(index) => Some(index),
                    None => {
                        let at = path.clone();
                        let saved = cx.background_executor().spawn(async move { session_index::Index::load(&at, limit).map(Arc::new) }).await;
                        if saved.is_some() {
                            let _ = this.update(cx, |this, cx| {
                                if this.goto.words.is_none() {
                                    this.goto.words = saved.clone();
                                    this.refresh_palette(cx);
                                }
                            });
                        }
                        saved
                    }
                };
                let earlier = known.clone();
                let outcome = cx
                    .background_executor()
                    .spawn(async move {
                        // The thread that frees the index that this read replaces is made here, and not by the window when the read comes back (`session_index::let_go`).
                        session_index::let_go_ready();
                        let homes = sessions::Homes::here()?;
                        let sources = word_sources(&homes, &projects, sessions::wall_now());
                        let here = Here::of(&homes, &projects);
                        // The index is back the moment it is built, and its file is put after by a thread of its own: a disk that is slow to take it, or a program that holds the saved one, holds up nothing that the window finds.
                        Some((session_index::refresh_for_window(&path, &sources, limit, earlier.as_deref()), here))
                    })
                    .await;
                let _ = this.update(cx, |this, cx| {
                    this.goto.reading_words = None;
                    // Turned off while the files were read: what that read saved is not kept.
                    if session_index::limit_of(this.config.search_threads_mb()).is_none() {
                        this.forget_thread_words();
                        return;
                    }
                    if this.goto.words_came(in_use, outcome, known) {
                        this.refresh_palette(cx);
                    }
                });
            }));
        }
        let why = if self.goto.words.is_none() || turned { tr!("Reading the Threads\u{2026}").to_string() } else { String::new() };
        (if turned { None } else { self.goto.words.clone() }, why)
    }

    /// While the search stays open the account in use may be turned (a command, the Settings of another window): the store is asked, and when it says that the account moved since the Threads were read, the
    /// rows of the words that were read for the account that was left go at once and the Threads are read again (`goto_words`), as they are when the search is opened or Back brings it in front.
    pub(super) fn words_follow_the_account(&mut self, cx: &mut Context<Self>) {
        if self.goto.account_turned() || self.goto.sessions_turned() {
            self.refresh_palette(cx);
        }
    }

    /// The words of the Threads are let go of (`Goto::forget_words`), and so is the search that Back would bring in front again, which holds them in its list.
    pub(super) fn forget_thread_words(&mut self) {
        self.goto.forget_words();
        self.nav.search_return = None;
    }

    /// What the search of the words may look through in this window, made of where the last read of the Threads found them (`Here`) and of which of them the person put away: the accounts in use, the
    /// places of the projects the window lists, and the Threads that Cursio began. Made again only when the read or the marks changed (a palette that is open keeps asking for it). None while no
    /// read has come: what the last run saved is looked through as it stands until then.
    pub(super) fn words_scope(&mut self) -> Option<Arc<session_index::Scope>> {
        let here = self.goto.here.clone()?;
        let key = (self.goto.here_made, self.files.card.marks_version);
        if let Some((read, marks, scope)) = &self.goto.scope
            && (*read, *marks) == key
        {
            return Some(scope.clone());
        }
        let scope = Arc::new(session_index::Scope {
            accounts: here.accounts.clone(),
            projects: here.projects.clone(),
            fenced: true,
            begun: here.begun.clone(),
            archived: Some(self.archived_by_marks()),
            now: 0,
        });
        self.goto.scope = Some((key.0, key.1, scope.clone()));
        Some(scope)
    }

    /// Why a message that was found cannot be gone to, when it cannot: the file of its Thread is not there any more, or the Thread is not in a place that this window looks through now (the project was
    /// taken out of the lists, or the account that is in use changed, since the search listed it). `account_judged`: the account was judged just now, by the door that gave the hit back (`task_opened`),
    /// so only the projects are asked of the scope, which has the accounts as they were when the Threads were last read. Where it was not, the account is asked of the store now as well
    /// (`is_of_another_account`), for the scope is as old as that read and a switch of account is not told to the window.
    fn found_is_gone(&mut self, hit: &session_index::Hit, account_judged: bool) -> Option<String> {
        let out_of_the_scope = self.words_scope().is_some_and(|scope| !(if account_judged { scope.lets_apart_from_the_account(hit) } else { scope.lets(hit) }));
        if out_of_the_scope || (!account_judged && self.is_of_another_account(hit)) {
            return Some(not_looked_through());
        }
        let there = crate::stuck_disk::exists_in("found", &hit.file).unwrap_or(true);
        (!there).then(|| tr!("That Thread is not there any more.").to_string())
    }

    /// Why a session of the one search cannot be gone back to, when it cannot: its file lies with another account than the one that its agent works on now (`is_of_another_account`). The rows of the
    /// sessions are as old as the last look at the store (`words_follow_the_account` asks it once a second), and a press that comes before that look is turned away here, as a press on a message is
    /// (`found_is_gone`): nothing is opened or brought to the front in its place, and the sessions are read again at the next look. A session that has no file to say whose it is (an agent that keeps none)
    /// is not judged, and one that lies with no account is the login's own and is gone back to whichever account is in use.
    pub(super) fn session_is_gone(&mut self, past: &sessions::Past) -> Option<String> {
        let file = past.file.as_deref()?;
        if !crate::assistant_find::access::is_of_another_account(past.product, &past.cwd.to_string_lossy(), file) {
            return None;
        }
        self.goto.forget_sessions();
        Some(not_looked_through())
    }

    /// Whether the Thread of `hit` lies positively with another account than the one that its agent works on now (`assistant_find::access::is_of_another_account`: the store as the window may read it, no
    /// disk waited for). When it does, what the window read of the Threads is older than the account in use, and the next search reads them again at once and not when the read has aged out (`WORDS_FRESH`).
    pub(super) fn is_of_another_account(&mut self, hit: &session_index::Hit) -> bool {
        let another = crate::assistant_find::access::is_of_another_account(hit.product, &hit.cwd, &hit.file);
        if another {
            self.goto.words_stale();
        }
        another
    }

    /// The files of the project of the pane in front, how far their reading has come, and what to say of that in place of a list. Those the Files card read are used when they are of that project,
    /// else those that this search read, else what the card's tree knows so far; and a read begins when none is on its way (`files_read::held` has the rule).
    fn goto_files(&mut self, cx: &mut Context<Self>) -> (Option<PathBuf>, Arc<Vec<String>>, FilesRead, String) {
        let none = Arc::new(Vec::new());
        if self.machine.is_some() && self.far.is_none() {
            return (None, none, FilesRead::Whole, tr!("The files of another computer are looked through from its own tab.").to_string());
        }
        let Some(root) = self.tab_root_at(self.active) else {
            return (None, none, FilesRead::Whole, tr!("This pane is not in a project folder, so there are no files to look through.").to_string());
        };
        let own = self.goto.files.as_ref().filter(|index| index.root == root);
        // A failure of either place stands in the way of the other's list that is not whole: the newest is the one that is told.
        let failed = [self.files.index_failed.as_ref(), self.goto.files_failed.as_ref()].into_iter().flatten().filter(|failed| failed.root == root).max_by_key(|failed| failed.at).cloned();
        let card_here = self.files.tree.as_ref().is_some_and(|tree| tree.root() == root);
        let reading = self.goto.reading_files.as_ref().is_some_and(|(reading, _)| *reading == root) || (card_here && self.files.reading.is_some());
        let held = files_read::held(&files_read::Facts {
            card: self.files.index.as_ref().filter(|index| index.root == root),
            own,
            own_old: own.is_some_and(|index| index.at.elapsed() >= FILES_FRESH),
            failed: failed.as_ref(),
            reading,
        });
        if held.ask {
            // The two places read the files of a project once between them: the Files panel reads them when it is on this project, and this search when it is not.
            if card_here {
                self.read_index(root.clone(), cx);
            } else {
                self.goto_read_files(root.clone(), cx);
            }
        }
        let said = match &held.read {
            FilesRead::Whole => String::new(),
            FilesRead::Reading => tr!("Reading the files of this project\u{2026}").to_string(),
            FilesRead::Failed(_) => match &self.machine {
                Some(machine) => tr_f!("The files on {machine} did not load", machine = machine),
                None => tr!("The files did not load").to_string(),
            },
        };
        (Some(root), held.files, held.read, said)
    }

    /// Reads the files of a project, out of the way of the window: one read at a time, and the one that is on its way for another project is let go of, so that what it finds lands on nothing.
    fn goto_read_files(&mut self, root: PathBuf, cx: &mut Context<Self>) {
        if self.goto.reading_files.as_ref().is_some_and(|(reading, _)| *reading == root) {
            return;
        }
        let far = self.far.clone();
        let asked = root.clone();
        self.goto.reading_files = Some((
            root,
            cx.spawn(async move |this, cx| {
                let listed = files_read::read_files_later(cx.background_executor(), far, asked.clone()).await;
                let _ = this.update(cx, |this, cx| this.goto_files_read(asked, listed, cx));
            }),
        ));
    }

    /// The read of the files that this search asked for came back: a list is kept for the project, and why there is none is told until a list comes or the person asks again.
    fn goto_files_read(&mut self, root: PathBuf, listed: files_read::Listed, cx: &mut Context<Self>) {
        self.goto.reading_files = None;
        match listed {
            Ok(files) => {
                self.forget_files_failure(&root);
                self.goto.files = Some(FilesIndex { root, files: Arc::new(files), at: Instant::now(), partial: false });
            }
            Err(why) => self.goto.files_failed = Some(files_read::IndexFailure::now(root, why)),
        }
        self.refresh_palette(cx);
    }

    /// What this search was told of a read of the files of `root` that failed is let go of.
    pub(super) fn goto_forget_failure(&mut self, root: &Path) {
        if self.goto.files_failed.as_ref().is_some_and(|failed| failed.root == root) {
            self.goto.files_failed = None;
        }
    }

    /// `Try again` under the sentence that says the files did not load: what was told of the failure is forgotten, and the search is made again, which reads them.
    pub(super) fn files_try_again(&mut self, cx: &mut Context<Self>) {
        // A file connection that was given up on, for a login that a person has to see to, is made again by this press, as by the one of the Files panel (`files_again`): the read that follows would be told the same refusal otherwise.
        if let Some(far) = &self.far {
            far.try_again();
        }
        let Some(root) = self.tab_root_at(self.active) else { return };
        self.forget_files_failure(&root);
        self.refresh_palette(cx);
    }

    /// A read of the files that failed is made again when its time is up (`files_read::RETRY_AFTER`), while the search stays open: the search is made again, and its rule begins the read.
    pub(super) fn files_retry_if_due(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.tab_root_at(self.active) else { return };
        let due = [self.files.index_failed.as_ref(), self.goto.files_failed.as_ref()].into_iter().flatten().any(|failed| failed.root == root && failed.is_due());
        if due {
            self.refresh_palette(cx);
        }
    }

    /// The commands of the shell of the pane in front, the latest first, and what to say when there are none. They are read on a
    /// thread of their own the first time, and the palette looks again soon after.
    fn goto_history(&mut self, cx: &mut Context<Self>) -> (Arc<Vec<String>>, String) {
        let none = Arc::new(Vec::new());
        if let Some(name) = &self.machine {
            let listed = match crate::keymap::live::keys_or("command-history", "\u{2318}R") {
                Some(keys) => tr_f!("The commands of {name} are listed with {keys}.", name = name, keys = keys),
                None => tr_f!("The commands of {name} are listed in the command history.", name = name),
            };
            return (none, listed);
        }
        let in_front = self
            .focused_pane()
            .and_then(|pane| pane.terminal.read(cx).process.clone())
            .filter(|process| is_shell(process));
        let name = in_front.unwrap_or_else(crate::pty::shell_name);
        let Some(kind) = history::Kind::of(&name) else {
            return (none, tr_f!("{name} is not read: only zsh, bash, fish and PowerShell are.", name = name));
        };
        let past = self.history.past(kind);
        if !past.commands.is_empty() {
            return (past.commands, String::new());
        }
        if self.goto.again.is_none() {
            self.goto.again = Some(cx.spawn(async move |this, cx| {
                for wait in [250u64, 600, 1200] {
                    cx.background_executor().timer(Duration::from_millis(wait)).await;
                    if this.update(cx, |this, cx| this.refresh_palette(cx)).is_err() {
                        return;
                    }
                }
                let _ = this.update(cx, |this, _| this.goto.again = None);
            }));
        }
        (none, history_nothing_words(kind.name(), past.read))
    }

    /// Begins to read the sessions of the project in front and of the latest others, when they were never read or are old. Those of
    /// another computer are not looked through here: the card lists them.
    fn goto_sessions(&mut self, cx: &mut Context<Self>) {
        if self.machine.is_some() {
            return;
        }
        let stale = self.goto.sessions_turned() || self.goto.sessions.as_ref().is_none_or(|(at, _)| at.elapsed() >= SESSIONS_FRESH);
        if stale && self.goto.reading_sessions.is_none() {
            // Asked before the read begins: a switch while it goes on is then seen by the next look, which reads again.
            let in_use = accounts_in_use();
            let mut roots: Vec<PathBuf> = Vec::new();
            // The projects that were taken out of the list (`removed`, Settings, Projects) have no sessions offered here.
            let recent = self.projects.recents.list().iter().filter(|root| !self.config.project_removed(root)).cloned();
            for root in self.tab_root_at(self.active).into_iter().chain(recent) {
                if !roots.contains(&root) {
                    roots.push(root);
                }
            }
            roots.truncate(SESSION_PROJECTS);
            // Every project that the window lists, the recent ones and the ones found in the folders that hold code, less those taken out of the list: a session of
            // any of them is found, not only the sessions of the recent few.
            let mut listed: Vec<PathBuf> = Vec::new();
            for root in self.projects.recents.list().iter().chain(self.projects.scanned.iter()) {
                if !self.config.project_removed(root) && !listed.contains(root) {
                    listed.push(root.clone());
                }
            }
            self.goto.reading_sessions = Some(cx.spawn(async move |this, cx| {
                let heard = cx
                    .background_executor()
                    .spawn(async move {
                        let Some(homes) = sessions::Homes::here() else {
                            return Vec::new();
                        };
                        let dir = config::data_dir();
                        let now = sessions::wall_now();
                        read_goto_sessions(&roots, &listed, &homes, &dir, SESSIONS_EACH, SESSIONS_ALL, now)
                    })
                    .await;
                let _ = this.update(cx, |this, cx| {
                    this.goto.reading_sessions = None;
                    this.goto.sessions = Some((Instant::now(), Arc::new(heard)));
                    this.goto.sessions_accounts = Some(in_use);
                    this.refresh_palette(cx);
                });
            }));
        }
    }

    /// The rows of the sessions that were read, newest first, called by the name the user gave them when they gave one, and the ones
    /// that were put away after the others, saying so. The window is what asks for them to be read (`goto_sources`); these are what is
    /// there now.
    pub(super) fn session_entries(&self, cx: &gpui_kit::App) -> Vec<Entry> {
        let Some((_, heard)) = &self.goto.sessions else {
            return Vec::new();
        };
        // The account in use was turned since they were read, which no window is told: the Threads of the account that was left are not offered while the sessions are read again (`goto_sessions`).
        if self.goto.sessions_turned() {
            return Vec::new();
        }
        let now = sessions::wall_now();
        // A session whose whole talk a tab of this window has (the Thread was continued there with another agent) is that tab's work, not an earlier one.
        let carried = self.sessions_carried(cx);
        session_entries_without(heard, &carried, |past| self.given_in_the_panel(past), |root| self.folder_label(root), now)
    }

    /// What the Sessions panel keeps of a session that the search lists: the name (the marks first, then the names an older layout
    /// kept) and whether it is in the archive. They are the panel's own readings (`session_given`, `session_archived`), so that the
    /// search and the list never tell two stories of one session.
    fn given_in_the_panel(&self, past: &sessions::Past) -> Given {
        let key = sessions::name_key(past.product, &past.id);
        Given { name: self.session_given(&key), archived: self.session_archived(&key, past.at), note: self.session_note(&key).map(str::to_string) }
    }

    /// The tabs for the one search: those that ask first, then those that were in front lately (the one in front last), so that
    /// of two tabs that match as well, it is the one that was visited last that is the first.
    pub(super) fn tabs_by_visit(&self, mut tabs: Vec<Entry>) -> Vec<Entry> {
        tabs.sort_by_key(|entry| match entry.choice {
            Choice::Tab(index) => {
                let id = self.tabs.get(index).map_or(0, |tab| tab.id);
                (!entry.urgent, index == self.active, self.goto.visit_rank(id))
            }
            _ => (true, false, usize::MAX),
        });
        tabs
    }

    // ---- going to what is found ----------------------------------------------------

    /// Goes back to a session that an agent had, as the card's row of it does: a tab in the folder it was in, which tells the agent
    /// to carry on from it. `as_chat` is the agent's conversation, drawn by Cursio; `beside` is a split of the pane in front. A session that a
    /// pane is in comes to the front and is not opened a second time (two panes in one session make each other wait), unless a split beside
    /// this pane was asked for.
    pub(super) fn resume_found(&mut self, past: &sessions::Past, as_chat: bool, beside: bool, window: &mut Window, cx: &mut Context<Self>) {
        // A step from one pane of this tab to another is no place of the history: Back is told where the person was (`keep_the_way_back`).
        let from = self.tabs.get(self.active).map(|tab| (tab.id, tab.focused));
        if !beside && self.reveal_holder(&past.id, window, cx) {
            self.keep_the_way_back(from);
            return;
        }
        self.resume_found_pane(past, as_chat, beside, window, cx);
        self.keep_the_way_back(from);
    }

    /// `resume_found`, and the pane that it started, when it started one (a folder that is not there any more starts none).
    pub(super) fn resume_found_pane(
        &mut self,
        past: &sessions::Past,
        as_chat: bool,
        beside: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<PaneId> {
        self.resume_found_with(past, None, as_chat, beside, window, cx)
    }

    /// `resume_found_pane` for a session that is gone back to by a line that is given (what the entry of an agent that the person wrote makes of it: `catalogue::Entry::resume_line`),
    /// which is typed as it is. Where none is given the way is the agent's own (`Product::resume_pane`).
    pub(super) fn resume_found_with(
        &mut self,
        past: &sessions::Past,
        line: Option<String>,
        as_chat: bool,
        beside: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<PaneId> {
        let local = self.machine.is_none();
        let (command, session) = match line {
            Some(line) => (line, past.id.clone()),
            None => past.product.resume_pane(&past.id, as_chat, local)?,
        };
        // Whether a folder over there is there is for its shell to say, in the tab that goes to it.
        if self.machine.is_some() && self.far.is_none() {
            return None;
        }
        if self.machine.is_none()
            && let Some(words) = super::project_follow::folder_cannot_be_gone_to(&past.cwd)
        {
            cx.emit(WorkspaceEvent::Tell(words));
            return None;
        }
        if beside && !self.tabs.is_empty() {
            // The new shell begins where this pane is: it is told to go to the folder of the session first, unless it is there.
            let input = if self.current_directory(cx).as_deref() == Some(past.cwd.as_path()) {
                Some(format!("{command}\r"))
            } else {
                cd_then(&past.cwd, &command)
            };
            let Some(input) = input else {
                self.say_here(tr!(crate::view::NOT_TYPED).to_string(), true, cx);
                return None;
            };
            // A pane that has no room for two is not split and says so (`split_into_program`): the one that has the keyboard is the pane that was there, and it is not told to resume anything.
            self.split_with(Axis::Columns, Some(input), window, cx)?;
        } else {
            self.open_tab(Some(past.cwd.clone()), Some(format!("{command}\r")), window, cx);
        }
        let pane = self.tabs.get(self.active).map(|tab| tab.focused);
        if let Some(pane) = pane {
            self.pane_resumes(pane, &session, cx);
        }
        self.found_is_open(past, beside, cx);
        pane
    }

    /// Goes to the Thread that a message of the words that were looked for is in, as a row of the sessions does (`resume_found`): a tab in
    /// the folder it was in, with the agent going back to its session. The message is what a person looks for, and it can be shown only
    /// in the Thread, the conversation that Cursio draws: so where the agent has one that is what opens, and the agent's own screen is
    /// what `own_screen` (⌥↵) asks for (as the sessions of the panel and of the one search, which open the Thread first and the agent's
    /// own screen by the other key). `beside` is a split of the pane in front.
    pub(super) fn open_found_words(
        &mut self,
        hit: &session_index::Hit,
        own_screen: bool,
        beside: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_found_message(hit, false, None, None, own_screen, beside, window, cx);
    }

    /// `open_found_words`, where `account_judged` says that the door of a task has judged the account of the hit just now (`found_is_gone`).
    pub(super) fn open_found_message(
        &mut self,
        hit: &session_index::Hit,
        account_judged: bool,
        resume_line: Option<String>,
        verified: Option<(u64, usize)>,
        own_screen: bool,
        beside: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.goto.found_in = None;
        if let Some(gone) = self.found_is_gone(hit, account_judged) {
            cx.emit(WorkspaceEvent::Tell(gone));
            return;
        }
        // Where the person is as the message is gone to: a step from one pane of this tab to another is no place of the history, so Back is told where they were (`keep_the_way_back`).
        let from = self.tabs.get(self.active).map(|tab| (tab.id, tab.focused));
        let past = sessions::Past {
            product: hit.product,
            id: hit.id.clone(),
            title: hit.title.clone(),
            cwd: PathBuf::from(&hit.cwd),
            at: crate::asked::time_of_secs(hit.at).unwrap_or(UNIX_EPOCH),
            file: Some(hit.file.clone()),
            archived: false,
            named: false,
        };
        // The message is told apart from the others that say the same words by how it begins and by which of those that begin so it is, where the index still holds the Thread as the search saw it.
        // The assistant worker has already verified the occurrence on disk.
        // Its Thread need not be in the global index after restore.
        let exact = verified.or_else(|| self.goto.words.as_ref()?.occurrence(hit).map(|occurrence| (hit.anchor, occurrence)));
        // The Thread is open in a pane of this window already: that pane comes to the front, and shows the message if it shows a Thread (it is
        // not opened a second time: two panes in one session make each other wait).
        if !beside
            && let Some(holder) = self.holder_of_session(PaneId::MAX, &hit.id, cx)
        {
            self.reveal(holder.pane, window, cx);
            let chat = self.panes.get(&holder.pane).filter(|pane| pane.shows_chat()).and_then(|pane| pane.chat.clone());
            // The Thread that the person was reading is the one that the message is in: its list is taken from where it stood, and Back puts it there again, once (`remember_place`).
            let reading_it = from.is_some_and(|(_, pane)| pane == holder.pane);
            if let Some(chat) = chat {
                chat.update(cx, |chat, cx| {
                    if reading_it {
                        chat.remember_place(None, cx);
                    }
                    match exact {
                        Some((anchor, occurrence)) => chat.show_exact_hit(hit.words.clone(), hit.nth, anchor, occurrence, cx),
                        None => chat.show_hit(hit.words.clone(), hit.nth, cx),
                    }
                });
            }
            self.goto.found_in = Some(holder.pane);
            self.keep_the_way_back(from);
            return;
        }
        let as_chat = !own_screen && hit.product.resume_as_chat(&hit.id).is_some();
        if let Some(pane) = self.resume_found_with(&past, resume_line, as_chat, beside, window, cx) {
            self.goto.found_in = Some(pane);
            if as_chat {
                self.goto.hit_waits(pane, hit.words.clone(), hit.nth);
                if let Some((anchor, occurrence)) = exact {
                    self.goto.hit_exact(pane, anchor, occurrence);
                }
            }
            self.keep_the_way_back(from);
        }
    }

    /// Goes to what a task of an assistant points to, that the one search found (`=`): the Thread that did the task, at the message that said the words where the index of the words knows which it is.
    /// The door that found the task judges it again first (`Tasks::open`): a task that may not be looked at now is said so in a line, and no other Thread is opened in its place. The Thread is then
    /// opened as a found message is (`open_found_words`), but its account is not asked again of the scope of the search, which has it as of the last read of the Threads: a pane that has it comes to
    /// the front as it is, and what stands in the field of any pane is left alone. The door answers after a while, so the account that the Thread works on is noted as the row is pressed and asked again
    /// when the answer comes (`task_opened`), and so is the search that the row was picked in (`Goto::task_search`), for Back to bring in front again once the Thread is open.
    pub(super) fn open_found_task(&mut self, hit: &crate::task_find::hit::Hit, own_screen: bool, beside: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(door) = self.goto.tasks.clone() else {
            cx.emit(WorkspaceEvent::Tell(crate::task_find::words::no_door().to_string()));
            return;
        };
        // Where the person is as the row is pressed, the account of its Thread and the search it was picked in: the door answers after a while, and the answer takes them nowhere if they have gone on or the account was turned (`task_opened`).
        let pressed = Pressed {
            at: self.tabs.get(self.active).map(|tab| (tab.id, tab.focused)),
            on: crate::assistant_find::access::AccountAtPress::of(hit),
            search: self.goto.task_search.take(),
        };
        let hit = hit.clone();
        cx.spawn_in(window, async move |this, cx| {
            let opened = cx.background_executor().spawn(async move { door.open(&hit) }).await;
            let _ = this.update_in(cx, |this, window, cx| this.task_opened(opened, pressed, own_screen, beside, window, cx));
        })
        .detach();
    }

    /// The door has judged the task again: the Thread opens where it says, or a line says why not. A person who has gone on since the row was pressed (to another tab or pane) is not taken from it by a
    /// late answer, which would take the keyboard into another Thread with their words still to be typed: a line says that nothing was opened. Nor is a Thread opened when the account that its agent works
    /// on was turned since the row was pressed (`AccountAtPress`), for the door judged the task before that and what it answers is a Thread of the account that was left: the line is the one for a Thread that
    /// this window does not look through, and the Threads and their words are read again at the next look, which finds the tasks of the account now in use. An account that was turned and turned back is the one
    /// that the row was pressed on, and the Thread is opened. Nor is it opened when the folder of the Thread is no place of a project that this window lists any more, though it was when the Threads were last read
    /// (`lists_the_place_of`): the same line, and the same reading again. The way back is kept by what opens the Thread (`open_found_message`, `resume_found`), as it is for any result of the search, and the search
    /// that the row was picked in is kept with it, as it is for a message (`keep_the_search`); a task that was refused moved nobody, so it keeps nothing.
    fn task_opened(
        &mut self,
        opened: Result<crate::task_find::hit::Source, crate::task_find::hit::Gone>,
        pressed: Pressed,
        own_screen: bool,
        beside: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::task_find::hit::{Gone, Source};
        let Pressed { at, on, search } = pressed;
        let now = self.tabs.get(self.active).map(|tab| (tab.id, tab.focused));
        if now != at {
            cx.emit(WorkspaceEvent::Tell(crate::task_find::words::moved_on().to_string()));
            return;
        }
        // Where the Thread of the answer lies, for the two questions that the wait may have changed the answer to: its account, and its project.
        let place = match &opened {
            Ok(Source::Message(found)) => Some((found.product, found.id.as_str(), found.cwd.as_str())),
            Ok(Source::Thread { product, id, cwd, .. }) => Some((*product, id.as_str(), cwd.as_str())),
            Ok(Source::Nowhere) | Err(_) => None,
        };
        if let Some((product, id, folder)) = place
            && (on.as_ref().is_some_and(|on| on.turned()) || !self.lists_the_place_of(product, id, folder, cx))
        {
            self.goto.words_stale();
            self.goto.forget_sessions();
            cx.emit(WorkspaceEvent::Tell(not_looked_through()));
            return;
        }
        let gone = match opened {
            // The door judged the account of the task a moment ago, against the account in use now (`Tasks::open`).
            Ok(Source::Message(found)) => {
                self.open_found_message(&found, true, None, None, own_screen, beside, window, cx);
                let pane = self.goto.found_in.take();
                self.keep_the_search(search, pane, on);
                return;
            }
            Ok(Source::Thread { product, id, cwd, title }) => {
                let past = sessions::Past { product, id, title, cwd: PathBuf::from(cwd), at: UNIX_EPOCH, file: None, archived: false, named: false };
                let as_chat = !own_screen && product.resume_as_chat(&past.id).is_some();
                self.resume_found(&past, as_chat, beside, window, cx);
                // The Thread is in the pane that holds it now: the one that was started, or the one that held it and came to the front.
                let pane = self.holder_of_session(PaneId::MAX, &past.id, cx).map(|holder| holder.pane);
                self.keep_the_search(search, pane, on);
                return;
            }
            Ok(Source::Nowhere) => Gone::NoThread,
            Err(gone) => gone,
        };
        cx.emit(WorkspaceEvent::Tell(crate::task_find::words::gone(&gone)));
    }

    /// The search that a task was picked in is kept for Back, as the one that a message was picked in is (`PaletteEvent::Run`): `pane` is the pane that the Thread of the task came to, none where nothing was
    /// opened, and `on` the account that the row was pressed on, which Back asks again before it brings the search in front (`nav_go`). The person may have opened a search of their own, or gone to another place with
    /// a pick of it, while the door answered: what they have in front or were given since is theirs, and nothing is put in its place.
    fn keep_the_search(&mut self, search: Option<Entity<Palette>>, pane: Option<PaneId>, on: Option<crate::assistant_find::access::AccountAtPress>) {
        if self.palette.is_some() || self.nav.search_return.is_some() {
            return;
        }
        self.nav.search_return = search.zip(pane).map(|(page, pane)| (page, pane, nav_history::Picked::Task(on)));
    }

    /// Whether the folder of a Thread is a place of a project that this window lists now, or the Thread is one that Cursio began. The scope of the search (`words_scope`) is as old as the last read of the Threads,
    /// and a project may have been taken out of the lists, or the tab and the pane that stood for it closed, since: a pick that waited for the door is held to the projects as they are when it is carried out
    /// (`task_opened`). The places of a project are those that the last read found for it (its folder and its Worktrees), and a project that is listed now and was not then has its folder alone, for nothing is read
    /// from the disk here. Where no read has come, nothing is known of where the Threads lie and the Thread is gone to as it stands (`words_scope`).
    fn lists_the_place_of(&mut self, product: sessions::Product, id: &str, folder: &str, cx: &gpui_kit::App) -> bool {
        let Some(scope) = self.words_scope() else { return true };
        if !scope.fenced || scope.begun.contains(&(product.key().to_string(), id.to_string())) {
            return true;
        }
        let folder = Path::new(folder);
        self.scope_projects(cx).iter().any(|root| {
            let read = scope.projects.iter().find(|(known, _)| known == root);
            let places = read.map_or(std::slice::from_ref(root), |(_, places)| places.as_slice());
            places.iter().any(|place| crate::os_fs::is_within(folder, place))
        })
    }

    /// What follows a session that was opened from the one search, as it follows one that was opened from the panel: a session that has a
    /// name goes back to its tab with it, and one that was put away is taken out of the archive (`session_taken_up`).
    pub(super) fn found_is_open(&mut self, past: &sessions::Past, beside: bool, cx: &mut Context<Self>) {
        let key = sessions::name_key(past.product, &past.id);
        if let Some(name) = self.session_given(&key)
            && !beside
            && let Some(tab) = self.tabs.get_mut(self.active)
        {
            tab.name = Some(name);
        }
        self.session_taken_up(&key, cx);
    }
}

/// What a press on the row of a task keeps until the door of the tasks has answered (`Workspace::open_found_task`): where the person was, as the tab and the pane that had the keyboard, the account that the
/// Thread of the row works on (none where it cannot be asked of the row: the agent has no Threads that Cursio knows), and the search that the row was picked in, where it was picked in one.
struct Pressed {
    at: Option<(u64, PaneId)>,
    on: Option<crate::assistant_find::access::AccountAtPress>,
    search: Option<Entity<Palette>>,
}

/// What a line says of a Thread that the search listed and that this window does not look through now: the project was taken out of the lists, or the account that is in use is another's.
fn not_looked_through() -> String {
    tr!("That Thread is not in a place that this window looks through any more.").to_string()
}

/// What the store of accounts says is in use, for each agent that has accounts: the folder of that account, None where the agent is on its own login.
type AccountsInUse = Vec<(sessions::Product, Option<PathBuf>)>;

/// The account in use of each agent, as the store of accounts says it now and as a read of the Threads is told by it: asked while the search is open, since a switch of account is told to no window.
fn accounts_in_use() -> AccountsInUse {
    crate::assistant_find::access::accounts_in_use()
}

/// Where the Threads may be looked through, as a read of them found it (`goto_words`): the folder that each agent keeps its Threads in for the account in use, the places of each project that the window lists
/// (the folder and its Worktrees), and the Threads that Cursio began. Made out of the way of the window, with the files that the index was made of.
struct Here {
    accounts: Vec<(sessions::Product, PathBuf)>,
    projects: Vec<(PathBuf, Vec<PathBuf>)>,
    begun: std::collections::HashSet<(String, String)>,
}

impl Here {
    fn of(homes: &sessions::Homes, projects: &[PathBuf]) -> Here {
        use sessions::Product;
        Here {
            accounts: vec![
                (Product::Claude, homes.claude.clone()),
                (Product::Codex, homes.codex.clone()),
                (Product::Omp, homes.omp.clone()),
                (Product::Pi, homes.pi.clone()),
            ],
            projects: projects.iter().map(|root| (root.clone(), sessions::project_roots(root))).collect(),
            begun: sessions::begun::all().into_iter().map(|kept| (kept.agent, kept.id)).collect(),
        }
    }
}

/// The sessions that the index of the words is made of: those that are over, in the folders of the Projects and the ones that Cursio began (the list that the Sessions panel calls All
/// folders, before the rest of an agent is asked for: `sessions::scope`), of the agents that keep a file of their own. A session that is going on is not in it until it is over. What the
/// index had of the others stays in it (`session_index::refresh_for_window`).
fn word_sources(homes: &sessions::Homes, projects: &[PathBuf], now: SystemTime) -> Vec<session_index::Source> {
    let wanted = sessions::scope::Wanted::for_projects(projects, &sessions::begun::all());
    sessions::scope::earlier_wanted_counted(&wanted, homes, session_index::MOST_THREADS, now).0.iter().filter_map(session_index::Source::of).collect()
}

/// Reads the sessions of `roots` (the project in front and the recent ones), up to `each` per project, and then those of the other projects that the
/// window lists (`listed`): the newest sessions of every folder, each given to the project that holds its folder, so that its row says which project it
/// is of. A session in a folder that no listed project holds is left out, and so is every session of a project that was taken out of the list (it is
/// not in `listed`). In all, the newest `all` of them.
fn read_goto_sessions(
    roots: &[PathBuf],
    listed: &[PathBuf],
    homes: &sessions::Homes,
    dir: &Path,
    each: usize,
    all: usize,
    now: SystemTime,
) -> Vec<Heard> {
    let mut heard: Vec<Heard> = Vec::new();
    for root in roots {
        // The Threads of a project are listed by ONE function, the one that the `@` list and the tool that reads a Thread use (f7 of `fix110`): this
        // search had a combiner of its own, which listed a dsh session twice (once as its log, once as what dsh says it has).
        for past in crate::project::threads::listed(root, homes, dir, each, now) {
            if !heard.iter().any(|known| known.past.product == past.product && known.past.id == past.id) {
                heard.push(Heard { past, root: root.clone() });
            }
        }
    }
    heard.extend(elsewhere(&heard, listed, homes, all, now));
    heard.sort_by_key(|found| std::cmp::Reverse(found.past.at));
    heard.truncate(all);
    heard
}

/// The newest sessions of every folder that `known` does not have yet, each given to the project of `listed` that holds its folder (the deepest of them, where a
/// project is kept inside another): what a project that is not among the recent few has is found too, and its row can say whose it is.
fn elsewhere(known: &[Heard], listed: &[PathBuf], homes: &sessions::Homes, most: usize, now: SystemTime) -> Vec<Heard> {
    let real = |path: &Path| crate::os_fs::canonical(path).unwrap_or_else(|_| path.to_path_buf());
    // A project whose folder is gone is not listed (`projects::listed`), and none of its sessions is found here.
    let held: Vec<(&PathBuf, PathBuf)> = listed.iter().filter(|root| root.is_dir()).map(|root| (root, real(root))).collect();
    if held.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<Heard> = Vec::new();
    // Only the folders of the listed projects are read (`sessions::scope`): the sessions of every other folder were read to be left out.
    let wanted = sessions::scope::Wanted::for_projects(listed, &[]);
    for past in sessions::scope::earlier_wanted_counted(&wanted, homes, most, now).0 {
        if past.id.is_empty() || known.iter().any(|one| one.past.product == past.product && one.past.id == past.id) {
            continue;
        }
        let folder = real(&past.cwd);
        let holder = held.iter().filter(|(_, root)| crate::os_fs::is_within(&folder, root)).max_by_key(|(_, root)| root.components().count());
        if let Some((root, _)) = holder {
            found.push(Heard { past, root: (*root).clone() });
        }
    }
    found
}

/// Builds the palette session entries from `heard`: each is called by the name the person gave it (`given`), and says how long ago it
/// was, or, for a session that was put away, `Archived` in that place. The sessions that were put away come after the others, so that of
/// two that match as well it is the one in the list that is first (the ranking keeps the order of those that tie).
///
/// `label` says what the project of a session is called where it is drawn (`Workspace::folder_label`: `Config::project_label`, and for the folder of one assistant's own what the assistant is called now).
///
/// The window asks `session_entries_without`, which also leaves out the sessions that a tab carries; the tests that have no tab ask this one.
#[cfg(test)]
pub(super) fn session_entries_of(heard: &[Heard], given: impl Fn(&sessions::Past) -> Given, label: impl Fn(&Path) -> String, now: SystemTime) -> Vec<Entry> {
    session_entries_without(heard, &[], given, label, now)
}

/// `session_entries_of`, without the sessions that `carried` names: the ones whose whole talk a tab of the window has (`Workspace::sessions_carried`), which the search does not offer
/// as earlier sessions while that tab is open.
pub(super) fn session_entries_without(
    heard: &[Heard],
    carried: &[&str],
    given: impl Fn(&sessions::Past) -> Given,
    label: impl Fn(&Path) -> String,
    now: SystemTime,
) -> Vec<Entry> {
    let (mut listed, mut away) = (Vec::new(), Vec::new());
    for found in heard.iter().filter(|found| !carried.contains(&found.past.id.as_str())) {
        let given = given(&found.past);
        let title = given.name.as_deref().unwrap_or(found.past.title.as_str());
        let when = if given.archived { tr!(ARCHIVED_SAID).to_string() } else { crate::elapsed::ago_at(now, found.past.at) };
        let entry = Entry::session(&found.past, title, &label(&found.root), &when).with_note(given.note.as_deref());
        if given.archived { away.push(entry) } else { listed.push(entry) }
    }
    listed.extend(away);
    listed
}

/// What the line of a session in the one search says where it says how long ago, when the session was put away.
pub(super) const ARCHIVED_SAID: &str = tr_const!("Archived");

/// What is typed into a new shell to go to a folder and run a command there, with the line break that sends it. None when the name
/// of the folder holds a control character (see `view::shell_quote`): nothing is typed for it.
fn cd_then(folder: &Path, command: &str) -> Option<String> {
    // Windows PowerShell 5.1 has no `&&`: the shell's own spelling joins the two (`os_shell::Typed`), and on a Unix it is the line it always was.
    let form = crate::os_shell::typed_form();
    let enter = form.enter(&form.quote(&folder.to_string_lossy())?);
    Some(format!("{}\r", form.and_then(&enter, command)))
}

/// How many characters of a line of a screen are kept to find its tab by.
const MOST_LINE: usize = 120;

/// The last lines of what a screen shows, as words to find its tab by: what was run and what it said. A line is cut between whole clusters.
pub(super) fn last_lines(screen: &str, count: usize) -> String {
    let lines: Vec<&str> = screen.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
    let from = lines.len().saturating_sub(count);
    lines[from..].iter().map(|line| crate::graphemes::head(line, MOST_LINE)).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_lines_of_a_screen_are_what_a_tab_is_found_by() {
        let screen = "$ cargo build\n   Compiling cursio\n\n   Finished release\n\n\n";
        assert_eq!(last_lines(screen, 2), "Compiling cursio Finished release");
        assert_eq!(last_lines(screen, 9), "$ cargo build Compiling cursio Finished release");
        assert_eq!(last_lines("", 2), "");
        let long = "x".repeat(500);
        assert_eq!(last_lines(&long, 1).len(), 120);
    }

    #[test]
    fn a_long_line_of_a_screen_is_cut_between_whole_clusters() {
        crate::testkit::hostile::each_cluster_at_the_cut(MOST_LINE, "tail", |what, line, kept| {
            assert_eq!(last_lines(line, 1), kept, "{what}, {} letters in", line.chars().count());
        });
    }

    #[cfg(unix)]
    #[test]
    fn a_session_goes_back_through_a_cd_to_its_folder_that_is_quoted_and_not_typed_for_a_name_with_a_control_character() {
        assert_eq!(cd_then(Path::new("/p/app"), "claude --resume x").as_deref(), Some("cd /p/app && claude --resume x\r"));
        assert_eq!(cd_then(Path::new("/p/my app"), "codex resume y").as_deref(), Some("cd '/p/my app' && codex resume y\r"));
        for name in ["/p/a\nb", "/p/a\rb", "/p/\u{1b}[2J", "/p/a\u{3}", "/p/a\u{7f}"] {
            assert_eq!(cd_then(Path::new(name), "claude"), None, "{name:?}");
        }
    }

    #[test]
    fn the_tabs_that_were_in_front_lately_are_remembered_in_order() {
        let mut goto = Goto::new(&[]);
        goto.visit(3);
        goto.visit(5);
        goto.visit(3);
        assert_eq!(goto.visit_rank(3), 0);
        assert_eq!(goto.visit_rank(5), 1);
        assert_eq!(goto.visit_rank(9), usize::MAX);
        for id in 0..200 {
            goto.visit(id);
        }
        assert_eq!(goto.visited.len(), VISITED);
        assert_eq!(goto.visit_rank(199), 0);
    }
}

/// What the history door says while it lists nothing: that the file of the shell is being read, until a look at it has come to its end, and then that the shell has kept no command. The first look is
/// answered at once and the file is read on a thread, so an empty list before that says nothing of the shell.
fn history_nothing_words(shell: &str, read: bool) -> String {
    if read { tr_f!("No {} commands yet.", shell) } else { tr!("Reading the list\u{2026}").to_string() }
}

#[cfg(test)]
#[path = "goto_asked_tests.rs"]
mod goto_asked_tests;

#[cfg(test)]
#[path = "goto_history_tests.rs"]
mod goto_history_tests;

#[cfg(test)]
#[path = "goto_words_tests.rs"]
mod goto_words_tests;

// `Go to recent tab`: the tab that was in front before, and again back (Rex Beta's `Go to Recent Tab`).
#[cfg(all(test, feature = "offscreen"))]
#[path = "goto_recent_tab_tests.rs"]
mod goto_recent_tab_tests;
#[cfg(all(test, feature = "offscreen"))]
#[path = "goto_time_tests.rs"]
mod goto_time_tests;
// The search of the words from the window's side: where it may look, the way to a message that is gone or revoked, the very message, and Back to the search.
#[cfg(all(test, feature = "offscreen"))]
#[path = "goto_search_tests.rs"]
mod goto_search_tests;
// The same search when the account in use turns after its rows were listed: a session and a message of the account that was left are turned away by every key, and Back after a turn and a turn back.
#[cfg(all(test, feature = "offscreen"))]
#[path = "goto_turned_tests.rs"]
mod goto_turned_tests;
// The same search on Windows: a message goes back to its Thread whichever way the system spells the folder (the agent's or the window's), no field or attached file is touched, and a read that comes after the search was closed is held for the next.
#[cfg(all(test, feature = "offscreen"))]
#[path = "goto_windows_tests.rs"]
mod goto_windows_tests;
// A session of any project that the window lists is found, and its row says which project it is of.
#[cfg(test)]
#[path = "goto_everywhere_tests.rs"]
mod goto_everywhere_tests;
// What a person was writing and reading when the one search was opened, left, gone from to a result and come back from: the words, the files and the place of the Thread are as they were.
#[cfg(all(test, feature = "offscreen"))]
#[path = "goto_return_tests.rs"]
mod goto_return_tests;
// A task that the door of the tasks answers for after the person has gone to another place.
#[cfg(all(test, feature = "offscreen"))]
#[path = "goto_late_answer_tests.rs"]
mod goto_late_answer_tests;
// A task that the door of the tasks answers for after the account that its Thread works on was turned (or turned and turned back): nothing is opened for the account that was left, and the search asked again goes to the account in use.
#[cfg(all(test, feature = "offscreen"))]
#[path = "goto_task_account_tests.rs"]
mod goto_task_account_tests;
// Two alike messages of other projects and other agents under the chips of the author, the period and the archive: Return or a click goes to the lit one, Back brings the search as it was left, the Threads read again keep the row that was chosen, and a row of a project that is not listed any more opens nothing.
#[cfg(all(test, feature = "offscreen"))]
#[path = "goto_scope_return_tests.rs"]
mod goto_scope_return_tests;

