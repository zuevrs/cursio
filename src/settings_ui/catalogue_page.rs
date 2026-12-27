//! What stands behind the Agents page: the agents Cursio can work with, how each stands on this computer (one of six words, `welcome::stand`), how it opens (a Thread or the
//! Terminal), whether it is set up (`agents_page`), and what can be done about it: set it up, sign in, see how to install it, ask the agent (Check), make it the one a new
//! thread starts, add one of your own. What the person sees of an agent is its page (`agent_page`); the fold at the end of the Agents page is `more`.
//!
//! Nothing here starts an agent by itself. The look at the agents is a few `stat` calls (and the login shell, once, as the page of the agents' ways already does); an agent is
//! run only when Check is pressed, for a handshake that sends no prompt and ends it (`catalogue::check`), and Sign in opens a tab, which is the person's own terminal. Cursio never
//! installs anything: an install line is shown, copied, or typed into a new shell with its Return left to the person.

use super::agents_page::{self, Line};
use super::*;
use crate::catalogue::{self, Entry, State};
use gpui_kit::{App, ClipboardItem};
use std::collections::VecDeque;
use std::sync::Mutex;

pub(super) mod account_row;
// The accounts of an agent put in an order by hand: a row taken and let go on another, or moved with the keys.
pub(super) mod account_order;
// One account for a project, the last row of the account block of an agent.
pub(super) mod account_project;
// The page of one agent: it reads this module's private parts, so it is one of its modules, and its file stands with the other pages.
#[path = "agent_page.rs"]
pub(super) mod agent_page;
pub(super) mod card;
pub(super) mod find;
pub(super) mod health;
mod login_check;
pub(super) mod more;
pub(super) mod profiles_card;
pub(super) mod rows;

use crate::agents::recovery::login::{StatusRead, current_status};
use crate::agents::recovery::login::installation::{Profile, Program, live_status};
use login_check::LoginCheck;

const MOST_CONCURRENT_CHECKS: usize = 4;

/// What the frame of the page that says how Cursio stands in the agent is called: the block that the palette's Teach My Agents About Cursio goes to.
pub(super) const CURSIO_IN: &str = tr_const!("Cursio in the agent");

/// What the list of agents is called for a search: the title that finds the page, whose list stands at the left of it.
pub(super) const AGENT_LIST: &str = tr_const!("Agents on this computer");

/// What the list is found by in a search, besides its title: the words of an agent's page and of what can be done with it.
pub(super) const AGENT_LIST_WORDS: &str = "agents list catalogue set up setup your my about hooks hook skill skills teach teaching taught cursio library welcome first run thread threads terminal opens as enter default start new check update updates newer version out sign in sign-in signin login install homepage claude codex gemini cursor opencode omp pi grok goose ready needs one step not installed failed account details command about use heard bring in all every put into extension status";

/// The agents that Sign in was pressed for. The sign-in is gone through in a tab, away from the settings, so the next time the
/// page is opened each of them is asked again, which is how the chip learns that it is done.
type PendingLogin = ((Entry, LoginCheck), Option<std::path::PathBuf>);
static SIGNING: Mutex<Vec<PendingLogin>> = Mutex::new(Vec::new());

/// How soon the person's shell is asked again after its last answer: a login shell reads every startup file the person has, which takes seconds for some.
const SHELL_AGAIN: std::time::Duration = std::time::Duration::from_secs(10);

/// How soon after a look at what is installed another may be asked for by the end of a command: a run of short commands is one look.
const LOOK_AGAIN: std::time::Duration = std::time::Duration::from_millis(1500);

/// Whether the person's shell is due to be asked: it never was, or `SHELL_AGAIN` has passed since it answered.
pub(in crate::settings_ui) fn shell_due(answered: Option<std::time::Instant>, now: std::time::Instant) -> bool {
    answered.is_none_or(|at| now.saturating_duration_since(at) >= SHELL_AGAIN)
}

/// Whether the end of a command may ask for a look at what is installed: none was made yet, or `LOOK_AGAIN` has passed since the last.
pub(in crate::settings_ui) fn look_due(looked: Option<std::time::Instant>, now: std::time::Instant) -> bool {
    looked.is_none_or(|at| now.saturating_duration_since(at) >= LOOK_AGAIN)
}

/// What the list remembers between frames.
pub(super) struct CataloguePage {
    merged: catalogue::Merged,
    /// How each stands without asking it: its program is here, or is not. By id.
    seen: HashMap<String, State>,
    /// The programs that only the person's own shell knows of, as it answered last.
    by_shell: HashSet<String>,
    /// When that shell last answered, and whether it is being asked now: it is asked again when the page looks again (an install in a pane may have put a program where only the shell's
    /// own folders reach), but never twice at once and not within `SHELL_AGAIN` of the last answer.
    shell_at: Option<std::time::Instant>,
    shell_busy: bool,
    shell_retry: bool,
    /// When the computer was last looked at for what is installed, so that the ends of several commands in a row make one look (`LOOK_AGAIN`).
    looked_at: Option<std::time::Instant>,
    /// A test's own list is in (`catalogue_stand_in`): the page opened again must not read this computer over it.
    #[cfg(all(test, feature = "offscreen"))]
    stood_in: bool,
    _shell: Option<Task<()>>,
    /// What the agent's own status command said of the sign-in the last time it was asked, by id: Some(true) it is signed in, Some(false) it is not, None it said nothing that its
    /// card reads. An agent that was not asked (its card has no such command, or it is not here) has no entry. Asked when the page is shown, when the window comes back to the front
    /// and when a command ends in a pane; never twice at once (`catalogue_ask_status`).
    statuses: HashMap<String, Option<bool>>,
    // A check completed after the current batch began, by agent.
    newer_checks: HashSet<String>,
    status_at: Option<std::time::Instant>,
    status_read: StatusRead,
    login_epoch: std::rc::Rc<()>,
    _status: Option<Task<()>>,
    /// Whether the program of each agent that is here runs, by id: `Ok` it ran when it was asked its version (nothing else is asked of it), `Err` why it did not (it could not be run, or it did
    /// not answer in time). An agent that was not asked has no entry. Asked when the page is shown and again, for the ones that did not run, when it looks again; never twice at once
    /// (`catalogue_ask_runs`). A program that was only seen says `Found` until it has run, and `Installed` once it did (`rows::row_stand`).
    ran: HashMap<String, Result<(), String>>,
    runs_busy: bool,
    _runs: Option<Task<()>>,
    /// What Check learned, by id; and the ids that are being asked now.
    checked: HashMap<String, catalogue::Checked>,
    checked_profile: HashMap<String, Profile>,
    checking: HashMap<String, LoginCheck>,
    queued: VecDeque<(Entry, Option<super::accounts_page::Recovery>)>,
    tasks: HashMap<String, Task<()>>,
    /// The agents whose program says a version that its card knows not to work, by id, with the card's words for it (`known_bad`, A3); and the look
    /// at their programs that is under way.
    bad: HashMap<String, &'static str>,
    _bad: Option<Task<()>>,
    /// The line of an install list that was copied last: the agent's id and the line's place.
    copied: Option<(String, usize)>,
    /// The form of an agent of your own, and what the last try said was wrong with it.
    adding: bool,
    name: Entity<Field>,
    line: Entity<Field>,
    env: Entity<Field>,
    note: Option<String>,
    /// The agent of your own whose Remove was pressed once: a second press removes it.
    sure: Option<String>,
    /// Whether the quiet block behind `Show the command` at the foot of the page is open: it is shut each time the page is opened or another agent is picked.
    command: bool,
    /// The form of a new account of an agent, and what the accounts of the panels said last.
    accounts: account_row::Accounts,
    /// `Find an agent`, the card under the list that reads the official registry when a person opens it.
    pub(in crate::settings_ui) find: find::Find,
    /// `Profiles`, the card of named ways to start an agent: the form of a new one.
    pub(in crate::settings_ui) profiles: profiles_card::Profiles,
    /// What the look at the computer found of each agent (`agents_health::read_all`), by card: read out of the way of the window when the page is opened and
    /// again when a step ends, and empty until the first look is back. The line under a row is judged from it (`health`).
    health: HashMap<crate::vendors::VendorId, crate::agents_health::Found>,
    _health: Option<Task<()>>,
    /// The page of one agent: which agent is picked and what was read for it.
    pub(in crate::settings_ui) agent_page: agent_page::AgentPage,
    /// The fields of the page of an agent that take a typed word (`agent_page::texts`).
    pub(in crate::settings_ui) texts: agent_page::texts::AgentTexts,
    /// What the Thread in front was told to allow for its session, for the frame `Allowed` of the page of its agent.
    pub(in crate::settings_ui) allowed: agent_page::allowed::Told,
    /// A test's own place to look at (a home that it made): the look is then made at once, on the window's thread, at that place, so that what a step does to the files
    /// and the look after it can be tested end to end (`catalogue_look_in`).
    #[cfg(all(test, feature = "offscreen"))]
    health_place: Option<crate::agents_health::Where>,
}

fn field(hint: &'static str, theme: Theme, window: &mut Window, cx: &mut Context<SettingsView>) -> Entity<Field> {
    cx.new(|cx| Field::new(hint, theme, 13.0, window, cx))
}

/// The entries to list, in order: the ones of your own first, then what is here in the order of the first screen (which does not change when
/// a step is taken: an agent that moved when Check or Set up changed how it stood was hard to find again), then what is not installed. What
/// the first screen does not know follows its agents, as the catalogue has them. What is not found is listed only when it is yours (it is
/// yours to put right), or when the config asks for it to open as a thread (`keep`: it was switched on, and the page says that it is not here).
/// This is the list that the dump of the agents says (`agents_stands`); the page of an agent has the nine of the first screen, here or not. Cursor Agent is not in it where its program is the one
/// that Grok's is too (`catalogue::is_folded`: Cursor is Grok Build, and one program is listed once).
fn listed<'a>(entries: &'a [Entry], state_of: &dyn Fn(&Entry) -> State, keep: &dyn Fn(&Entry) -> bool) -> Vec<&'a Entry> {
    let mut shown: Vec<&Entry> =
        entries.iter().filter(|entry| !catalogue::is_folded(entry) && (entry.own || keep(entry) || state_of(entry) != State::NotFound)).collect();
    let place = |entry: &Entry| welcome::Agent::all().iter().copied().position(|agent| agent.title() == entry.name).unwrap_or(usize::MAX);
    // Stable: what is equally placed stays in the order the catalogue has it.
    shown.sort_by_key(|entry| (!entry.own, state_of(entry) == State::NotFound, place(entry)));
    shown
}

impl CataloguePage {
    pub(super) fn new(config: &Config, theme: Theme, window: &mut Window, cx: &mut Context<SettingsView>) -> CataloguePage {
        let mut page = CataloguePage {
            merged: catalogue::Merged::default(),
            seen: HashMap::new(),
            by_shell: HashSet::new(),
            shell_at: None,
            shell_busy: false,
            shell_retry: false,
            looked_at: None,
            #[cfg(all(test, feature = "offscreen"))]
            stood_in: false,
            _shell: None,
            statuses: HashMap::new(),
            newer_checks: HashSet::new(),
            status_at: None,
            status_read: StatusRead::Idle,
            login_epoch: std::rc::Rc::new(()),
            _status: None,
            ran: HashMap::new(),
            runs_busy: false,
            _runs: None,
            checked: HashMap::new(),
            checked_profile: HashMap::new(),
            checking: HashMap::new(),
            queued: VecDeque::new(),
            tasks: HashMap::new(),
            bad: HashMap::new(),
            _bad: None,
            copied: None,
            adding: false,
            name: field(tr!("A name, like My agent"), theme, window, cx),
            line: field(tr!("What runs it, like my-agent --acp"), theme, window, cx),
            env: field(tr!("Variables it reads, like MY_API_KEY (names only)"), theme, window, cx),
            note: None,
            sure: None,
            command: false,
            accounts: account_row::Accounts::new(theme, window, cx),
            find: find::Find::new(theme, window, cx),
            profiles: profiles_card::Profiles::new(theme, window, cx),
            health: HashMap::new(),
            _health: None,
            agent_page: agent_page::AgentPage::default(),
            texts: agent_page::texts::AgentTexts::new(theme, window, cx),
            allowed: agent_page::allowed::Told::default(),
            #[cfg(all(test, feature = "offscreen"))]
            health_place: None,
        };
        page.refresh(config);
        page
    }

    /// The catalogue as the config says it now, how each stands without asking, and what Check learned before.
    fn refresh(&mut self, config: &Config) {
        let merged = catalogue::merged(config);
        for entry in &merged.entries {
            if self.entry(&entry.id).is_some_and(|old| old.command != entry.command) {
                self.ran.remove(&entry.id);
                self.statuses.remove(&entry.id);
                self.bad.remove(&entry.id);
            }
        }
        self.statuses.retain(|id, _| merged.entries.iter().any(|entry| &entry.id == id && !entry.own));
        self.merged = merged;
        let dirs = agents::search_dirs_within();
        self.seen = self.merged.entries.iter().map(|entry| (entry.id.clone(), catalogue::probe(entry, &dirs, &self.by_shell))).collect();
        // A program that is not here has no answer kept for it: the file that is put there next is asked afresh, and not taken for the one that ran.
        rows::forget_what_is_gone(&mut self.ran, &self.seen);
        self.statuses.retain(|id, _| self.seen.get(id).is_some_and(|state| *state != State::NotFound));
        self.checked_profile.clear();
        self.checked = self
            .merged
            .entries
            .iter()
            .filter_map(|entry| catalogue::remembered_for(entry).map(|checked| (entry.id.clone(), checked)))
            .collect();
        if self.sure.as_ref().is_some_and(|id| !self.merged.entries.iter().any(|entry| &entry.id == id)) {
            self.sure = None;
        }
    }

    /// The fields of the form, for the theme to be told of.
    pub(super) fn fields(&self) -> [&Entity<Field>; 3] {
        [&self.name, &self.line, &self.env]
    }

    /// Every field of the page, for the theme to be told of: the form of an agent of your own, the name of a new account, the search of
    /// `Find an agent` and the two of the form of a profile (its model, effort and mode are menus).
    pub(super) fn themed_fields(&self) -> [&Entity<Field>; 7] {
        let [name, when] = self.profiles.fields();
        [&self.name, &self.line, &self.env, &self.accounts.name, &self.find.search, name, when]
    }

    pub(super) fn entry(&self, id: &str) -> Option<&Entry> {
        self.merged.entries.iter().find(|entry| entry.id == id)
    }

    pub(super) fn invalidate_login(&mut self, product: crate::sessions::Product) {
        self.clear_product(product, None);
    }

    pub(super) fn selection_changed(&mut self, product: crate::sessions::Product, selected: Profile) {
        self.clear_product(product, Some(selected));
    }

    fn clear_product(&mut self, product: crate::sessions::Product, selected: Option<Profile>) {
        // The first account snapshot may arrive after the return handshake.
        // Keep only an answer already scoped to the observed selection.
        let entries: Vec<_> = self.merged.entries.iter()
            .filter(|entry| account_row::product_of(entry) == Some(product))
            .cloned()
            .collect();
        for entry in entries {
            if let Some(profile) = selected
                && (self.checking.get(&entry.id).is_some_and(|check| check.selected(profile))
                    || self.checked_profile.get(&entry.id) == Some(&profile))
            {
                continue;
            }
            self.forget_session(&entry);
        }
    }

    fn forget_session(&mut self, entry: &Entry) {
        if let Some(check) = self.checking.get(&entry.id) {
            check.cancel();
        }
        self.newer_checks.insert(entry.id.clone());
        self.statuses.insert(entry.id.clone(), None);
        self.checked.remove(&entry.id);
        self.checked_profile.remove(&entry.id);
        catalogue::forget_login(entry);
    }

    pub(super) fn account_program(&self, product: crate::sessions::Product) -> &[String] {
        self.merged.entries.iter()
            .find(|entry| !entry.own && account_row::product_of(entry) == Some(product))
            .map_or(&[], |entry| entry.command.as_slice())
    }

    /// What it takes to ask the agent of `product` one thing out of the way of the window: the words of its command and how it is started, from the entry a Thread starts it by (the
    /// built-in one before an agent of your own with the same name). The reason in a line where the list has none for it or its program is not found.
    pub(super) fn launch_for(&self, product: crate::sessions::Product) -> Result<(Vec<String>, catalogue::Launch), String> {
        let entry = self.merged.entries.iter().filter(|entry| account_row::product_of(entry) == Some(product)).min_by_key(|entry| entry.own);
        let entry = entry.ok_or_else(|| tr!("it is not in the list of agents").to_string())?;
        Ok((entry.command.clone(), catalogue::launch_of(entry, &crate::agents::search_dirs_within(), &self.by_shell)?))
    }
}

fn status_command(program: &std::path::Path, args: &[&str]) -> (crate::firstrun::Ran, String) {
    crate::firstrun::run_said(program, args, std::time::Duration::from_secs(8))
}

impl SettingsView {
    pub(super) fn catalogue_incompatible(&self, id: &str) -> bool {
        self.catalogue.bad.contains_key(id)
    }

    pub(super) fn catalogue_retry_discovery(&mut self, id: &str, cx: &mut Context<Self>) {
        self.catalogue.ran.remove(id);
        // An installation can finish while the first search is still running.
        self.catalogue.shell_at = None;
        self.catalogue.shell_retry = self.catalogue.shell_busy;
        self.catalogue_look_again(cx);
    }

    /// The page is opened: the catalogue is read again, the person's shell is asked once for programs that only it knows, and
    /// each agent that a sign-in was started for is asked again, silently.
    pub(super) fn catalogue_open(&mut self, cx: &mut Context<Self>) {
        // A test's own list is the truth of that test: what this computer has installed must not replace it, or a door of the page passes only on
        // a computer that has the agent it names (a clean one drew `Get Codex` where the test pressed Starts).
        #[cfg(all(test, feature = "offscreen"))]
        let tests_own = self.catalogue.stood_in;
        #[cfg(not(all(test, feature = "offscreen")))]
        let tests_own = false;
        if !tests_own {
            self.catalogue_refresh();
        }
        self.catalogue.looked_at = Some(std::time::Instant::now());
        self.catalogue.accounts.base = crate::accounts::accounts_dir();
        self.setup_forget();
        self.catalogue.sure = None;
        self.catalogue.copied = None;
        self.catalogue.command = false;
        self.catalogue_ask_shell(cx);
        let returning = SIGNING.lock().map(|mut pending| {
            crate::agent_page::login::returning(&mut *pending, self.front.as_ref().map(|front| &front.root), |(entry, _)| {
                self.catalogue.entry(&entry.id) == Some(entry)
            })
        }).unwrap_or_default();
        for (entry, _) in &returning {
            self.catalogue.forget_session(entry);
        }
        self.catalogue_ask_status(!returning.is_empty(), cx);
        self.catalogue_ask_runs(cx);
        self.catalogue_ask_bad(cx);
        self.catalogue_ask_health(cx);
        self.heard_ask(cx);
        self.fetch_watch(cx);
        for (entry, login) in returning {
            self.catalogue_check_for(&entry.id, None, login, cx);
        }
        cx.notify();
    }

    /// The Agents page, scrolled to the list, with the form of an agent of your own open and the keyboard in its name: what the
    /// palette's Add a Chat Agent asks for.
    pub fn show_chat_agents(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.go(Page::Agents, window, cx);
        // The form is on the page for every agent: not on an agent's own page, which has no such form.
        self.agent_page_pick_everyone(window, cx);
        // The form is in the fold, More: it is open, or the keyboard would be sent to a field that is not drawn.
        self.open_more();
        self.catalogue_open_form(window, cx);
        // The form is far under the list of agents, in the fold: the page is taken to the name that has the keyboard.
        self.bring_into_sight(Page::Agents, "catalogue-add-name");
    }

    /// The Agents page, where every agent that Cursio knows of the first screen is in the list at the left, the ones that are not installed too, each with the line that installs
    /// it: what the last line of the Thread's list of agents, `Add an agent…`, asks for (`build162_agent_list_plain`; the Thread's list has only the agents that are here and that
    /// Cursio has a card for, and this page is where the rest of the catalogue lives). Nothing is installed or run.
    pub fn show_agent_catalogue(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.go(Page::Agents, window, cx);
    }

    /// The file says this now: a new agent is in the list, one that was taken out is not.
    pub(super) fn catalogue_refresh(&mut self) {
        self.catalogue.refresh(&self.config);
        // A shell discovery or a focus change can reload the process cache
        // without changing the account snapshot. That cache is default-only.
        let scoped: Vec<_> = self.catalogue_entries().iter()
            .filter(|entry| self.catalogue.checked.contains_key(&entry.id) || self.catalogue.statuses.get(&entry.id) == Some(&Some(true)))
            .filter(|entry| self.login_folder(entry).is_some())
            .map(|entry| entry.id.clone())
            .collect();
        for id in scoped {
            self.catalogue.checked.remove(&id);
            self.catalogue.statuses.insert(id, None);
        }
    }

    /// The agents of the catalogue as the Agents page has them now, for a page that offers some of them too (the chips of the form of an
    /// Automation, `schedule_agents`); how each stands is `catalogue_state`.
    pub(super) fn catalogue_entries(&self) -> &[Entry] {
        &self.catalogue.merged.entries
    }

    /// A test's page, whose last look at what is installed was long ago: the next end of a command makes one (`look_due`), where one a moment ago would have stopped it.
    #[cfg(all(test, feature = "offscreen"))]
    pub(super) fn catalogue_looked_long_ago(&mut self) {
        self.catalogue.looked_at = None;
    }

    /// A test's list: these agents, each in the state given, whatever this computer has. The person's shell is not asked for more (what it
    /// found would replace the list), and no Check is under way.
    #[cfg(all(test, feature = "offscreen"))]
    pub(super) fn catalogue_stand_in(&mut self, agents: Vec<(Entry, State)>) {
        let page = &mut self.catalogue;
        page.stood_in = true;
        page._shell = None;
        page.shell_busy = false;
        page._status = None;
        page.status_read = StatusRead::Idle;
        page.status_at = None;
        page.statuses.clear();
        page._runs = None;
        page.runs_busy = false;
        page.ran.clear();
        page.seen = agents.iter().map(|(entry, state)| (entry.id.clone(), state.clone())).collect();
        page.checked.clear();
        page.checking.clear();
        page.merged = catalogue::Merged { entries: agents.into_iter().map(|(entry, _)| entry).collect(), problems: Vec::new() };
    }

    /// Asks the person's shell, out of the way of the window, which of the programs that the folders do not have it has (what version managers make of a PATH). It is asked again
    /// each time the page looks again (`catalogue_look_again`), for an install in a pane may have made a program known to that shell only; never twice at once, and not within
    /// `SHELL_AGAIN` of its last answer, for a login shell reads every startup file the person has. What it answers replaces what it answered before, so that a program that was taken
    /// away is no longer said to be here, unless it was not done in time (asked twice, the second time with half a minute): then what it said before is kept and the silence is no word of
    /// an agent that was removed. A scripted run says that only its own PATH counts, and then the shell is not asked; a test that did ask once asks no more.
    fn catalogue_ask_shell(&mut self, cx: &mut Context<Self>) {
        #[cfg(all(test, feature = "offscreen"))]
        if self.catalogue.stood_in {
            return;
        }
        if self.catalogue.shell_busy || (cfg!(test) && self.catalogue.shell_at.is_some()) || !shell_due(self.catalogue.shell_at, std::time::Instant::now()) {
            return;
        }
        if std::env::var_os("CURSIO_PATH_ONLY").is_some_and(|value| !value.is_empty()) {
            return;
        }
        // What the folders do not have: a name that the shell found before is asked again, and one that is gone from it is gone from the list.
        let dirs = agents::search_dirs_within();
        let before: HashMap<_, _> = self.catalogue.merged.entries.iter()
            .filter(|entry| self.catalogue.by_shell.contains(&entry.needs))
            .map(|entry| (entry.id.clone(), agents::find(&entry.needs, &dirs)))
            .collect();
        let wanted: HashSet<String> = self
            .catalogue
            .merged
            .entries
            .iter()
            .filter(|entry| self.catalogue.by_shell.contains(&entry.needs)
                || catalogue::probe(entry, &dirs, &HashSet::new()) == State::NotFound)
            .map(|entry| entry.needs.clone())
            .collect();
        let wanted: Vec<String> = wanted.into_iter().collect();
        self.catalogue.shell_busy = true;
        self.catalogue._shell = Some(cx.spawn(async move |this, cx| {
            let has = cx.background_executor().spawn(async move { agents::ask_login_shell_patiently(&wanted) }).await;
            let _ = this.update(cx, |this, cx| {
                this.catalogue.shell_busy = false;
                if std::mem::take(&mut this.catalogue.shell_retry) {
                    this.catalogue_ask_shell(cx);
                    return;
                }
                this.catalogue.shell_at = Some(std::time::Instant::now());
                // A shell that was not done in time, twice, is no word that its programs are gone: what it said before stays, with what it said now added.
                let found = has.over(&this.catalogue.by_shell);
                let dirs = agents::search_dirs_within();
                let mut changed = found != this.catalogue.by_shell;
                for entry in &this.catalogue.merged.entries {
                    let seen = catalogue::probe(entry, &dirs, &found);
                    let moved = before.get(&entry.id).is_some_and(|was| *was != agents::find(&entry.needs, &dirs));
                    if moved || this.catalogue.seen.get(&entry.id) != Some(&seen) {
                        this.catalogue.ran.remove(&entry.id);
                        this.catalogue.statuses.remove(&entry.id);
                        this.catalogue.bad.remove(&entry.id);
                        catalogue::forget_login(entry);
                        changed = true;
                    }
                }
                if changed {
                    this.catalogue.by_shell = found;
                    this.catalogue_refresh();
                    this.catalogue.status_at = None;
                    this.catalogue_ask_status(false, cx);
                    this.catalogue_ask_runs(cx);
                    cx.notify();
                }
            });
        }));
    }

    /// The computer is looked at again for what is installed: the folders, the person's shell for what only it knows, and the files that each agent's facts are read from. The page does it
    /// whenever it is shown (`catalogue_open`), when the window gets the focus back (`catalogue_back`) and when a command ends in a pane while it is open (`catalogue_command_ended`),
    /// so that the line that says `Not installed` is true after the install that the person just ran. Nothing is run but the shell's own look for a name.
    pub(super) fn catalogue_look_again(&mut self, cx: &mut Context<Self>) {
        // A test's own list is the truth of that test, as when the page is opened.
        #[cfg(all(test, feature = "offscreen"))]
        let tests_own = self.catalogue.stood_in;
        #[cfg(not(all(test, feature = "offscreen")))]
        let tests_own = false;
        if !tests_own {
            self.catalogue_refresh();
        }
        self.catalogue.looked_at = Some(std::time::Instant::now());
        self.catalogue_ask_shell(cx);
        self.catalogue_ask_status(true, cx);
        self.catalogue_ask_runs(cx);
        self.catalogue_ask_health(cx);
        cx.notify();
    }

    /// A command ended in one of the panes of the window (the shell's own word, `OSC 133;D`): when the Agents page is the one that is open, it looks again, unless it just did (a run of
    /// short commands is one look).
    pub fn catalogue_command_ended(&mut self, cx: &mut Context<Self>) {
        if self.page == Page::Agents && look_due(self.catalogue.looked_at, std::time::Instant::now()) {
            self.catalogue_look_again(cx);
        }
    }

    /// How an agent stands: what Check learned of it while its program is still here, else what the look at the files said. Over that stands what the agent's own status command said of
    /// the sign-in (`statuses`): an agent that says it is signed in is ready where it was only found or Check took it for one that wants a sign-in (it lists its ways whether or not the
    /// person is signed in), and one that says it is not wants the sign-in where it was found or ready.
    pub(super) fn catalogue_state(&self, id: &str) -> State {
        let state = rows::state_of_program(self.catalogue.seen.get(id), self.catalogue.checked.get(id).map(|checked| &checked.state), self.catalogue.ran.get(id));
        match (&state, self.catalogue.statuses.get(id).copied().flatten()) {
            (State::Found | State::NeedsSignIn, Some(true)) => State::Ready,
            (State::Found | State::Ready, Some(false)) => State::NeedsSignIn,
            _ => state,
        }
    }

    /// What the agent's own status command said of the sign-in, when it was asked: Some(Some(true)) signed in, Some(Some(false)) not, Some(None) it said nothing that the card reads, None
    /// not asked (the card has no such command, or the answer is not back yet).
    pub(super) fn catalogue_status_of(&self, id: &str) -> Option<Option<bool>> {
        self.catalogue.statuses.get(id).copied()
    }

    /// Asks each agent that is here, and whose card names how the words of its status command are read, whether it is signed in: the program is run with that one command, within
    /// a few seconds and out of the way of the window (`firstrun::ask_signed_in`: a file or a variable of the card that says yes is enough and nothing is run then; nothing of what the
    /// program printed is kept but the answer). Never twice at once, and not within `SHELL_AGAIN` of the last answer unless `now` (a command that just ended, the window back in front:
    /// the person may have signed in). A test starts nothing: it says what the commands would have said (`catalogue_told_status`).
    pub(super) fn catalogue_ask_status(&mut self, now: bool, cx: &mut Context<Self>) {
        if cfg!(test) {
            return;
        }
        self.catalogue_spawn_status(now, cx);
    }

    fn catalogue_spawn_status(&mut self, now: bool, cx: &mut Context<Self>) {
        if now {
            // A terminal command may have expired or replaced the login
            // while the preceding status command was still running.
            self.catalogue.login_epoch = std::rc::Rc::new(());
            self.catalogue.statuses.clear();
        }
        if !self.catalogue.status_read.request(now) || !(now || shell_due(self.catalogue.status_at, std::time::Instant::now())) {
            return;
        }
        let dirs = agents::search_dirs_within();
        let asks: Vec<_> = self
            .catalogue
            .merged
            .entries
            .iter()
            .filter(|entry| !entry.own && self.catalogue.seen.get(&entry.id).is_some_and(|seen| *seen != State::NotFound))
            .filter_map(|entry| {
                let spec = crate::vendors::by_name(&entry.name)?.spec();
                if self.config.program_of(spec.key).is_some_and(|line| catalogue::program_words(line).is_ok()) {
                    return None;
                }
                let check = spec.first_screen.signed_in;
                let program = agents::find(spec.tui_binary, &dirs)?;
                (check.command.is_some() && check.reads != crate::vendors::first_hour::Reads::ExitCode).then(|| (entry.id.clone(), welcome::Agent::from(spec.id), program, account_row::product_of(entry)))
            })
            .collect();
        self.catalogue.statuses.retain(|id, _| asks.iter().any(|(asked, ..)| asked == id));
        if asks.is_empty() {
            return;
        }
        self.catalogue.newer_checks.clear();
        self.catalogue.status_read = StatusRead::Running;
        let base = self.accounts_base();
        let project = self.front.as_ref().map(|front| front.root.clone());
        let asked_in = project.clone();
        self.catalogue._status = Some(cx.spawn(async move |this, cx| {
            // A few at a time: an agent whose command hangs holds its own place for its time and not the commands of the agents behind it.
            let said = cx
                .background_executor()
                .spawn(async move {
                    crate::firstrun::asked_a_few_at_a_time(asks, |(id, agent, program, product)| {
                        // This command inherits the default environment. It cannot
                        // report on a profile selected for a different launch.
                        let managed = || product.is_some_and(|of| !crate::accounts::profile_matches(&base, of, project.as_deref(), None));
                        let answer = if managed() { None } else {
                            live_status(&program, &crate::firstrun::check_of(agent), status_command)
                        };
                        (id, program, managed(), answer)
                    })
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if !this.catalogue.status_read.complete()
                    || this.front.as_ref().map(|front| &front.root) != asked_in.as_ref()
                {
                    this.catalogue_spawn_status(true, cx);
                    return;
                }
                let dirs = agents::search_dirs_within();
                let said = said.into_iter()
                    .filter(|(id, ..)| !this.catalogue.newer_checks.contains(id))
                    .map(|(id, program, managed, answer)| {
                    let present = this.catalogue.entry(&id)
                        .filter(|entry| !entry.own && this.catalogue.seen.get(&entry.id).is_some_and(|state| *state != State::NotFound))
                        .and_then(|entry| crate::vendors::by_name(&entry.name))
                        .filter(|card| !this.config.program_of(card.spec().key).is_some_and(|line| catalogue::program_words(line).is_ok()))
                        .and_then(|card| agents::find(card.spec().tui_binary, &dirs));
                    (id, current_status(&program, present.as_deref(), managed, answer))
                }).collect();
                this.catalogue.status_at = Some(std::time::Instant::now());
                this.catalogue_status_told(said, cx);
            });
        }));
    }

    /// What the commands said arrives: what changed is drawn again.
    fn catalogue_status_told(&mut self, said: Vec<(String, Option<bool>)>, cx: &mut Context<Self>) {
        let mut changed = false;
        for (id, says) in said {
            let Some(entry) = self.catalogue.entry(&id) else { continue };
            if crate::vendors::by_name(&entry.name).is_some_and(|card| self.config.program_of(card.spec().key).is_some_and(|line| catalogue::program_words(line).is_ok())) {
                continue;
            }
            // A background success cannot finish a pending Check, even if
            // the selected program subsequently times out or is replaced.
            if says == Some(true) && self.catalogue_busy(&id) {
                continue;
            }
            // A default CLI must not undo the selected adapter's refusal.
            // A fresh scoped Check or a return from Sign in clears it.
            if self.catalogue.checked.get(&id).is_some_and(crate::agent_page::login::refused) {
                changed |= self.catalogue.statuses.insert(id, Some(false)) != Some(Some(false));
                continue;
            }
            // A live refusal or a lost answer cannot renew an old login.
            if self.catalogue.checked.get(&id).is_some_and(|old| match &old.state {
                State::Ready => says != Some(true),
                State::NeedsSignIn => says != Some(false),
                _ => false,
            }) {
                catalogue::forget_login(entry);
                self.catalogue.checked_profile.remove(&id);
                self.catalogue.checked.remove(&id);
                changed = true;
            }
            changed |= self.catalogue.statuses.insert(id, says) != Some(says);
        }
        if changed {
            self.agent_page_ask(cx);
            cx.notify();
        }
    }

    /// A test's page, told what the status commands said of these agents (by id).
    #[cfg(all(test, feature = "offscreen"))]
    pub(super) fn catalogue_told_status(&mut self, said: Vec<(String, Option<bool>)>, cx: &mut Context<Self>) {
        self.catalogue_status_told(said, cx);
    }

    /// A test's page, told what the programs said when they were asked their version (by id): `Ok` where one ran, and the reason where one did not.
    #[cfg(all(test, feature = "offscreen"))]
    pub(super) fn catalogue_told_runs(&mut self, ran: Vec<(String, Result<(), String>)>, cx: &mut Context<Self>) {
        self.catalogue_runs_told(ran, cx);
    }

    /// Whether the program of this agent has been run and ran: when it was asked its version, or when Check talked to it. `Installed` is true of such a program, and of one that was only seen the
    /// page says `Found` (`rows::run_stand`).
    pub(super) fn catalogue_has_run(&self, id: &str) -> bool {
        rows::has_run(self.catalogue.ran.get(id), self.catalogue.checked.contains_key(id))
    }

    /// Why the program of this agent did not run when it was asked its version, where it did not: it could not be run, or it did not answer in time, as a line that starts with a capital. None where
    /// it ran and where it was not asked, and where Check has answered since: that is the later word, and it stands over this one.
    pub(super) fn catalogue_run_failed(&self, id: &str) -> Option<String> {
        match self.catalogue.ran.get(id) {
            Some(Err(why)) if !self.catalogue.checked.contains_key(id) => Some(crate::thread_states::capitalised(why)),
            _ => None,
        }
    }

    /// Runs each agent that is here and has not run yet (or did not the last time) for its version, and for nothing else: within five seconds each, a few at a time, out of the way of the window
    /// (`firstrun::runs`), so that a program that hangs holds up nothing but its own answer and the page never waits for one. Never twice at once. A test starts nothing: it hands the page's own
    /// function the answers (`rows::state_of_program`).
    pub(super) fn catalogue_ask_runs(&mut self, cx: &mut Context<Self>) {
        if cfg!(test) {
            return;
        }
        self.catalogue_spawn_runs(cx);
    }

    fn catalogue_spawn_runs(&mut self, cx: &mut Context<Self>) {
        if self.catalogue.runs_busy {
            return;
        }
        let dirs = agents::search_dirs_within();
        let asks: Vec<(String, Option<&'static [&'static str]>, std::path::PathBuf)> = self
            .catalogue
            .merged
            .entries
            .iter()
            .filter(|entry| !entry.own && !self.catalogue_has_run(&entry.id) && self.catalogue.seen.get(&entry.id).is_some_and(|seen| *seen != State::NotFound))
            .filter_map(|entry| {
                let spec = crate::vendors::by_name(&entry.name)?.spec();
                // It is the card's own program that is asked its version. The program that the person said (`[agent_program]`) is another file, and what the card's says is no word for it:
                // Check is what talks to that one.
                if self.config.program_of(spec.key).is_some() {
                    return None;
                }
                let program = agents::find(spec.tui_binary, &dirs)?;
                Some((entry.id.clone(), spec.version_args, program))
            })
            .collect();
        if asks.is_empty() {
            return;
        }
        self.catalogue.runs_busy = true;
        self.catalogue._runs = Some(cx.spawn(async move |this, cx| {
            let ran = cx
                .background_executor()
                .spawn(async move {
                    crate::firstrun::asked_a_few_at_a_time(asks, |(id, version_args, program)| {
                        let said = crate::firstrun::runs(version_args, &program).map(|_| ());
                        (id, program, said)
                    })
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.catalogue.runs_busy = false;
                // An answer is for the file that was asked, in the seconds it took: a program that is gone or replaced since is not the one that ran.
                let dirs = agents::search_dirs_within();
                let ran = rows::answers_for_the_file_that_is_there(ran, &|id| {
                    let card = crate::vendors::by_name(&this.catalogue.entry(id)?.name)?;
                    if this.config.program_of(card.spec().key).is_some_and(|line| catalogue::program_words(line).is_ok()) {
                        return None;
                    }
                    agents::find(card.spec().tui_binary, &dirs)
                });
                this.catalogue_runs_told(ran, cx);
            });
        }));
    }

    /// What the programs said when they were asked their version arrives: what changed is drawn again.
    fn catalogue_runs_told(&mut self, ran: Vec<(String, Result<(), String>)>, cx: &mut Context<Self>) {
        let mut changed = false;
        for (id, said) in ran {
            changed |= self.catalogue.ran.insert(id, said.clone()) != Some(said);
        }
        if changed {
            self.agent_page_ask(cx);
            cx.notify();
        }
    }

    /// Whether the agent is the one a new Thread starts with: the project's own choice where `This project` is chosen.
    fn catalogue_is_default(&self, entry: &Entry) -> bool {
        let view = self.shown();
        catalogue::is_default(entry, view.default_chat_agent.as_deref())
    }

    // ---- what the buttons do ---------------------------------------------------------------------

    /// Check: the agent is run for a handshake, in the background, and ended. Only when this is pressed (and for an agent that
    /// was signed in to through Cursio, when the page is next opened). Concurrent background checks are capped at
    /// `MOST_CONCURRENT_CHECKS`.
    pub(super) fn catalogue_check(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(entry) = self.catalogue.entry(id) else { return };
        self.catalogue_check_for(id, None, self.login_target(entry), cx);
    }

    pub(super) fn catalogue_check_account(&mut self, id: &str, recovery: super::accounts_page::Recovery, cx: &mut Context<Self>) {
        let Some(entry) = self.catalogue.entry(id) else { return };
        self.catalogue_check_for(id, Some(recovery), self.login_target(entry), cx);
    }

    fn login_target(&self, entry: &Entry) -> LoginCheck {
        let project = self.front.as_ref().map(|front| front.root.clone());
        LoginCheck::new(project, self.login_folder(entry))
    }

    fn login_folder(&self, entry: &Entry) -> Option<std::path::PathBuf> {
        let project = self.front.as_ref().map(|front| front.root.as_path());
        let product = account_row::product_of(entry)?;
        crate::accounts::active_env_kept(&self.accounts_base(), product, project).map(|(_, dir)| dir)
    }

    fn catalogue_check_for(
        &mut self, id: &str, recovery: Option<super::accounts_page::Recovery>, login: LoginCheck, cx: &mut Context<Self>,
    ) {
        let Some(entry) = self.catalogue.entry(id).cloned() else { return };
        if entry.kind != catalogue::Kind::Acp || self.catalogue.seen.get(id) == Some(&State::NotFound)
            || self.catalogue.checking.get(id).is_some_and(LoginCheck::current)
        {
            return;
        }
        // A cancelled recheck cannot leave a previous Ready on the card or
        // in the process cache used by the next launch.
        if self.catalogue.checked.get(id).is_some_and(|checked| checked.state == State::Ready)
            || self.catalogue.statuses.get(id) == Some(&Some(true))
        {
            self.catalogue.forget_session(&entry);
        }
        self.catalogue.newer_checks.insert(id.to_owned());
        self.catalogue.checking.insert(id.to_string(), login);
        self.catalogue.queued.retain(|(old, _)| old.id != id);
        if self.catalogue.tasks.len() >= MOST_CONCURRENT_CHECKS || self.catalogue.tasks.contains_key(id) {
            self.catalogue.queued.push_back((entry, recovery));
            cx.notify();
            return;
        }
        self.catalogue_spawn_check(entry, recovery, cx);
    }

    fn catalogue_spawn_check(&mut self, entry: Entry, recovery: Option<super::accounts_page::Recovery>, cx: &mut Context<Self>) {
        let id = entry.id.clone();
        let Some(login_check) = self.catalogue.checking.get(&id).cloned() else { return };
        let by_shell = self.catalogue.by_shell.clone();
        // A custom adapter may use a different installation. Only ask
        // the built-in CLI on an explicit check of its default login.
        let card = crate::vendors::by_name(&entry.name).map(|vendor| vendor.spec())
            .filter(|spec| !entry.own && self.config.program_of(spec.key).is_none_or(|line| catalogue::program_words(line).is_err()))
            .map(|spec| (spec.tui_binary, spec.first_screen.signed_in));
        let own = id.clone();
        let started = self.catalogue.login_epoch.clone();
        let base = self.accounts_base();
        let product = account_row::product_of(&entry);
        let project = login_check.project.clone();
        let asked_in = project.clone();
        let task = cx.spawn(async move |this, cx| {
            let checked = cx
                .background_executor()
                .spawn({
                    let entry = entry.clone();
                    async move {
                        // The folders that programs are looked for in are named, and a sign of the agent on this Mac is looked for, here and not on the thread that draws the window: a home or a folder
                        // on a share that is gone holds each look for half a minute and more, and the press that began this check must not wait for it.
                        if !login_check.current() {
                            return None;
                        }
                        let dirs = agents::search_dirs();
                        let profile = product.and_then(|of| crate::accounts::active_env_for_in(&base, of, project.as_deref(), 0));
                        let folder = profile.as_ref().map(|(_, dir)| dir.as_path());
                        let matches = || login_check.accepts(folder)
                            && recovery.as_ref().is_none_or(|row| row.matches(&base, product, folder))
                            && product.is_none_or(|of| {
                                crate::accounts::profile_matches(&base, of, project.as_deref(), folder)
                            });
                        if !matches() {
                            return None;
                        }
                        use crate::agent_page::login::Login;
                        let command = card.filter(|(_, check)| profile.is_none() && check.command.is_some());
                        let cli = std::cell::OnceCell::new();
                        let login = Login::probe(command, |(binary, check)| {
                            let path = agents::find(binary, &dirs)?;
                            cli.set((binary, Program::at(&path)?)).ok()?;
                            live_status(&path, &check, status_command)
                        });
                        if !matches() {
                            return None;
                        }
                        let asked = std::cell::OnceCell::new();
                        // A file can outlive a logout. Only the live probe
                        // or the selected adapter may confirm this check.
                        // A shell function has no local executable identity.
                        // Leave it available for an interactive launch only.
                        let direct = HashSet::new();
                        let mut checked = catalogue::check(&entry, &dirs, &by_shell, false, &|launch| {
                            asked.get_or_init(|| Program::at(&launch.program));
                            crate::agent_page::setup::check_local(
                                launch.launcher.is_some() || catalogue::launch_of(&entry, &dirs, &direct).is_err(),
                                || catalogue::Reply::Unstarted(tr!("Select a local agent program to check it.").to_string()),
                                || catalogue::talk_in(launch, launch.within(), profile.as_ref().map(|(key, dir)| (*key, dir.as_path()))),
                            )
                        });
                        if let Some(file) = asked.into_inner() {
                            let now = catalogue::launch_of(&entry, &agents::search_dirs(), &by_shell).ok()?;
                            if !file.is_some_and(|was| was.still_at(&now.program)) {
                                return None;
                            }
                        }
                        if let Some((binary, original)) = cli.into_inner() {
                            let latest = agents::find(binary, &agents::search_dirs())?;
                            if !original.still_at(&latest) {
                                return None;
                            }
                        }
                        let status = login.resolve(&mut checked);
                        matches().then_some((checked, profile.is_none(), status, recovery))
                    }
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                let still_waiting = !this.catalogue.queued.iter().any(|(next, _)| next.id == own);
                if still_waiting
                    && let Some(check) = this.catalogue.checking.remove(&own)
                    && let Some((checked, default_login, status, recovery)) = checked
                    && recovery.as_ref().is_none_or(|row| row.pending(this))
                    && this.front.as_ref().map(|front| &front.root) == asked_in.as_ref()
                    && this.catalogue.entry(&own) == Some(&entry)
                    && this.catalogue.seen.get(&own).is_some_and(|seen| *seen != State::NotFound)
                    && std::rc::Rc::ptr_eq(&started, &this.catalogue.login_epoch)
                    && check.accepts(this.login_folder(&entry).as_deref())
                {
                    // An older status must not override this scoped handshake.
                    this.catalogue.newer_checks.insert(own.clone());
                    this.catalogue.statuses.remove(&own);
                    if let Some(answer) = status {
                        this.catalogue.statuses.insert(own.clone(), answer);
                    }
                    if default_login {
                        catalogue::remember(&entry, &checked);
                    }
                    this.catalogue.checked_profile.insert(own.clone(), check.identity);
                    this.catalogue.checked.insert(own.clone(), checked);
                    this.agent_page_ask(cx);
                }
                this.catalogue.tasks.remove(&own);
                // A retry can wait behind its own cancelled worker. Keep the
                // concurrency limit and never run two probes for the same id.
                while this.catalogue.tasks.len() < MOST_CONCURRENT_CHECKS {
                    let Some(at) = this.catalogue.queued.iter().position(|(next, _)| !this.catalogue.tasks.contains_key(&next.id)) else { break };
                    let Some((next, recovery)) = this.catalogue.queued.remove(at) else { break };
                    if this.catalogue.entry(&next.id) == Some(&next)
                        && this.catalogue.checking.get(&next.id).is_some_and(|check| {
                            check.current() && check.project.as_ref() == this.front.as_ref().map(|front| &front.root)
                        })
                    {
                        this.catalogue_spawn_check(next, recovery, cx);
                    } else {
                        this.catalogue.checking.remove(&next.id);
                    }
                }
                cx.notify();
            });
        });
        self.catalogue.tasks.insert(id, task);
        cx.notify();
    }

    /// Start chat: a tab, in the folder of the one that is open, which runs the chat with the agent.
    fn catalogue_start(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.catalogue_state(id) != State::NotFound && let Some(entry) = self.catalogue.entry(id) {
            cx.emit(SettingsEvent::StartChat(entry.start_line_with_starts(&self.config)));
        }
    }

    /// Sign in: the chat is started with the way that is gone through at a terminal, which is the same route as the chat's own
    /// question (the agent's program runs there, interactively, and the chat goes on when it ends well).
    fn catalogue_sign_in(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.catalogue_state(id) == State::NotFound {
            return;
        }
        let ways = self.catalogue.checked.get(id).map(|checked| checked.ways.as_slice()).unwrap_or_default();
        let Some(entry) = self.catalogue.entry(id) else { return };
        let line = entry.sign_in_line(crate::agent_page::login::terminal_method(ways));
        let entry = entry.clone();
        let login = self.login_target(&entry);
        if let Ok(mut signing) = SIGNING.lock() {
            signing.retain(|((known, _), folder)| known.id != id || *folder != login.project);
            let project = login.project.clone();
            signing.push(((entry.clone(), login), project));
        }
        self.catalogue.forget_session(&entry);
        cx.emit(SettingsEvent::StartChat(line));
    }

    /// A press on `Show the command` at the foot of the page of an agent: the quiet block behind it is shown, or put away.
    fn catalogue_toggle_command(&mut self, cx: &mut Context<Self>) {
        self.catalogue.command = !self.catalogue.command;
        cx.notify();
    }

    /// The line of an install list is put on the clipboard.
    fn catalogue_copy(&mut self, id: &str, at: usize, cx: &mut Context<Self>) {
        let Some(hint) = self.catalogue.entry(id).and_then(|entry| entry.how_to_install.get(at)) else { return };
        cx.write_to_clipboard(ClipboardItem::new_string(hint.command.clone()));
        self.catalogue.copied = Some((id.to_string(), at));
        cx.notify();
    }

    /// The line of an install list is typed into a new shell in a new tab, and not run: Return is the person's.
    fn catalogue_run(&mut self, id: &str, at: usize, cx: &mut Context<Self>) {
        if let Some(hint) = self.catalogue.entry(id).and_then(|entry| entry.how_to_install.get(at)) {
            cx.emit(SettingsEvent::TypeInNewTab(hint.command.clone()));
        }
    }

    /// Remove takes two presses: the first says what it will do.
    fn catalogue_remove(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.catalogue.sure.as_deref() == Some(id) {
            self.catalogue.sure = None;
            if let Some(name) = self.catalogue.entry(id).map(|entry| entry.name.clone()) {
                self.config
                    .own_acp
                    .retain(|one| !one.name.eq_ignore_ascii_case(&name) && catalogue::slug(&one.name) != id);
                self.catalogue_refresh();
                self.pick(Pick::ForgetAcpAgent(name), cx);
            }
        } else {
            self.catalogue.sure = Some(id.to_string());
        }
        cx.notify();
    }

    // ---- the form of an agent of your own --------------------------------------------------------

    fn catalogue_form_texts(&self, cx: &App) -> (String, String, String) {
        let text = |field: &Entity<Field>| field.read(cx).text().trim().to_string();
        (text(&self.catalogue.name), text(&self.catalogue.line), text(&self.catalogue.env))
    }

    /// What is wrong with the form as it stands, in a line, or nothing when it can be added. The words that say that something
    /// is not given yet are for a try to add, and not for someone who is still typing.
    fn catalogue_form_problem(&self, cx: &App) -> Option<String> {
        let (name, line, env) = self.catalogue_form_texts(cx);
        catalogue::from_form(&name, &line, &env, &self.catalogue.merged.entries).err()
    }

    fn catalogue_open_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.catalogue.adding = true;
        self.catalogue.note = None;
        let focus = self.catalogue.name.read(cx).focus.clone();
        window.focus(&focus, cx);
        cx.notify();
    }

    fn catalogue_close_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.catalogue.adding = false;
        self.catalogue.note = None;
        for field in self.catalogue.fields() {
            field.update(cx, |field, cx| field.clear(window, cx));
        }
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Add: what was typed is checked word by word, and only what is right is written to the config, as an `[[acp_agent]]`.
    pub(super) fn catalogue_submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.agent_texts_has_keyboard(window, cx) {
            self.agent_texts_submit(window, cx);
            return;
        }
        if self.account_has_keyboard(window, cx) {
            self.account_submit(window, cx);
            return;
        }
        // Return in the search of `Find an agent` is nothing: only the form's own Add saves, and a row's Add only fills the form.
        if self.find_has_keyboard(window, cx) {
            return;
        }
        if self.profile_has_keyboard(window, cx) {
            self.profile_submit(window, cx);
            return;
        }
        let (name, line, env) = self.catalogue_form_texts(cx);
        match catalogue::from_form(&name, &line, &env, &self.catalogue.merged.entries) {
            Err(why) => {
                self.catalogue.note = Some(why);
                cx.notify();
            }
            Ok(own) => {
                self.catalogue_close_form(window, cx);
                self.config.own_acp.push(own.clone());
                self.catalogue_refresh();
                self.pick(Pick::AddAcpAgent { name: own.name, command: own.command, args: own.args, env: own.env }, cx);
            }
        }
    }

    /// Whether the keyboard is in a field of the form.
    pub(super) fn catalogue_has_keyboard(&self, window: &Window, cx: &App) -> bool {
        self.agent_texts_has_keyboard(window, cx)
            || self.account_has_keyboard(window, cx)
            || self.find_has_keyboard(window, cx)
            || self.profile_has_keyboard(window, cx)
            || self.catalogue.adding && self.catalogue.fields().into_iter().any(|field| field.read(cx).focus.is_focused(window))
    }

    /// Escape in a field of the form empties it; with nothing in it, it is for the settings.
    pub(super) fn catalogue_escape(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.agent_texts_has_keyboard(window, cx) {
            return self.agent_texts_escape(window, cx);
        }
        if self.account_has_keyboard(window, cx) {
            return self.account_escape(window, cx);
        }
        if self.find_has_keyboard(window, cx) {
            return self.find_escape(window, cx);
        }
        if self.profile_has_keyboard(window, cx) {
            return self.profile_escape(window, cx);
        }
        let typed = self.catalogue.fields().into_iter().find(|field| field.read(cx).focus.is_focused(window) && !field.read(cx).text().is_empty()).cloned();
        let Some(field) = typed else { return false };
        field.update(cx, |field, cx| field.erase(window, cx));
        self.catalogue.note = None;
        true
    }

    /// Tab goes to the next field of the form, and Shift-Tab to the one before it.
    pub(super) fn catalogue_tab(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        // The name of a new account is the one field of its form, and the search of `Find an agent` is one field alone, as the field of a page of an agent is: Tab stays in them.
        if self.account_has_keyboard(window, cx) || self.find_has_keyboard(window, cx) || self.agent_texts_has_keyboard(window, cx) {
            return;
        }
        if self.profile_has_keyboard(window, cx) {
            self.profile_tab(back, window, cx);
            return;
        }
        let fields = self.catalogue.fields();
        let at = fields.iter().position(|field| field.read(cx).focus.is_focused(window)).unwrap_or(0);
        let to = fields[if back { (at + 2) % 3 } else { (at + 1) % 3 }];
        let focus = to.read(cx).focus.clone();
        window.focus(&focus, cx);
    }

    /// Types into a field of the form: `name`, `line` or `env`; or, `account`, into the name of a new account; or, `find`, into the search of
    /// `Find an agent`.
    pub fn type_catalogue(&mut self, which: &str, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        // `profile-name`, `profile-model`, `profile-effort`, `profile-mode`, `profile-when`: the form of the card `Profiles`, which is under the list and
        // not in the fold (the model, the effort and the mode are menus there, and the step says the word that stands in one).
        if let Some(field) = which.strip_prefix("profile-") {
            self.type_profile(field, text, window, cx);
            return;
        }
        // `agent-model`: the field of the page of an agent, under its Model row (`agent_page::texts`).
        if let Some(field) = which.strip_prefix("agent-") {
            self.type_agent_text(field, text, window, cx);
            cx.notify();
            return;
        }
        // A field is typed in where it is seen: its fold is open (the search of `Find an agent` is under the list and not in the fold).
        if which != "find" {
            self.open_more();
        }
        let field = match which {
            "find" => &self.catalogue.find.search,
            "line" => &self.catalogue.line,
            "env" => &self.catalogue.env,
            "account" => &self.catalogue.accounts.name,
            _ => &self.catalogue.name,
        };
        field.update(cx, |field, cx| field.type_text(text, window, cx));
        self.catalogue.note = None;
        self.catalogue.accounts.said = None;
        cx.notify();
    }

    // ---- what the page says, for tests -----------------------------------------------------------

    /// A test's page, told that these agents (by id) are in a window of versions that their cards know not to work.
    #[cfg(all(test, feature = "offscreen"))]
    pub(super) fn catalogue_told_bad(&mut self, told: Vec<(String, &'static str)>) {
        self.catalogue.bad = told.into_iter().collect();
    }

    /// Asks the programs of the agents that are here and whose cards know versions that do not work (`VendorSpec::known_bad`: pi's, and Gemini CLI's one version, today) for
    /// their `--version`, out of the way of the window, and keeps the card's words for the ones that are in a window. The file that the list of
    /// agents keeps versions in makes it a look at a file when the program is the one it was. A test starts nothing: it tells the page what
    /// it wants it to say (`catalogue_told_bad`).
    fn catalogue_ask_bad(&mut self, cx: &mut Context<Self>) {
        if cfg!(test) {
            return;
        }
        // The file of versions that are known not to work is looked at when it is due, off this thread (`known_bad_file`); what it holds is read below.
        crate::known_bad_file::refresh_soon();
        let cards: Vec<(String, &'static crate::vendors::VendorSpec)> = self
            .catalogue
            .merged
            .entries
            .iter()
            .filter(|entry| self.catalogue.seen.get(&entry.id).is_some_and(|state| *state != State::NotFound))
            .filter_map(|entry| crate::vendors::by_name(&entry.name).map(|vendor| (entry.id.clone(), vendor.spec())))
            .filter(|(_, card)| catalogue::has_known_bad(card) && crate::agent_page::setup::uses_default(
                self.config.program_of(card.key), |line| catalogue::program_words(line).is_ok()))
            .collect();
        if cards.is_empty() {
            self.catalogue.bad.clear();
            return;
        }
        self.catalogue._bad = Some(cx.spawn(async move |this, cx| {
            let told: HashMap<String, &'static str> = cx
                .background_executor()
                .spawn(async move { cards.into_iter().filter_map(|(id, card)| catalogue::known_bad_in(card).map(|words| (id, words))).collect() })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.catalogue.bad = told.into_iter().filter(|(id, _)| {
                    let Some(entry) = this.catalogue.entry(id) else { return false };
                    crate::vendors::by_name(&entry.name).is_some_and(|card| crate::agent_page::setup::uses_default(
                        this.config.program_of(card.spec().key), |line| catalogue::program_words(line).is_ok()))
                }).collect();
                cx.notify();
            });
        }));
    }

    /// The window comes back to the front: what the Agents page says of an agent is read from files that a terminal, a Thread or the window's own start may have
    /// changed while this one was behind (an adapter that was moved, an extension that was put in), so the page reads them again (`catalogue_ask_health`: files only,
    /// no agent is run). The owner's A741: the Codex row went on saying that its adapter was older than this Cursio uses until the page was left and opened again. The same
    /// goes for the programs: an agent that was installed in a terminal while this window was behind is looked for again (`catalogue_look_again`), where the head went on saying
    /// `Not installed` after `npm install -g` had run.
    pub(super) fn catalogue_back(&mut self, cx: &mut Context<Self>) {
        if self.page == Page::Agents {
            self.catalogue_look_again(cx);
        }
    }

    /// Where `Move now` puts an adapter: the places of this window (`adapters::Where::of_window_within`, with the folders that a program is looked for in widened as the
    /// window's own start widens them, and asked for a moment at the most: this is a press), or, in a test, the home that the test made and the stand-in npm in its `bin`.
    pub(super) fn adapter_place(&self) -> crate::adapters::Where {
        #[cfg(all(test, feature = "offscreen"))]
        if let Some(place) = &self.catalogue.health_place {
            return place.for_adapters();
        }
        crate::adapters::Where::of_window_within()
    }

    /// The folder of the adapters whose fetches this page looks at (`adapters::ahead`): this computer's, or, in a test, the home that the test made.
    pub(super) fn adapter_home(&self) -> std::path::PathBuf {
        #[cfg(all(test, feature = "offscreen"))]
        if let Some(place) = &self.catalogue.health_place {
            return place.for_adapters().home;
        }
        crate::adapters::home()
    }

    /// A test's page, told where to look and looking there at once: the same look, at the home that the test made, now and after each step.
    #[cfg(all(test, feature = "offscreen"))]
    pub(super) fn catalogue_look_in(&mut self, place: crate::agents_health::Where, cx: &mut Context<Self>) {
        self.catalogue.health_place = Some(place);
        self.catalogue_ask_health(cx);
    }

    /// A test's page, told what the look at the computer found of these agents (by card).
    #[cfg(all(test, feature = "offscreen"))]
    pub(super) fn catalogue_told_health(&mut self, found: Vec<(crate::vendors::VendorId, crate::agents_health::Found)>, cx: &mut Context<Self>) {
        self.catalogue.health = found.into_iter().collect();
        self.setup_facts_read();
        // The page of the picked agent is read when the look is back, as a window does.
        self.agent_page_ask(cx);
    }

    /// Asks the computer what it has of each agent, out of the way of the window: files and folders only, no agent is run and nothing asks the network
    /// (`agents_health::read_all`). The newest versions are not read here: the page has them from the About page's record, which its head draws. A test starts
    /// nothing: it tells the page what the look would have found (`catalogue_told_health`).
    pub(super) fn catalogue_ask_health(&mut self, cx: &mut Context<Self>) {
        #[cfg(all(test, feature = "offscreen"))]
        {
            // A test that gave a place looks at it now, on this thread: nothing else of a window test waits for a read that is made out of the way.
            if let Some(place) = self.catalogue.health_place.clone() {
                self.catalogue.health = crate::agents_health::read_all(&place).into_iter().collect();
                self.setup_facts_read();
                self.agent_page_ask(cx);
                cx.notify();
                return;
            }
        }
        if cfg!(test) {
            return;
        }
        self.catalogue._health = Some(cx.spawn(async move |this, cx| {
            let found = cx.background_executor().spawn(async move { crate::agents_health::read_all(&crate::agents_health::Where::here(false)) }).await;
            let _ = this.update(cx, |this, cx| {
                this.catalogue.health = found.into_iter().collect();
                // What the press that ended said gives way to what the files say now (`setup_facts_read`).
                this.setup_facts_read();
                this.agent_page_ask(cx);
                cx.notify();
            });
        }));
    }

    pub(super) fn catalogue_describe(&self, cx: &App) -> String {
        if self.page != Page::Agents {
            return String::new();
        }
        let page = &self.catalogue;
        let own = page.merged.entries.iter().filter(|entry| entry.own).count();
        let default = page.merged.entries.iter().find(|entry| self.catalogue_is_default(entry)).map(|entry| entry.id.clone());
        let mut out = format!("  catalogue: {} agents, {} of your own, default {}\n", page.merged.entries.len(), own, default.unwrap_or_else(|| "none".to_string()));
        for entry in &page.merged.entries {
            let busy = page.checking.get(&entry.id).is_some_and(LoginCheck::current);
            let state = self.catalogue_state(&entry.id);
            let word = agents_page::status_of(&state, busy);
            out.push_str(&format!(
                "  catalogue {}: {}{}{} -- {}\n",
                entry.id,
                word,
                if entry.own { " (own)" } else { "" },
                if entry.kind == catalogue::Kind::TerminalOnly { " (terminal only)" } else { "" },
                catalogue::shown_line(&entry.command)
            ));
            if let State::Failed(why) = &state {
                out.push_str(&format!("    why: {why}\n"));
            }
            if let Some(checked) = page.checked.get(&entry.id) {
                if let Some(who) = &checked.who {
                    out.push_str(&format!("    calls itself: {who}\n"));
                }
                for way in &checked.ways {
                    out.push_str(&format!("    way: {} ({}){}\n", way.id, way.name, if way.terminal { " at a terminal" } else { "" }));
                }
            }
        }
        for problem in &page.merged.problems {
            out.push_str(&format!("  catalogue problem: {problem}\n"));
        }
        if let Some((id, at)) = &page.copied {
            out.push_str(&format!("  catalogue copied: {id} line {}\n", at + 1));
        }
        out.push_str(&self.agents_stands());
        out.push_str(&self.health_describe());
        out.push_str(&self.agent_page_describe());
        out.push_str(&self.accounts_describe(cx));
        if page.sure.is_some() {
            out.push_str("  catalogue remove: waiting for the second press\n");
        }
        out.push_str(&self.find_describe(cx));
        out.push_str(&self.profiles_describe(cx));
        if page.adding {
            let (name, line, env) = self.catalogue_form_texts(cx);
            out.push_str(&format!("  catalogue form: name {name:?}, line {line:?}, env {env:?}\n"));
            if let Some(note) = self.catalogue_shown_problem(cx) {
                out.push_str(&format!("  catalogue form says: {note}\n"));
            }
        }
        out
    }

    /// The line under the form: what the last try to add said, else what is wrong with what is typed (not what is not typed yet).
    fn catalogue_shown_problem(&self, cx: &App) -> Option<String> {
        let page = &self.catalogue;
        if let Some(note) = &page.note {
            return Some(note.clone());
        }
        let (name, line, env) = self.catalogue_form_texts(cx);
        if name.is_empty() && line.is_empty() && env.is_empty() {
            return None;
        }
        self.catalogue_form_problem(cx).filter(|why| !why.starts_with("It needs"))
    }

    // ---- what is drawn ---------------------------------------------------------------------------

    /// The entries that are listed now, in the order they are drawn.
    pub(super) fn catalogue_shown(&self) -> Vec<&Entry> {
        let page = &self.catalogue;
        let state_of = |entry: &Entry| self.catalogue_state(&entry.id);
        let keep = |entry: &Entry| self.config.acp_agents.iter().any(|asked| crate::agents::same_agent(asked, &entry.name));
        listed(&page.merged.entries, &state_of, &keep)
    }

    /// Whether Check is asking this agent now.
    pub(super) fn catalogue_busy(&self, id: &str) -> bool {
        self.catalogue.checking.get(id).is_some_and(LoginCheck::current)
    }

    /// What is on the page above the fold: the page of one agent (`agent_page`), with what went wrong in reading the catalogue over it, and the two cards of named starts and
    /// of the search for an agent under it.
    pub(super) fn catalogue_items(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        self.agent_page_items(window, cx)
    }

    /// A button of a row: its name for a script is `stem-ID`.
    fn catalogue_button(
        &self,
        stem: &str,
        id: &str,
        label: &'static str,
        kind: Kind,
        cx: &mut Context<Self>,
        act: impl Fn(&mut Self, &str, &mut Window, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        let name = format!("{stem}-{id}");
        let own = id.to_string();
        named(
            widgets::button(SharedString::from(name.clone()), label, kind, self.theme)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| act(this, &own, window, cx))),
            move || name,
        )
        .into_any_element()
    }

    /// What runs the agent, as it is typed: a line of its own, in the person's font.
    fn catalogue_command(&self, entry: &Entry) -> Div {
        div()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .font_family(SharedString::from(self.config.font.family.clone()))
            .text_size(px(12.0))
            .text_color(self.theme.text_dim)
            .child(SharedString::from(catalogue::shown_line(&entry.command)))
    }

    /// One agent of your own, in the list under the form: its name and the line that runs it, and the one button that takes it out again, which says what it does on the first press.
    /// An agent of your own has no page of its own (the page is of the nine agents of the first screen), so this is where it is removed.
    fn catalogue_own_line(&self, entry: &Entry, cx: &mut Context<Self>) -> Div {
        let (theme, id) = (self.theme, entry.id.clone());
        let sure = self.catalogue.sure.as_deref() == Some(id.as_str());
        let (button, own) = (format!("catalogue-remove-{id}"), id.clone());
        let name = named(div().text_size(px(13.0)).text_color(theme.text).child(SharedString::from(entry.name.clone())), {
            let id = id.clone();
            move || format!("catalogue-own-{id}")
        });
        div()
            .flex_none()
            .min_h(px(calm::ROW_HINT))
            .px(px(controls::MD))
            .flex()
            .items_center()
            .gap(px(controls::MD))
            .child(div().flex_1().min_w_0().flex().flex_col().child(name).child(self.catalogue_command(entry)))
            .child(named(
                controls::destructive_button(SharedString::from(button.clone()), if sure { tr!("Sure? It leaves the list") } else { tr!("Remove") }, sure, theme)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.catalogue_remove(&own, cx))),
                move || button,
            ))
    }

    /// The form that adds an agent of your own, and the agents that were added. A row says what the form is for and has the one button that opens it; while it is open the three lines it asks
    /// for stand under it as rows (a name, what runs the agent, the variables it reads), with `Add` inside the last and the one word that leaves the form, and what is wrong with what was typed is
    /// the line under the name of the last. The agents that were added are lines of the same card, each with the one button that takes it out.
    fn catalogue_form_items(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        let theme = self.theme;
        let page = &self.catalogue;
        let own: Vec<Div> = page.merged.entries.iter().filter(|entry| entry.own).map(|entry| self.catalogue_own_line(entry, cx)).collect();
        let shown = self.catalogue_shown_problem(cx);
        let open = named(
            widgets::button("catalogue-add", tr!("Add"), Kind::Secondary, theme)
                .disabled(page.adding)
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.catalogue_open_form(window, cx))),
            || "catalogue-add".to_string(),
        );
        let about = (tr!("The command that runs an agent, as given and never in a shell").to_string(), theme.text_dim);
        let mut items = vec![self.action_row(tr!(more::ADD_AGENT), Some(about), more::ADD_AGENT_WORDS, open)];
        if page.adding {
            let ready = self.catalogue_form_problem(cx).is_none();
            let acts = vec![
                self.form_act("catalogue-add-cancel", tr!("Cancel"), form::Act::Reset, false, Self::catalogue_close_form, cx),
                self.form_act("catalogue-add-save", tr!("Add"), form::Act::Use, ready, Self::catalogue_submit, cx),
            ];
            let name = self.form_well("catalogue-add-name", &page.name, false, Vec::new(), window, cx);
            let line = self.form_well("catalogue-add-line", &page.line, false, Vec::new(), window, cx);
            let env = self.form_well("catalogue-add-env", &page.env, shown.is_some(), acts, window, cx);
            let fault = shown.map(|note| (note, theme.danger));
            items.push(form::of_form(self.field_row(tr!("Name"), None, more::ADD_AGENT_WORDS, name)));
            items.push(form::of_form(self.field_row(tr!("Command"), None, more::ADD_AGENT_WORDS, line)));
            items.push(form::of_form(self.field_row(tr!("Environment"), fault, more::ADD_AGENT_WORDS, env)));
        }
        if !own.is_empty() {
            items.push(self.lines_foot(own));
        }
        items
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, own: bool) -> Entry {
        Entry {
            id: id.to_string(),
            name: id.to_string(),
            kind: catalogue::Kind::Acp,
            command: vec![id.to_string()],
            how_to_install: Vec::new(),
            homepage: String::new(),
            auth: Vec::new(),
            notes: String::new(),
            cwd: None,
            needs: id.to_string(),
            own,
        }
    }

    /// The order of the first screen, which does not change when a step is taken, with your own agents before it and what is not installed
    /// at the end of each; what is not installed is listed only when it is yours or the config asks for it.
    #[test]
    fn what_is_here_is_listed_in_the_order_of_the_first_screen_with_your_own_before_it_and_the_rest_only_when_asked() {
        let entries = vec![
            entry("Aider", false),
            entry("Codex", false),
            entry("Gemini CLI", false),
            entry("Claude Code", false),
            entry("omp", false),
            entry("mine-missing", true),
            entry("mine", true),
        ];
        let state_of = |entry: &Entry| match entry.id.as_str() {
            "Aider" | "omp" | "mine" => State::Ready,
            "Codex" => State::NeedsSignIn,
            "Claude Code" => State::Found,
            _ => State::NotFound,
        };
        let ids = |keep: &dyn Fn(&Entry) -> bool| listed(&entries, &state_of, keep).iter().map(|entry| entry.id.clone()).collect::<Vec<_>>();
        // Yours first (and yours that is not here after yours that is); then the first screen's agents in its order, whatever they say of
        // themselves; what is not installed and is not yours is not listed.
        assert_eq!(ids(&|_| false), ["mine", "mine-missing", "Claude Code", "Codex", "omp", "Aider"]);
        // One that the config asks to open as a thread stays in the list when it is not here, after what is, so that its row can say so.
        assert_eq!(ids(&|entry| entry.id == "Gemini CLI"), ["mine", "mine-missing", "Claude Code", "Codex", "omp", "Aider", "Gemini CLI"]);
        // A step that is taken changes how a row stands and not where it stands.
        let signed_in = |entry: &Entry| if entry.id == "Codex" { State::Ready } else { state_of(entry) };
        assert_eq!(listed(&entries, &signed_in, &|_| false).iter().map(|entry| entry.id.as_str()).collect::<Vec<_>>(), ids(&|_| false));
    }

    /// Cursor Agent and Grok are one program where Grok Build's updater has run: the list has it once, under Grok, and an agent of your own that runs it is still yours and still listed.
    #[test]
    fn one_program_that_has_two_names_is_listed_once_and_an_agent_of_your_own_is_left_alone() {
        let entries = vec![entry("Cursor Agent", false), entry("Grok", false), entry("Cursor Agent (work)", true)];
        let state_of = |_: &Entry| State::Ready;
        let ids = || listed(&entries, &state_of, &|_| true).iter().map(|entry| entry.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(), ["Cursor Agent (work)", "Cursor Agent", "Grok"], "two files, two agents");
        let _same = crate::testkit::vendors::cursor::kind::forced_twins(true);
        assert_eq!(ids(), ["Cursor Agent (work)", "Grok"], "one file: Cursor Agent is Grok, listed once, even though the config asked for it to open as a Thread");
    }
}
