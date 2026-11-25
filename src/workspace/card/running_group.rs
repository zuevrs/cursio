//! The group `Running` of the Sessions panel (design41, build272): the sessions that run on this computer right now and that no pane of this window
//! holds, whoever started them, standing over the earlier ones. What each agent says is its card's reader (`VendorSpec::running`, plain data in
//! `sessions::running`, tested apart); this file asks each reader on its own, keeps what each said, reads again every `RUNNING_FOR` while the panel is
//! open (a program that only lists is asked at most once every `COMMAND_EVERY`) and not at all while it is closed, and draws the rows with the row kit
//! of the panel (`calm`): the row of an earlier session with what the agent says it does (or the folder) as a chip where the title keeps its room, `since 12m` at
//! its end, and the dot at the tile's corner that the agents of this window have for a session that works or asks for you.
//!
//! A reader is never asked on the thread of the window, and never twice at once. One that has not answered in `SLOW` has a row that waits, with a grey bar
//! where its words will stand, until it does (only while it has said nothing yet: a list that is being read again stays as it was); one that could not be read says so in ONE quiet line under
//! the rows, whatever the number of agents; one whose agent or program is not on this computer says nothing and is not drawn at all.
//!
//! Nothing here stops, attaches to or asks an agent. A press does what a press on an earlier row does (`session_default_go`): the agent's own screen
//! where it has one here, a Thread where it has not, and the tip says which. The rows are for the pointer: they are not in the keyboard's walk of the
//! list (`session_pick`), which stays what it was.

use super::*;
use crate::sessions::{Memory, Product, Running};
use futures::FutureExt as _;
use futures::future::{Either, select};
use std::collections::HashMap;
use std::sync::Arc;

/// How long what was read of the sessions that files tell of is believed while the panel is open. A closed panel reads nothing (`card_follow` asks for
/// the open one only) and draws nothing.
pub(super) const RUNNING_FOR: Duration = Duration::from_secs(5);
/// How long a program that only lists is left alone after it answered: every question starts a program, and a person looks at this panel for a minute
/// at a time.
pub(super) const COMMAND_EVERY: Duration = Duration::from_secs(60);
/// How long a reader may take before it has a row that waits (`running_reading_row`).
pub(super) const SLOW: Duration = Duration::from_millis(300);
/// How long what was read from files is believed when the group is DRAWN: three readings. A Mac that slept, or a reading that failed, leaves what is older
/// than this unsaid: a session is never said to run on what was true half a minute ago.
const RUNNING_BELIEVED: Duration = Duration::from_secs(15);
/// How long what a program that lists said is believed: two of its minutes and a tick.
const COMMAND_BELIEVED: Duration = Duration::from_secs(130);
/// How many of the projects worked in last are looked into for the list of every folder, besides the one that is open.
pub(super) const RUNNING_PROJECTS: usize = 12;
/// How long what a reader said is believed, by how it is read.
fn believed_for(way: sessions::Way) -> Duration {
    match way {
        sessions::Way::Files => RUNNING_BELIEVED,
        sessions::Way::Command => COMMAND_BELIEVED,
    }
}

/// What the panel keeps of the group.
#[derive(Default)]
pub(super) struct Group {
    /// What the readers said the last time they were asked, put in one list for the project and scope that were asked about.
    pub(super) found: Option<Found>,
    /// What each agent's reader said, and whether it is being asked.
    pub(super) lists: Lists,
    /// The little loop that asks for a new reading every `RUNNING_FOR` while the panel is open: in a quiet window no frame is drawn, and
    /// the folder's own timer is slower than that.
    pub(super) watching: Option<Task<()>>,
    /// The loop's tick has come: the next call asks the readers of files whatever the age of what they said (a reading that ends a hair under
    /// `RUNNING_FOR` before the tick would otherwise make the group wait for the tick after it).
    due: bool,
    /// Since when each session was first seen, for the agents that do not say when one began.
    memory: Memory,
    /// The rows are put away: a press on the head of the group, kept by the window for as long as it lives (not written).
    pub(super) folded: bool,
}

impl Group {
    /// Whether a question is out: some reader has been asked and has not answered. Only the tests ask it.
    #[cfg(test)]
    pub(super) fn out(&self) -> bool {
        self.lists.by.values().any(|listed| listed.asking.is_some())
    }
}

/// What the readers said, for one project and scope.
#[derive(Default)]
pub(super) struct Lists {
    /// What was asked about: an answer to a question that was put for another one is thrown away.
    scope: Option<(PathBuf, bool)>,
    /// The folders of the scope, which the readers look for sessions in (and the merge keeps), looked at again every `COMMAND_EVERY`.
    folders: Vec<PathBuf>,
    folders_at: Option<Instant>,
    pub(super) by: HashMap<Product, Listed>,
}

/// One agent's reader: what it said last, and the question that is out.
#[derive(Default)]
pub(super) struct Listed {
    /// What it said, when, and how it is read (which says how long it is believed).
    pub(super) said: Option<(Instant, sessions::Way, sessions::Reading)>,
    /// The question that is out, and when it was put: there is never a second one.
    pub(super) asking: Option<(Instant, Task<()>)>,
    /// The question that is out has taken longer than `SLOW`.
    pub(super) slow: bool,
}

impl Listed {
    /// What it said, while it is believed.
    fn believed(&self) -> Option<&sessions::Reading> {
        self.said.as_ref().filter(|(at, way, _)| at.elapsed() < believed_for(*way)).map(|(_, _, reading)| reading)
    }
}

impl Lists {
    /// Whether the reader of `product` is to be asked now: it is not being asked, and what it said is as old as its way is asked again at (a reader of files
    /// whenever the group is not `fresh`, which is every tick of the loop; a program that lists once a minute, whatever the tick).
    fn wants(&self, product: Product, way: sessions::Way, fresh: bool) -> bool {
        let listed = self.by.get(&product);
        if listed.is_some_and(|listed| listed.asking.is_some()) {
            return false;
        }
        match way {
            sessions::Way::Files => !fresh,
            sessions::Way::Command => listed.and_then(|listed| listed.said.as_ref()).is_none_or(|(at, _, _)| at.elapsed() >= COMMAND_EVERY),
        }
    }

    /// The agents whose list could not be read, as far as it is believed, in the order of their names.
    fn unreadable(&self) -> Vec<(Product, String)> {
        let mut found: Vec<(Product, String)> = self
            .by
            .iter()
            .filter_map(|(product, listed)| match listed.believed() {
                Some(sessions::Reading::Unreadable(why)) => Some((*product, why.clone())),
                _ => None,
            })
            .collect();
        found.sort_by_key(|(product, _)| product.key());
        found
    }

    /// The agents that have not answered and have been asked for longer than `SLOW`, with nothing believed of them from before.
    fn waiting(&self) -> Vec<Product> {
        let mut found: Vec<Product> = self.by.iter().filter(|(_, listed)| listed.slow && listed.believed().is_none()).map(|(product, _)| *product).collect();
        found.sort_by_key(|product| product.key());
        found
    }
}

/// What was read, for which project, and when.
pub(super) struct Found {
    pub(super) root: PathBuf,
    pub(super) all: bool,
    pub(super) list: Vec<Running>,
    /// What the end of each row said when this was read (`since_words`): a reading that changes one of them asks for a frame, so that a row nobody
    /// else redraws is wrong by five seconds at most, not by minutes.
    pub(super) words: Vec<String>,
    pub(super) at: Instant,
}

/// What the end of a row says of how long the session has run: `since <1m`, `since 12m`, `since 3h`. A minute at a time and no finer: a reading that
/// finds one of the words changed asks for a frame, so a row that nothing else redraws is wrong by five seconds at most.
pub(super) fn since_words(now: SystemTime, since: Option<SystemTime>) -> String {
    let held = since.and_then(|since| now.duration_since(since).ok()).map_or(0, |held| held.as_secs());
    tr_f!("since {age}", age = crate::sidebar::age(held))
}

/// The one line that says a list could not be read, whatever the number of agents, with the thing that was to be read as its subject: `What runs in Cursor
/// Agent and Codex could not be read.`
pub(super) fn unreadable_words(names: &[&str]) -> String {
    let who = match names {
        [] => String::new(),
        [one] => (*one).to_string(),
        [first @ .., last] => tr_f!("{first} and {last}", first = first.join(", "), last = last),
    };
    tr_f!("What runs in {who} could not be read.", who = who)
}

/// A reader and whose it is.
#[derive(Clone)]
pub(super) struct Source {
    product: Product,
    way: sessions::Way,
    ask: Ask,
}

/// How a reader is asked: the function of its card, or (in a test) a stand-in that answers after a time of the test's own clock.
#[derive(Clone)]
enum Ask {
    Card(sessions::Reader),
    #[cfg(test)]
    Stand(stand::Stand),
}

/// The readers there are: the card of each agent that has one, when the files of the agents are to be looked into (`homes_here`: in a test none are
/// unless the test said where), and in a test the stand-ins it put in their place.
pub(super) fn sources(files_here: bool) -> Vec<Source> {
    #[cfg(test)]
    if let Some(stands) = stand::installed() {
        return stands;
    }
    if !files_here {
        return Vec::new();
    }
    let all = Product::all().iter().filter_map(|&product| product.spec().running.map(|reader| Source { product, way: reader.way, ask: Ask::Card(reader) }));
    // A reader that starts a program is never asked by a test that did not put a stand-in in its place: it would ask the machine the test runs on.
    #[cfg(test)]
    let all = all.filter(|source| source.way == sessions::Way::Files);
    all.collect()
}

/// What a reader's answer is made of: the function of its card, which is run where the future is (the executor, never the thread of the window), and in a test
/// the stand-in's answer after the time that the test's clock is given.
#[cfg_attr(not(test), allow(unused_variables))]
fn reading_work(ask: Ask, look: Arc<sessions::Look>, executor: &gpui_kit::BackgroundExecutor) -> futures::future::BoxFuture<'static, sessions::Reading> {
    match ask {
        Ask::Card(reader) => async move { (reader.read)(&look) }.boxed(),
        #[cfg(test)]
        Ask::Stand(stand) => {
            let executor = executor.clone();
            async move {
                executor.timer(stand.delay).await;
                stand.count();
                stand.answer.clone()
            }
            .boxed()
        }
    }
}

/// Asks every reader of `sources` at once, each off the thread of the window, and says what each said: one that has not answered within `within` is unreadable
/// (`it did not answer in time`). The group of the panel asks each reader on its own and never waits; a list that was asked for (`Join a session...`) waits for
/// them all, for as long as that and no longer, so that nothing hangs on a program that is stuck.
pub(super) async fn read_together(
    sources: Vec<Source>,
    look: Arc<sessions::Look>,
    executor: gpui_kit::BackgroundExecutor,
    within: Duration,
) -> Vec<(Product, sessions::Reading)> {
    let asks = sources.into_iter().map(|source| {
        let Source { product, ask, .. } = source;
        let answer = executor.spawn(reading_work(ask, look.clone(), &executor));
        let timer = executor.timer(within);
        async move {
            let reading = match select(answer, timer).await {
                Either::Left((reading, _)) => reading,
                Either::Right(_) => sessions::Reading::Unreadable("it did not answer in time".to_string()),
            };
            (product, reading)
        }
    });
    futures::future::join_all(asks).await
}

impl Workspace {
    /// Has the sessions that run now read, out of the way of the window, unless what was read is not older than it is asked again at. Called with
    /// `card_follow` for the open panel only. What runs on another computer is for its own Cursio to say: this one has no question for it.
    pub(super) fn card_read_running(&mut self, root: &Path, cx: &mut Context<Self>) {
        if self.machine.is_some() {
            return;
        }
        self.card_watch_running(cx);
        let all = self.session_all();
        let scope = (root.to_path_buf(), all);
        // The seam of the files of the agents: in a test it is the homes the test said, and none otherwise, never a person's own.
        let homes = sessions::homes_here();
        let sources = sources(homes.is_some());
        if sources.is_empty() {
            return;
        }
        let mut roots = vec![root.to_path_buf()];
        if all {
            roots.extend(self.projects.recents.list().iter().take(RUNNING_PROJECTS).cloned());
        }
        // What the agents said they had is a list that is kept for minutes: it names the sessions, and the clock of a session is the one of its own files
        // (`sessions::file_clock`), so an answer that is old tells nothing wrong.
        let caches: Vec<asked::Cache> = self.files.card.heard.as_ref().map(|heard| heard.caches.clone()).unwrap_or_default();
        let group = &mut self.files.card.running;
        // What was put together a moment ago is believed, unless the loop's tick has come (a frame asks for nothing then).
        let fresh = !group.due && group.found.as_ref().is_some_and(|found| found.root == root && found.all == all && found.at.elapsed() < RUNNING_FOR);
        if group.lists.scope.as_ref() != Some(&scope) {
            group.lists = Lists { scope: Some(scope.clone()), ..Lists::default() };
        }
        group.due = false;
        let wanted: Vec<Source> = sources.into_iter().filter(|source| group.lists.wants(source.product, source.way, fresh)).collect();
        if wanted.is_empty() {
            return;
        }
        if group.lists.folders_at.is_none_or(|at| at.elapsed() >= COMMAND_EVERY) {
            let mut folders: Vec<PathBuf> = roots.iter().flat_map(|root| sessions::roots_of(root)).collect();
            folders.sort();
            folders.dedup();
            group.lists.folders = folders;
            group.lists.folders_at = Some(Instant::now());
        }
        let homes = homes.unwrap_or_else(|| sessions::Homes { claude: PathBuf::new(), codex: PathBuf::new(), omp: PathBuf::new(), pi: PathBuf::new() });
        let look = Arc::new(sessions::Look { homes, roots: group.lists.folders.clone(), now: sessions::wall_now(), caches });
        for source in wanted {
            self.ask_reader(source, look.clone(), scope.clone(), cx);
        }
    }

    /// Asks one reader, out of the way of the window: its work is done on the background executor, and when it takes longer than `SLOW` the window is
    /// told so, so that the agent has a row that waits (a grey bar where its words will stand) until the answer comes.
    fn ask_reader(&mut self, source: Source, look: Arc<sessions::Look>, scope: (PathBuf, bool), cx: &mut Context<Self>) {
        let Source { product, way, ask } = source;
        let work = reading_work(ask, look.clone(), cx.background_executor());
        let asked = scope.clone();
        let task = cx.spawn(async move |this, cx| {
            let executor = cx.background_executor().clone();
            let answer = executor.spawn(work);
            let reading = match select(answer, executor.timer(SLOW)).await {
                Either::Left((reading, _)) => reading,
                Either::Right((_, answer)) => {
                    let _ = this.update(cx, |this, cx| this.running_slow(product, &asked, cx));
                    answer.await
                }
            };
            let _ = this.update(cx, |this, cx| this.running_heard(product, way, scope, reading, cx));
        });
        self.files.card.running.lists.by.entry(product).or_default().asking = Some((Instant::now(), task));
    }

    /// A question has been out for longer than `SLOW`: the agent has a row that waits (if there is nothing from before to show in its place).
    fn running_slow(&mut self, product: Product, scope: &(PathBuf, bool), cx: &mut Context<Self>) {
        let lists = &mut self.files.card.running.lists;
        if lists.scope.as_ref() != Some(scope) {
            return;
        }
        if let Some(listed) = lists.by.get_mut(&product) {
            listed.slow = true;
            cx.notify();
        }
    }

    /// A reader answered: the list is made again from what every reader said, and a frame is asked for when the rows, what they say or a line of the
    /// group changed. An answer to a question that was put about another project or scope is dropped.
    fn running_heard(&mut self, product: Product, way: sessions::Way, scope: (PathBuf, bool), reading: sessions::Reading, cx: &mut Context<Self>) {
        let group = &mut self.files.card.running;
        if group.lists.scope.as_ref() != Some(&scope) {
            return;
        }
        let before = group.lists.unreadable();
        let listed = group.lists.by.entry(product).or_default();
        let was_slow = std::mem::take(&mut listed.slow);
        listed.asking = None;
        listed.said = Some((Instant::now(), way, reading));
        let after = group.lists.unreadable();
        let (root, all) = scope;
        let mut found: Vec<Running> = Vec::new();
        for listed in group.lists.by.values() {
            if let Some(sessions::Reading::Said(list)) = listed.believed() {
                found.extend(list.iter().cloned());
            }
        }
        let folders = group.lists.folders.clone();
        let scope = if all { sessions::Scope::Everywhere } else { sessions::Scope::Folders(&folders) };
        let mut list = sessions::merge(found, &[], scope);
        let now = sessions::wall_now();
        group.memory.settle(&mut list, now);
        let words: Vec<String> = list.iter().map(|one| since_words(now, one.since)).collect();
        // What is on the screen was true when it was drawn: a frame is asked for when the rows or what they say changed, when what was on the screen was
        // too old to be believed (`running_now` left it out), when a row that waited is no more, and when a line of the group came or went.
        let same = group.found.as_ref().is_some_and(|known| {
            known.root == root && known.all == all && known.list == list && known.words == words && known.at.elapsed() < RUNNING_BELIEVED
        });
        group.found = Some(Found { root, all, list, words, at: Instant::now() });
        if !same || was_slow || before != after {
            cx.notify();
        }
    }

    /// The loop that keeps the group fresh while the panel is open: every `RUNNING_FOR` it asks `card_follow`, which reads when a reading is
    /// due, and it ends with the panel. Nothing animates and no frame is asked for: a reading that changes the rows asks for one.
    fn card_watch_running(&mut self, cx: &mut Context<Self>) {
        if self.files.card.running.watching.is_some() {
            return;
        }
        self.files.card.running.watching = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(RUNNING_FOR).await;
                let kept = this.update(cx, |this, cx| {
                    if !this.files.sessions.open {
                        this.files.card.running.watching = None;
                        return false;
                    }
                    this.files.card.running.due = true;
                    this.card_follow(cx);
                    true
                });
                if !kept.unwrap_or(false) {
                    break;
                }
            }
        }));
    }

    /// The sessions of the group as the panel shows them now: what was read for this project and scope, less what a pane of this window
    /// holds (the rail and the tab are the row of that one), the one that began last at the top. None on another computer. The body in the list of tabs draws no
    /// group (`design61_sessions_one_column`, his A904: «активные вряд ли нужны»), but it has the same sessions here: they are the ones its rows leave out while they run
    /// (`running_ids`), and an ordinary row once they stop.
    pub(super) fn running_now(&self, root: &Path, cx: &gpui_kit::App) -> Vec<Running> {
        // A closed panel has no group, and what it read when it was last open is never told to the other lists (the earlier sessions of the tab list
        // are what they were while the panel is shut).
        if self.machine.is_some() || !self.files.sessions.open {
            return Vec::new();
        }
        let all = self.session_all();
        let Some(found) =
            self.files.card.running.found.as_ref().filter(|found| found.root == root && found.all == all && found.at.elapsed() < RUNNING_BELIEVED)
        else {
            return Vec::new();
        };
        let held: Vec<&str> = self.sessions_at_work(cx).into_iter().collect();
        sessions::merge(found.list.clone(), &held, sessions::Scope::Everywhere)
    }

    /// The agents that have not answered yet (their rows wait) and those whose list could not be read, with why, for the project and scope that are open.
    /// Nothing of either on another computer or in a panel that is shut.
    pub(super) fn running_states(&self, root: &Path) -> (Vec<Product>, Vec<(Product, String)>) {
        if self.machine.is_some() || !self.files.sessions.open || self.files.card.in_list.get() {
            return (Vec::new(), Vec::new());
        }
        let lists = &self.files.card.running.lists;
        match &lists.scope {
            Some((here, all)) if here == root && *all == self.session_all() => (lists.waiting(), lists.unreadable()),
            _ => (Vec::new(), Vec::new()),
        }
    }

    /// The ids of the sessions of the group: the list of the earlier ones does not tell them again (a file that was written to a moment
    /// ago is going on, and a session that an agent said it had is the same one).
    pub(super) fn running_ids(&self, root: &Path, cx: &gpui_kit::App) -> Vec<String> {
        self.running_now(root, cx).into_iter().map(|running| running.id).collect()
    }

    /// What a script is told of the group: how many rows, and each one's agent, title, folder, what it does, since when and how it is known; then the
    /// agents that are being read and those that could not be.
    pub(super) fn running_describe(&self, root: &Path, out: &mut String, cx: &gpui_kit::App) {
        // The body in the list of tabs draws no group, so a script is told of none: what runs is only left out of its rows.
        if self.files.card.in_list.get() {
            return;
        }
        let now = sessions::wall_now();
        let list = self.running_now(root, cx);
        let (waiting, unreadable) = self.running_states(root);
        // Nothing is said of a group that is not there: the report of a panel with no running session is what it was.
        if list.is_empty() && waiting.is_empty() && unreadable.is_empty() {
            return;
        }
        out.push_str(&format!("sessions running group: {}{}\n", list.len(), if self.files.card.running.folded { " (folded)" } else { "" }));
        for (ix, running) in list.iter().enumerate() {
            let folder = self.config.project_label(&running.folder);
            let doing = running.doing.map_or_else(String::new, |doing| format!("{}, ", doing.word()));
            let line = format!(
                "sessions running row {ix}: {} \"{}\" in {folder}, {doing}{} ({})\n",
                running.product.name(),
                running.title,
                since_words(now, running.since),
                running.known.word()
            );
            out.push_str(&line);
        }
        for product in waiting {
            out.push_str(&format!("sessions running reading: {}\n", product.name()));
        }
        for (product, why) in unreadable {
            out.push_str(&format!("sessions running unreadable: {} ({why})\n", product.name()));
        }
    }
}

/// The stand-in readers of the tests: what a card's reader says, with no agent and no program, and the time it takes to say it.
#[cfg(test)]
pub(super) mod stand {
    use super::*;
    use std::cell::RefCell;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A reader that answers `answer` after `delay` of the test's clock and counts the questions it was asked.
    #[derive(Clone)]
    pub(in crate::workspace) struct Stand {
        pub delay: Duration,
        pub answer: sessions::Reading,
        pub asked: Arc<AtomicUsize>,
    }

    impl Stand {
        pub(in crate::workspace) fn new(delay: Duration, answer: sessions::Reading) -> Stand {
            Stand { delay, answer, asked: Arc::new(AtomicUsize::new(0)) }
        }

        /// How many times it was asked.
        pub(in crate::workspace) fn questions(&self) -> usize {
            self.asked.load(Ordering::SeqCst)
        }

        pub(super) fn count(&self) {
            self.asked.fetch_add(1, Ordering::SeqCst);
        }
    }

    thread_local! {
        static INSTALLED: RefCell<Option<Vec<Source>>> = const { RefCell::new(None) };
    }

    /// The stand-ins that stand in the place of every card's reader for the thread of a test, until the guard is dropped.
    pub(in crate::workspace) struct Installed(Option<Vec<Source>>);

    pub(in crate::workspace) fn install(readers: Vec<(Product, sessions::Way, Stand)>) -> Installed {
        let sources = readers.into_iter().map(|(product, way, stand)| Source { product, way, ask: Ask::Stand(stand) }).collect();
        Installed(INSTALLED.with(|slot| slot.replace(Some(sources))))
    }

    impl Drop for Installed {
        fn drop(&mut self) {
            INSTALLED.with(|slot| *slot.borrow_mut() = self.0.take());
        }
    }

    pub(super) fn installed() -> Option<Vec<Source>> {
        INSTALLED.with(|slot| slot.borrow().clone())
    }
}
