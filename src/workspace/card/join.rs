//! `Join a session...` in the window (`build273_one_server_many_screens`): the sessions that run right now, whoever started them, as a list in the palette and in the menu of the
//! `+`, and on a press the agent's own screen in a new pane, joined to that session.
//!
//! A second screen is the agent's own screen going to a session that the agent keeps, which is one agent and two screens. It is never a second agent started on the session: the
//! agents write one session from one program, and two programs make each other wait. So the list is only what the readers of the cards say runs (`VendorSpec::running`, asked
//! once, all together, with a deadline), a press asks the door of the card (`VendorSpec::join`) AGAIN, at the press, because what was listed may have ended since, and a card with
//! no door says so in one line and asks nothing. What a door says is `sessions::join::Asked`; the words are `join_words`.
//!
//! Nothing here starts an agent, stops one, or writes into an agent's folder. The only program that is run is the one a door is (`tmux list-sessions`, a connection to Codex's
//! shared server), and only at a press; the pane that opens types the line of the agent's own screen into a shell, as a press on a row of earlier sessions does.

use super::join_words as words;
use super::running_group::{self, RUNNING_PROJECTS, SLOW};
use super::*;
use crate::palette::{Entry, Palette};
use crate::sessions::join::{Asked, ask};
use crate::sessions::{Product, Running};
use crate::vendors::join::Door;
use futures::FutureExt as _;
use futures::future::{Either, select};
use std::sync::Arc;

/// How long the readers are given to say what runs, all of them together: an agent that has not answered by then is a list that could not be read.
const READ_WITHIN: Duration = Duration::from_secs(6);
/// How long a door is given to answer at a press: what it asks of a program has its own limit, and this is the one under which nothing hangs.
const ASK_WITHIN: Duration = Duration::from_secs(15);

/// What the window holds of a join that is going on.
#[derive(Default)]
pub(super) struct State {
    /// The readers are being asked for the list: there is never a second question.
    reading: Option<Task<()>>,
    /// The door of the session that was picked is being asked: a press on another row takes its place.
    pressing: Option<Task<()>>,
}

/// How a door is asked: the function of this computer, or (in a test) a stand-in that answers after a time of the test's own clock.
#[derive(Clone)]
enum Asker {
    Here,
    #[cfg(test)]
    Stand(stand::Stand),
}

/// The asker that stands: the stand-in a test put there, else this computer's.
fn asker() -> Asker {
    #[cfg(test)]
    if let Some(stand) = stand::installed() {
        return Asker::Stand(stand);
    }
    Asker::Here
}

/// What asking the door comes to, as a future: the function that looks into this computer, run on the executor, or in a test the stand-in's answer.
#[cfg_attr(not(test), allow(unused_variables))]
fn door_work(asker: Asker, door: Door, row: Running, executor: &gpui_kit::BackgroundExecutor) -> futures::future::BoxFuture<'static, Asked> {
    match asker {
        Asker::Here => async move { ask(door, &row) }.boxed(),
        #[cfg(test)]
        Asker::Stand(stand) => {
            let executor = executor.clone();
            async move {
                executor.timer(stand.delay).await;
                stand.count();
                (stand.answer)(door, &row)
            }
            .boxed()
        }
    }
}

impl Workspace {
    /// `Join a session...`: the readers are asked for what runs, and the list opens when they have said (or at once where there is no reader to ask). The sessions of another
    /// computer are for the Cursio that runs there, and this window says so.
    pub(in crate::workspace) fn open_join(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        if let Some(computer) = self.machine.clone() {
            self.say_here(words::far(&computer), true, cx);
            return;
        }
        // One question at a time: a second press while the readers are asked has the first one's list.
        if self.files.card.join.reading.is_some() {
            return;
        }
        let homes = sessions::homes_here();
        let sources = running_group::sources(homes.is_some());
        if sources.is_empty() {
            self.join_heard(Vec::new(), Vec::new(), window, cx);
            return;
        }
        // Every folder that is worked in: the list is of what runs on this computer, as the group of the panel is with its `All folders`.
        let mut roots: Vec<PathBuf> = self.sessions_root().into_iter().collect();
        roots.extend(self.projects.recents.list().iter().take(RUNNING_PROJECTS).cloned());
        let (folders, _) = running_group::folders_of(&roots);
        let caches: Vec<asked::Cache> = self.files.card.heard.as_ref().map(|heard| heard.caches.clone()).unwrap_or_default();
        let homes = homes.unwrap_or_else(|| sessions::Homes { claude: PathBuf::new(), codex: PathBuf::new(), omp: PathBuf::new(), pi: PathBuf::new() });
        let look = Arc::new(sessions::Look { homes, roots: folders, now: sessions::wall_now(), caches });
        // What a pane of this window holds is on the screen already, and is not listed (the group `Running` leaves it out as well).
        let held: Vec<String> = self.sessions_at_work(cx).into_iter().map(str::to_string).collect();
        self.files.card.join.reading = Some(cx.spawn_in(window, async move |this, cx| {
            let executor = cx.background_executor().clone();
            let all = Box::pin(running_group::read_together(sources, look, executor.clone(), READ_WITHIN));
            let readings = match select(all, executor.timer(SLOW)).await {
                Either::Left((readings, _)) => readings,
                Either::Right((_, all)) => {
                    let _ = this.update_in(cx, |this, _, cx| this.say_here(tr!(words::READING).to_string(), false, cx));
                    all.await
                }
            };
            let _ = this.update_in(cx, |this, window, cx| this.join_heard(readings, held, window, cx));
        }));
    }

    /// What the readers said is here: the sessions that run, those that wait for the person first and the one that began last first among either (as the group `Running` of the
    /// panel has them), as the rows of a list of their own; with none, the words that say so, and which agent could not be read.
    fn join_heard(&mut self, readings: Vec<(Product, sessions::Reading)>, held: Vec<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.files.card.join.reading = None;
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        let mut found: Vec<Running> = Vec::new();
        let mut unreadable: Vec<Product> = Vec::new();
        for (product, reading) in readings {
            match reading {
                sessions::Reading::Said(list) => found.extend(list),
                sessions::Reading::Unreadable(_) => unreadable.push(product),
                sessions::Reading::Absent => {}
            }
        }
        unreadable.sort_by_key(|product| product.key());
        unreadable.dedup();
        let held: Vec<&str> = held.iter().map(String::as_str).collect();
        let mut list = sessions::merge(found, &held, sessions::Scope::Everywhere);
        // A session that asks something of the person is the one to go to first: the sort keeps the order of the rest, which is the newest first.
        list.sort_by_key(|running| !running.doing.is_some_and(sessions::Doing::asks));
        let now = sessions::wall_now();
        let entries: Vec<Entry> = list.iter().map(|running| self.join_entry(running, now)).collect();
        let names: Vec<&str> = unreadable.iter().map(|product| product.name()).collect();
        let nothing = words::nothing(&names);
        let theme = self.theme;
        let palette = cx.new(|cx| Palette::joins(entries, nothing, theme, window, cx));
        self.show_palette(palette, window, cx);
        // A list that has rows and left an agent out says so too: it is not the whole of what runs.
        if !list.is_empty() && !names.is_empty() {
            self.say_here(running_group::unreadable_words(&names), true, cx);
        }
    }

    /// The row of a session that runs: its name, and whose it is, whether it works or waits for the person, and since when.
    fn join_entry(&self, running: &Running, now: SystemTime) -> Entry {
        let given = self.session_given(&sessions::name_key(running.product, &running.id));
        let title = words::name_of(running, given.as_deref());
        Entry::join(running, &title, &words::row_detail(running, now), running.doing.is_some_and(sessions::Doing::asks))
    }

    /// A row of the list was picked. A session that a pane of this window holds is brought to the front and nothing more; an agent whose card has no door says why in one line and
    /// asks nothing; any other has its door asked now, and the pane opens or the line says why not.
    pub(in crate::workspace) fn join_picked(&mut self, running: Running, window: &mut Window, cx: &mut Context<Self>) {
        if self.reveal_holder(&running.id, window, cx) {
            return;
        }
        let given = self.session_given(&sessions::name_key(running.product, &running.id));
        let name = words::name_of(&running, given.as_deref());
        let door = running.product.spec().join_here();
        if let Door::Nothing { why } = door {
            self.say_here(words::no_door(running.product.name(), why), true, cx);
            return;
        }
        let asker = asker();
        self.files.card.join.pressing = Some(cx.spawn_in(window, async move |this, cx| {
            let executor = cx.background_executor().clone();
            let work = door_work(asker, door, running.clone(), &executor);
            let answer = executor.spawn(work);
            let asking = Box::pin(async move {
                match select(answer, executor.timer(ASK_WITHIN)).await {
                    Either::Left((asked, _)) => asked,
                    Either::Right(_) => Asked::Unsaid("it did not answer in time".to_string()),
                }
            });
            let asked = match select(asking, cx.background_executor().timer(SLOW)).await {
                Either::Left((asked, _)) => asked,
                Either::Right((_, asking)) => {
                    let (agent, who) = (running.product.name(), name.clone());
                    let _ = this.update_in(cx, |this, _, cx| this.say_here(words::asking(agent, &who), false, cx));
                    asking.await
                }
            };
            let _ = this.update_in(cx, |this, window, cx| this.join_answered(running, name, asked, window, cx));
        }));
    }

    /// The door answered: a screen is opened in a new pane, in the folder of the session where it is there, with the line that joins it typed in; any other answer is one line, and
    /// nothing is opened.
    fn join_answered(&mut self, running: Running, name: String, asked: Asked, window: &mut Window, cx: &mut Context<Self>) {
        self.files.card.join.pressing = None;
        let Asked::Screen(line) = &asked else {
            if let Some(words) = words::refusal(&running, &name, &asked) {
                self.say_here(words, true, cx);
            }
            return;
        };
        // A folder that is gone, or that does not answer, is not where the pane starts: the screen goes to a session that is somewhere else, and it does not need the folder.
        let cwd = (super::resume_folder::standing_of(&running.folder) == super::resume_folder::Folder::There).then(|| running.folder.clone());
        self.open_tab(cwd, Some(format!("{line}\r")), window, cx);
        self.session_taken_up(&sessions::name_key(running.product, &running.id), cx);
        // The pane knows its session from the first moment, as a pane that went back to it does: the group `Running` leaves it out, and a second press on it brings the pane forward.
        if let Some(pane) = self.tabs.get(self.active).map(|tab| tab.focused) {
            self.files.card.resumed.push((running.id.clone(), pane));
            self.pane_resumes(pane, &running.id, cx);
        }
        if let Some(given) = self.session_given(&sessions::name_key(running.product, &running.id))
            && let Some(tab) = self.tabs.get_mut(self.active)
        {
            tab.name = Some(given);
        }
    }
}

/// The stand-ins of the tests: what a door says with no agent, no program and no server asked, and the time it takes to say it.
#[cfg(test)]
pub(super) mod stand {
    use super::*;
    use std::cell::RefCell;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// The answer of a stand-in door for a card's door and a session.
    pub(in crate::workspace) type Answer = Arc<dyn Fn(Door, &Running) -> Asked + std::marker::Send + Sync>;

    /// A door that answers `answer` after `delay` of the test's clock and counts the questions it was asked.
    #[derive(Clone)]
    pub(in crate::workspace) struct Stand {
        pub delay: Duration,
        pub answer: Answer,
        pub asked: Arc<AtomicUsize>,
    }

    impl Stand {
        pub(in crate::workspace) fn new(delay: Duration, answer: impl Fn(Door, &Running) -> Asked + std::marker::Send + Sync + 'static) -> Stand {
            Stand { delay, answer: Arc::new(answer), asked: Arc::new(AtomicUsize::new(0)) }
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
        static INSTALLED: RefCell<Option<Stand>> = const { RefCell::new(None) };
    }

    /// The stand-in that stands in the place of every door for the thread of a test, until the guard is dropped.
    pub(in crate::workspace) struct Installed(Option<Stand>);

    pub(in crate::workspace) fn install(stand: Stand) -> Installed {
        Installed(INSTALLED.with(|slot| slot.replace(Some(stand))))
    }

    impl Drop for Installed {
        fn drop(&mut self) {
            INSTALLED.with(|slot| *slot.borrow_mut() = self.0.take());
        }
    }

    pub(super) fn installed() -> Option<Stand> {
        INSTALLED.with(|slot| slot.borrow().clone())
    }
}

#[cfg(all(test, feature = "offscreen"))]
#[path = "join_tests.rs"]
mod join_tests;
