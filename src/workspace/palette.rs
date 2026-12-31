use super::*;
use crate::catalogue;
use crate::controls::{AgentKind, Host, no_agent_found_line};
use crate::palette::goto::Narrow;
use crate::palette::{RowTip, Shape};
use crate::theme::SchemeOf;

/// The most of a selection that the search of the files is opened with: a line of code or a sentence, never a page.
const SEED_MOST: usize = 120;

/// How often the open search is told how the agents of its tabs stand now: often enough that a Thread that asks shows it within moments, and the age of one that works says the minute it has reached.
const STANDINGS_EVERY: Duration = Duration::from_secs(5);

/// How often the open search asks the store of accounts whether the account in use was turned, which no window is told: a second leaves the rows of the account that was left up for no longer than a glance.
const ACCOUNT_EVERY: Duration = Duration::from_secs(1);

/// How many pages the search keeps behind the one in front: more than a person goes into one search, and few enough that a page that was forgotten costs nothing.
const PAGES_KEPT: usize = 6;

/// What the words that are selected put after the `%` when the search of the text of the files is opened: the first line that has something on it, with the space at both ends taken
/// off and cut whole at `SEED_MOST` characters. Nothing where that is too thin to look for (the search wants two letters), so that a stray letter that a drag took never starts a look.
pub(super) fn seed_of(selected: &str) -> String {
    let line = selected.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default();
    let line = crate::graphemes::head(line, SEED_MOST).trim_end();
    if crate::text_find::Needle::new(line).is_some() { line.to_string() } else { String::new() }
}

/// What the window knows of the programs that the person's shell has, once the shell has been asked (`look_for_agents`): what it said is added to what was found before and nothing is taken
/// back. Wherever the shell gave no word of its own, because it was not done in time or because it could not be started at all (a Mac that has no process left to give), it is asked again when the
/// search is next opened: a window must not keep for good a failure of its first ask as its word that no agent is installed. Whether the list of what was found grew.
fn after_the_shell_answered(found: &mut HashSet<String>, scanned: &mut bool, has: agents::ShellHas) -> bool {
    if !has.complete() {
        *scanned = false;
    }
    let before = found.len();
    found.extend(has.found);
    found.len() != before
}

/// The editors that the last walk of the disk found (`editors_by`), and none before one has ended.
fn editors_kept() -> std::sync::MutexGuard<'static, Option<Vec<crate::editor::Found>>> {
    static KEPT: std::sync::OnceLock<std::sync::Mutex<Option<Vec<crate::editor::Found>>>> = std::sync::OnceLock::new();
    KEPT.get_or_init(Default::default).lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The editors that `walk` finds, asked of the disk for no longer than a blink (`stuck_disk::looked`). Finding them looks into the folders of the apps and into every folder of the `PATH`, and one
/// that does not answer held the window still at every opening of the search and every time its list was made again. What a walk finds is kept, so that one that was late is read at the next
/// asking; until one has ended there are none, and the rows that stand for an editor are left out.
fn editors_by(walk: impl FnOnce() -> Vec<crate::editor::Found> + std::marker::Send + 'static) -> Vec<crate::editor::Found> {
    crate::stuck_disk::looked("editors", std::path::Path::new("/"), move || {
        let found = walk();
        *editors_kept() = Some(found.clone());
        found
    })
    .unwrap_or_else(|| editors_kept().clone().unwrap_or_default())
}

/// The editors that this computer has, for the rows of the search that stand for one.
fn editors_in_a_blink() -> Vec<crate::editor::Found> {
    // A test says which editors the machine has (`editor::pretend_has`) and says it on its own thread, which is the one that asks here: the walk is not handed to another one.
    #[cfg(test)]
    {
        crate::editor::found()
    }
    #[cfg(not(test))]
    {
        editors_by(crate::editor::found)
    }
}

impl Workspace {
    // ---- the palette -------------------------------------------------------

    pub(super) fn on_toggle_palette(&mut self, _: &TogglePalette, window: &mut Window, cx: &mut Context<Self>) {
        self.toggle_palette(window, cx);
    }

    pub(super) fn toggle_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            self.dismiss_palette(window, cx);
            return;
        }
        // With `palette_keeps_text` it opens with the words of the last time in it, selected so that the first letter typed takes their place (b3632).
        let kept = if self.config.palette_keeps_text { self.goto.typed.clone() } else { String::new() };
        self.open_one(&kept, window, cx);
        if !kept.is_empty()
            && let Some(palette) = self.palette.clone()
        {
            palette.update(cx, |palette, cx| palette.select_typed(window, cx));
        }
    }

    /// Opens the one search (tabs, sessions, files, commands, history and what the palette always had), with `query` typed in it.
    pub(super) fn open_one(&mut self, query: &str, window: &mut Window, cx: &mut Context<Self>) {
        // A search that was left by a message that it found is not come back to once another has been opened.
        self.nav.search_return = None;
        self.goto.looks_again();
        // The Board is put away as the search opens: the card that its keys are on is asked now, for the three rows that stand for its buttons (`overview/acts_by_name.rs`).
        self.goto.board = self.board_doors(cx);
        let sources = self.goto_sources(cx);
        let go = Go {
            entries: self.palette_entries(cx),
            sources,
            recent: self.goto.recent.list().to_vec(),
            query: query.to_string(),
            mono: SharedString::from(self.config.font.family.clone()),
        };
        let theme = self.theme;
        let palette = cx.new(|cx| Palette::new(go, theme, window, cx));
        // The list that a `#` opens is a tree of the projects, the tabs in each and the panes of a tab: how they hang together is the window's to say.
        let shape = self.tab_tree_shape(false);
        palette.update(cx, |palette, cx| palette.set_tree(shape, true, cx));
        self.show_palette(palette, window, cx);
        self.look_for_agents(cx);
        // A window of a Computer lists the agents that it has: it is asked which (once, and again when what it said is old), and the list is made again when it has said.
        if self.machine.is_some() {
            self.card_know_askers(cx);
        }
        self.keep_standings_fresh(cx);
    }

    /// The one search, narrowed to what a prefix says: what the keys for the sessions do. The key that opened it narrowed closes
    /// it, and while it is open on another narrowing the key changes it.
    pub(super) fn open_narrowed(&mut self, narrow: Narrow, window: &mut Window, cx: &mut Context<Self>) {
        self.open_narrowed_with(narrow, "", window, cx);
    }

    /// `open_narrowed`, and where the search is opened afresh the words `seed` are already typed after the prefix. One that is open on another narrowing is only changed to this list, and one
    /// that is put away is put away: what a person typed there is theirs, and words from elsewhere do not replace them.
    pub(super) fn open_narrowed_with(&mut self, narrow: Narrow, seed: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(palette) = self.palette.clone() {
            let (one, narrowed) = {
                let palette = palette.read(cx);
                (palette.is_one(), palette.narrowed())
            };
            if one && narrowed != narrow {
                palette.update(cx, |palette, cx| palette.narrow_to(narrow, window, cx));
                return;
            }
            if one {
                self.dismiss_palette(window, cx);
                return;
            }
            self.close_palette(window, cx);
        }
        let prefix = narrow.prefix().map(String::from).unwrap_or_default();
        self.open_one(&format!("{prefix}{seed}"), window, cx);
    }

    /// Search in files, from the key or the row of the palette: the words that are selected in the pane that has the keyboard (a Thread's, or a Terminal's screen) are already typed.
    pub(super) fn search_in_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let selected = self.tabs.get(self.active).and_then(|tab| self.selected_in(tab.focused, cx));
        let seed = selected.map(|words| seed_of(&words)).unwrap_or_default();
        self.open_narrowed_with(Narrow::Text, &seed, window, cx);
    }

    /// Puts a palette in front, and hears what is picked in it.
    pub(super) fn show_palette(&mut self, palette: Entity<Palette>, window: &mut Window, cx: &mut Context<Self>) {
        // A plugin's question that this card takes the place of has no card any more: the plugin is told that it was closed.
        self.plugin_prompt_card_displaced(&palette);
        self.palette_events = Some(self.listen_to(&palette, window, cx));
        self.palette = Some(palette);
        // Two things asking for the keyboard at once is one too many. The menu of the marks goes, and so does any other menu that was open: one that stayed under the search would have no
        // keyboard when the search went, and the Escape that follows would be heard by nobody (Escape puts one layer away at a time, b1850 D6). The keyboard is the search's, so none is given back.
        self.mark_menu = None;
        self.pane_menu = None;
        self.sidebar.menu = None;
        if self.files_menu.take().is_some() {
            // The row the menu was of is outlined by the tree until its rows are made again.
            self.files.list_made = 0;
        }
        self.files.card.drop_menu();
        self.menu_return_focus = None;
        cx.notify();
    }

    /// Hears what is picked or said in `palette`, the page in front.
    fn listen_to(&self, palette: &Entity<Palette>, window: &mut Window, cx: &mut Context<Self>) -> Subscription {
        cx.subscribe_in(
            palette,
            window,
            |this, palette, event: &PaletteEvent, window, cx| match event {
                PaletteEvent::Dismiss => this.dismiss_palette(window, cx),
                PaletteEvent::Run { choice, alternate, other } => {
                    let (choice, alternate, other) = (choice.clone(), *alternate, *other);
                    // What is picked in the one search is remembered, so that it is at hand the next time.
                    if palette.read(cx).is_one()
                        && let Some(key) = choice.key()
                        && this.goto.recent.touch(&key)
                    {
                        this.touch(cx);
                    }
                    // A scheme that is chosen stays: the palette going away must not put the old one back. In the picker of a side of the pair
                    // (`Change light theme...`) it is that side's look that is kept, and the window is not put in it (`keep_pair_side`).
                    if let Choice::Scheme(id) = choice {
                        match palette.read(cx).side() {
                            Some(side) => this.keep_pair_side(side, id, cx),
                            None => this.keep_scheme(id, window, cx),
                        }
                    }
                    // So does a style: it is worn and written before the page goes away.
                    if let Choice::Style(style) = choice {
                        this.keep_style(style, window, cx);
                    }
                    // A line of the files that the search found is picked: the lines that its list showed are kept, so that the keys of the next and the previous result go on from it.
                    this.keep_text_hits(palette, &choice, cx);
                    // The page goes while the pages behind it stay; a pick that opens another page puts this one behind it, and any other pick ends the search (`stack_page`).
                    let page = palette.clone();
                    let message = page.read(cx).is_one() && matches!(choice, Choice::Words(_));
                    // The message that is picked is kept with the search, so that Back can ask again whose Thread it is (`nav_go`).
                    let picked = match &choice {
                        Choice::Words(hit) if message => Some(nav_history::Picked::Message(hit.clone())),
                        _ => None,
                    };
                    // A task is gone to when the door of the tasks has answered, a moment after the search was put away: the page goes along with the press, and what is made of it is told by `task_opened`.
                    let task_in = (page.read(cx).is_one() && matches!(choice, Choice::Task(_))).then(|| page.clone());
                    // The card of the Board that the search was opened over goes with the pick, for the rows that press its buttons (`Goto::board`), and with no other.
                    let board = this.goto.board.take();
                    this.leave_palette(window, cx);
                    this.goto.board = board;
                    this.goto.found_in = None;
                    this.goto.task_search = task_in;
                    this.run_choice(choice, alternate, other, window, cx);
                    this.goto.task_search = None;
                    this.goto.board = None;
                    this.stack_page(&page, cx);
                    // A message that was gone to leaves the search whole behind it: Back brings it in front again as it was left (`reopen_search`).
                    let found_in = this.goto.found_in.take();
                    this.nav.search_return = found_in.zip(picked).map(|(pane, hit)| (page.clone(), pane, hit));
                    // A message that was not gone to (its Thread is not there any more, or its project is not looked through now) opened nothing and moved nobody, and the line that was told says why: the search is in front
                    // again as it was left, with its words, its filters and the rows made again, to pick another message from or to be put away. What it lists is read again, as it is for Back (`reopen_search`).
                    if message && found_in.is_none() && this.palette.is_none() {
                        page.update(cx, |page, _| page.run_refused());
                        this.reopen_search(page, window, cx);
                    }
                }
                PaletteEvent::Preview(id) => this.preview_scheme(id, window, cx),
                PaletteEvent::Answer { what, state, text } => {
                    // The line that a plugin asked for is sent to the server, and the card goes.
                    if this.plugin_prompt_line_answered(what, state, text, window, cx) {
                        return;
                    }
                    this.close_palette(window, cx);
                    if !this.git_asks_answered(what, text, window, cx)
                        && !this.look_asks_answered(what, state, window, cx)
                        && !this.open_repo_answered(what, state, text, window, cx)
                        && !this.setting_asks_answered(what, text, window, cx)
                        && !this.terminal_look_answered(what, text, window, cx)
                        && !this.assistant_thread_answered(what, state, text, cx)
                        && !this.assistant_restore_answered(what, state, text, window, cx)
                        && !this.assistant_group_answered(what, state, text, window, cx)
                        && !this.project_rename_answered(what, state, text, window, cx)
                        && !this.later_answered(what, state, text, window, cx)
                        && !this.computer_asks_answered(what, state, cx)
                    {
                        this.answered(what, state.clone(), text.clone(), window, cx);
                    }
                }
                PaletteEvent::DeleteLook(id) => this.ask_delete_look(id, window, cx),
                // The list that a plugin's question offers was answered.
                PaletteEvent::Replied(answer) => this.plugin_prompt_replied(answer.clone(), window, cx),
                // A key was set on a command where it stands in the list: it is kept, and the line at the foot says so with Undo.
                PaletteEvent::Remap { now, before, words } => this.key_remapped(now.clone(), before.clone(), words.clone(), window, cx),
                PaletteEvent::Back => this.palette_back(window, cx),
                // A row that has a clock was taken out of the paths that were put into a pane before.
                PaletteEvent::ForgetPath(path) => this.forget_inserted_path(path, palette, cx),
                // `⇧↵` copied what a row stands for: the window says so, as every other copy does, and `Dismiss` follows.
                PaletteEvent::Copied => cx.emit(WorkspaceEvent::Tell(tr!("Copied").to_string())),
                // `Try again` under the sentence that says the files did not load: they are read once more.
                PaletteEvent::FilesAgain => this.files_try_again(cx),
            },
        )
    }

    // ---- the commands that were run before -------------------------------

    /// Opens the list of the commands that were run in the shell before; the
    /// key that opens it closes it again.
    pub(super) fn open_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let was_history = self.palette.as_ref().is_some_and(|palette| palette.read(cx).is_history());
        if self.palette.is_some() {
            if was_history {
                self.dismiss_palette(window, cx);
                return;
            }
            self.close_palette(window, cx);
        }
        let theme = self.theme;
        let mono = SharedString::from(self.config.font.family.clone());
        if let Some(name) = self.machine.clone() {
            // Another computer's: it is asked, and the list fills in when it has answered.
            let known = self.config.machines.iter().find(|known| known.name == name).cloned();
            let waiting = tr_f!("Reading the commands from {name}\u{2026}", name = name);
            let palette = cx.new(|cx| Palette::history(&[], waiting, mono, theme, window, cx));
            self.show_palette(palette.clone(), window, cx);
            let Some(known) = known else {
                palette.update(cx, |palette, cx| {
                    palette.fill_history(&[], tr_f!("{name} is not among the computers of the settings.", name = name), cx);
                });
                return;
            };
            self.remote_history = Some(cx.spawn_in(window, async move |_, cx| {
                let outcome = cx
                    .background_executor()
                    .spawn(async move { history::of_machine(&known) })
                    .await;
                let (commands, nothing) = match outcome {
                    Ok((_, commands)) if !commands.is_empty() => (commands, String::new()),
                    Ok((shell, _)) => (
                        Vec::new(),
                        match history::Kind::of(&shell) {
                            Some(kind) => tr_f!("{name} has kept no command of {} so far.", kind.name(), name = name),
                            None if shell.is_empty() => {
                                tr_f!("The commands are read from zsh, bash, fish and PowerShell. {name} has none that can be told.", name = name)
                            }
                            None => tr_f!("The commands are read from zsh, bash, fish and PowerShell. {name} has {}.", shell.as_str(), name = name),
                        },
                    ),
                    Err(problem) => (Vec::new(), problem),
                };
                palette.update(cx, |palette, cx| palette.fill_history(&commands, nothing, cx));
            }));
            return;
        }
        let (commands, nothing) = self.past_commands(cx);
        let palette = cx.new(|cx| Palette::history(&commands, nothing, mono, theme, window, cx));
        self.show_palette(palette, window, cx);
    }

    /// The commands of the shell of the pane in front, on this Mac, the latest
    /// first, and, when there are none, what to say about it.
    fn past_commands(&self, cx: &gpui_kit::App) -> (Vec<String>, String) {
        // The program in front, when it is a shell; else the one that was
        // started, which is what the pane goes back to.
        let in_front = self
            .focused_pane()
            .and_then(|pane| pane.terminal.read(cx).process.clone())
            .filter(|process| is_shell(process));
        let name = in_front.unwrap_or_else(crate::pty::shell_name);
        let Some(kind) = history::Kind::of(&name) else {
            return (
                Vec::new(),
                tr_f!("{name} is not read: only zsh, bash, fish and PowerShell are.", name = name),
            );
        };
        let env = history::Env::current();
        let Some((path, origin)) = history::locate(kind, &env, &self.config.terminal.history_file) else {
            return (Vec::new(), tr_f!("There is no home folder to look for the commands of {} in.", kind.name()));
        };
        let shown = history::shown(&path, &env);
        match history::load(kind, &path) {
            Ok(commands) if !commands.is_empty() => (commands, String::new()),
            Ok(_) => (Vec::new(), tr_f!("There is nothing in {shown} yet.", shown = shown)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => (
                Vec::new(),
                match origin {
                    history::Origin::Named => tr_f!("{shown}, which the settings give for the commands, is not there.", shown = shown),
                    history::Origin::Startup(from) => tr_f!(
                        "{} says the commands are in {shown}, and it is not there yet.",
                        history::shown(&from, &env), shown = shown
                    ),
                    history::Origin::Usual => {
                        tr_f!("There is no {shown} yet: {} has not kept a command so far.", kind.name(), shown = shown)
                    }
                },
            ),
            Err(error) => (Vec::new(), tr_f!("{shown} could not be read: {}", crate::io_words::why(&error), shown = shown)),
        }
    }

    /// Puts a command that was run before on the command line of the pane in
    /// front, in place of what was typed there, and runs it only if asked.
    pub(super) fn put_on_line(&mut self, command: &str, run: bool, cx: &mut Context<Self>) {
        let Some(pane) = self.focused_pane() else {
            return;
        };
        // Whatever else is in front (an agent, an editor) is no command line.
        let at_prompt = pane.terminal.read(cx).process.as_deref().is_none_or(is_shell);
        let terminal = pane.terminal.clone();
        terminal.update(cx, |terminal, _| {
            if at_prompt {
                // Ctrl-U: a shell clears the line, as it would to be given
                // another.
                terminal.input(&b"\x15"[..]);
            }
            terminal.paste(command);
            if run {
                terminal.input(&b"\r"[..]);
            }
        });
    }

    /// The search is put away, every page of it: a click outside it, the key that opened it, or a pick that is done with it.
    pub(super) fn close_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.goto.pages.clear();
        self.leave_palette(window, cx);
    }

    /// The search is put away with no pick (Escape, a press outside it, the key that opened it, a Back with no page behind): the keyboard goes back to the place that the search took it from when that place is
    /// no pane's (the filter of a list, a field of a card), else to the pane in front, as it goes where the place is not drawn any more.
    pub(super) fn dismiss_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The page that the search began on knows where the keyboard was; the pages that a pick opened over it were made with the keyboard in the pane.
        let back = self.goto.pages.first().or(self.palette.as_ref()).and_then(|page| page.read(cx).came_from());
        // A pane's own handle is for the pane in front to take (`focus_current` knows its Thread, its screen, the Browser's page).
        let back = back.filter(|focus| !self.panes.values().any(|pane| pane.focus_handle(cx) == *focus));
        self.close_palette(window, cx);
        if let Some(focus) = back {
            window.focus(&focus, cx);
            if window.context_stack().is_empty() {
                self.focus_current(window, cx);
            }
        }
    }

    /// The page in front goes and the pages behind it stay, to be put in front of by `palette_back`, or let go of by `stack_page` when what was picked ends the search.
    fn leave_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // What was typed in the one search is kept for the next time, when the file asks for it (`palette_keeps_text`); in the window's memory only.
        if self.config.palette_keeps_text
            && let Some(palette) = &self.palette
            && palette.read(cx).is_one()
        {
            self.goto.typed = palette.read(cx).typed(cx);
        }
        // A plugin's question whose card closes with no answer is answered as closed.
        self.plugin_prompt_card_closing();
        // A scheme the picker was only trying on goes back to the one in use.
        self.end_preview(window, cx);
        self.palette = None;
        self.palette_events = None;
        self.goto.board = None;
        self.focus_current(window, cx);
        cx.notify();
    }

    /// What a pick did to the pages: if it put another page in front (a list of tabs, a scheme to choose, the commands of a shell) the page it was made on is kept behind it, to go back to; if it
    /// put none, the search is over and the pages behind go. A page that is asking something, or waiting for a key, is not one to come back to.
    fn stack_page(&mut self, page: &Entity<Palette>, cx: &mut Context<Self>) {
        let opened = self.palette.as_ref().is_some_and(|front| front != page);
        if !opened || !page.read(cx).keeps_place() {
            self.goto.pages.clear();
            if let Some(front) = &self.palette {
                front.update(cx, |front, _| front.set_returns(false));
            }
            return;
        }
        self.goto.pages.push(page.clone());
        if self.goto.pages.len() > PAGES_KEPT {
            self.goto.pages.remove(0);
        }
        if let Some(front) = &self.palette {
            front.update(cx, |front, _| front.set_returns(true));
        }
    }

    /// Back, after a message that the search found was gone to: the search is in front again as it was left, its words, its filters, its row and how far it was scrolled, and what it looks through is
    /// read again now (the Threads may have changed while it stood aside).
    pub(super) fn reopen_search(&mut self, page: Entity<Palette>, window: &mut Window, cx: &mut Context<Self>) {
        self.goto.pages.clear();
        self.show_palette(page.clone(), window, cx);
        page.update(cx, |page, cx| {
            page.set_returns(false);
            page.restored(window, cx);
        });
        self.goto.looks_again();
        self.refresh_palette(cx);
        self.refresh_standings(cx);
        self.keep_standings_fresh(cx);
    }

    /// Escape, or Backspace on an empty line, on a page that was opened from another: the page goes, and the one it was opened from is in front again as it was left, its words, its row and how far it
    /// was scrolled. With no page behind it is the end of the search.
    pub(super) fn palette_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = self.goto.pages.pop() else {
            self.dismiss_palette(window, cx);
            return;
        };
        // A question that a plugin put in the card that goes is answered as closed, and a look that was only being tried on goes back to the one in use.
        self.plugin_prompt_card_closing();
        self.end_preview(window, cx);
        let more = !self.goto.pages.is_empty();
        self.palette_events = Some(self.listen_to(&page, window, cx));
        self.palette = Some(page.clone());
        page.update(cx, |page, cx| {
            page.set_returns(more);
            page.restored(window, cx);
        });
        // What the search lists may have moved on while it stood behind another page: the tabs are as they are now, and the ages go on.
        if page.read(cx).is_one() {
            self.goto.looks_again();
            self.refresh_palette(cx);
            self.refresh_standings(cx);
            self.keep_standings_fresh(cx);
        }
        cx.notify();
    }

    /// The tabs, by the names they have, as rows to go to. A tab whose agent
    /// asks something of the user, or has failed, comes first and says what it
    /// asks: the list is the inbox too, with the tabs after it in their order.
    pub(super) fn tab_entries(&self, cx: &gpui_kit::App) -> Vec<Entry> {
        let agents = self.agents(cx);
        let tints = self.tab_tints();
        let roots: Vec<Option<&Path>> =
            self.tabs.iter().map(|tab| self.tab_group(tab)).collect();
        // Two projects that are called alike say where each is, so that a row never names a project that it cannot be told from another by.
        let project_names = self.names_told_apart(roots.iter().flatten().copied());
        // (asks, where its project first has a tab, the row)
        let mut rows: Vec<(bool, usize, Entry)> = Vec::new();
        for (index, tab) in self.tabs.iter().enumerate() {
            // A tab is named by the pane it is in front with, or the one a float over it floats over: focusing a float never renames it. A page never names it while another
            // pane of the tab is none (`naming_pane`).
            let Some(pane) = self.panes.get(&self.naming_pane(tab)) else {
                continue;
            };
            let terminal = pane.terminal.read(cx);
            // The tab of the Browser is called by its page, shows the page's address where a shell shows its folder, and wears the globe: the shell under the pane is nobody's, so
            // neither its folder nor what its screen last said is told or looked for (`browser_view::pane`).
            let browser = pane.browser.is_some();
            let heading = tab.name.clone().unwrap_or_else(|| {
                if browser {
                    self.browser_name()
                } else if self.is_new_tab(tab) {
                    tr!(crate::chat_ui::start_page::NEW_TAB).to_string()
                } else {
                    self.heading_of(terminal)
                }
            });
            // With projects to tell apart, a tab says which it is in, and where in it.
            let tint = tints.get(index).copied().flatten();
            let folder = match (tint, roots[index]) {
                _ if browser => Some(self.browser_page_url().to_string()).filter(|url| !url.is_empty()),
                (Some(_), Some(root)) => {
                    let name = project_names.get(root).cloned().unwrap_or_else(|| self.config.project_label(root));
                    let inside = terminal
                        .cwd
                        .as_deref()
                        .and_then(|cwd| cwd.strip_prefix(root).ok())
                        .filter(|rest| !rest.as_os_str().is_empty());
                    Some(match inside {
                        Some(rest) => format!("{name} \u{b7} {}", rest.display()),
                        None => name,
                    })
                }
                _ => terminal.short_dir(),
            };
            let badges = self.badges(&self.float.panes(tab), &agents);
            // A tab that sleeps says so in its row, as in every list of tabs: by the crescent at the end, with its standing (`Standing::with_sleep`, `tab_rest.rs`). Its word is not written in the row as well: a row
            // that says it twice is louder than a quiet mark should be, and a word before the folder is one that only some rows would carry.
            let sleep = self.tab_sleep(tab, cx);
            // What is asked of the user, then what failed, then what is at work.
            let wants = badges
                .iter()
                .find(|badge| matches!(badge.look, rail::Look::Waiting))
                .or_else(|| badges.iter().find(|badge| matches!(badge.look, rail::Look::Error)));
            let working = badges.iter().find(|badge| matches!(badge.look, rail::Look::Working));
            let detail = match (wants, working) {
                (Some(badge), _) => Some(badge.said.clone()),
                (None, Some(badge)) => Some(match &folder {
                    Some(folder) => format!("{} \u{b7} {folder}", badge.said),
                    None => badge.said.clone(),
                }),
                (None, None) => folder,
            };
            let mut entry = Entry::tab(index, &heading, detail.as_deref());
            // A Thread is not a terminal: its row wears the mark of its agent, as a session of that agent does (b720). A page wears none: the agent warm under it is one that nobody
            // chose, and the row of a tab of pages is `New tab` with no mark of its own (b1373).
            if browser {
                entry = entry.marked(crate::assets::GLOBE);
            } else if let Some(log) = terminal.chat().filter(|_| pane.shows_chat() && !pane.page) {
                entry = entry.marked(mark::auto_logo(&log.who).unwrap_or(crate::assets::BOT));
            }
            // A tab is found by what is in it too: the agents, its folder and project, what its screen last said.
            // What it says of what it does now, and the word of how it stands, which a tab that works has no more in the first.
            let mut words: Vec<String> = badges.iter().flat_map(|badge| [badge.said.clone(), badge.look.word().to_string()]).collect();
            // The names that a person gave the tab's panes find it too (`pane_names.rs`).
            words.extend(self.float.panes(tab).into_iter().filter_map(|pane| self.given_name(pane)).map(str::to_string));
            // A tab that sleeps is found by the word that the other lists say of it, though its row has only the crescent.
            words.extend(sleep.map(|sleep| sleep.word().to_string()));
            if browser {
                // The Browser is found by the page that is open, and what ⇧↵ copies is its address.
                words.push(self.browser_page_url().to_string());
                if !self.browser_page_url().is_empty() {
                    entry = entry.copying(self.browser_page_url());
                }
            } else if let Some(cwd) = terminal.cwd.as_deref() {
                words.push(cwd.to_string_lossy().into_owned());
                entry = entry.copying(&cwd.to_string_lossy());
            }
            if let Some(root) = roots[index] {
                // Found by the name that was given to its project, and by its folder's name too: either is what a person looks for.
                words.push(self.config.project_label(root));
                words.push(projects::name_of(root));
            }
            if !browser {
                words.push(goto::last_lines(&terminal.screen_text(), 2));
            }
            entry = entry.knowing(&words.join(" "));
            // How its agent stands, as the tab list at the side says it: the mark of what it does, and for how long. What asks speaks for the tab first, then what works, then what finished.
            let standing = wants.or(working).or_else(|| badges.iter().find(|badge| matches!(badge.look, rail::Look::Done))).map(|badge| self.badge_standing_of(badge, &agents));
            if let Some(standing) = crate::palette::Standing::with_sleep(standing, sleep) {
                entry = entry.standing(standing);
            }
            if wants.is_some() {
                entry = entry.asking();
            } else if let Some(tint) = tint {
                entry = entry.tinted(mark::TINTS[tint].1);
            }
            // The tabs of a project are listed together, where its first tab is.
            let first = roots[index].map_or(index, |root| roots.iter().position(|other| *other == Some(root)).unwrap_or(index));
            rows.push((wants.is_some(), first, entry));
        }
        // A stable sort: those that ask come first, then the projects one after the
        // other, and the tabs of each keep their order.
        rows.sort_by_key(|(asks, first, _)| (!asks, *first));
        rows.into_iter().map(|(_, _, entry)| entry).collect()
    }

    /// The panes of the tabs that have several, a row for each, when the palette is set to list them (`palette_panes`): the name that the head of the pane shows (`head_title`: the tab's own name would
    /// call every pane of it the same), and under it the tab it is in and what it does or where it stands. It is found by its agent, its folder, its project and what its screen last said, as its tab is. A tab of one pane is its own row already (`tabs` are the rows of the tabs, which
    /// say what each is called), so it has none here; a pane that asks something of the person comes first.
    pub(super) fn palette_pane_entries(&self, tabs: &[Entry], cx: &gpui_kit::App) -> Vec<Entry> {
        let agents = self.agents(cx);
        let mut rows: Vec<Entry> = Vec::new();
        for (index, tab) in self.tabs.iter().enumerate() {
            let leaves = self.float.panes(tab);
            let Some(heading) = tabs.iter().find(|row| row.choice == Choice::Tab(index)).map(|row| row.title.as_str()).filter(|_| leaves.len() > 1) else {
                continue;
            };
            let root = self.tab_group(tab);
            for id in leaves {
                let Some(pane) = self.panes.get(&id) else {
                    continue;
                };
                let terminal = pane.terminal.read(cx);
                let browser = pane.browser.is_some();
                let badge = self.badges(&[id], &agents).into_iter().next();
                let folder = if browser { None } else { terminal.short_dir() };
                let doing = match &badge {
                    Some(badge) if matches!(badge.look, rail::Look::Waiting | rail::Look::Error | rail::Look::Working) => Some(badge.said.clone()),
                    _ => folder,
                };
                let detail = match doing {
                    Some(doing) => format!("{heading} \u{b7} {doing}"),
                    None => heading.to_string(),
                };
                let mut entry = Entry::pane(id, &self.head_title(id, cx), Some(&detail));
                if let Some(badge) = badge.as_ref().filter(|badge| !matches!(badge.look, rail::Look::Idle)) {
                    entry = entry.standing(self.badge_standing_of(badge, &agents));
                }
                if browser {
                    entry = entry.marked(crate::assets::GLOBE);
                } else if let Some(log) = terminal.chat().filter(|_| pane.shows_chat() && !pane.page) {
                    entry = entry.marked(mark::auto_logo(&log.who).unwrap_or(crate::assets::BOT));
                }
                let mut words: Vec<String> = badge.iter().flat_map(|badge| [badge.said.clone(), badge.look.word().to_string()]).collect();
                words.push(heading.to_string());
                if !browser {
                    if let Some(cwd) = terminal.cwd.as_deref() {
                        words.push(cwd.to_string_lossy().into_owned());
                        entry = entry.copying(&cwd.to_string_lossy());
                    }
                    words.push(goto::last_lines(&terminal.screen_text(), 2));
                }
                if let Some(root) = root {
                    words.push(self.config.project_label(root));
                    words.push(projects::name_of(root));
                }
                entry = entry.knowing(&words.join(" "));
                if badge.as_ref().is_some_and(|badge| matches!(badge.look, rail::Look::Waiting)) {
                    entry = entry.asking();
                }
                rows.push(entry);
            }
        }
        rows.sort_by_key(|entry| !entry.urgent);
        rows
    }

    /// How the rows of the tabs hang together, for the pages of the search that list them as a tree (`Palette::set_tree`, and the navigator of the panes where `navigator` is set, which also says which row is in front): a tab hangs from the project it is grouped under (`tab_group`), which
    /// is a row of its own wherever the window has a tab in it, and a pane of a tab that has several hangs from its tab. A tab that is in no project, and the one pane of a tab of one, hang from nothing and stand at the top.
    pub(super) fn tab_tree_shape(&self, navigator: bool) -> Shape {
        let mut shape = Shape::new();
        // A window of one tab lists no tab in the search (`palette_entries`), and so has nothing to hang from a project; the navigator lists the tabs and the panes of a window of one tab too.
        if !navigator && self.tabs.len() <= 1 && !self.config.palette_panes {
            return shape;
        }
        let tints = self.tab_tints();
        let mut grouped: Vec<&Path> = Vec::new();
        for (index, tab) in self.tabs.iter().enumerate() {
            if let Some(root) = self.tab_group(tab) {
                if !grouped.contains(&root) {
                    grouped.push(root);
                    shape.group(self.group_entry(root, tints.get(index).copied().flatten()));
                }
                shape.hang(&Choice::Tab(index), &Choice::Project(root.to_path_buf()));
            }
            let leaves = self.float.panes(tab);
            // The navigator opens with the light on the pane in front, or on its tab where the tab has one pane.
            if navigator && index == self.active {
                shape.in_front(&if leaves.len() > 1 { Choice::Pane(tab.focused) } else { Choice::Tab(index) });
            }
            if leaves.len() > 1 {
                for id in leaves {
                    shape.hang(&Choice::Pane(id), &Choice::Tab(index));
                }
            }
        }
        shape
    }

    /// The row of a project that the window has tabs in, as the tree lists it: what the list of projects says of it (its name, where it is, the branch it is on), but not that a tab is open in it, as the rows under
    /// it are the tabs. It wears the colour that its tabs wear.
    fn group_entry(&self, root: &Path, tint: Option<usize>) -> Entry {
        // The branch and the kind are known of a project that a pane is in.
        let found = self.panes.values().find_map(|pane| pane.project.as_ref().filter(|found| found.root == root));
        let branch = found.and_then(|found| found.branch.clone());
        let kind = found.map_or(projects::Kind::Git, |found| found.kind);
        let entry = if self.machine.is_some() {
            Entry::project(root, &projects::name_of(root), branch.as_deref(), kind, self.projects.far_home.as_deref(), false)
        } else {
            Entry::project(root, &self.config.project_label(root), branch.as_deref(), kind, crate::procinfo::home().as_deref(), false)
        };
        match tint {
            Some(tint) => entry.tinted(mark::TINTS[tint].1),
            None => entry,
        }
    }

    /// The two ways along a family from the pane in front: to the pane that began it, and to the panes it began (one row, which goes to the
    /// one that wants the person most and names them all). A pane that began none and was begun by none has no such row.
    fn family_entries(&self, cx: &gpui_kit::App) -> Vec<Entry> {
        let Some(front) = self.tabs.get(self.active).map(|tab| tab.focused) else {
            return Vec::new();
        };
        let mut panes: Vec<PaneId> = self.panes.keys().copied().collect();
        panes.sort_unstable();
        let (up, down) = crate::family::ways_from(front, &panes, |pane| self.session.parent_pane(pane));
        let mut entries = Vec::new();
        if let Some(parent) = up {
            entries.push(Entry::go_to_parent(&self.pane_name(parent, cx), parent));
        }
        if !down.is_empty() {
            let agents = self.agents(cx);
            let mut started: Vec<(u8, PaneId, String)> = down
                .into_iter()
                .map(|id| {
                    let look = agents.iter().find(|agent| agent.key.1 == id).map_or(rail::Look::Idle, |agent| agent.look);
                    (look.urgency(), id, self.pane_name(id, cx))
                })
                .collect();
            started.sort();
            let names: Vec<String> = started.iter().map(|(_, _, name)| name.clone()).collect();
            entries.push(Entry::go_to_started(&names, started[0].1));
        }
        entries
    }

    /// The row of `New Thread` names the agent that a press starts: the one that the rule takes (`agent_for_a_new_thread_in`). Where none can be started it is as it was, and a press says why.
    fn new_thread_row(&self, entry: Entry, cx: &gpui_kit::App) -> Entry {
        match self.new_thread_agent(cx) {
            Some(agent) => Entry { title: tr_f!("New Thread with {agent}", agent = agent), ..entry },
            None => entry,
        }
    }

    /// A command's row, with what it tells at its right: that its mode is on, or what it is set to now.
    pub(super) fn command_entry(&self, command: Command, editors: &[crate::editor::Found]) -> Entry {
        let entry = Entry::command(command);
        // A whole sentence for the computer the window is on and one for a computer that has a name: the place is a noun that another language puts in the case the verb takes.
        let there = self.machine.as_deref();
        match command {
            Command::UpdateThere => Entry {
                title: match there {
                    Some(there) => tr_f!("Update Cursio on {there}", there = there),
                    None => tr!("Update Cursio on this computer").to_string(),
                },
                ..entry
            },
            Command::SendFile => Entry {
                title: match there {
                    Some(there) => tr_f!("Send file to {there}\u{2026}", there = there),
                    None => tr!("Send file to this computer\u{2026}").to_string(),
                },
                ..entry
            },
            Command::FetchFile => Entry {
                title: match there {
                    Some(there) => tr_f!("Fetch file from {there}\u{2026}", there = there),
                    None => tr!("Fetch file from this computer\u{2026}").to_string(),
                },
                ..entry
            },
            Command::ForwardPort => Entry {
                title: tr!("Forward a port\u{2026}").to_string(),
                detail: Some(match there {
                    Some(there) => tr_f!("from {there}", there = there),
                    None => tr!("from this computer").to_string(),
                }),
                ..entry
            },
            Command::ClosePortForward | Command::CloseAllPortForwards | Command::KeepPortForward => Entry {
                detail: Some(match there {
                    Some(there) => tr_f!("on {there}", there = there),
                    None => tr!("on this computer").to_string(),
                }),
                ..entry
            },
            Command::OpenInCursor | Command::OpenInZed | Command::OpenInVsCode | Command::OpenInEditor => {
                self.editor_command_entry(command, entry, editors)
            }
            // The editor is this Mac's whatever computer the pane is on, so the row does not say "on devbox"; it says which editor.
            Command::OpenScrollbackInEditor => self.chosen_editor_shown(entry, editors, None),
            Command::Files if self.files.open => entry.showing(Show::On),
            Command::ToggleGlass if self.look.glass => while_on(command, entry).showing(Show::On),
            Command::ToggleSecureKeyboardEntry if self.config.secure_keyboard_entry => while_on(command, entry).showing(Show::On),
            // The panel stays up while the keyboard is elsewhere: the title says what a press does, which is to let it hide again.
            Command::KeepQuickTerminalOnTop if !self.config.quick_terminal.hide_on_blur => while_on(command, entry).showing(Show::On),
            Command::ToggleDensity if crate::scale::density() == crate::config::Density::Compact => while_on(command, entry).showing(Show::On),
            Command::TogglePaneStyle if crate::design::pane_style() == crate::config::PaneStyle::Compact => while_on(command, entry).showing(Show::On),
            Command::ToggleExtendedPalette if self.look.extended_in(self.theme.appearance) => while_on(command, entry).showing(Show::On),
            Command::ToggleActivityIdle if self.config.activity_idle => while_on(command, entry).showing(Show::On),
            Command::ToggleEachProcess if self.config.activity_each_process => while_on(command, entry).showing(Show::On),
            // The two orders of the list of what goes on are both listed, as the two lines of the funnel's menu are: the one in force carries the check mark.
            Command::GroupActivityBySession if self.config.eye_group == crate::config::EyeGroup::Session => entry.showing(Show::On),
            Command::GroupActivityByNeed if self.config.eye_group == crate::config::EyeGroup::NeedsYou => entry.showing(Show::On),
            Command::ToggleListModel if self.config.list_rows.shows_model() => while_on(command, entry).showing(Show::On),
            Command::ToggleFileIcons if self.config.file_icons == crate::config::FileIcons::Colour => while_on(command, entry).showing(Show::On),
            Command::ToggleOnlyOnline if self.config.computers_only_online => while_on(command, entry).showing(Show::On),
            Command::ToggleTabStatus if self.config.tab_status => while_on(command, entry).showing(Show::On),
            Command::NavButtons if self.config.nav_buttons => while_on(command, entry).showing(Show::On),
            Command::ToggleActivity if self.sidebar.activity => while_on(command, entry).showing(Show::On),
            Command::ToggleGitBlame if self.preview_blame_on() => while_on(command, entry).showing(Show::On),
            // The row that puts the floats away brings them back while none is drawn and a press of it put some away: the title says which a press does (b2272).
            Command::MinimizeAllFloatingPanes if self.tabs.get(self.active).is_some_and(|tab| self.float.all_can_come_back(tab.id)) => while_on(command, entry),
            // The title says what a press does to the tab in front: it lets the tab speak again while it is muted, and mutes it otherwise (b4152).
            Command::MuteTab if self.tabs.get(self.active).is_some_and(|tab| self.muted.is(tab.id)) => while_on(command, entry),
            // The title says the side a press goes to; there is no `On` for a choice of two places.
            Command::TabsSide if self.config.tabs_side == TabsSide::Right => while_on(command, entry),
            // The same for the strip's edge: the title says the edge a press goes to.
            Command::TabsStripAt if self.config.strip_at == crate::config::StripAt::Bottom => while_on(command, entry),
            // The title says where a press goes: out of full screen while the window fills the screen, into it otherwise. The last frame noted which.
            Command::ToggleFullScreen if self.full_screen.get() => while_on(command, entry),
            Command::ZenMode if self.zen_on() => while_on(command, entry),
            // In the window of an agent the one command takes the agent back to the window it came from (`agent_window.rs`): the title says so.
            Command::MoveToWindow if self.agent.is_some() => while_on(command, entry),
            // The title says where a press goes: back beside the panes while the panel fills the window, over it otherwise.
            Command::FilesFill if self.files.fills => while_on(command, entry),
            // Opening the pull request is updating it once the branch has one, and the row says which.
            Command::AskPullRequest => match self.git_ask_title(command) {
                Some(title) => Entry { title, ..entry },
                None => entry,
            },
            Command::ZoomInterfaceReset => entry.showing(Show::Value(format!("{}%", crate::scale::percent()))),
            // The title says the look a press goes to, the other of the two; the look it is now stays at the right.
            Command::ToggleAppearance => {
                let goes_to = if self.theme.appearance == crate::theme::Appearance::Dark { tr!("Switch to light") } else { tr!("Switch to dark") };
                Entry { title: goes_to.to_string(), ..entry }.showing(Show::Value(self.theme.appearance.name().to_string()))
            }
            Command::ChangeTheme => {
                let name = crate::theme::schemes::find(self.theme.scheme).map_or("", |scheme| scheme.name);
                entry.showing(Show::Value(name.to_string()))
            }
            // The look of each side of the pair, as the file says it (Cursio's own look of the side where it says none), whatever the window wears now.
            Command::ChangeLightTheme => entry.showing(Show::Value(self.config.theme_pair().scheme(crate::theme::Appearance::Light).name.to_string())),
            Command::ChangeDarkTheme => entry.showing(Show::Value(self.config.theme_pair().scheme(crate::theme::Appearance::Dark).name.to_string())),
            Command::ChangeInterfaceStyle => entry.showing(Show::Value(self.look.style().name().to_string())),
            _ => entry,
        }
    }

    /// Whether the terminal pane in front has its prompt bar open: the row of the bar says what a press does, and the bar is the pane's own.
    fn prompt_bar_is_open(&self, cx: &gpui_kit::App) -> bool {
        self.focused_pane().filter(|pane| !pane.shows_chat()).is_some_and(|pane| pane.view.read(cx).prompt_bar.is_some())
    }

    /// The list of all the tabs, for when the bar has no room to show them all.
    pub(super) fn open_tabs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let was_tabs = self.palette.as_ref().is_some_and(|palette| palette.read(cx).is_tabs());
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        if was_tabs {
            return;
        }
        let entries = self.tab_entries(cx);
        let theme = self.theme;
        let palette = cx.new(|cx| Palette::tabs(entries, theme, window, cx));
        self.show_palette(palette, window, cx);
    }

    /// The navigator of the panes: the projects of the window with their tabs and the panes of each tab, all in sight and the light on the pane in front, to go to one by where it stands (Rex's page of the panes). It is
    /// the tree that the list of a `#` shows, opened to its leaves, with the computers that need a new try under it and `New tab` at its foot. The same command closes it again.
    pub(super) fn open_pane_navigator(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let was_navigator = self.palette.as_ref().is_some_and(|palette| palette.read(cx).is_navigator());
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        if was_navigator {
            return;
        }
        let (entries, shape) = self.navigator_rows(cx);
        let theme = self.theme;
        let palette = cx.new(|cx| Palette::navigator(entries, shape, theme, window, cx));
        self.show_palette(palette, window, cx);
        self.keep_standings_fresh(cx);
    }

    /// What the navigator of the panes lists and how it hangs together: the rows of the tabs and of their panes (every tab with several panes, whatever `palette_panes` says), a `Reconnect` for each computer
    /// that needs a new try, and `New tab`, which the page pins under the rows and which is found by `new session` as well.
    pub(super) fn navigator_rows(&self, cx: &gpui_kit::App) -> (Vec<Entry>, Shape) {
        let tabs = self.tab_entries(cx);
        let panes = self.palette_pane_entries(&tabs, cx);
        let mut entries = tabs;
        entries.extend(panes);
        entries.extend(self.reconnect_entries(cx));
        entries.push(self.command_entry(Command::NewTab, &[]).knowing_by(tr_const!("new session create add")));
        (entries, self.tab_tree_shape(true))
    }

    /// `Reconnect NAME` for each computer over ssh whose link is down, being picked up again or silent: the words under its name are the ones its heading says (`sidebar::says`), and the press is the
    /// menu's `Try again` for it. A computer that is well, one that is only being reached and This Mac have none.
    fn reconnect_entries(&self, cx: &gpui_kit::App) -> Vec<Entry> {
        let machines = self.machines.read(cx);
        let mut stuck: Vec<Entry> = Vec::new();
        for (ix, chip) in machines.chips.iter().enumerate() {
            if self.computer_menu_rows(ix, cx).contains(&super::computer_menu::ComputerRow::Again) {
                let standing = self.computer_why(ix, cx).map(|why| why.title).unwrap_or_default();
                stuck.push(Entry::reconnect(&chip.name, &standing));
            }
        }
        crate::machine_order::sorted(stuck, &self.config.machine_order, |entry| match &entry.choice {
            Choice::Reconnect(name) => name.as_str(),
            _ => "",
        })
    }

    /// The tabs that were closed lately, to bring one back: a list of its own, the latest first.
    pub(super) fn open_closed_tabs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        if self.closed.is_empty() {
            self.say_plain_here(tr!("No tab was closed lately").to_string(), cx);
            return;
        }
        let home = crate::procinfo::home();
        let entries: Vec<Entry> = self
            .closed
            .iter()
            .enumerate()
            .map(|(index, closed)| {
                let (title, detail) = tabs::closed_line(closed, home.as_deref());
                Entry::closed(index, &title, &detail)
            })
            .collect();
        let theme = self.theme;
        let palette = cx.new(|cx| Palette::closed(entries, theme, window, cx));
        self.show_palette(palette, window, cx);
    }

    /// The schedules of the config, to run one now: a list of its own, as it is written in the file.
    pub(super) fn open_schedules(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        let entries: Vec<Entry> = self
            .config
            .schedules
            .list
            .iter()
            .map(|schedule| Entry::schedule(&schedule.name, &crate::schedule_words::when_words(&schedule.when), !schedule.enabled))
            .collect();
        let nothing = tr!("No automation yet: Settings, Automations says how to add one").to_string();
        let theme = self.theme;
        let palette = cx.new(|cx| Palette::schedules(entries, nothing, theme, window, cx));
        self.show_palette(palette, window, cx);
    }

    /// Asks the session server to start a run of a schedule, as `cursio schedule run` does: what it says of it is told, and the run
    /// comes up as a tab and in the rail's inbox as any other.
    fn run_schedule(&mut self, name: String, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let asked = name.clone();
            let answer = cx.background_executor().spawn(async move { crate::schedule_cmd::ask_to_run(&asked) }).await;
            let said = match answer {
                Ok(text) => text,
                Err(why) => why,
            };
            let _ = this.update(cx, |_, cx| cx.emit(WorkspaceEvent::Tell(said)));
        })
        .detach();
    }

    /// Whether the pane in front is a Terminal that has a block of a program with a lens of its own (`cmdblocks::command_lens`): the command line of
    /// one began with `cargo tree`, `npm why`, `ls -l` and the like. Only then is the palette command of that lens listed.
    fn front_has_lens(&self, lens: crate::blocks::OutputLens, cx: &gpui_kit::App) -> bool {
        self.focused_pane().is_some_and(|pane| !pane.shows_chat() && pane.view.read(cx).has_lens(lens, cx))
    }

    /// `front_has_lens` for a lens of a text (`Json`, `Stacktrace`), which has a switch: the command is listed while the switch is on, or while the lens is at
    /// work on the block that the command would take, so that the way back from a lens that is at work does not go with its switch (`TerminalView::offers_lens`).
    fn front_offers_lens(&self, lens: crate::blocks::OutputLens, cx: &gpui_kit::App) -> bool {
        self.focused_pane().is_some_and(|pane| !pane.shows_chat() && pane.view.read(cx).offers_lens(lens, cx))
    }

    /// What the palette lists: the agents that can be started, then what the
    /// window can do, then the tabs, to go to one by name.
    pub(super) fn palette_entries(&self, cx: &gpui_kit::App) -> Vec<Entry> {
        // A row opens the agent in the form that its person chose for it (`agents::opens_in`): the one that a tile of the new tab and a session mean as well. The other form is ⌥↵. The window
        // of a Computer keeps its rows as they were: what an agent there is made of is not known from here. The agent is started THERE, so the rows are the agents that the Computer said it has (`programs_there`).
        let here = self.machine.is_none();
        let mut entries: Vec<Entry> = agents::available(&self.candidates, self.programs_there().unwrap_or(&self.found), here)
            .into_iter()
            .map(|agent| Entry::agent(&if here { agents::opening_in(&self.config, agent) } else { agent }))
            .collect();
        // The profiles that a person made, by their names, among the agents that can be started: a line of the menu of the `+` had no other door (`profile_tab::rows`).
        if !self.config.profiles.is_empty() {
            entries.extend(profile_tab::rows(&self.profile_lines()));
        }
        // The agent in this pane, when it has both forms: the other one is a choice away (while one is opening, the one it came from).
        if let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused)
            && let Some((agent, to)) = self.switch_offer(id, cx)
        {
            entries.push(Entry::switch(&agent, to == Form::Chat));
        }
        // The list of what runs in the pane in front, where something does: what the agent of a Thread left running, or the programs of a Terminal.
        if let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused)
            && let Some(thread) = self.running_in(id, cx)
        {
            entries.push(Entry::show_running(thread));
        }
        // The settings of the agent, where the pane in front is a Thread of an agent that has a sheet (omp, or one that reads its own files).
        if let Some(chat) = self.front_settings_thread(cx) {
            let who = chat.read(cx).settings_door(cx).map(|door| door.trim_end_matches(" settings"));
            entries.push(match who {
                Some(who) if who != "omp" => Entry::thread_settings_of(who),
                _ => Entry::thread_settings(),
            });
        }
        // The layout of the tabs is offered as the other one, and not as what it is. A task is made on this Mac, and
        // can be archived from a tab that is in one that Cursio made.
        let task = self.task_here(cx);
        let in_task = task.is_some();
        // What a task's project has a command for, and whether its dev server is up: read once for the whole list.
        let task_actions = task.as_ref().map(|here| self.task_run_actions(here)).unwrap_or_default();
        let task_serving = task.as_ref().is_some_and(|here| self.task_serving(here, cx));
        let front = self.tabs.get(self.active);
        let editors = editors_in_a_blink();
        // What the two lines that close other tabs would close is read once, and only when the list gets to them.
        let closes = std::cell::OnceCell::new();
        // What waits for the person is read once too, for the two rows that are listed by it.
        let waits = std::cell::OnceCell::new();
        // What the card that the keys of the Board are on offers, for the three rows that stand for its buttons (`overview/acts_by_name.rs`): read once, and only when the list gets to one of them.
        let board = std::cell::OnceCell::new();
        entries.extend(
            Command::ALL
                .iter()
                .filter(|command| match command {
                    Command::VerticalTabs => !self.vertical() || self.sidebar.away,
                    Command::HorizontalTabs => self.vertical() && !self.sidebar.away,
                    // The tabs that hide are said wherever they stand and do not hide yet: the list (vertical tabs) and the strip along the top or the foot hide by the same key (his A1039f).
                    // To let them stay is said wherever the file says they hide.
                    // `Hidden` is a way of hiding as well: from it the tabs can go to `On hover` (the first) or to staying (the second).
                    Command::HideTabListUntilNeeded => self.config.tabs_hide != crate::config::TabsHide::Auto,
                    Command::AlwaysShowTabList => self.config.tabs_hide.hides(),
                    // The tabs that are `Hidden` are brought by hand while they are not on show (`tabs_hidden.rs`): the list's drawer, or the strip.
                    Command::RevealTabs => self.reveal_is_offered(),
                    // A glance at the bar is offered while the window hides something at the top that is not on show (`glance.rs`).
                    Command::GlanceAtBar => self.bar_has_something_away(),
                    // The whole tabs put away and brought back, the list or the bar (`sidebar_swipe.rs`, his A1212c): said where they stand in the layout, and the way back where they are away. Tabs that hide
                    // by the setting have their drawer or strip and the key, and the bar of a window in Zen is not there to put away.
                    Command::HideTabList => !self.config.tabs_hide.hides() && !self.tabs_are_away() && (self.vertical() || !self.zen_on()),
                    Command::ShowTabList => self.tabs_are_away(),
                    // The eye of the list, for the person whose list has none (the calm set hides it, `build149`): where the tabs are vertical, away or not.
                    Command::ToggleActivity => self.vertical(),
                    // The side of the list is said where the list is: with the tabs along the top the key stays in the file and nothing is offered.
                    Command::TabsSide => self.vertical(),
                    // The edge of the strip is said where the strip is: with the list there is no strip and the key stays in the file.
                    Command::TabsStripAt => !self.vertical(),
                    // The window's top row says what it does in every layout (`chrome`): each of the three ways is offered while the row is not that way already, so a title says where a press goes.
                    Command::ToolbarOnHover => self.config.chrome_shows() != crate::config::ChromeShows::Hover,
                    Command::ToolbarAlways => self.config.chrome_shows() != crate::config::ChromeShows::Always,
                    Command::ToolbarHidden => self.config.chrome_shows() != crate::config::ChromeShows::Hidden,
                    // A row that is `hidden` is brought by hand while it is away (`glance.rs`): it comes for a few seconds, as a glance at the bar does.
                    Command::RevealToolbar => self.config.chrome_shows() == crate::config::ChromeShows::Hidden && self.toolbar_is_away(),
                    // The lens that folds a long output has no door in the palette while its switch is off (`terminal.lens_long`).
                    Command::FoldLongOutput => self.config.terminal.lens_long,
                    // The lenses of a program are listed where the pane in front has a block of one: a command line that starts with it.
                    Command::TreeLens => self.front_has_lens(crate::blocks::OutputLens::Tree, cx),
                    Command::ListingLens => self.front_has_lens(crate::blocks::OutputLens::Listing, cx),
                    // The lenses of a text are listed in the same way, and the switch of each hides its command as it hides the lens (`terminal.lens_json`, `terminal.lens_stacktrace`).
                    Command::JsonLens => self.front_offers_lens(crate::blocks::OutputLens::Json, cx),
                    Command::StacktraceLens => self.front_offers_lens(crate::blocks::OutputLens::Stacktrace, cx),
                    Command::NewTask => self.machine.is_none(),
                    // What is this Mac's own (its dialogs, its folders, its command line, the sessions of its server) is listed in the window of another computer too, quiet, with the reason, so that a word
                    // that finds it says why it does nothing there (`Command::this_macs_own`, and the quiet row made below).
                    Command::OpenFolder | Command::OpenRepository | Command::InstallCommandLine | Command::GoToFolderInNewTab | Command::JoinSession | Command::ImportThread => true,
                    // The paths are this Mac's, and the one that is picked is typed into the pane that has the keyboard: a window of another computer lists
                    // none, and a window with no tab has no pane to type into.
                    Command::InsertRecentPath => self.machine.is_none() && front.is_some(),
                    // A `cd` is typed on the line of a shell that stands at its prompt, in this Mac's window: a Thread, a program in the pane, a page and a window of another computer have none to give it to.
                    Command::GoToDirectory => self.machine.is_none() && front.is_some_and(|tab| self.at_a_shell_prompt(tab.focused, cx)),
                    // The folders are this Mac's too, and the one that is picked is gone to by the pane that has the keyboard, which can be told to only where a shell waits for a command.
                    Command::GoToRecentDirectory => self.machine.is_none() && self.front_is_at_a_prompt(cx),
                    // The Thread in front, once something has been said in it: the pane that has a document, as the line of its head menu has (`has_thread_document`).
                    Command::ExportThread | Command::ExportThreadMarkdown => front.is_some_and(|tab| self.has_thread_document(tab.focused, cx)),
                    // A pane to put away is the one with the keyboard; the cards are fanned when there are some.
                    Command::ParkPane => front.is_some(),
                    // The head that is asked for is the one of the pane with the keyboard, and there is nothing to ask for while every head is drawn whole (`pane_head_shows.rs`).
                    Command::RevealPaneHead => front.is_some() && self.config.pane_head != crate::config::PaneHeadShows::Always,
                    Command::ParkedPanes => !self.parked_panes.is_empty(),
                    // A pane that is tiled is the one that `Float pane` is about, and a float goes back by `Dock pane`: the one that fits is listed. Where a tiled pane cannot float (alone in its
                    // tab, the Browser, a tab that keeps three floats) the row stays, quiet, with the reason (`float_entry`), so that the word finds it and says why.
                    Command::PopOutPane => front.is_some_and(|tab| self.float_hand(tab.focused) != float::Hand::Return),
                    Command::ReturnPaneToSplit => front.is_some_and(|tab| self.float_hand(tab.focused) == float::Hand::Return),
                    // A float that has the keyboard is put away, or every float of the tab that is drawn; a float that is put away has no keyboard.
                    // A new float needs a tab with room for one more of the three (the split's size does not matter: it is not touched); the row of a tab that keeps three says so.
                    Command::NewFloatingPane => front.is_some(),
                    Command::MinimizeFloatingPane => front.is_some_and(|tab| self.float.get(tab.id, tab.focused).is_some_and(|float| !float.minimized)),
                    // The same float that can be put away can go on to the next corner; a tiled pane has no corner to move to.
                    Command::MoveFloatingPaneToNextCorner => front.is_some_and(|tab| self.float.get(tab.id, tab.focused).is_some_and(|float| !float.minimized)),
                    // The same row is the way back while no float is drawn and its last press put some away (b2272).
                    Command::MinimizeAllFloatingPanes => front.is_some_and(|tab| self.float.drawn(tab.id).next().is_some() || self.float.all_can_come_back(tab.id)),
                    // A shell is restarted in a Terminal: a Thread has none, and a window with no tab has no pane.
                    Command::RestartShell => front.is_some_and(|tab| self.panes.get(&tab.focused).is_some_and(|pane| !pane.shows_chat())),
                    // A tab moves where there is a place to move it to.
                    Command::MoveTabLeft => self.active > 0,
                    Command::MoveTabRight => self.active + 1 < self.tabs.len(),
                    // Up and down are rows of the list at the side, inside the project of the tab; along the top they are left and right.
                    Command::MoveTabUp => self.can_move_front_row(-1, cx),
                    Command::MoveTabDown => self.can_move_front_row(1, cx),
                    // The review of the Changes list (`card::viewed`): a walk and "Mark all viewed" while a listed file is not viewed, and
                    // "Clear viewed" while a file of the project is.
                    Command::NextUnviewed | Command::MarkAllViewed => self.viewed_can_mark(),
                    Command::PreviousFile => self.viewed_can_walk(),
                    Command::ClearViewed => self.viewed_can_clear(),
                    Command::ArchiveTask => in_task,
                    Command::ClearBuildOutput => in_task,
                    // A task's own commands: the project has one for it, or a dev server of the task is up.
                    Command::RunTask => task_actions.contains(&crate::worktree::run::Action::Run),
                    Command::TestTask => task_actions.contains(&crate::worktree::run::Action::Test),
                    Command::BuildTask => task_actions.contains(&crate::worktree::run::Action::Build),
                    Command::StopTaskRun => task_serving,
                    // What is done with the changes of the project that is shown.
                    Command::Commit | Command::Push | Command::CreatePullRequest | Command::StageAll | Command::CleanUpBranches => self.files.tree.is_some(),
                    // The picker of branches is the Changes panel's: it is listed where the panel has a project to show.
                    Command::OpenBranchPicker => self.files.tree.is_some(),
                    // The bar that asks for a line is the viewer's: it is listed while the file in it shows lines.
                    Command::GoToLine => self.preview_has_lines(),
                    // The column of who wrote each line is the viewer's: it is listed while a file of this computer is shown as its lines.
                    Command::ToggleGitBlame => self.preview_can_blame(),
                    // The link to a file is the viewer's: it is listed while a file of this computer is looked at.
                    Command::CopyRemoteLink => self.preview_can_link(),
                    // A note goes on a session that the pane in front has: its agent has said which (a Thread's, or one that was gone back to).
                    Command::SessionNote => self.focused_session_key(cx).is_some(),
                    // The walk through the lines that a search found is offered while it has lines to go through (`text_hits.rs`).
                    Command::NextSearchResult | Command::PreviousSearchResult => self.goto.text_hits.is_some(),
                    // The gallery lists the pictures of a Thread: the pane in front has to be one.
                    Command::OpenGallery => front.is_some_and(|tab| self.panes.get(&tab.focused).is_some_and(Pane::shows_chat)),
                    // The fold of the Sessions list takes the session of the pane in front and gives it back (b3700): one line for each end, by where the session stands now.
                    Command::ArchiveSession => self.focused_session_archived(cx) == Some(false),
                    Command::UnarchiveSession => self.focused_session_archived(cx) == Some(true),
                    // Redo is offered straight after an undo of an archive and for the seven seconds that the key has (`card/session_redo.rs`, b3604).
                    Command::Redo => self.files.card.archived_lately.can_redo(widgets::now()),
                    // The update that waits goes on once no agent is at work: only where the window installs an update itself and has one (`update_window.rs`, b3538).
                    Command::InstallUpdateWhenIdle => self.update_idle_offered(),
                    // The filter at the foot of the tab list is where the keyboard goes: offered where that filter is drawn (`foot_filter.rs`).
                    Command::FocusFilter => self.filter_is_here(),
                    // The sessions are read again while some are shown, as rows of the list or as the card (`palette_words.rs`).
                    Command::RefreshSessions => self.refresh_sessions_offered(),
                    // More lines are opened in a change that is open over the panes and has some to open.
                    Command::ShowMoreLines => self.peek_can_show_more(),
                    // The file that is open in the viewer, on this Mac, is the one that is shown at a revision.
                    Command::OpenFileAtRevision => self.previewing() && self.machine.is_none(),
                    // The four ways back to a pane that had the keyboard are listed while there is a pane to go to (`pane_trail.rs`); the ones for the tab count the tab's panes only.
                    Command::GoToRecentPane | Command::FocusBackInWindow => self.trail_has_a_place(false),
                    Command::GoToRecentPaneInTab | Command::FocusBackInTab => self.trail_has_a_place(true),
                    // A pane is named where there is one to name: the one with the keyboard, and not the page of a new tab (`pane_names.rs`).
                    Command::RenamePane => front.is_some_and(|tab| self.can_rename_pane(tab.focused)),
                    // A Terminal is made new where the pane in front is one: not a Thread, a Browser or the page of a new tab (`pane_reset.rs`).
                    Command::ResetTerminal => front.is_some_and(|tab| self.can_reset_terminal(tab.focused)),
                    // The page is asked for again where a Browser pane is drawn (`browser_view/pane.rs`).
                    Command::HardReload => self.browser_shown(),
                    // Back and Forward are listed while there is a place to go to (`nav_history.rs`).
                    Command::GoBack => self.nav_can_here(false, cx),
                    Command::GoForward => self.nav_can_here(true, cx),
                    // F6 moves between the areas of a window that has a tab (which of them are drawn is for the key to see).
                    Command::NextArea | Command::PreviousArea => front.is_some(),
                    // The asks of the agent about git are offered while they fit the project as the Changes view knows it; handing an
                    // issue over needs a folder to ask GitHub in, and a task is made on this Mac.
                    Command::AskCommit
                    | Command::AskCommitPush
                    | Command::AskPullRequest
                    | Command::AskReview
                    | Command::AskFixComments
                    | Command::AskConflicts => self.git_ask_offered(**command),
                    Command::HandOffIssue => self.files.tree.is_some() && self.machine.is_none(),
                    Command::HandOffIssueHere => self.files.tree.is_some(),
                    // Only over a Thread that may be asked something beside (or already has the card open): the same question as the menu's.
                    Command::AskOnTheSide => front.is_some_and(|tab| self.side_thread_in(tab.focused, cx).is_some()),
                    // The pane that has the keyboard, where it can be marked as unread: not a page, not one that rings, not an agent at work (`card/read_marks.rs`, his b4146).
                    Command::MarkAsUnread => front.is_some_and(|tab| self.can_mark_unread(tab.focused, cx)),
                    // The pin and the project line that fit the tab in front; what needs another tab, or a closed one.
                    Command::PinTab => !front.is_some_and(|tab| tab.pinned),
                    Command::UnpinTab => front.is_some_and(|tab| tab.pinned),
                    // One row mutes the tab in front and lets it speak again: it is listed over any tab, and its title says which a press does (`command_entry`, b4152).
                    Command::MuteTab => front.is_some(),
                    Command::KeepWithProject => {
                        front.is_some_and(|tab| tab.kept_with.is_none() && self.tab_group(tab).is_some())
                    }
                    Command::LetGoOfProject => front.is_some_and(|tab| tab.kept_with.is_some()),
                    // A project of the window that the tab in front, and the tabs chosen with it, are not all in already (b4266): the page needs one; the two neighbours need the project beside the tab's own, in the order of the headings.
                    Command::MoveTabToProject => front.is_some_and(|tab| self.can_move_to_a_project(tab.id)),
                    Command::MoveTabToPreviousProject => front.is_some_and(|tab| self.neighbour_project(tab.id, tab_to_project::Beside::Before, cx).is_some()),
                    Command::MoveTabToNextProject => front.is_some_and(|tab| self.neighbour_project(tab.id, tab_to_project::Beside::After, cx).is_some()),
                    // The pane that has the keyboard, where there is another tab to put it in or company in its tab to leave, so that a name typed can make a tab (b5118, `pane_to_tab.rs`).
                    Command::MovePaneToTab => front.is_some_and(|tab| self.can_move_pane_by_words(tab.focused)),
                    // The layouts are of the project of the tab in front: the page is listed over any tab, and the one that takes a layout away where the project has one (`layouts.rs`).
                    Command::Layouts => front.is_some(),
                    Command::DeleteLayout => self.has_layouts_here(),
                    // A pane is shown beside another of a tab of its own: the window needs two tabs, a comparison that is on has them (`compare_panes.rs`).
                    Command::CompareWith => self.can_compare(self.active),
                    // The lock is of the project the tab in front is grouped under: offered to lock one that is not locked, to unlock one that is.
                    Command::LockProjectTabs => front.and_then(|tab| self.tab_group(tab)).is_some_and(|root| !self.is_project_locked(root)),
                    Command::UnlockProjectTabs => front.and_then(|tab| self.tab_group(tab)).is_some_and(|root| self.is_project_locked(root)),
                    // Where they would close a tab, as the lines of a tab's menu are pressed only where they would (`closes_some`): the pinned tabs are left by both, and the last tab has none after it.
                    Command::CloseOtherTabs => closes.get_or_init(|| self.closes_some_now(cx)).0,
                    Command::CloseTabsToTheRight => closes.get_or_init(|| self.closes_some_now(cx)).1,
                    // The panes of the tab in front, the floats counted: there is another to close when it has more than the one that has the keyboard (b1618).
                    Command::CloseOtherPanes => front.is_some_and(|tab| self.float.panes(tab).len() > 1),
                    // The twelve that go to a side of the pane that has the keyboard (`pane_keys.rs`): there is a side to go to only where the tab has another pane.
                    Command::FocusPaneLeft | Command::FocusPaneRight | Command::FocusPaneUp | Command::FocusPaneDown | Command::ResizePaneLeft | Command::ResizePaneRight | Command::ResizePaneUp | Command::ResizePaneDown | Command::MovePaneLeft | Command::MovePaneRight | Command::MovePaneUp | Command::MovePaneDown => front.is_some_and(|tab| self.float.panes(tab).len() > 1),
                    // The tab that was in front before this one, when it is still there (`tab_history.rs`): the same question as closing the tab in front asks.
                    Command::GoToRecentTab => self.tab_to_return_to(self.active).is_some(),
                    // Another project of the list that is not folded away to walk to (`project_walk.rs`): a window with one project, or with the others folded, has none.
                    Command::NextProject | Command::PreviousProject => self.can_walk_to_another_project(),
                    // The tab that was in front last of another project than the one in front, when it is still there: the same question as `Go to recent tab` asks of tabs.
                    Command::GoToRecentProject => front.is_some_and(|tab| self.tab_in_another_project(tab.id).is_some()),
                    // The same two questions as `Back` and `Go to recent tab` ask, of the tabs of the project the tab in front is in; the pane walk asks the trail (`pane_trail.rs`).
                    Command::BackInProject => self.nav_can_in_project(),
                    Command::GoToRecentTabInProject => self.tab_to_return_to_in_project(self.active).is_some(),
                    Command::FocusBackInProject => self.trail_has_a_place_in_project(),
                    // The project of the tab in front is what is renamed: a tab of no project has none.
                    Command::RenameProject => front.is_some_and(|tab| self.tab_group(tab).is_some()),
                    // Two agents are what there is to go between (`agent_walk.rs`): a window with one has no other to go to.
                    Command::NextAgent | Command::PreviousAgent => self.tabs_with_agents(cx).len() > 1,
                    // The list of the tabs by when they were in front has a row to go to with two tabs or more (`recent_tabs.rs`).
                    Command::RecentTabs | Command::RecentTabsOldest => self.tabs.len() >= 2,
                    Command::ReopenClosedTab | Command::ReopenClosedTabs => !self.closed.is_empty(),
                    Command::ForwardPort | Command::UpdateThere | Command::SendFile | Command::FetchFile => self.machine.is_some(),
                    // The forwards of the Computer are listed while it has one to act on: one to close, and one that was made on demand to keep.
                    Command::ClosePortForward | Command::CloseAllPortForwards => self.has_port_forwards(false),
                    Command::KeepPortForward => self.has_port_forwards(true),
                    // Zoom needs a tab with company; Unzoom a pane that is zoomed; a pane breaks out of a tab that has others.
                    Command::ZoomPane => front.is_some_and(|tab| tab.zoomed.is_none() && tab.root.zoomable(self.float.lead(tab))),
                    Command::UnzoomPane => front.is_some_and(|tab| tab.zoomed.is_some()),
                    // Zen needs a tab to keep one view of; while it is on, the row is the way out whatever the tab is.
                    Command::ZenMode => front.is_some() || self.zen_on(),
                    Command::BreakPaneOut => front.is_some_and(|tab| self.float.panes(tab).len() > 1),
                    Command::UndoLastTurn => self.turn_to_undo(cx).is_some(),
                    // Over a Thread, running or not: the word finds its row at any time, and the row says why it cannot act while nothing runs (`stop_door.rs`).
                    Command::StopAgent => self.stop_agent_is_listed(),
                    // Only over a Thread that has a message of the person in it, which is what the two commands walk between.
                    Command::ThreadPreviousPrompt | Command::ThreadNextPrompt => {
                        front.and_then(|tab| self.panes.get(&tab.focused)).filter(|pane| pane.shows_chat()).and_then(|pane| pane.chat.clone()).is_some_and(|chat| chat.read(cx).has_prompts(cx))
                    }
                    // Only where the agent in the pane has a hand-off door (a session and another agent to take it).
                    Command::HandOff => front.is_some_and(|tab| self.has_door(tab.focused, cx)),
                    Command::DesignGallery => crate::design::gallery::available(),
                    // The editors that are installed, for the file in the card or the folder of the project.
                    Command::OpenInCursor => self.editor_door_listed(crate::editor::Which::Is(crate::editor::Editor::Cursor), &editors),
                    Command::OpenInZed => self.editor_door_listed(crate::editor::Which::Is(crate::editor::Editor::Zed), &editors),
                    Command::OpenInVsCode => self.editor_door_listed(crate::editor::Which::Is(crate::editor::Editor::VsCode), &editors),
                    Command::OpenInEditor => self.editor_door_listed(crate::editor::Which::Chosen, &editors),
                    // The Terminal in front has a screen and its history to read; a Thread's words are not that.
                    Command::OpenScrollbackInEditor => front.is_some_and(|tab| self.scrollback_door_listed(tab.focused, &editors)),
                    Command::CopySessionId => front
                        .and_then(|tab| self.panes.get(&tab.focused))
                        .is_some_and(|pane| super::pane_view::pane_session_id(pane.shows_chat(), pane.terminal.read(cx)).is_some()),
                    // The link is of a Thread and the session it has said: a plain shell, or an agent that has not said which, has none to copy. Shift-Command-C is the Terminal's own (the last output) in an agent's
                    // own screen, so the row stands over a Thread only, as the two prompt keys' rows do, and the key that it shows is the one that does it.
                    Command::CopyThreadLink => front.is_some_and(|tab| self.panes.get(&tab.focused).is_some_and(|pane| pane.shows_chat()) && self.thread_link_of(tab.focused, cx).is_some()),
                    // The agent in front goes out into a window of its own: listed over an agent that runs in this window, and over nothing else; in the window of an agent that was taken out
                    // of another, over that agent, where it is the way back (`agent_window.rs`).
                    Command::MoveToWindow => front.is_some_and(|tab| self.can_move_to_window(tab.focused, cx) || self.can_move_back_to_window(tab.focused, cx)),
                    // Any pane has a number: the one `cursio ps` prints for it. A window with no tab has no pane.
                    Command::CopyPaneNumber => front.is_some_and(|tab| self.panes.contains_key(&tab.focused)),
                    // The Thread with the keyboard, where its agent is up: one that sleeps has nothing to let go of, and a pane that is no Thread has no agent to.
                    Command::SleepThread => front.is_some_and(|tab| self.can_be_put_to_sleep(tab.focused, cx)),
                    // Any Thread whose agent is up but the one with the keyboard: `Sleep` is the line for that one.
                    Command::SleepIdleTabs => front.is_some_and(|tab| self.panes.keys().any(|id| *id != tab.focused && self.can_be_put_to_sleep(*id, cx))),
                    // The list is drawn over the panes of a window that has a tab: the window with none draws no overlay (`empty_window::NOT_HEARD`).
                    Command::Notices => front.is_some(),
                    // The rows about the automations stand where they do something: the list over a window that has a tab, the picker where there is an automation to run, and the card of the runs
                    // where a run is news (`automation_rows`).
                    Command::ShowAutomations | Command::RunSchedule | Command::ShowScheduleRuns => automation_rows::listed(
                        **command,
                        automation_rows::Facts {
                            tab: front.is_some(),
                            automations: self.config.schedules.list.len(),
                            news: !self.run_news().is_empty(),
                            elsewhere: self.machines.read(cx).chips.len() > 1,
                        },
                    ),
                    // Where a press goes nowhere the row is left out, by the question of each group (`palette_goes_somewhere.rs`): another tab to step to; an agent that waits, the inbox's
                    // wherever it is and the jump key's in another tab or on another computer; a project to fold, or folded; the blocks of a shell, which only a Terminal has.
                    Command::NextTab | Command::PreviousTab => front.is_some() && command.listed_when(crate::os_words::windows_words()) && self.tabs_to_step_to(cx),
                    Command::AnswerAgents | Command::NextWaiting => command.listed_when(crate::os_words::windows_words()) && waits.get_or_init(|| self.waits(cx)).lists(**command),
                    // The list of what happened while away stands where a pane rang while nobody looked, or an agent waits where nobody is looking, or another computer may have either.
                    Command::ShowWhileAway => self.may_have_news_while_away(cx),
                    Command::FoldAllProjects => command.listed_when(crate::os_words::windows_words()) && !self.projects_to_fold().is_empty(),
                    Command::UnfoldProjects => command.listed_when(crate::os_words::windows_words()) && !self.folded.is_empty(),
                    Command::PreviousPrompt | Command::NextPrompt | Command::SelectLastOutput | Command::CopyLastOutput | Command::SelectBlockOutput => {
                        command.listed_when(crate::os_words::windows_words()) && front.is_some_and(|tab| self.pane_is_a_terminal(tab.focused))
                    }
                    // The menu of the model's chip, over a Thread whose chip opens it (the key Command-/ opens nothing over any other).
                    Command::ChangeModel => command.listed_when(crate::os_words::windows_words()) && self.thread_with_a_model_menu(cx).is_some(),
                    // What a Thread has a button for: `Resume at` of its limit line, only while the line offers it, and `Compact context` of the ring's tray, over a Thread whose agent has the command
                    // (`resume_compact_doors.rs`).
                    Command::ResumeAtReset => command.listed_when(crate::os_words::windows_words()) && self.resume_offer(cx).is_some(),
                    Command::CompactContext => command.listed_when(crate::os_words::windows_words()) && self.compact_door(cx) != crate::chat_ui::CompactDoor::Nothing,
                    // The assistants are this Mac's: another Computer's window has none to make or to talk to. The list is there while one is in use (`assistants.rs`).
                    Command::NewAssistant => self.machine.is_none(),
                    Command::TalkToAssistant => self.assistants_are_in_use(),
                    // Over the Thread with the keyboard, where its agent can be begun again or not: the Thread says why where it cannot, and nothing is lost (`resume_compact_doors.rs`).
                    Command::RestartAgent => command.listed_when(crate::os_words::windows_words()) && self.restart_agent_is_listed(),
                    // What a card of the Board has a button for: listed while the Board is open and the card that its keys are on has the button, and over no other card (`overview/acts_by_name.rs`).
                    Command::BoardFixCi | Command::BoardMerge | Command::BoardBringBack => {
                        command.listed_when(crate::os_words::windows_words()) && board.get_or_init(|| self.board_doors_for_search(cx)).as_ref().is_some_and(|doors| doors.lists(**command))
                    }
                    // The next pane that wants a look: where there is none the press goes nowhere.
                    Command::NextAttention => command.listed_when(crate::os_words::windows_words()) && self.next_wanted(cx).is_some(),
                    // What acts on the tab or the pane in front does nothing in a window with no tab, which does not hear the keys of these either (`palette/needs_a_tab.rs`).
                    command if command.needs_a_tab() => front.is_some() && command.listed_when(crate::os_words::windows_words()),
                    // The sessions that were put away: the row stands where some are, or where the list is not read yet (`archived_door_is_listed`).
                    Command::ArchivedSessions => command.listed_when(crate::os_words::windows_words()) && self.archived_door_is_listed(cx),
                    // A Terminal's screen is what it reads: a Thread and the Browser have none, and a Windows palette has no such panel (`Command::only_on_a_mac`).
                    Command::QuickLook => {
                        command.listed_when(crate::os_words::windows_words())
                            && front.and_then(|tab| self.panes.get(&tab.focused)).is_some_and(|pane| !pane.shows_chat() && pane.browser.is_none())
                    }
                    // The ten lines for copy mode (b4267) are listed while a Terminal pane has the keyboard: a Thread and the Browser have no screen to go over. `Copy mode`, the one line that goes both
                    // ways, stays listed over any pane and says why it cannot (`Copy mode is for a terminal`).
                    command if command.copy_mode_line().is_some() => front.and_then(|tab| self.panes.get(&tab.focused)).is_some_and(|pane| !pane.shows_chat() && pane.browser.is_none()),
                    // The same for the list of the links of that screen: a Windows palette has it too (a click opens a link there as well).
                    Command::OpenScreenLink => front.and_then(|tab| self.panes.get(&tab.focused)).is_some_and(|pane| !pane.shows_chat() && pane.browser.is_none()),
                    // A manager is an agent that the person marked: the mark is offered for an agent that has none, and its taking away
                    // and its brief for one that has.
                    Command::MakeManager => front.is_some_and(|tab| self.can_make_manager(tab.focused, cx)),
                    Command::UnmakeManager | Command::BriefManager => front.is_some_and(|tab| self.session.is_manager(tab.focused)),
                    // Where the Thread in front has a turn behind it and nothing at work: a new session of it, with its summary.
                    Command::ContinueFromSummary => front.is_some_and(|tab| self.carry_on_offered(tab.focused, cx)),
                    // Where two or more Threads stand stopped by a limit that has reset (`continue_all.rs`): one alone has its own banner and its Retry.
                    Command::ContinueAllStopped => self.has_stopped_threads(cx),
                    // The same for the Threads that a restart cut, and offered to go on (b2414): one alone has its own strip.
                    Command::ContinueAllCut => self.has_cut_threads(cx),
                    // The bar under a Terminal pane that goes back through its tape: a row while the pane in front is one and the server reads the question, and while the bar is open (b1703).
                    Command::ToggleReplayBar => self.replay_is_listed(cx),
                    // The lines of the Mac's menu bar are rows only where the window has no menu bar (`build177`, t4): a Mac's list is what it was.
                    Command::About
                    | Command::Minimize
                    | Command::ZoomWindow
                    | Command::NextComputer
                    | Command::PreviousComputer
                    | Command::OpenConfigFile => command.listed_when(cfg!(windows)),
                    // What only a Mac can do is not a row of a Windows palette (`Command::only_on_a_mac`): it would do nothing there.
                    _ => command.listed_when(crate::os_words::windows_words()),
                })
                .map(|command| {
                    let entry = self.command_entry(*command, &editors);
                    match *command {
                        Command::TogglePromptBar if self.prompt_bar_is_open(cx) => while_on(*command, entry),
                        Command::ToggleReplayBar if self.replay_is_open(cx) => while_on(*command, entry),
                        // A new Thread starts with the agent that the rule takes: the row says which, as the line of the plus's menu does.
                        Command::NewChat => self.new_thread_row(entry, cx),
                        // Quiet, with its reason, while the Thread in front has nothing to stop.
                        Command::StopAgent => self.stop_agent_entry(entry, cx),
                        // Quiet, with its reason, while the ring's tray has its button waiting for the agent to be done.
                        Command::CompactContext => self.compact_entry(entry, cx),
                        // The helper that the row starts is one of several that may be over: the line under its title says which, in the words of its row on the Board.
                        Command::BoardBringBack => Entry {
                            detail: board.get_or_init(|| self.board_doors_for_search(cx)).as_ref().and_then(|doors| doors.helper()).map(str::to_string),
                            ..entry
                        },
                        // Quiet, with its reason, where the pane in front cannot float or its tab keeps three floats.
                        Command::PopOutPane | Command::NewFloatingPane => self.float_entry(*command, entry),
                        // Quiet, with its reason, in the window of another computer: the dialog, the folders and the sessions that the command works on are this Mac's.
                        command if command.this_macs_own() && self.machine.is_some() => Entry::off(entry, crate::reasons::Reason::ThisMacOnly.at(crate::reasons::Spot::Row)),
                        // A new tab opens what `new_tab` says, and the row says which (the Settings row of that name says it too).
                        Command::NewTab => Entry {
                            detail: Some(match self.config.new_tab() {
                                crate::config::NewTabOpens::Thread => tr!("Opens a page of agents to choose from"),
                                crate::config::NewTabOpens::Terminal => tr!("Opens a Terminal"),
                            }
                            .to_string()),
                            ..entry
                        },
                        _ => entry,
                    }
                }),
        );
        // The shells of this PC, a row `New Tab: SHELL` for each, among the commands (`shell_tab.rs`): New Terminal stays the one that `terminal_command` says.
        entries.extend(self.shells_here().iter().map(Entry::shell));
        // What runs in this pane, when it is not known to be an agent: it may
        // be told to be one.
        if let Some(program) = self
            .tabs
            .get(self.active)
            .and_then(|tab| self.unknown_program(tab.focused, cx))
        {
            entries.push(Entry::teach(&program));
        }
        entries.extend(self.family_entries(cx));
        // What the plugins that are running offer, among the commands.
        entries.extend(self.plugin_rows());
        // The key modes of the file: `Key mode: panes` turns one on without its key.
        entries.extend(self.key_mode_rows());
        // The switches of the Terminal and Notifications pages: `set bell`.
        entries.extend(self.setting_rows());
        // The rows of every page of the settings that no switch is the door to, each by its name: nothing typed lists one (`settings_ui::rows`).
        entries.extend(self.setting_doors());
        let machines = self.machines.read(cx);
        let this_mac = self.this_mac_label();
        // This Mac, when it is not the one in front, comes first; the other computers, the ones that are open and the ones that are not, stand in the order
        // the person left them in Settings, Computers (`machine_order`), and the ones that order does not name after those, as they stood.
        let mut computers: Vec<Entry> = Vec::new();
        for (ix, chip) in machines.chips.iter().enumerate() {
            if ix != machines.active {
                let entry = Entry::machine(&chip.name, &chip.shown(&this_mac), chip.host.as_deref(), true);
                if chip.is_remote() { computers.push(entry) } else { entries.push(entry) }
            }
        }
        computers.extend(machines.unopened().map(|known| Entry::machine(&known.name, &known.name, Some(&known.host), false)));
        entries.extend(crate::machine_order::sorted(computers, &self.config.machine_order, |entry| match &entry.choice {
            Choice::Machine(name) => name.as_str(),
            _ => "",
        }));
        // `Disconnect NAME` for each computer over ssh that is open, in the same order: found by typing, never at rest. The way back is the `Connect to NAME` that a computer that is not open has.
        let leaving: Vec<Entry> = machines.chips.iter().filter(|chip| chip.is_remote()).map(|chip| Entry::disconnect(&chip.name)).collect();
        entries.extend(crate::machine_order::sorted(leaving, &self.config.machine_order, |entry| match &entry.choice {
            Choice::Disconnect(name) => name.as_str(),
            _ => "",
        }));
        // `Remove NAME` for each computer of the list of Settings, Computers (b5107), open or not, in the same order: found by typing, never at rest, and asked once before it goes.
        let forgettable: Vec<Entry> = self.config.machines.iter().map(|spec| spec.name.trim()).filter(|name| !name.is_empty()).map(Entry::forget_computer).collect();
        entries.extend(crate::machine_order::sorted(forgettable, &self.config.machine_order, |entry| match &entry.choice {
            Choice::ForgetComputer(name) => name.as_str(),
            _ => "",
        }));
        // The computers that ssh knows by a name, and Cursio has not been to; the ones that only its known_hosts
        // remembers are fewer, and say so.
        let used: Vec<(String, String)> = machines
            .chips
            .iter()
            .map(|chip| (chip.name.to_string(), chip.host.as_deref().unwrap_or_default().to_string()))
            .chain(machines.known.iter().map(|known| (known.name.to_string(), known.host.to_string())))
            .collect();
        // ssh's files are read out of the way of the window (see `machines::KeptHosts`): the palette has what was read last, and
        // what is read now is for the next time it is opened.
        cx.background_executor().spawn(async { crate::machines::read_ssh_hosts() }).detach();
        entries.extend(crate::palette::ssh_rows(&crate::machines::ssh_hosts_kept(), &used));
        entries.extend(Setup::ALL.iter().map(|setup| Entry::setup(*setup)));
        let tabs = if self.tabs.len() > 1 || self.config.palette_panes { self.tab_entries(cx) } else { Vec::new() };
        let panes = if self.config.palette_panes { self.palette_pane_entries(&tabs, cx) } else { Vec::new() };
        if self.tabs.len() > 1 {
            entries.extend(self.tabs_by_visit(tabs));
        }
        entries.extend(panes);
        // The projects, to be found by name; they are below the rest while
        // nothing is typed. One that a tab of the same name is in is that tab.
        let named: HashSet<String> = entries
            .iter()
            .filter(|entry| matches!(entry.choice, Choice::Tab(_)))
            .map(|entry| entry.title.to_lowercase())
            .collect();
        entries.extend(
            self.project_entries(cx)
                .into_iter()
                .filter(|(entry, open)| !(*open && named.contains(&entry.title.to_lowercase())))
                .map(|(entry, _)| entry),
        );
        entries.extend(self.session_entries(cx));
        entries
    }

    /// Asks the user's shell which agents are installed, once. The files in
    /// the usual places were checked at the start; this catches what only a
    /// login shell knows about (version managers, profile scripts).
    fn look_for_agents(&mut self, cx: &mut Context<Self>) {
        if self.scanned {
            return;
        }
        self.scanned = true;
        let binaries: Vec<String> = self
            .candidates
            .iter()
            .flat_map(|agent| agent.programs().into_iter().map(str::to_string).collect::<Vec<_>>())
            .collect();
        self._scan = Some(cx.spawn(async move |this, cx| {
            let has = cx
                .background_executor()
                .spawn(async move { agents::ask_login_shell_patiently(&binaries) })
                .await;
            let _ = this.update(cx, |this, cx| {
                // A shell that was not done in time, twice, or could not be started, has not said that it has none: the palette asks it again when it is next opened, and what was found stays.
                if after_the_shell_answered(&mut this.found, &mut this.scanned, has) {
                    this.refresh_palette(cx);
                }
                // The shell has said which copy of each agent it runs, and a version that was read before it said is of the copy that the folders list first.
                this.update_reread(cx);
            });
        }));
    }

    /// More is known of what the one search looks through: it is given what came, and what was typed stays.
    pub(super) fn refresh_palette(&mut self, cx: &mut Context<Self>) {
        let Some(palette) = self.palette.clone().filter(|palette| palette.read(cx).is_one()) else {
            return;
        };
        let entries = self.palette_entries(cx);
        let sources = self.goto_sources(cx);
        let shape = self.tab_tree_shape(false);
        palette.update(cx, |palette, cx| {
            palette.set_entries(entries, cx);
            palette.set_sources(sources, cx);
            palette.set_tree(shape, false, cx);
        });
    }

    /// How the agent behind a badge stands, for the end of the row of its tab or its pane: what it does, for how long (the agent's own count, where the window has one) and whether it finished
    /// while nobody looked.
    fn badge_standing_of(&self, badge: &Badge, agents: &[rail::Agent]) -> crate::palette::Standing {
        let held = agents.iter().find(|agent| agent.key == (self.machine.clone(), badge.pane)).map(|agent| agent.for_secs);
        crate::palette::Standing { look: badge.look, held, unseen: badge.unseen, limit: badge.limit, sleep: None }
    }

    /// The signs and ages of the rows of the open search, made again from the agents as they stand now. The order of the rows and what was typed stay (`Palette::set_standings`).
    fn refresh_standings(&mut self, cx: &mut Context<Self>) {
        let Some(palette) = self.palette.clone().filter(|palette| palette.read(cx).is_one() || palette.read(cx).is_navigator()) else {
            return;
        };
        // Only the rows that can stand (the tabs, and the panes where those are listed) are made again, not the whole list of the search; the navigator lists the panes always.
        let tabs = self.tab_entries(cx);
        let panes = if self.config.palette_panes || palette.read(cx).is_navigator() { self.palette_pane_entries(&tabs, cx) } else { Vec::new() };
        let now: Vec<(Choice, crate::palette::Standing)> = tabs
            .into_iter()
            .chain(panes)
            .filter_map(|entry| match entry.show {
                Show::Standing(standing) => Some((entry.choice, standing)),
                _ => None,
            })
            .collect();
        palette.update(cx, |palette, cx| palette.set_standings(&now, cx));
    }

    /// While the search stays open the agents go on: what was working may have finished or asked, and an age that said `4m` says `5m` a minute on. The rows are told how the agents stand a few times a
    /// minute until it is put away; a search that is opened again begins the count afresh.
    fn keep_standings_fresh(&mut self, cx: &mut Context<Self>) {
        self.goto.standings = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(STANDINGS_EVERY).await;
                match this.update(cx, |this, cx| {
                    this.refresh_standings(cx);
                    // Files that could not be read are asked for again when it is time, so that a Computer that came back is listed without a key.
                    this.files_retry_if_due(cx);
                    this.palette.as_ref().is_some_and(|palette| palette.read(cx).is_one() || palette.read(cx).is_navigator())
                }) {
                    Ok(true) => {}
                    _ => break,
                }
            }
        }));
        // The account in use may be turned while the search stays open: the rows of the words that were read for the account that was left go as soon as the store says so (`words_follow_the_account`).
        self.goto.account_watch = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(ACCOUNT_EVERY).await;
                match this.update(cx, |this, cx| {
                    this.words_follow_the_account(cx);
                    this.palette.as_ref().is_some_and(|palette| palette.read(cx).is_one())
                }) {
                    Ok(true) => {}
                    _ => break,
                }
            }
        }));
    }

    pub(in crate::workspace) fn run_choice(&mut self, choice: Choice, alternate: bool, other: bool, window: &mut Window, cx: &mut Context<Self>) {
        match choice {
            Choice::Command(command) => self.run_command(command, window, cx),
            // The other form of an agent that has two, when that is asked for and there is one.
            Choice::Agent(agent) => {
                let agent = if other { agent.other_form().unwrap_or(agent) } else { agent };
                self.launch_agent(&agent, alternate, window, cx)
            }
            Choice::Tab(index) => self.select_tab_at(index, window, cx),
            Choice::Closed(index) => self.reopen_closed_tab(index, window, cx),
            Choice::Schedule(name) => self.run_schedule(name, cx),
            // A profile that a person made: the Thread that the line of the `+` menu opens, or the line of the window that says why it cannot (`profile_tab.rs`).
            Choice::Profile(name) => {
                self.open_profile_tab(&name, window, cx);
            }
            Choice::Forward { local, keep } => self.port_forward_picked(local, keep, cx),
            Choice::Revision { path, rev } => self.preview_open_at(&path, &rev, window, cx),
            Choice::Machine(name) => cx.emit(WorkspaceEvent::OpenMachine(name)),
            // `Disconnect NAME` (b4147): the list of the disconnected with the name on it, as the menu of the computer's heading asks for it.
            Choice::Disconnect(name) => self.disconnect_computer(&name, cx),
            // `Reconnect NAME`, in the navigator of the panes: the `Try again` of the computer's menu, as its heading offers it.
            Choice::Reconnect(name) => {
                let at = self.machines.read(cx).chips.iter().position(|chip| chip.is_remote() && chip.name.as_ref() == name.as_str());
                if let Some(ix) = at {
                    self.computer_menu_do(ix, super::computer_menu::ComputerRow::Again, window, cx);
                }
            }
            // `Remove NAME` (b5107): asked once in the line that other questions are asked in, and then taken off the list as the button of the Computers page does it.
            Choice::ForgetComputer(name) => self.ask_forget_computer(&name, window, cx),
            // `New Thread on computer...` (b3539): that computer comes to the front and the Thread is started in its window, as `New tab on <Computer>` at its heading starts a tab (`Shell::start_on`).
            Choice::ThreadOn(computer) => cx.emit(WorkspaceEvent::StartOnComputer { computer, id: crate::chat_ui::agent_list::NEW_THREAD.to_string(), folder: None, words: String::new() }),
            // Written into the config first, and then gone to: the window takes the events in this order.
            Choice::SshHost(name) => {
                cx.emit(WorkspaceEvent::Setting(Pick::AddMachine { name: name.clone(), host: name.clone() }));
                cx.emit(WorkspaceEvent::OpenMachine(name));
            }
            Choice::Teach(program) => {
                if let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) {
                    self.teach(&program, id, cx);
                }
            }
            // To the form the line said, so that a line that was offered for a pane that has changed since does not turn it the other way.
            Choice::Switch { chat } => {
                if let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) {
                    self.switch_form_with(id, Some(if chat { Form::Chat } else { Form::Terminal }), false, window, cx);
                }
            }
            Choice::Family { to, .. } | Choice::Pane(to) => {
                self.reveal(to, window, cx);
            }
            // Kept already, as the palette was going away (see `show_palette`).
            Choice::Scheme(_) | Choice::Style(_) => {}
            // A row of the page of keys is for reading: the palette closed as the row was picked, and that is all.
            Choice::KeyHelp(_) => {}
            // One value of a list that a command opened: written as the control of its page of Settings writes it, and said in a line.
            Choice::Pick { pick, said } => {
                cx.emit(WorkspaceEvent::Setting(pick));
                self.notice(said, false, cx);
            }
            // A line of the history goes on the line of the pane in front, and runs there with the alternate key: where that pane is the Browser, whose shell is nobody's, or where there is none, it says so.
            Choice::History(_) if !self.front_takes_text() => self.say_nothing_takes_it(cx),
            Choice::History(command) => self.put_on_line(&command, alternate, cx),
            Choice::Project(root) => self.open_project(root, alternate, window, cx),
            Choice::Setup(setup) => {
                // Cursio's own command, in a tab of its own: what it says, and
                // what it changed in the settings of the agents, is there to
                // be read and scrolled back.
                let cwd = self.current_directory(cx);
                self.open_tab(cwd, Some(format!("{}\r", setup.command())), window, cx);
            }
            // As the card's row of it (`session_route`): in a tab of its own, as the Thread where the agent has one (the Terminal where its person chose that) and with ⌥ in the other form;
            // ⌘ puts it beside this pane. The row may be of an account that was left since the sessions were read: that one opens nothing, and no pane that holds it comes to the front (`session_is_gone`).
            Choice::Session(past) => {
                if let Some(gone) = self.session_is_gone(&past) {
                    cx.emit(WorkspaceEvent::Tell(gone));
                    return;
                }
                let as_chat = self.session_goes_as_thread(&past, other);
                self.resume_found(&past, as_chat, alternate, window, cx)
            }
            // The Thread that a message is in, as the row of a session goes back to it: with ⌥ the agent's own screen, with ⌘ beside this pane.
            Choice::Words(hit) => self.open_found_words(&hit, other, alternate, window, cx),
            // The Thread of a task of an assistant (`=`), at the message that was found, when the task may still be looked at (`open_found_task`).
            Choice::Task(hit) => self.open_found_task(&hit, other, alternate, window, cx),
            // Enter opens the file in the viewer, as the quick open of an editor does; the name of the file goes to the pane in front with the other key of the row (`⌘↵`, the act `Add to prompt`
            // that the quick find of the Files card has on its Enter), and says so where nothing takes it.
            Choice::File(_) if alternate && !self.front_takes_text() => self.say_nothing_takes_it(cx),
            Choice::File(path) if alternate => self.mention_path(&path, window, cx),
            Choice::File(path) => self.preview_open_found(&path, window, cx),
            // A line of a file that says the words (`%`, b1620): the file is opened in the viewer at that line.
            Choice::Text { path, line, .. } => self.preview_open_found_line(&path, line, window, cx),
            // These narrow the search and are not run: the palette did it already.
            Choice::More { .. } | Choice::Prefix(_) => {}
            // The rows of a plugin's list answer the question inside the palette (`PaletteEvent::Replied`) and are never run.
            Choice::PromptItem(_) | Choice::PromptOther | Choice::PromptDone => {}
            // A switch of the Terminal or Notifications page, set to what the row said.
            Choice::Setting { id, to } => self.run_setting(&id, to, cx),
            // A row of a page of the settings: Settings open at it (`setting_commands.rs`).
            Choice::SettingRow { page, title, group } => self.run_setting_row(page, title, group, cx),
            Choice::Prompt(name) => self.use_prompt(&name, window, cx),
            Choice::RecentPath(path) => self.insert_recent_path(&path, window, cx),
            Choice::GoToFolder(path) => self.go_to_folder(&path, window, cx),
            Choice::OpenFolder(path) => self.open_folder_in_new_tab(path, window, cx),
            // A project of the page that `Move tab to project...` and the line of a tab's menu open: the tab goes there as a drop on its heading does (`tab_to_project.rs`).
            Choice::MoveTabTo { tab, root } => self.move_tab_to_project(tab, &root, cx),
            // A project of the page that the line `Continue in project...` of a Thread's menu opens: the Thread goes on there with what was said in it (`thread_attach.rs`).
            Choice::ContinueIn { tab, root } => self.continue_in_project(tab, root, window, cx),
            // An assistant of the page that `Talk to assistant...` opens: its Thread is opened or gone back to, as a press on its line in the sidebar does (`assistants.rs`).
            Choice::Assistant(id) => {
                self.talk_to_assistant(&id, window, cx);
            }
            // A tab of the page that `Move pane to tab...` opens: the pane goes there as a drop on the tab does; a name typed that no tab has makes a tab of that name for it (`pane_to_tab.rs`, b5118).
            Choice::MovePaneTo { pane, tab } => self.move_pane_picked(pane, tab, window, cx),
            Choice::MovePaneToNewTab { pane, name } => self.move_pane_to_new_tab(pane, &name, window, cx),
            // A row of the page of the layouts of the project in front: one is put back, kept, or taken away (`layouts.rs`).
            Choice::Layout(pick) => self.layout_picked(pick, window, cx),
            // A pane of another tab of the page of `Compare with...`, or the row that puts the two panes back (`compare_panes.rs`).
            Choice::Compare(pick) => self.compare_picked(pick, window, cx),
            Choice::RecentDirectory(path) => self.go_to_recent_directory(&path, window, cx),
            // The link opens as a Command-click on it opens it, in the Terminal that had the keyboard (`screen_link_list.rs`, b3628).
            Choice::ScreenLink(found) => self.open_screen_link(&found, window, cx),
            // The agent's own screen joined to a session that runs, or one line of why not (`card/join.rs`): its door is asked again now.
            Choice::Join(running) => self.join_picked(*running, window, cx),
            Choice::Rebind(command) => self.rebind_picked(command, cx),
            Choice::PluginCommand { plugin, command } => self.run_plugin_command(&plugin, &command),
            // The mode is turned on in this window, as its key does (`keymap::listen`).
            Choice::KeyMode(name) => {
                crate::keymap::listen::enter_mode(window.window_handle(), &name, cx);
            }
            // A new tab that runs the shell, as the program of `terminal_command` is run (`shell_tab.rs`).
            Choice::Shell(shell) => self.open_shell_tab(&shell, window, cx),
            Choice::PluginPanel { plugin, panel } => self.plugin_panel_open(&plugin, &panel, window, cx),
            // What `/settings` does in the field of the Thread: the sheet of the agent's settings opens (or goes away) over it.
            Choice::ThreadSettings => {
                if let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) {
                    self.toggle_settings_in(id, window, cx);
                }
            }
            // The list of what runs in the pane in front: a Thread's is the one behind its chip, a Terminal's is the card of its programs.
            Choice::ShowRunning => {
                if let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) {
                    self.open_pane_proc_popover(id, cx);
                }
            }
        }
    }

    /// Whether something runs in the pane `id`, and so `Show what is running` is offered for it: `Some(true)` for a Thread whose agent left programs or tasks running (the
    /// list behind its chip), `Some(false)` for a Terminal with programs in it (its card), none where nothing runs. A pane of another computer is read as it is told (a Thread's
    /// list is what its engine said); a Terminal there has no sample on this Mac.
    fn running_in(&self, id: PaneId, cx: &gpui_kit::App) -> Option<bool> {
        let pane = self.panes.get(&id)?;
        if pane.shows_chat() {
            return pane.chat.as_ref().is_some_and(|chat| chat.read(cx).running_count(cx) > 0).then_some(true);
        }
        self.pane_running(id, f32::MAX, false, cx).map(|_| false)
    }

    /// The Thread that the pane `id` shows, if it shows one of an agent that has a settings door (`ChatView::settings_door`): the
    /// settings of that agent are offered over it.
    pub(super) fn settings_thread_in(&self, id: PaneId, cx: &gpui_kit::App) -> Option<Entity<crate::chat_ui::ChatView>> {
        let pane = self.panes.get(&id)?;
        let chat = pane.chat.clone().filter(|_| pane.shows_chat())?;
        chat.read(cx).settings_door(cx).is_some().then_some(chat)
    }

    /// The Thread of such an agent that the pane in front shows, if it shows one.
    fn front_settings_thread(&self, cx: &gpui_kit::App) -> Option<Entity<crate::chat_ui::ChatView>> {
        let id = self.tabs.get(self.active)?.focused;
        self.settings_thread_in(id, cx)
    }

    /// Opens the settings of the agent of the Thread in `id`, as the palette's `Thread settings` row and `/settings` do: omp's sheet over the Thread (put away
    /// when asked again), or for any other agent its page in Settings, which the window opens over the Thread (`ChatEvent::AgentSettings`).
    pub(super) fn toggle_settings_in(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(chat) = self.settings_thread_in(id, cx) {
            chat.update(cx, |chat, cx| chat.toggle_settings(window, cx));
        }
    }

    /// Starts an agent where the user is: in a tab of its own, or beside the
    /// current pane. The command is typed into the new shell, so it runs
    /// with the PATH of an ordinary terminal, and the pane stays a shell when
    /// the agent ends.
    fn launch_agent(&mut self, agent: &Agent, beside: bool, window: &mut Window, cx: &mut Context<Self>) {
        let input = format!("{}\r", agent.command);
        if beside && !self.tabs.is_empty() {
            self.split_with(Axis::Columns, Some(input), window, cx);
        } else {
            let cwd = self.current_directory(cx);
            self.open_tab(cwd, Some(input), window, cx);
        }
    }

    /// New Thread: a thread in a tab with the agent that a new Thread takes (the one used last in the project, else the one the config
    /// names, else the first that is ready, else the first that is here: `agent_switch::agent_for_new_thread`). Nothing is asked of any
    /// agent for this: what Check learned is used where there is any. Where no agent is found nothing opens and a line says so.
    pub(super) fn new_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.beginning_a_thread(|this| this.open_thread_tab(false, window, cx));
    }

    /// New Thread with...: the agents that a thread can be started with, as a list of the palette, the default first and then the ones
    /// that are ready, so that picking one starts a thread with it in a tab (the second key: beside this pane).
    pub(super) fn open_chat_agents(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        if self.machine.is_some() {
            // The Computer is asked which programs it has when that is not known, for the next list to be judged by them.
            self.card_know_askers(cx);
        }
        let merged = catalogue::merged(&self.config);
        let state_of = |entry: &catalogue::Entry| self.standing_in_window(entry);
        // How much of its plan an agent has left is what the rail and the card read last (nothing is read for this list): only Claude Code
        // and Codex tell, and not for a computer that is not this one, whose agents are not read from here.
        let local = self.machine.is_none();
        let named = self.settings_in(self.current_directory(cx).as_deref()).default_chat_agent;
        let mut tips = Vec::new();
        // Cursor Agent and Grok are one program on a Mac that Grok Build's updater has run on: it is listed once (`catalogue::is_folded`).
        let entries: Vec<Entry> = catalogue::picking_order(&merged.entries, named.as_deref(), &state_of)
            .into_iter()
            .filter(|(entry, _, _)| !(local && catalogue::is_folded(entry)))
            .map(|(entry, state, default)| {
                let said = if local { crate::limits::said_for(&entry.name) } else { None };
                let (row, tip) = thread_row(entry, &state, default, said.as_ref());
                tips.extend(tip);
                row
            })
            .collect();
        let nothing = no_agent_found_line(AgentKind::Thread, self.machine.as_deref().map_or(Host::ThisMac, Host::Computer));
        let theme = self.theme;
        let palette = cx.new(|cx| Palette::chat_agents(entries, nothing, theme, window, cx).with_tips(tips));
        self.show_palette(palette, window, cx);
    }

    /// How an agent stands for a Thread of this window: by the programs of this Mac as the window last heard of them (`catalogue::standing_kept`: a draw waits for no disk) and what Check learned here in a window
    /// of this Mac, and in the window of a Computer that has said which programs it has, by those: the Thread is started there, and a check made on this Mac says nothing of the agent over there.
    pub(super) fn standing_in_window(&self, entry: &catalogue::Entry) -> catalogue::State {
        match self.programs_there() {
            Some(there) => catalogue::probe(entry, &[], there),
            None => self.standing_here(entry),
        }
    }

    /// The rows of `New Thread on computer...` (b3539): every computer that a Thread can be started on, the one in front first (it is where a New Thread goes), this Mac next when another computer is in
    /// front, then the other computers, the ones that are open and the ones that are only known, in the order the person left them in Settings, Computers (`machine_order`), as the one search stands them.
    pub(super) fn thread_host_entries(&self, cx: &gpui_kit::App) -> Vec<Entry> {
        let machines = self.machines.read(cx);
        let this_mac = self.this_mac_label();
        let mut near: Vec<Entry> = Vec::new();
        let mut computers: Vec<Entry> = Vec::new();
        for (ix, chip) in machines.chips.iter().enumerate() {
            let entry = Entry::thread_on(&chip.name, &chip.shown(&this_mac), chip.host.as_deref());
            if ix == machines.active {
                near.insert(0, entry);
            } else if chip.is_remote() {
                computers.push(entry);
            } else {
                near.push(entry);
            }
        }
        computers.extend(machines.unopened().map(|known| Entry::thread_on(&known.name, &known.name, Some(&known.host))));
        near.extend(crate::machine_order::sorted(computers, &self.config.machine_order, |entry| match &entry.choice {
            Choice::ThreadOn(name) => name.as_str(),
            _ => "",
        }));
        near
    }

    /// New Thread on computer...: the computers that a Thread can be started on, as a list of the palette (b3539, Rex Beta's `session.new.on_host`). A pick brings that computer to the front and starts the Thread
    /// that its New Thread starts in its window (`WorkspaceEvent::StartOnComputer`, `Shell::start_on`): a computer that is not open is opened first, and the Thread starts when it is there.
    pub(super) fn open_thread_hosts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        let entries = self.thread_host_entries(cx);
        let nothing = tr!("No computer is known").to_string();
        let theme = self.theme;
        let palette = cx.new(|cx| Palette::thread_hosts(entries, nothing, theme, window, cx));
        self.show_palette(palette, window, cx);
    }
}

/// The row that picks an agent for a Thread, and what the pointer resting on it says: how much of the agent's plan is left, when it has
/// told (`said`, from `limits::said_for`, which is only ever Claude Code's or Codex's).
fn thread_row(entry: &catalogue::Entry, state: &catalogue::State, default: bool, said: Option<&crate::limits::Said>) -> (Entry, Option<RowTip>) {
    let agent = Agent { name: entry.name.clone(), command: entry.start_line(), twin: None, listed: false };
    let mut row = Entry::agent(&agent);
    let left = said.and_then(crate::limits::left_words);
    row.detail = Some(thread_row_detail(state.word(), default, left.as_deref()));
    // words-allow: Search words of an agent's row with its names filled in: the old words (chat, conversation, acp) are there so that a person who types them finds the row; they are never shown
    row.keywords = format!("thread chat new agent conversation acp {} {}", entry.id, state.word());
    let tip = said
        .and_then(crate::limits::left_tip)
        .map(|body| RowTip { command: agent.command.clone(), label: tr_f!("{}: plan left", entry.name), body });
    (row, tip)
}

/// The second line of that row: how ready the agent is (and that it is the default), and how much of its plan is left when it has told. The command that
/// starts it is not in it (build126, the owner's "хрен пойми какие блоки непонятные": the program's name and flags are not what a person picks an agent by;
/// the row still has them for the choice, and the page of agents in Settings shows them), so the line is short enough to stand whole in a narrow card.
pub(super) fn thread_row_detail(state: &str, default: bool, left: Option<&str>) -> String {
    let ready = if default { tr_f!("{state}, the default", state = state) } else { state.to_string() };
    match left {
        Some(left) => format!("{ready} \u{b7} {left}"),
        None => ready,
    }
}

/// The row of a switch that is ON: its title says what a press goes to now (`Command::title_while_on`), where the switch has two states.
fn while_on(command: Command, entry: Entry) -> Entry {
    match command.title_while_on() {
        Some(title) => Entry { title: title.to_string(), ..entry },
        None => entry,
    }
}

#[cfg(all(test, feature = "offscreen"))]
#[path = "palette_dsh_remote_tests.rs"]
mod palette_dsh_remote_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "palette_computer_tests.rs"]
mod palette_computer_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "palette_computer_rows_tests.rs"]
mod palette_computer_rows_tests;

// The questions that leave a row out where a press goes nowhere, and the table of which row stands in which state.
#[path = "palette_goes_somewhere.rs"]
mod palette_goes_somewhere;
#[cfg(all(test, feature = "offscreen"))]
#[path = "palette_goes_somewhere_tests.rs"]
mod palette_goes_somewhere_tests;

// The editors that the rows of the search stand for are asked of a disk that may not answer.
#[cfg(test)]
#[path = "palette_editors_tests.rs"]
mod palette_editors_tests;

// A file or a line of the history that is picked where no pane can take it.
#[cfg(all(test, feature = "offscreen"))]
#[path = "palette_front_takes_text_tests.rs"]
mod palette_front_takes_text_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalogue::State;
    use crate::limits::{Pace, Part, Said};

    /// What an agent has told: this much of the 5 hours and of the week used, 31 minutes to the reset of the first.
    fn told(five: u32, week: u32, old: Option<&str>) -> Said {
        let part = |percent: u32, resets_in: &str, at: &str| Part { percent, fill: percent as f32 / 100.0, pace: Pace::On, resets_in: resets_in.into(), at: at.into() };
        Said {
            pools: Vec::new(),
            five: Some(part(five, "31m", "13:29")),
            week: Some(part(week, "3d 4h", "Tue 08:59")),
            month: None,
            resets: Some("13:29".into()),
            old: old.map(str::to_string),
        }
    }

    fn known(name: &str) -> catalogue::Entry {
        catalogue::merged(&crate::config::Config::default())
            .entries
            .into_iter()
            .find(|entry| entry.name == name)
            .unwrap_or_else(|| panic!("the catalogue knows {name}"))
    }

    #[test]
    fn the_row_of_an_agent_that_has_told_says_how_much_is_left_and_has_a_tip() {
        let claude = known("Claude Code");
        // The week has 55 left and the 5 hours 60: the smaller is the one that is said.
        let (row, tip) = thread_row(&claude, &State::Ready, true, Some(&told(40, 45, None)));
        // MENDED to the new fact (build126): the second line no longer ends in the command that starts the agent.
        assert_eq!(row.detail, Some("ready, the default \u{b7} 55% left".to_string()));
        let Choice::Agent(agent) = &row.choice else { panic!("a row of an agent") };
        let tip = tip.expect("an agent that has told has a tip");
        assert_eq!(tip.command, agent.command, "the tip is of this row");
        assert_eq!(tip.label, "Claude Code: plan left");
        assert_eq!(tip.body, "5-hour: 60% left, resets in 31m (13:29). Weekly: 55% left, resets Tue 08:59");
        // A figure that was told a while ago says so, in the words that the card uses.
        let (old, _) = thread_row(&claude, &State::Found, false, Some(&told(40, 45, Some("as of 12m ago"))));
        assert_eq!(old.detail, Some("found \u{b7} 55% left, as of 12m ago".to_string()));
    }

    #[test]
    fn the_row_of_an_agent_that_has_not_told_says_how_ready_it_is_and_no_command() {
        for (name, default) in [("Claude Code", true), ("Codex", false), ("OpenCode", false)] {
            let entry = known(name);
            let (row, tip) = thread_row(&entry, &State::Ready, default, None);
            // MENDED to the new fact (build126): it was `ready, the default \u{b7} <command>`.
            let now = format!("ready{}", if default { ", the default" } else { "" });
            assert_eq!(row.detail, Some(now), "{name}: no number where nothing was told, and no command");
            assert_eq!(tip, None, "{name}: and no tip");
            assert_eq!(row.title, name);
            assert_eq!(row.keywords, format!("thread chat new agent conversation acp {} ready", entry.id));
        }
    }

    fn has(found: &[&str], unanswered: Option<agents::Why>) -> agents::ShellHas {
        agents::ShellHas { found: found.iter().map(|name| name.to_string()).collect(), unanswered, ..agents::ShellHas::default() }
    }

    #[test]
    fn a_shell_that_was_slow_or_could_not_be_started_is_asked_again_and_one_that_answered_is_not() {
        for (unanswered, asked_again) in [(None, false), (Some(agents::Why::TimedOut), true), (Some(agents::Why::NotStarted), true)] {
            let (mut found, mut scanned) = (HashSet::new(), true);
            assert!(after_the_shell_answered(&mut found, &mut scanned, has(&["claude"], unanswered)), "{unanswered:?}: what it said is added");
            assert_eq!(scanned, !asked_again, "{unanswered:?}");
            assert!(found.contains("claude"), "{unanswered:?}");
        }
    }

    #[test]
    fn a_shell_that_could_not_be_started_takes_back_nothing_that_was_found_before() {
        let mut found: HashSet<String> = ["codex".to_string()].into();
        let mut scanned = true;
        assert!(!after_the_shell_answered(&mut found, &mut scanned, has(&[], Some(agents::Why::NotStarted))), "nothing was learned");
        assert!(!scanned, "and the next opening asks again");
        assert_eq!(found, HashSet::from(["codex".to_string()]));
        // Asked again, and this time it answers: its programs are added and the asking is over.
        scanned = true;
        assert!(after_the_shell_answered(&mut found, &mut scanned, has(&["claude"], None)));
        assert!(scanned, "an answer ends the asking");
        assert_eq!(found.len(), 2);
    }

    #[test]
    fn the_second_line_has_the_state_and_the_number_in_that_order_and_never_the_command() {
        // MENDED to the new fact (build126): the command that was the third part of the line is gone from it.
        assert_eq!(thread_row_detail("ready", false, None), "ready");
        assert_eq!(thread_row_detail("ready", true, None), "ready, the default");
        assert_eq!(thread_row_detail("found", false, Some("8% left")), "found \u{b7} 8% left");
        assert_eq!(thread_row_detail("needs sign-in", true, Some("55% left")), "needs sign-in, the default \u{b7} 55% left");
    }

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn the_palette_offers_open_folder_on_this_mac_and_quiet_with_its_reason_in_the_window_of_a_computer(cx: &mut gpui_kit::TestAppContext) {
        let (_guard, handle, workspace) = super::super::popover_kit::window(cx, super::super::door_tests::quiet_workspace);
        let row_of = |entries: &[Entry]| entries.iter().find(|entry| entry.choice == Choice::Command(Command::OpenFolder)).cloned();
        let here = cx.update_window(handle, |_, _, cx| workspace.read(cx).palette_entries(cx)).expect("the window is open");
        assert_eq!(row_of(&here).map(|row| row.title).as_deref(), Some("Open folder\u{2026}"), "the palette has it, in the words of the other commands");
        // The dialog is this Mac's: the window of another computer has no folder to choose from it.
        // MENDED to the new fact: the row was left out there, and a word that typed its name found nothing; it stays, quiet, and its second line says why (`Reason::ThisMacOnly`).
        cx.update(|cx| workspace.update(cx, |ws, _| ws.machine = Some("elsewhere".to_string())));
        let there = cx.update_window(handle, |_, _, cx| workspace.read(cx).palette_entries(cx)).expect("the window is open");
        let row = row_of(&there).expect("the row stays in the window of a computer");
        assert_eq!(row.show, crate::palette::Show::Off, "quiet: it has nothing to act on there");
        assert_eq!(row.detail.as_deref(), Some(crate::reasons::Reason::ThisMacOnly.at(crate::reasons::Spot::Row)), "and its second line says why");
    }

    /// b902: the row that goes back to this Mac says what the list of tabs and the Computers page call it (`this_mac_label`: `This Mac`, or the name
    /// that `this_mac_name` gives) and not the name that the system gives the machine; the row still goes to the computer by its own name.
    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn the_row_that_goes_back_to_this_mac_says_the_word_the_list_of_tabs_says(cx: &mut gpui_kit::TestAppContext) {
        let (_guard, handle, workspace) = super::super::popover_kit::window(cx, super::super::door_tests::quiet_workspace);
        let own = cx.update(|cx| {
            workspace.update(cx, |ws, cx| {
                ws.machines.update(cx, |machines, cx| {
                    let chip = crate::machines::Chip { name: "box".into(), host: Some("box.example.org".into()), status: crate::machines::Status::Ready, attention: 0 };
                    let ix = machines.push(chip, cx);
                    machines.set_active(ix, cx);
                });
                ws.machines.read(cx).chips[0].name.to_string()
            })
        });
        let row_of_this_mac = |cx: &mut gpui_kit::TestAppContext, named: &str| {
            cx.update(|cx| workspace.update(cx, |ws, _| ws.config.this_mac_name = named.to_string()));
            let entries = cx.update_window(handle, |_, _, cx| workspace.read(cx).palette_entries(cx)).expect("the window is open");
            let rows: Vec<Entry> = entries.into_iter().filter(|entry| entry.choice == Choice::Machine(own.clone())).collect();
            assert_eq!(rows.len(), 1, "one row goes back to this Mac: {:?}", rows.iter().map(|row| &row.title).collect::<Vec<_>>());
            rows[0].title.clone()
        };
        assert_eq!(row_of_this_mac(cx, ""), "Switch to This Mac", "with no name given it is the word of the list of tabs");
        assert_eq!(row_of_this_mac(cx, "  Studio "), "Switch to Studio", "and with one given it is that, as the list of tabs cuts it");
    }

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn a_config_that_still_has_a_rig_table_puts_no_rig_row_in_the_palette(cx: &mut gpui_kit::TestAppContext) {
        let (_guard, handle, workspace) = super::super::popover_kit::window(cx, |window, cx| {
            let mut ws = super::super::door_tests::quiet_workspace(window, cx);
            ws.config = crate::config::Config::parse(
                r#"
                [[rig]]
                name = "review"
                cwd = "~/app"
                  [[rig.seat]]
                  name = "builder"
                  run = "claude"
                "#,
            )
            .expect("the config loads");
            ws
        });
        let entries = cx
            .update_window(handle, |_, _, cx| workspace.read(cx).palette_entries(cx))
            .expect("the window is open");
        assert!(
            !entries.iter().any(|entry| {
                let title = entry.title.to_lowercase();
                let words = entry.keywords.to_lowercase();
                title.contains("start rig")
                    || title.contains("end rig")
                    || words.split_whitespace().any(|w| w == "rig" || w == "rigs")
            }),
            "{entries:?}"
        );
    }
}
