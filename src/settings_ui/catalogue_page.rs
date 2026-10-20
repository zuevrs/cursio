//! The one list of the Agents page: the agents Cursio can work with, how each stands on this computer (not found, found, needs sign-in,
//! ready), how it opens (a Thread or the Terminal), whether it is set up (`agents_page`), and what can be done about it: start a thread,
//! ask the agent (Check), sign in, see how to install it, make it the one a new thread starts, add one of your own.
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

const MOST_CONCURRENT_CHECKS: usize = 4;

/// What the list is called: the title of its block for a search, and the block that is lit when the page is opened at it (the palette's
/// Teach My Agents About Cursio goes here: setting an agent up is what teaching them is now).
pub(super) const AGENT_LIST: &str = "Agents on this computer";

/// What the head of the list says, once: what its two buttons do, with the names of the controls in quotes. A row says only how its agent
/// stands, and how an agent opens is said by the choice itself (P3-3 and P3-6 of the third audit).
pub(super) const AGENT_LIST_ABOUT: &str = "\u{201c}Set up\u{201d} lets an agent tell Cursio when it works or waits, and teaches it about Cursio. \u{201c}Check\u{201d} runs an agent once, with nothing to do, to see what it needs.";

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
    /// The row that shows more of itself, and the one that shows how to get it.
    open: Option<String>,
    install: Option<String>,
    /// The line of an install list that was copied last: the row's id and the line's place.
    copied: Option<(String, usize)>,
    /// Whether every known agent is listed, and not only the ones that are here.
    all: bool,
    /// The form of an agent of your own, and what the last try said was wrong with it.
    adding: bool,
    name: Entity<Field>,
    line: Entity<Field>,
    env: Entity<Field>,
    note: Option<String>,
    /// The agent whose Remove was pressed once: a second press removes it.
    sure: Option<String>,
}

fn field(hint: &'static str, theme: Theme, window: &mut Window, cx: &mut Context<SettingsView>) -> Entity<Field> {
    cx.new(|cx| Field::new(hint, theme, 13.0, window, cx))
}

/// The entries to list, in order: the ones of your own first, then what is here, the most ready first. What is not found follows
/// only when `all` says so, or when it is yours (it is yours to put right), or when the config asks for it to open as a thread (`keep`: it
/// was switched on, and the row says that it is not here).
fn listed<'a>(entries: &'a [Entry], state_of: &dyn Fn(&Entry) -> State, all: bool, keep: &dyn Fn(&Entry) -> bool) -> Vec<&'a Entry> {
    let mut shown: Vec<&Entry> = entries.iter().filter(|entry| all || entry.own || keep(entry) || state_of(entry) != State::NotFound).collect();
    // Stable: what is equally ready stays in the order the catalogue has it.
    shown.sort_by_key(|entry| (!entry.own, if entry.own { 0 } else { state_of(entry).rank() }));
    shown
}

/// A state as a chip says it, and in what tone.
fn chip_of(state: &State, busy: bool, theme: &Theme) -> (&'static str, Hsla) {
    let tone = if busy {
        theme.text_dim
    } else {
        match state {
            State::Ready => theme.ok,
            State::NeedsSignIn => theme.warn,
            State::Found => theme.text_dim,
            State::Failed(_) => theme.danger,
            State::NotFound => theme.text_faint,
        }
    };
    (agents_page::status_of(state, busy), tone)
}

impl CataloguePage {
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

    fn entry(&self, id: &str) -> Option<&Entry> {
        self.merged.entries.iter().find(|entry| entry.id == id)
    }
}

impl SettingsView {
    /// The page is opened: the catalogue is read again, the person's shell is asked once for programs that only it knows, and
    /// each agent that a sign-in was started for is asked again, silently.
    pub(super) fn catalogue_open(&mut self, cx: &mut Context<Self>) {
        self.catalogue.refresh(&self.config);
        self.setup_forget();
        self.catalogue.sure = None;
        self.catalogue.install = None;
        self.catalogue.copied = None;
        self.catalogue_ask_shell(cx);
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
        self.catalogue_open_form(window, cx);
    }

    /// The file says this now: a new agent is in the list, one that was taken out is not.
    pub(super) fn catalogue_refresh(&mut self) {
        self.catalogue.refresh(&self.config);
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

    fn catalogue_is_default(&self, entry: &Entry) -> bool {
        catalogue::is_default(entry, &self.config)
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
            cx.emit(SettingsEvent::StartChat(entry.start_line()));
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
        self.catalogue.open = if self.catalogue.open.as_deref() == Some(id) { None } else { Some(id.to_string()) };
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
        let _ = crate::accounts::cycle_profile(product);
        cx.notify();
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
        self.catalogue.adding && self.catalogue.fields().into_iter().any(|field| field.read(cx).focus.is_focused(window))
    }

    /// Escape in a field of the form empties it; with nothing in it, it is for the settings.
    pub(super) fn catalogue_escape(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let typed = self.catalogue.fields().into_iter().find(|field| field.read(cx).focus.is_focused(window) && !field.read(cx).text().is_empty()).cloned();
        let Some(field) = typed else { return false };
        field.update(cx, |field, cx| field.clear(window, cx));
        self.catalogue.note = None;
        true
    }

    /// Tab goes to the next field of the form, and Shift-Tab to the one before it.
    pub(super) fn catalogue_tab(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        let fields = self.catalogue.fields();
        let at = fields.iter().position(|field| field.read(cx).focus.is_focused(window)).unwrap_or(0);
        let to = fields[if back { (at + 2) % 3 } else { (at + 1) % 3 }];
        let focus = to.read(cx).focus.clone();
        window.focus(&focus, cx);
    }

    /// Types into a field of the form: `name`, `line` or `env`.
    pub fn type_catalogue(&mut self, which: &str, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let field = match which {
            "line" => &self.catalogue.line,
            "env" => &self.catalogue.env,
            _ => &self.catalogue.name,
        };
        field.update(cx, |field, cx| field.type_text(text, window, cx));
        self.catalogue.note = None;
        cx.notify();
    }

    // ---- what the page says, for tests -----------------------------------------------------------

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
            let (word, _) = chip_of(&state, busy, &self.theme);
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
        if page.sure.is_some() {
            out.push_str("  catalogue remove: waiting for the second press\n");
        }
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

    pub(super) fn catalogue_items(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        // The list's own title is the heading: a caption above it said the same words twice.
        let mut items: Vec<Item> = Vec::new();
        for problem in &self.catalogue.merged.problems {
            items.push(Item::Trouble(SharedString::from(problem.clone())));
        }
        items.push(Item::Block {
            label: AGENT_LIST,
            words: "agents list catalogue set up setup your my about hooks hook skill skills teach teaching taught cursio library welcome first run thread threads terminal opens as enter default start new check sign in login install homepage claude codex gemini cursor opencode omp pi grok goose",
            body: self.catalogue_list(cx).into_any_element(),
        });
        items.push(Item::Block {
            label: "Add a Thread agent",
            words: "catalogue add own custom thread chat agent acp command program arguments environment variable name",
            body: self.catalogue_form(window, cx).into_any_element(),
        });
        items
    }

    fn catalogue_list(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let page = &self.catalogue;
        let shown = self.catalogue_shown();
        let hidden = page.merged.entries.len() - shown.len();
        let places = self.setup_places();
        let rows: Vec<Div> = shown
            .iter()
            .map(|entry| {
                let line = self.line_for(entry, &self.catalogue_state(&entry.id), self.catalogue_busy(&entry.id), &places);
                self.catalogue_row(entry, &line, cx)
            })
            .collect();
        let empty = rows.is_empty();
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(self.block_title(AGENT_LIST, AGENT_LIST_ABOUT))
            .child(if empty {
                self.list_card(vec![div().child(
                    controls::state_block(
                        controls::Phase::Empty,
                        controls::Room::Panel,
                        controls::no_agent_found(controls::AgentKind::Thread, controls::Host::ThisMac),
                        &theme,
                    )
                    .icon(assets::BOT)
                    .hint("Show every known agent to see how to get one")
                    .named("state-catalogue-none"),
                )])
            } else {
                self.list_card(rows)
            })
            .when(hidden > 0 || page.all, |column| {
                column.child(div().flex().child(named(
                    widgets::button(
                        "catalogue-all",
                        if page.all { "Show only what is here" } else { "Show every known agent" },
                        Kind::Quiet,
                        theme,
                    )
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.catalogue.all = !this.catalogue.all;
                        cx.notify();
                    })),
                    || "catalogue-all".to_string(),
                )))
            })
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

    /// One agent, in one row: its name and how it stands, the Set up switch at the right of the name; under it what is known of it and how
    /// far it is set up; and the buttons that fit its state, with how it opens at the right of them.
    fn catalogue_row(&self, entry: &Entry, line: &Line, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let page = &self.catalogue;
        let id = entry.id.clone();
        let state = self.catalogue_state(&id);
        let busy = page.checking.contains(&id);
        let (word, tone) = chip_of(&state, busy, &theme);
        let checked = page.checked.get(&id);
        let default = self.catalogue_is_default(entry);
        let open = page.open.as_deref() == Some(id.as_str());
        let chat = entry.kind == catalogue::Kind::Acp;
        let face = match crate::mark::auto_logo(&entry.name) {
            Some(path) => widgets::Face::Logo(path),
            None => widgets::Face::Initials(crate::rail::monogram(&entry.name)),
        };
        // The lines under the name, each of its own colour: what Check learned, a thread that is asked for and has no program, how far the
        // agent is set up, and what went wrong the last time its switch was turned.
        let mut details: Vec<(String, Hsla)> = Vec::new();
        match (&state, checked.and_then(|checked| checked.who.as_ref())) {
            (State::Failed(why), _) => details.push((why.clone(), theme.danger)),
            (_, Some(who)) => details.push((format!("It calls itself {who}"), theme.text_dim)),
            _ if !chat => details.push(("No Thread: it runs in a tab".to_string(), theme.text_dim)),
            _ => {}
        }
        if line.opens == Some(true) && state == State::NotFound {
            details.push((format!("Opens as a Thread, but it is not found on {}", controls::Host::ThisMac.in_a_sentence()), theme.warn));
        }
        if let Some(agent) = line.follows {
            if let Some((words, look_at)) = agents_page::setup_words(agents_page::can_of(agent), &line.setup) {
                details.push((words, if look_at { theme.warn } else { theme.text_dim }));
            }
            details.extend(self.setup_said(agent).iter().map(|said| (said.clone(), theme.danger)));
        }

        let mut actions: Vec<AnyElement> = Vec::new();
        let found = state != State::NotFound;
        if found {
            if state == State::NeedsSignIn && chat {
                actions.push(self.catalogue_button("catalogue-signin", &id, "Sign in", Kind::Secondary, cx, |this, id, _, cx| this.catalogue_sign_in(id, cx)));
            }
            actions.push(self.catalogue_button(
                "catalogue-start",
                &id,
                if chat { "Start Thread" } else { "Open in a tab" },
                Kind::Secondary,
                cx,
                |this, id, _, cx| this.catalogue_start(id, cx),
            ));
            if chat {
                actions.push(self.catalogue_button("catalogue-check", &id, "Check", Kind::Quiet, cx, |this, id, _, cx| this.catalogue_check(id, cx)));
            }
        } else if !entry.how_to_install.is_empty() {
            actions.push(self.catalogue_button("catalogue-install", &id, "Install\u{2026}", Kind::Secondary, cx, |this, id, _, cx| this.catalogue_toggle_install(id, cx)));
        }
        // The account the agent is used with: a chip as tall as a button, which switches to the next one.
        if let Some(product) = crate::accounts::product_named(&entry.id).or_else(|| crate::accounts::product_named(&entry.name)) {
            let slug = crate::accounts::product_slug(product);
            let active = crate::accounts::active_profile(product);
            let label = active.as_ref().map(|info| format!("account: {}", info.profile)).unwrap_or_else(|| "account: default".to_string());
            let chip_tone = match active.as_ref().map(|info| info.status) {
                Some(crate::accounts::QuotaStatus::Exhausted { .. }) => theme.danger,
                Some(crate::accounts::QuotaStatus::Warning) => theme.warn,
                Some(crate::accounts::QuotaStatus::Ok) => theme.ok,
                None => theme.text_dim,
            };
            let probe_name = format!("account-switch-{slug}");
            actions.push(
                named(
                    div()
                        .id(SharedString::from(probe_name.clone()))
                        .flex_none()
                        .h(px(controls::HIT))
                        .px(px(controls::SM))
                        .flex()
                        .items_center()
                        .rounded_full()
                        .tone(&theme, Tone::Sunken)
                        .cursor_pointer()
                        .hover_tone(&theme, Tone::Sunken)
                        .pressed_tone(&theme, Tone::Sunken)
                        .text_size(px(11.5))
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .text_color(chip_tone)
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            this.catalogue_switch_account(product, cx);
                        }))
                        .child(SharedString::from(label)),
                    move || probe_name,
                )
                .into_any_element(),
            );
        }

        // The name opens the row. The line is a control tall, which is what a press is found in.
        let title = {
            let own = id.clone();
            named(
                div()
                    .id(SharedString::from(format!("catalogue-row-{id}")))
                    .min_h(px(controls::HIT))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.catalogue_toggle_open(&own, cx)))
                    .child(
                        div()
                            .text_size(px(13.5))
                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                            .text_color(theme.text)
                            .child(SharedString::from(entry.name.clone())),
                    )
                    .child(named(
                        div().flex_none().text_size(px(12.0)).text_color(tone).child(word),
                        {
                            let id = id.clone();
                            move || format!("catalogue-state-{id}")
                        },
                    ))
                    .when(default, |line| line.child(div().flex_none().text_size(px(11.5)).text_color(theme.text_dim).child("default")))
                    .when(entry.own, |line| line.child(div().flex_none().text_size(px(11.5)).text_color(theme.text_faint).child("yours"))),
                {
                    let id = id.clone();
                    move || format!("catalogue-row-{id}")
                },
            )
        };
        let head = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(controls::MD))
            .child(div().flex_1().min_w_0().child(title))
            .when_some(line.follows.zip(line.switch), |head, (agent, on)| head.child(self.setup_switch(&id, agent, on, cx)));

        let mut column = div().flex_1().min_w_0().flex().flex_col().gap(px(4.0)).child(head);
        if entry.own {
            column = column.child(self.catalogue_command(entry));
        }
        for (text, color) in details {
            column = column.child(div().text_size(px(12.0)).line_height(px(17.0)).text_color(color).child(SharedString::from(text)));
        }
        let opens = line.opens.map(|thread| self.opens_choice(&id, &entry.name, thread, cx));
        if !actions.is_empty() {
            column = column.child(div().flex().flex_wrap().items_center().gap_x(px(controls::MD)).gap_y(px(controls::SM)).pt(px(4.0)).children(actions));
        }
        // How it opens is on a line of its own in every row, under the buttons: it wrapped to such a line in a row that has an account chip and
        // stood at the right end of the buttons in one that has none, so it was in a different place from row to row (P3-7).
        if let Some(choice) = opens {
            column = column.child(div().flex().pt(px(4.0)).child(choice));
        }
        if open {
            column = column.child(self.catalogue_more(entry, &state, cx));
        }
        if page.install.as_deref() == Some(id.as_str()) {
            column = column.child(self.catalogue_install_card(entry, cx));
        }
        self.list_row().items_start().child(widgets::disc(28.0, crate::mark::auto_rgb(&entry.name), face, None, theme)).child(column)
    }

    /// What a row says of itself when it is opened: how it signs in, what is known of it, and the less usual buttons.
    fn catalogue_more(&self, entry: &Entry, state: &State, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let id = entry.id.clone();
        let default = self.catalogue_is_default(entry);
        let line = |text: String| div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(SharedString::from(text));
        let mut buttons: Vec<AnyElement> = Vec::new();
        if !entry.homepage.is_empty() {
            let url = entry.homepage.clone();
            buttons.push(self.catalogue_button("catalogue-homepage", &id, "Open homepage", Kind::Quiet, cx, move |_, _, _, cx| cx.open_url(&url)));
        }
        if entry.kind == catalogue::Kind::Acp && *state != State::NotFound {
            buttons.push(self.catalogue_button(
                "catalogue-default",
                &id,
                if default { "Not the default" } else { "Make default" },
                Kind::Quiet,
                cx,
                move |this, id, _, cx| this.catalogue_default(id, !default, cx),
            ));
        }
        if !entry.how_to_install.is_empty() && *state != State::NotFound {
            buttons.push(self.catalogue_button("catalogue-install", &id, "Install\u{2026}", Kind::Quiet, cx, |this, id, _, cx| this.catalogue_toggle_install(id, cx)));
        }
        if entry.own {
            let sure = self.catalogue.sure.as_deref() == Some(id.as_str());
            let (name, own) = (format!("catalogue-remove-{id}"), id.clone());
            buttons.push(
                named(
                    controls::destructive_button(
                        SharedString::from(name.clone()),
                        if sure { "Sure? It leaves your config" } else { "Remove" },
                        sure,
                        theme,
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.catalogue_remove(&own, cx))),
                    move || name,
                )
                .into_any_element(),
            );
        }
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .pt(px(4.0))
            .when(!entry.own, |more| more.child(self.catalogue_command(entry)))
            .when(!entry.notes.is_empty(), |more| more.child(line(entry.notes.clone())))
            .children(entry.auth.iter().map(|hint| line(format!("Signing in: {}", hint.words()))))
            .when(!entry.homepage.is_empty(), |more| more.child(line(entry.homepage.clone())))
            .when(entry.needs != entry.command.first().cloned().unwrap_or_default(), |more| {
                more.child(line(format!("It needs {} to be installed", entry.needs)))
            })
            .when(!buttons.is_empty(), |more| more.child(div().flex().flex_wrap().items_center().gap(px(8.0)).children(buttons)))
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
                let (copy_id, run_id) = (format!("catalogue-copy-{id}-{}", at + 1), format!("catalogue-run-{id}-{}", at + 1));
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
                                widgets::button(SharedString::from(run_id.clone()), "Run in a new terminal tab", Kind::Quiet, theme)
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
                    .child(self.caption(format!("How to get {}", entry.name)))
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
            .child(
                div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(
                    "Copy puts the line on the clipboard; the other button types it into a new terminal and leaves Return to you.",
                ),
            )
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

    #[test]
    fn what_is_here_is_listed_most_ready_first_with_your_own_before_it_and_the_rest_only_when_asked() {
        let entries = vec![entry("a", false), entry("b", false), entry("c", false), entry("d", false), entry("mine-missing", true), entry("mine", true)];
        let state_of = |entry: &Entry| match entry.id.as_str() {
            "a" => State::Found,
            "b" => State::Ready,
            "c" => State::NotFound,
            "d" => State::NeedsSignIn,
            "mine-missing" => State::NotFound,
            _ => State::Ready,
        };
        let ids = |all: bool, keep: &dyn Fn(&Entry) -> bool| listed(&entries, &state_of, all, keep).iter().map(|entry| entry.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(false, &|_| false), ["mine-missing", "mine", "b", "d", "a"]);
        assert_eq!(ids(true, &|_| false), ["mine-missing", "mine", "b", "d", "a", "c"]);
        // One that the config asks to open as a thread stays in the list when it is not here, after what is, so that its row can say so.
        assert_eq!(ids(false, &|entry| entry.id == "c"), ["mine-missing", "mine", "b", "d", "a", "c"]);
    }

    #[test]
    fn a_chip_says_one_word_in_a_tone_and_checking_hides_what_it_was() {
        let theme = Theme::from_scheme(&crate::theme::schemes::all()[0]);
        assert_eq!(chip_of(&State::Ready, false, &theme).0, "ready");
        assert_eq!(chip_of(&State::NeedsSignIn, false, &theme).0, "needs sign-in");
        assert_eq!(chip_of(&State::Failed("x".into()), false, &theme).0, "check failed");
        assert_eq!(chip_of(&State::Ready, true, &theme).0, "checking\u{2026}");
        assert_ne!(chip_of(&State::Ready, false, &theme).1, chip_of(&State::NeedsSignIn, false, &theme).1);
    }
}
