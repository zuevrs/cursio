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

use super::session_rows::Item;
use super::*;
use crate::sessions::{Doing, Memory, Product, Running};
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
/// The word over the group.
const RUNNING_WORD: &str = "Running";
/// The bar of a row whose agent has not answered yet, where its words will stand: how wide (at most the room of the row) and how high; a bar under 8 points is round at both ends.
const WAIT_BAR_WIDTH: f32 = 72.0;
const WAIT_BAR_HEIGHT: f32 = 6.0;
/// The word over the rows that stand under it, drawn only while the group is: a list with no running session is one run of rows with no
/// word over any part of it, as it was (`empty_sessions_tests`).
const EARLIER_WORD: &str = "Earlier";
/// The widest the chip of a row is, the room it keeps round its words, and the least a title has before the chip is left out.
const CHIP_MOST: f32 = 96.0;
const CHIP_PAD: f32 = 12.0;
const TITLE_LEAST: f32 = 96.0;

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
    format!("since {}", crate::sidebar::age(held))
}

/// What the tip of a row says under the title: where the session is, and where a press goes.
pub(super) fn running_hint(folder: &str, agent: &str, screen: bool) -> String {
    if screen {
        format!("In {folder}. Press to open it in {agent}\u{2019}s own screen.")
    } else {
        format!("In {folder}. Press to open it as a Thread.")
    }
}

/// The tip with what the agent says the session does in front of it, where it says (`Working. In ~/work/app. Press to open it ...`).
pub(super) fn running_tip(doing: Option<Doing>, hint: String) -> String {
    let Some(word) = doing.map(Doing::word) else { return hint };
    let mut chars = word.chars();
    let first: String = chars.next().map(|first| first.to_uppercase().collect()).unwrap_or_default();
    format!("{first}{}. {hint}", chars.as_str())
}

/// The dot at the corner of a session's tile, in the colours that the rows of this window's own agents say a state with: one for a session that works and
/// one for a session that asks for you, none for the rest (a panel at its opening width has no room for the chip, and this is how the state is seen there).
pub(super) fn state_ring(doing: Option<Doing>, theme: &Theme) -> Option<gpui_kit::Hsla> {
    match doing {
        Some(Doing::Working) => Some(theme.working()),
        Some(Doing::Waiting) => Some(theme.waiting),
        _ => None,
    }
}

/// The one line that says a list could not be read, whatever the number of agents, with the thing that was to be read as its subject: `What runs in Cursor
/// Agent and Codex could not be read.`
pub(super) fn unreadable_words(names: &[&str]) -> String {
    let who = match names {
        [] => String::new(),
        [one] => (*one).to_string(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    };
    format!("What runs in {who} could not be read.")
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

/// The face of an agent's tile: its logo, or its initials.
fn agent_face(name: &str) -> widgets::Face {
    match crate::mark::auto_logo(name) {
        Some(path) => widgets::Face::Logo(path),
        None => widgets::Face::Initials(rail::monogram(name)),
    }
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

    /// The group, to stand over the earlier sessions: its words, with how many there are, a row for each, a row that waits for each agent that
    /// has not answered, and the one line of the lists that could not be read. None when there is none of them (no group and no `0`).
    pub(super) fn running_group(&self, root: &Path, rect: Rect, window: &Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let list = self.running_now(root, cx);
        let (waiting, unreadable) = self.running_states(root);
        if list.is_empty() && waiting.is_empty() && unreadable.is_empty() {
            return None;
        }
        let theme = self.theme;
        let now = sessions::wall_now();
        let folded = self.files.card.running.folded;
        let mut group = div().w_full().flex_none().flex().flex_col().child(self.running_head(list.len(), folded, cx));
        if !folded {
            for (ix, running) in list.iter().enumerate() {
                group = group.child(self.running_session_row(ix, running, now, rect, window, cx));
            }
            for (ix, product) in waiting.iter().enumerate() {
                group = group.child(self.running_reading_row(ix, *product));
            }
        }
        if !unreadable.is_empty() {
            let names: Vec<&str> = unreadable.iter().map(|(product, _)| product.name()).collect();
            group = group.child(probe::named(said(unreadable_words(&names), theme), || "sessions-running-unreadable".to_string()));
        }
        Some(probe::named(group, || "sessions-running-group".to_string()).into_any_element())
    }

    /// The words that stand over the earlier sessions while the group is over them.
    pub(super) fn earlier_under_running(&self) -> gpui_kit::AnyElement {
        probe::named(heading(EARLIER_WORD, self.theme), || "sessions-earlier-head".to_string()).into_any_element()
    }

    /// The head of the group: `Running`, how many rows there are (none where only a line or a row that waits stands), and the chevron that says which way a
    /// press goes. A press puts the rows away and brings them back, and is remembered by the window only.
    fn running_head(&self, count: usize, folded: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let number = (count > 0).then(|| probe::named(div().child(count.to_string()), || "sessions-running-count".to_string()));
        let head = heading(RUNNING_WORD, theme)
            .id("sessions-running-fold")
            .cursor_pointer()
            .hover(move |style| style.text_color(theme.text_dim))
            .children(number)
            .child(glyph(if folded { assets::CHEVRON_RIGHT } else { assets::CHEVRON_DOWN }, controls::ICON_SMALL, theme.text_faint))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                let group = &mut this.files.card.running;
                group.folded = !group.folded;
                cx.notify();
            }));
        probe::named(head, || "sessions-running-head".to_string()).into_any_element()
    }

    /// The row of an agent that has not answered: its tile and a grey bar where the words of its rows will stand (a loading row), quiet and not pressed
    /// (there is nothing to go back to yet).
    fn running_reading_row(&self, ix: usize, product: Product) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let name = product.name();
        let row = div()
            .w_full()
            .flex_none()
            .h(px(calm::session_row_height()))
            .px(px(design::SM))
            .flex()
            .items_center()
            .gap(px(calm::ROW_GAP))
            .child(super::session_badge(crate::mark::auto_rgb(name), agent_face(name), None, theme))
            .child(div().flex_1().min_w_0().flex().items_center().child(probe::named(
                div().w(px(WAIT_BAR_WIDTH)).max_w_full().h(px(WAIT_BAR_HEIGHT)).rounded_full().bg(design::quiet(&theme).hover),
                move || format!("sessions-running-bar-{ix}"),
            )));
        probe::named(row, move || format!("sessions-running-reading-{ix}")).into_any_element()
    }

    /// A session that runs: the row of an earlier one (the agent's tile, the title, the end) with a chip before `since`: what the agent says the session
    /// does where it says one, else the folder.
    fn running_session_row(&self, ix: usize, running: &Running, now: SystemTime, rect: Rect, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let seen = Seen::File(running.past());
        let item = Item::of(&seen);
        let name = item.agent.as_str();
        // The name a person gave the session is its name here too, as in the list of earlier ones.
        let given = self.session_given(&item.key);
        let title = tabs::first_non_empty([given.as_deref(), Some(item.title.as_str())], &item.agent);
        let home = crate::procinfo::home();
        let folder_name = self.config.project_label(&running.folder);
        // The one fact of the chip: what the agent says it is doing, where it says, and the folder where it does not (the tip says both).
        let chip_words = running.doing.map_or_else(|| folder_name.clone(), |doing| doing.word().to_string());
        let chip_ink = if running.doing.is_some_and(Doing::asks) { theme.warn } else { theme.text_faint };
        let since = since_words(now, running.since);
        let ring = state_ring(running.doing, &theme);
        // The room of the title: what is left of the row when the end and, if it fits, the chip are taken. A chip that would leave the
        // title less than `TITLE_LEAST` is not drawn: the tip says where the session is.
        let rest = calm::slot_width(window, &since);
        let chip_w = (calm::text_width(window, &chip_words, 11.0, gpui_kit::FontWeight::NORMAL) + CHIP_PAD).min(CHIP_MOST);
        let chip = !chip_words.is_empty() && calm::title_room(rect.w, rest, chip_w + design::SM) >= TITLE_LEAST;
        let screen = running.product.has_screen(self.machine.is_none());
        let hint = running_tip(running.doing, running_hint(&projects::shown(&running.folder, home.as_deref()), name, screen));
        let menu_open = self.files.card.has_menu() || self.pane_menu.is_some();
        let title_line = probe::named(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_size(px(13.0))
                .font_weight(gpui_kit::FontWeight::MEDIUM)
                .text_color(theme.text)
                // What does not fit fades out at the end of the room that the chip and the end leave it, in place of an ellipsis (`calm::faded`).
                .child(calm::faded(window, &title, calm::title_room(rect.w, rest, if chip { chip_w + design::SM } else { 0.0 }), 13.0, gpui_kit::FontWeight::MEDIUM, theme.text)),
            move || format!("sessions-running-title-{ix}"),
        );
        let chip_view = probe::named(
            div()
                .flex_none()
                .max_w(px(CHIP_MOST))
                .truncate()
                .px(px(CHIP_PAD / 2.0))
                .py(px(1.0))
                .rounded(px(design::R_SMALL))
                .bg(design::fill(&theme, design::Tone::Sunken))
                .text_size(px(11.0))
                .text_color(chip_ink)
                .child(SharedString::from(chip_words)),
            move || format!("sessions-running-folder-{ix}"),
        );
        let end = probe::named(
            div().flex_none().w(px(rest)).flex().justify_end().child(calm::meta_words(since, theme.text_faint)),
            move || format!("sessions-running-since-{ix}"),
        );
        // Not `session-running`, the id of the rows of the agents of this window that stand over this group: two rows with one id share their pointer's state.
        let row = calm::list_row(("sessions-running-row", ix), calm::session_row_height(), theme)
            .child(super::session_badge(crate::mark::auto_rgb(name), agent_face(name), ring, theme))
            .child(title_line)
            .when(chip, |row| row.child(chip_view))
            .child(end)
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                let go = this.session_default_go(&seen);
                this.session_go(&go, window, cx);
            }));
        let row = if menu_open { row } else { row.tooltip(calm::beside(rect.x + rect.w, widgets::tip_with(title, hint, theme))) };
        probe::named(row, move || format!("sessions-running-row-{ix}")).into_any_element()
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
