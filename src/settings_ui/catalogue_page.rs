//! The one list of the Agents page: the agents Cursio can work with, how each stands on this computer (one of six words, `welcome::stand`),
//! how it opens (a Thread or the Terminal), whether it is set up (`agents_page`), and what can be done about it: set it up, sign in, see how
//! to install it, ask the agent (Check), start a thread, make it the one a new thread starts, add one of your own. The rows are `rows`,
//! the fold at the end of the page is `more`.
//!
//! Nothing here starts an agent by itself. The look at the list is a few `stat` calls (and the login shell, once, as the page of
//! the agents' ways already does); an agent is run only when Check is pressed, for a handshake that sends no prompt and ends it
//! (`catalogue::check`), and Sign in and Start thread open a tab, which is the person's own terminal. Cursio never installs
//! anything: an install line is shown, copied, or typed into a new shell with its Return left to the person.

use super::agents_page::{self, Line};
use super::*;
use crate::catalogue::{self, Entry, State};
use gpui_kit::{App, ClipboardItem};
use std::collections::VecDeque;
use std::sync::Mutex;

pub(super) mod account_row;
// The page of one agent (hidden behind the key `agent_page`): it reads this module's private parts, so it is one of its modules, and its file stands with the other pages.
#[path = "agent_page.rs"]
pub(super) mod agent_page;
pub(super) mod card;
pub(super) mod find;
pub(super) mod health;
pub(super) mod more;
pub(super) mod profiles_card;
pub(super) mod rows;

const MOST_CONCURRENT_CHECKS: usize = 4;

/// What the list is called: the title of its block for a search, and the block that is lit when the page is opened at it (the palette's
/// Teach My Agents About Cursio goes here: setting an agent up is what teaching them is now).
pub(super) const AGENT_LIST: &str = "Agents on this computer";

/// What the list is found by in a search, besides its title: the words of an agent's row and of what can be done with it.
pub(super) const AGENT_LIST_WORDS: &str = "agents list catalogue set up setup your my about hooks hook skill skills teach teaching taught cursio library welcome first run thread threads terminal opens as enter default start new check update updates newer version out sign in sign-in signin login install homepage claude codex gemini cursor opencode omp pi grok goose ready needs one step not installed failed account details command about use heard";

/// The agents that Sign in was pressed for. The sign-in is gone through in a tab, away from the settings, so the next time the
/// page is opened each of them is asked again, which is how the chip learns that it is done.
static SIGNING: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// What the list remembers between frames.
pub(super) struct CataloguePage {
    merged: catalogue::Merged,
    /// How each stands without asking it: its program is here, or is not. By id.
    seen: HashMap<String, State>,
    /// The programs that only the person's own shell knows of, once it was asked.
    by_shell: HashSet<String>,
    shell_asked: bool,
    _shell: Option<Task<()>>,
    /// What Check learned, by id; and the ids that are being asked now.
    checked: HashMap<String, catalogue::Checked>,
    checking: HashSet<String>,
    queued: VecDeque<String>,
    tasks: HashMap<String, Task<()>>,
    /// The agents whose program says a version that its card knows not to work, by id, with the card's words for it (`known_bad`, A3); and the look
    /// at their programs that is under way.
    bad: HashMap<String, &'static str>,
    _bad: Option<Task<()>>,
    /// The row that shows more of itself, and the one that shows how to get it.
    open: Option<String>,
    install: Option<String>,
    /// The line of an install list that was copied last: the row's id and the line's place.
    copied: Option<(String, usize)>,
    /// Whether every known agent is listed, and not only the ones that are here.
    pub(super) all: bool,
    /// The form of an agent of your own, and what the last try said was wrong with it.
    adding: bool,
    name: Entity<Field>,
    line: Entity<Field>,
    env: Entity<Field>,
    note: Option<String>,
    /// The agent whose Remove was pressed once: a second press removes it.
    sure: Option<String>,
    /// The two quiet blocks of the open card (`card`): `Details` of the account and `Show the command` of the about. Both are shut each time a card is opened.
    details: bool,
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
    /// The page of one agent behind the key `agent_page`: which agent is picked and what was read for it.
    pub(in crate::settings_ui) agent_page: agent_page::AgentPage,
    /// The row whose six facts are shown: `Details` of its health line.
    health_open: Option<String>,
    /// A test's own place to look at (a home that it made): the look is then made at once, on the window's thread, at that place, so that what a step does to the files
    /// and the look after it can be tested end to end (`catalogue_look_in`).
    #[cfg(all(test, feature = "offscreen"))]
    health_place: Option<crate::agents_health::Where>,
}

fn field(hint: &'static str, theme: Theme, window: &mut Window, cx: &mut Context<SettingsView>) -> Entity<Field> {
    cx.new(|cx| Field::new(hint, theme, 13.0, window, cx))
}

/// The entries to list, in order: the ones of your own first, then what is here in the order of the first screen (which does not change when
/// a step is taken: a row that moved when Check or Set up changed how it stood was hard to find again), then what is not installed. What
/// the first screen does not know follows its agents, as the catalogue has them. What is not found is listed only when `all` says so, or
/// when it is yours (it is yours to put right), or when the config asks for it to open as a thread (`keep`: it was switched on, and the
/// row says that it is not here).
fn listed<'a>(entries: &'a [Entry], state_of: &dyn Fn(&Entry) -> State, all: bool, keep: &dyn Fn(&Entry) -> bool) -> Vec<&'a Entry> {
    let mut shown: Vec<&Entry> = entries.iter().filter(|entry| all || entry.own || keep(entry) || state_of(entry) != State::NotFound).collect();
    let place = |entry: &Entry| welcome::Agent::all().iter().copied().position(|agent| agent.title() == entry.name).unwrap_or(usize::MAX);
    // Stable: what is equally placed stays in the order the catalogue has it.
    shown.sort_by_key(|entry| (!entry.own, state_of(entry) == State::NotFound, place(entry)));
    shown
}

impl CataloguePage {
    /// Both quiet blocks of the open card are shut: a card is opened with its developer's words out of sight.
    fn shut_blocks(&mut self) {
        self.details = false;
        self.command = false;
    }

    pub(super) fn new(config: &Config, theme: Theme, window: &mut Window, cx: &mut Context<SettingsView>) -> CataloguePage {
        let mut page = CataloguePage {
            merged: catalogue::Merged::default(),
            seen: HashMap::new(),
            by_shell: HashSet::new(),
            shell_asked: false,
            _shell: None,
            checked: HashMap::new(),
            checking: HashSet::new(),
            queued: VecDeque::new(),
            tasks: HashMap::new(),
            bad: HashMap::new(),
            _bad: None,
            open: None,
            install: None,
            copied: None,
            all: false,
            adding: false,
            name: field("A name, like My agent", theme, window, cx),
            line: field("What runs it, like my-agent --acp", theme, window, cx),
            env: field("Variables it reads, like MY_API_KEY (names only)", theme, window, cx),
            note: None,
            sure: None,
            details: false,
            command: false,
            accounts: account_row::Accounts::new(theme, window, cx),
            find: find::Find::new(theme, window, cx),
            profiles: profiles_card::Profiles::new(theme, window, cx),
            health: HashMap::new(),
            _health: None,
            agent_page: agent_page::AgentPage::default(),
            health_open: None,
            #[cfg(all(test, feature = "offscreen"))]
            health_place: None,
        };
        page.refresh(config);
        page
    }

    /// The catalogue as the config says it now, how each stands without asking, and what Check learned before.
    fn refresh(&mut self, config: &Config) {
        self.merged = catalogue::merged(config);
        let dirs = agents::search_dirs();
        self.seen = self.merged.entries.iter().map(|entry| (entry.id.clone(), catalogue::probe(entry, &dirs, &self.by_shell))).collect();
        self.checked = self
            .merged
            .entries
            .iter()
            .filter_map(|entry| catalogue::remembered_for(entry).map(|checked| (entry.id.clone(), checked)))
            .collect();
        if self.open.as_ref().is_some_and(|id| !self.merged.entries.iter().any(|entry| &entry.id == id)) {
            self.open = None;
        }
    }

    /// The fields of the form, for the theme to be told of.
    pub(super) fn fields(&self) -> [&Entity<Field>; 3] {
        [&self.name, &self.line, &self.env]
    }

    /// Every field of the page, for the theme to be told of: the form of an agent of your own, the name of a new account, the search of
    /// `Find an agent` and the five of the form of a profile.
    pub(super) fn themed_fields(&self) -> [&Entity<Field>; 10] {
        let [name, model, effort, mode, when] = self.profiles.fields();
        [&self.name, &self.line, &self.env, &self.accounts.name, &self.find.search, name, model, effort, mode, when]
    }

    pub(super) fn entry(&self, id: &str) -> Option<&Entry> {
        self.merged.entries.iter().find(|entry| entry.id == id)
    }
}

impl SettingsView {
    /// The page is opened: the catalogue is read again, the person's shell is asked once for programs that only it knows, and
    /// each agent that a sign-in was started for is asked again, silently.
    pub(super) fn catalogue_open(&mut self, cx: &mut Context<Self>) {
        self.catalogue.refresh(&self.config);
        self.catalogue.accounts.base = crate::accounts::accounts_dir();
        self.setup_forget();
        self.catalogue.sure = None;
        self.catalogue.install = None;
        self.catalogue.copied = None;
        self.catalogue.shut_blocks();
        self.catalogue.health_open = None;
        self.catalogue_ask_shell(cx);
        self.catalogue_ask_bad(cx);
        self.catalogue_ask_health(cx);
        self.heard_ask(cx);
        let signing: Vec<String> = SIGNING.lock().map(|mut signing| std::mem::take(&mut *signing)).unwrap_or_default();
        for id in signing {
            self.catalogue_check(&id, cx);
        }
        cx.notify();
    }

    /// The Agents page, scrolled to the list, with the form of an agent of your own open and the keyboard in its name: what the
    /// palette's Add a Chat Agent asks for.
    pub fn show_chat_agents(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.go(Page::Agents, window, cx);
        // The form is in the fold, More: it is open, or the keyboard would be sent to a field that is not drawn.
        self.open_more();
        self.catalogue_open_form(window, cx);
        // The form is far under the list of agents, in the fold: the page is taken to the name that has the keyboard.
        self.bring_into_sight(Page::Agents, "catalogue-add-name");
    }

    /// The Agents page with every agent that Cursio knows listed (`catalogue.all`), the ones that are not installed too, each with the line that installs it and
    /// the list lit for a moment: what the last line of the Thread's list of agents, `Add an agent…`, asks for (`build162_agent_list_plain`; the Thread's list has
    /// only the agents that are here and that Cursio has a card for, and this page is where the rest of the catalogue lives). Nothing is installed or run.
    pub fn show_agent_catalogue(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.go(Page::Agents, window, cx);
        self.catalogue.all = true;
        self.flash_agent_list(cx);
    }

    /// The file says this now: a new agent is in the list, one that was taken out is not.
    pub(super) fn catalogue_refresh(&mut self) {
        self.catalogue.refresh(&self.config);
    }

    /// The agents of the catalogue as the Agents page has them now, for a page that offers some of them too (the chips of the form of an
    /// Automation, `schedule_agents`); how each stands is `catalogue_state`.
    pub(super) fn catalogue_entries(&self) -> &[Entry] {
        &self.catalogue.merged.entries
    }

    /// A test's list: these agents, each in the state given, whatever this computer has. The person's shell is not asked for more (what it
    /// found would replace the list), and no Check is under way.
    #[cfg(all(test, feature = "offscreen"))]
    pub(super) fn catalogue_stand_in(&mut self, agents: Vec<(Entry, State)>) {
        let page = &mut self.catalogue;
        page.shell_asked = true;
        page._shell = None;
        page.seen = agents.iter().map(|(entry, state)| (entry.id.clone(), state.clone())).collect();
        page.checked.clear();
        page.checking.clear();
        page.merged = catalogue::Merged { entries: agents.into_iter().map(|(entry, _)| entry).collect(), problems: Vec::new() };
    }

    /// Asks the person's shell, once and out of the way of the window, which of the programs that are not found it has. A
    /// scripted run says that only its own PATH counts, and then the shell is not asked.
    fn catalogue_ask_shell(&mut self, cx: &mut Context<Self>) {
        if self.catalogue.shell_asked {
            return;
        }
        self.catalogue.shell_asked = true;
        if std::env::var_os("CURSIO_PATH_ONLY").is_some_and(|value| !value.is_empty()) {
            return;
        }
        let wanted: HashSet<String> = self
            .catalogue
            .merged
            .entries
            .iter()
            .filter(|entry| self.catalogue.seen.get(&entry.id) == Some(&State::NotFound))
            .map(|entry| entry.needs.clone())
            .collect();
        let wanted: Vec<String> = wanted.into_iter().collect();
        self.catalogue._shell = Some(cx.spawn(async move |this, cx| {
            let found = cx.background_executor().spawn(async move { agents::ask_login_shell(&wanted) }).await;
            let _ = this.update(cx, |this, cx| {
                if !found.is_empty() {
                    this.catalogue.by_shell.extend(found);
                    this.catalogue.refresh(&this.config);
                    cx.notify();
                }
            });
        }));
    }

    /// How an agent stands: what Check learned of it while its program is still here, else what the look at the files said.
    pub(super) fn catalogue_state(&self, id: &str) -> State {
        match (self.catalogue.seen.get(id), self.catalogue.checked.get(id)) {
            (Some(State::NotFound) | None, _) => State::NotFound,
            (_, Some(checked)) => checked.state.clone(),
            (Some(seen), None) => seen.clone(),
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
        let Some(entry) = self.catalogue.entry(id).cloned() else { return };
        if entry.kind != catalogue::Kind::Acp || self.catalogue.checking.contains(id) || self.catalogue.seen.get(id) == Some(&State::NotFound) {
            return;
        }
        self.catalogue.checking.insert(id.to_string());
        if self.catalogue.tasks.len() >= MOST_CONCURRENT_CHECKS {
            if !self.catalogue.queued.iter().any(|q| q == id) {
                self.catalogue.queued.push_back(id.to_string());
            }
            cx.notify();
            return;
        }
        self.catalogue_spawn_check(entry, cx);
    }

    fn catalogue_spawn_check(&mut self, entry: Entry, cx: &mut Context<Self>) {
        let id = entry.id.clone();
        let (dirs, by_shell) = (agents::search_dirs(), self.catalogue.by_shell.clone());
        let signed_here = catalogue::signed_in_evidence(&entry, crate::procinfo::home().as_deref());
        let own = id.clone();
        let task = cx.spawn(async move |this, cx| {
            let checked = cx
                .background_executor()
                .spawn({
                    let entry = entry.clone();
                    async move { catalogue::check(&entry, &dirs, &by_shell, signed_here, &catalogue::talk) }
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.catalogue.checking.remove(&own);
                catalogue::remember(&entry, &checked);
                if this.catalogue.entry(&own).and_then(catalogue::remembered_for).is_some() {
                    this.catalogue.checked.insert(own.clone(), checked);
                }
                this.catalogue.tasks.remove(&own);
                while this.catalogue.tasks.len() < MOST_CONCURRENT_CHECKS {
                    let Some(next_id) = this.catalogue.queued.pop_front() else { break };
                    if let Some(next_entry) = this.catalogue.entry(&next_id).cloned() {
                        this.catalogue_spawn_check(next_entry, cx);
                    } else {
                        this.catalogue.checking.remove(&next_id);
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
        if let Some(entry) = self.catalogue.entry(id) {
            cx.emit(SettingsEvent::StartChat(entry.start_line_with_starts(&self.config)));
        }
    }

    /// Sign in: the chat is started with the way that is gone through at a terminal, which is the same route as the chat's own
    /// question (the agent's program runs there, interactively, and the chat goes on when it ends well).
    fn catalogue_sign_in(&mut self, id: &str, cx: &mut Context<Self>) {
        let ways = self.catalogue.checked.get(id).map(|checked| checked.ways.clone()).unwrap_or_default();
        let Some(line) = self.catalogue.entry(id).map(|entry| entry.sign_in_line(&ways)) else { return };
        if let Ok(mut signing) = SIGNING.lock()
            && !signing.iter().any(|known| known == id)
        {
            signing.push(id.to_string());
        }
        cx.emit(SettingsEvent::StartChat(line));
    }

    fn catalogue_toggle_open(&mut self, id: &str, cx: &mut Context<Self>) {
        self.catalogue.sure = None;
        self.catalogue.shut_blocks();
        self.catalogue.open = if self.catalogue.open.as_deref() == Some(id) { None } else { Some(id.to_string()) };
        cx.notify();
    }

    /// Escape: the panel of the row that is open is put away. Whether there was one.
    pub(super) fn catalogue_close_panel(&mut self, cx: &mut Context<Self>) -> bool {
        if self.catalogue.open.take().is_none() {
            return false;
        }
        self.catalogue.sure = None;
        self.catalogue.shut_blocks();
        cx.notify();
        true
    }

    /// A press on `Details` or on `Show the command`: the quiet block of the open card is shown, or put away.
    fn catalogue_disclose(&mut self, which: card::Disclosure, cx: &mut Context<Self>) {
        let flag = match which {
            card::Disclosure::Details => &mut self.catalogue.details,
            card::Disclosure::Command => &mut self.catalogue.command,
        };
        *flag = !*flag;
        cx.notify();
    }

    fn catalogue_toggle_install(&mut self, id: &str, cx: &mut Context<Self>) {
        self.catalogue.copied = None;
        self.catalogue.install = if self.catalogue.install.as_deref() == Some(id) { None } else { Some(id.to_string()) };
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

    fn catalogue_default(&mut self, id: &str, on: bool, cx: &mut Context<Self>) {
        let Some(name) = self.catalogue.entry(id).map(|entry| entry.name.clone()) else { return };
        self.pick(Pick::DefaultChatAgent(if on { name } else { String::new() }), cx);
    }

    fn catalogue_switch_account(&mut self, product: crate::sessions::Product, cx: &mut Context<Self>) {
        self.account_switch(product, cx);
    }

    /// Remove takes two presses: the first says what it will do.
    fn catalogue_remove(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.catalogue.sure.as_deref() == Some(id) {
            self.catalogue.sure = None;
            if let Some(name) = self.catalogue.entry(id).map(|entry| entry.name.clone()) {
                self.config
                    .own_acp
                    .retain(|one| !one.name.eq_ignore_ascii_case(&name) && catalogue::slug(&one.name) != id);
                self.catalogue.refresh(&self.config);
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
                self.catalogue.refresh(&self.config);
                self.pick(Pick::AddAcpAgent { name: own.name, command: own.command, args: own.args, env: own.env }, cx);
            }
        }
    }

    /// Whether the keyboard is in a field of the form.
    pub(super) fn catalogue_has_keyboard(&self, window: &Window, cx: &App) -> bool {
        self.account_has_keyboard(window, cx)
            || self.find_has_keyboard(window, cx)
            || self.profile_has_keyboard(window, cx)
            || self.catalogue.adding && self.catalogue.fields().into_iter().any(|field| field.read(cx).focus.is_focused(window))
    }

    /// Escape in a field of the form empties it; with nothing in it, it is for the settings.
    pub(super) fn catalogue_escape(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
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
        field.update(cx, |field, cx| field.clear(window, cx));
        self.catalogue.note = None;
        true
    }

    /// Tab goes to the next field of the form, and Shift-Tab to the one before it.
    pub(super) fn catalogue_tab(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        // The name of a new account is the one field of its form, and the search of `Find an agent` is one field alone: Tab stays in them.
        if self.account_has_keyboard(window, cx) || self.find_has_keyboard(window, cx) {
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
        // not in the fold.
        if let Some(field) = which.strip_prefix("profile-") {
            self.type_profile(field, text, window, cx);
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
            .filter(|(_, card)| catalogue::has_known_bad(card))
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
                this.catalogue.bad = told;
                cx.notify();
            });
        }));
    }

    /// The window comes back to the front: what the Agents page says of an agent is read from files that a terminal, a Thread or the window's own start may have
    /// changed while this one was behind (an adapter that was moved, an extension that was put in), so the page reads them again (`catalogue_ask_health`: files only,
    /// no agent is run). The owner's A741: the Codex row went on saying that its adapter was older than this Cursio uses until the page was left and opened again.
    pub(super) fn catalogue_back(&mut self, cx: &mut Context<Self>) {
        if self.page == Page::Agents {
            self.catalogue_ask_health(cx);
        }
    }

    /// Where `Move now` puts an adapter: the places of this window (`adapters::Where::of_window`, with the folders that a program is looked for in widened as the
    /// window's own start widens them), or, in a test, the home that the test made and the stand-in npm in its `bin`.
    pub(super) fn adapter_place(&self) -> crate::adapters::Where {
        #[cfg(all(test, feature = "offscreen"))]
        if let Some(place) = &self.catalogue.health_place {
            return place.for_adapters();
        }
        crate::adapters::Where::of_window()
    }

    /// A test's page, told where to look and looking there at once: the same look, at the home that the test made, now and after each step.
    #[cfg(all(test, feature = "offscreen"))]
    pub(super) fn catalogue_look_in(&mut self, place: crate::agents_health::Where, cx: &mut Context<Self>) {
        self.catalogue.health_place = Some(place);
        self.catalogue_ask_health(cx);
    }

    /// A test's page, told what the look at the computer found of these agents (by card).
    #[cfg(all(test, feature = "offscreen"))]
    pub(super) fn catalogue_told_health(&mut self, found: Vec<(crate::vendors::VendorId, crate::agents_health::Found)>) {
        self.catalogue.health = found.into_iter().collect();
        self.setup_facts_read();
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
        let mut out = format!(
            "  catalogue: {} agents, {} of your own, default {}, {}\n",
            page.merged.entries.len(),
            own,
            default.unwrap_or_else(|| "none".to_string()),
            if page.all { "all listed" } else { "only what is here" }
        );
        for entry in &page.merged.entries {
            let busy = page.checking.contains(&entry.id);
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
        if let Some(id) = &page.install {
            let hints = page.entry(id).map(|entry| entry.how_to_install.iter().map(|hint| hint.command.clone()).collect::<Vec<_>>().join(" | "));
            out.push_str(&format!("  catalogue install: {id}: {}\n", hints.unwrap_or_default()));
        }
        if let Some((id, at)) = &page.copied {
            out.push_str(&format!("  catalogue copied: {id} line {}\n", at + 1));
        }
        if let Some(id) = &page.open {
            out.push_str(&format!("  catalogue open: {id}\n"));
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
        let keep = |entry: &Entry| self.config.acp_agents.iter().any(|asked| asked.eq_ignore_ascii_case(&entry.name));
        listed(&page.merged.entries, &state_of, page.all, &keep)
    }

    /// Whether Check is asking this agent now.
    pub(super) fn catalogue_busy(&self, id: &str) -> bool {
        self.catalogue.checking.contains(id)
    }

    /// What is on the page above the fold: what went wrong in reading the catalogue, the one sentence, and the list in a card.
    pub(super) fn catalogue_items(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        // Behind the key `agent_page` the page of one agent is what the body has (`agent_page`).
        if self.agent_page_on() {
            return self.agent_page_items(window, cx);
        }
        let mut items: Vec<Item> = Vec::new();
        for problem in &self.catalogue.merged.problems {
            items.push(Item::Trouble(SharedString::from(problem.clone())));
        }
        items.push(Item::About(rows::SENTENCE));
        items.push(Item::Card { label: AGENT_LIST, words: AGENT_LIST_WORDS, body: self.agent_list(window, cx).into_any_element() });
        items.push(Item::Card { label: profiles_card::PROFILES, words: profiles_card::PROFILES_WORDS, body: self.profiles_card(window, cx).into_any_element() });
        items.push(Item::Card { label: find::FIND_AGENT, words: find::FIND_AGENT_WORDS, body: self.find_card(window, cx).into_any_element() });
        items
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

    /// How to get an agent: each line that is known, with Copy, and with a button that types it into a new shell for you to run.
    /// Cursio runs none of it.
    fn catalogue_install_card(&self, entry: &Entry, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let id = entry.id.clone();
        let mono = SharedString::from(self.config.font.family.clone());
        let lines: Vec<Div> = entry
            .how_to_install
            .iter()
            .enumerate()
            .map(|(at, hint)| {
                let copied = self.catalogue.copied.as_ref().is_some_and(|(copied, place)| copied == &id && *place == at);
                // The button that types the line has the one name of the three places (`agent-install-terminal-ID`), and a number after it for the
                // second line of a card and on; the first line's is named after the agent alone.
                let (copy_id, run_id) =
                    (format!("catalogue-copy-{id}-{}", at + 1), if at == 0 { format!("agent-install-terminal-{id}") } else { format!("agent-install-terminal-{id}-{}", at + 1) });
                let (copy_own, run_own) = (id.clone(), id.clone());
                // The line is read whole (it wraps) before it is copied or run; the buttons are under it.
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(div().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(hint.label.clone())))
                    .child(
                        div()
                            .min_w_0()
                            .px(px(controls::MD))
                            .py(px(controls::SM))
                            .rounded(px(controls::RADIUS_CARD))
                            .tone(&theme, Tone::Sunken)
                            .font_family(mono.clone())
                            .text_size(px(12.0))
                            .line_height(px(17.0))
                            .text_color(theme.text)
                            .child(SharedString::from(hint.command.clone())),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(named(
                                widgets::button(SharedString::from(copy_id.clone()), if copied { "Copied" } else { "Copy" }, Kind::Secondary, theme)
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.catalogue_copy(&copy_own, at, cx))),
                                move || copy_id,
                            ))
                            .child(named(
                                widgets::button(SharedString::from(run_id.clone()), crate::firstrun::INSTALL_IN_A_TERMINAL, Kind::Quiet, theme)
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.catalogue_run(&run_own, at, cx))),
                                move || run_id,
                            )),
                    )
            })
            .collect();
        let close = id.clone();
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::SM))
            .mt(px(controls::SM))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    // The head of the page's own kit, as wide as its words so that Close keeps its place at the right.
                    .child(controls::settings_section_header(format!("How to get {}", entry.name), "", &theme).w_auto())
                    .child(named(
                        widgets::button(SharedString::from(format!("catalogue-install-close-{id}")), "Close", Kind::Quiet, theme)
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.catalogue_toggle_install(&close, cx))),
                        {
                            let id = id.clone();
                            move || format!("catalogue-install-close-{id}")
                        },
                    )),
            )
            .children(lines)
            .child(self.card_line(
                format!("agent-help-{id}-install"),
                "Nothing runs until you press Return",
                theme.text_dim,
                card::Fit::OneWith("Copy puts the line on the clipboard; the other button types it into a new terminal and leaves Return to you."),
            ))
    }

    fn catalogue_form(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let page = &self.catalogue;
        let shown = self.catalogue_shown_problem(cx);
        let mono = SharedString::from(self.config.font.family.clone());
        let name = self.text_box("catalogue-add-name", &page.name, false, window, cx).flex_none().w(px(FORM_NAME));
        let line = self.text_box("catalogue-add-line", &page.line, false, window, cx).flex_1();
        let env = self.text_box("catalogue-add-env", &page.env, false, window, cx).flex_1();
        let ready = self.catalogue_form_problem(cx).is_none();
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::SM))
            .child(self.block_title(
                "Add an agent of your own",
                "The command that runs a Thread agent, as given and never in a shell",
            ))
            .child(div().flex().child(named(
                widgets::button("catalogue-add", "Add an agent\u{2026}", Kind::Secondary, theme)
                    .disabled(page.adding)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.catalogue_open_form(window, cx))),
                || "catalogue-add".to_string(),
            )))
            .when(page.adding, |form| {
                form.child(div().flex().items_center().gap(px(8.0)).child(name).child(line))
                    .child(div().flex().items_center().gap(px(8.0)).child(env).child(named(
                        widgets::button("catalogue-add-save", "Add", if ready { Kind::Primary } else { Kind::Secondary }, theme)
                            .disabled(!ready)
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.catalogue_submit(window, cx))),
                        || "catalogue-add-save".to_string(),
                    )))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .min_h(px(NOTE_HEIGHT))
                                    .px(px(2.0))
                                    .text_size(px(12.0))
                                    .font_family(mono.clone())
                                    .text_color(theme.danger)
                                    .when_some(shown, |row, note| row.child(SharedString::from(note))),
                            )
                            .child(named(
                                widgets::button("catalogue-add-cancel", "Cancel", Kind::Quiet, theme)
                                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.catalogue_close_form(window, cx))),
                                || "catalogue-add-cancel".to_string(),
                            )),
                    )
            })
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
    /// at the end of each; the rest is listed only when asked for.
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
        let ids = |all: bool, keep: &dyn Fn(&Entry) -> bool| listed(&entries, &state_of, all, keep).iter().map(|entry| entry.id.clone()).collect::<Vec<_>>();
        // Yours first (and yours that is not here after yours that is); then the first screen's agents in its order, whatever they say of
        // themselves; then what the first screen does not know.
        assert_eq!(ids(false, &|_| false), ["mine", "mine-missing", "Claude Code", "Codex", "omp", "Aider"]);
        assert_eq!(ids(true, &|_| false), ["mine", "mine-missing", "Claude Code", "Codex", "omp", "Aider", "Gemini CLI"]);
        // One that the config asks to open as a thread stays in the list when it is not here, after what is, so that its row can say so.
        assert_eq!(ids(false, &|entry| entry.id == "Gemini CLI"), ["mine", "mine-missing", "Claude Code", "Codex", "omp", "Aider", "Gemini CLI"]);
        // A step that is taken changes how a row stands and not where it stands.
        let signed_in = |entry: &Entry| if entry.id == "Codex" { State::Ready } else { state_of(entry) };
        assert_eq!(listed(&entries, &signed_in, false, &|_| false).iter().map(|entry| entry.id.as_str()).collect::<Vec<_>>(), ids(false, &|_| false));
    }
}
