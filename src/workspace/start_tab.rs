//! The new tab's page, the window's side (`design32_new_tab_start_page`; the page itself is `chat_ui::start_page`). A new tab is not a Thread with tiles drawn in its room:
//! it is a PAGE of tiles, and what a person chooses on it is what runs in the tab. The plus, the New Tab key, the menu's and the palette's New Tab, the first tab of a
//! window that has nothing to restore and the tab that a window puts back when its last tab is closed open it; the window with no tab shows the same page in place of its card,
//! and the new pane of a split of a Thread is the same page (`split_as_page`), which a saved layout brings back as a page while nobody has answered it (`pending_pages`).
//!
//! WARMING (the one choice about what a page costs): the tab behind a page is the Thread that a new tab opened before there was a page, with the agent that a new Thread
//! takes (`agent_for_new_thread`), started at once and kept under the page. So the first message is as quick as it was (the agent is up when the person has chosen), a page
//! that stands unanswered costs exactly what that Thread cost, and a choice of the lit tile (or Return) only takes the page away. A choice of another tile replaces the Thread in
//! the same pane (`pick_agent`), which ends the process that was warm: two agents are never running for one page. A page that has no Thread behind it (no agent can be started, a
//! Manager, a Computer's Thread) is not shown at all, and the tab is what it was before.
//!
//! WHERE A TILE OPENS (`opens_in.rs`): the agent opens in the form its person chose for it, a Thread unless they said the Terminal. Where the agent that a new tab takes opens in
//! its own screen, the page is cold: nothing is started under it (`Pane::cold_page`), and a press on a tile makes the screen in that pane (`pick_agent_as`), or in a new tab with ⌥.
//! The tile's second action opens the other form, once, and writes nothing.

use super::agent_switch::{agent_for_new_thread, as_asked, has_spare_agent, same_agent};
use super::*;
use crate::catalogue::{self, Kind as EntryKind};
use crate::chat_ui::agent_list;
use crate::chat_ui::start_page::{self, Chips, PageEvent, Sources, StartPage};
use crate::far::Question;
use super::agent_switch::is_a_row;

/// The page of the window that has no tab, which the window holds from its first frame as such, with what it hears of it.
pub(super) struct EmptyPage {
    pub(super) page: Entity<StartPage>,
    /// The words that no agent could take while the page was shown (`PageEvent::Kept`): the window has no Thread to keep them in, so they wait here and go in front of what is typed with the
    /// choice that is made next.
    kept: String,
    _heard: Subscription,
}

impl Workspace {
    /// A new tab that is the page of tiles, in the folder `cwd`: the Thread that a new tab opens (`open_thread_tab_in`, with the agent a new Thread takes) with the page over it.
    /// Where no agent can be started, in a window of another computer and wherever the Thread cannot be switched from here, there is no page and the tab is the Thread (or its
    /// agentless card) that it always was.
    pub(super) fn open_page_tab_in(&mut self, cwd: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Option<PaneId> {
        // An agent that opens in its own screen by its person's choice has no Thread started under the page: nothing is run for a tab that may be answered with another tile, and the
        // tile that is lit is that agent all the same (`Pane::cold_page`).
        if self.new_tab_opens_in_screen(cwd.as_deref(), cx) {
            let pane = self.open_agentless_tab(cwd, window, cx);
            if let Some(held) = self.panes.get_mut(&pane) {
                held.cold_page = true;
            }
            if self.show_page(pane, window, cx) {
                return Some(pane);
            }
            if let Some(held) = self.panes.get_mut(&pane) {
                held.cold_page = false;
            }
            return Some(pane);
        }
        let pane = self.open_thread_tab_in(cwd, true, window, cx)?;
        self.show_page(pane, window, cx);
        Some(pane)
    }

    /// Whether the agent that a new tab takes in `cwd` opens in its own screen (`opens_in_terminal`), so that the page of that tab is cold. Not where the settings name a profile for a new
    /// Thread (its start is a Thread's, with its own words) and not in the window of a Computer.
    fn new_tab_opens_in_screen(&self, cwd: Option<&Path>, cx: &gpui_kit::App) -> bool {
        if self.machine.is_some() || self.config.default_profile.as_deref().is_some_and(|named| !named.trim().is_empty()) {
            return false;
        }
        self.agent_for_a_new_thread_in(cwd, cx).is_some_and(|entry| self.opens_in_terminal(&entry.name))
    }

    /// What the plus does where a new tab is a Thread, for a scripted run (`startpage`), whose new tab is a Terminal unless the config says otherwise.
    pub fn start_page_here(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.new_page_tab(window, cx);
    }

    /// The pane that names `tab` to the eye (its name, its folder, the mark of its row in the lists): the pane in front, or the one a float floats over while the float has the
    /// keyboard (`float::lead`), unless that is a page. A page names nothing, because the agent that is warm under it is one that nobody chose: a tab that has a Thread or a
    /// Terminal beside its pages is named by the first pane of it that is none, in the order of the layout (the tiled panes, then the floats), whichever of the pages has the
    /// keyboard. A tab that has nothing but pages has no such pane: the pane in front is given, for its folder, and `is_new_tab` is true of the tab.
    pub(super) fn naming_pane(&self, tab: &Tab) -> PaneId {
        let lead = self.float.lead(tab);
        let is_page = |id: &PaneId| self.panes.get(id).is_some_and(|pane| pane.page);
        if !is_page(&lead) {
            return lead;
        }
        self.float.panes(tab).into_iter().find(|id| !is_page(id)).unwrap_or(lead)
    }

    /// Whether the tab is `New tab` to the eye: nothing is chosen in it, every pane of it is a page that nobody has answered, however many they are (a split of a page is another
    /// page). A page that stands beside a Thread or a Terminal is a pane of a tab that already is something, and `naming_pane` is what names that tab.
    pub(super) fn is_new_tab(&self, tab: &Tab) -> bool {
        self.panes.get(&self.naming_pane(tab)).is_some_and(|pane| pane.page)
    }

    /// Whether the pane `id` shares its tab with another pane, tiled or floating. A choice on the page of such a pane makes no tab: it only says what that pane is.
    pub(super) fn is_split_pane(&self, id: PaneId) -> bool {
        self.tab_of_pane(id).is_some_and(|ix| self.float.panes(&self.tabs[ix]).len() > 1)
    }

    /// What the page in the pane `id` calls itself, in its title, in the pane's head and in the palette's row of the pane: `New tab` while it is the only pane of its tab, as the tab
    /// is called, and `New pane` once the tab has others, since nothing is made when a tile is chosen on it but the pane itself. The tab keeps `New tab` (`is_new_tab`).
    pub(super) fn page_name(&self, id: PaneId) -> &'static str {
        tr!(if self.is_split_pane(id) { start_page::NEW_PANE } else { start_page::NEW_TAB })
    }

    /// A split of the pane in front (Split right, Split down and Split best fit: the keys, the pane head's menu, the palette): the new pane is the PAGE, and the tile that is lit is the
    /// KIND of the pane that was split. Where that pane holds a Thread, a Thread of the same agent in the same folder is warm under the page and that agent is lit and ringed, so that
    /// Return is a second Thread of it and the Terminal is one tile away; but not an agent that asks to sign in while another can be started (`has_spare_agent`): the Thread that
    /// a new tab would open is the one that is warm and lit then, as it is for a new tab. Where it is anything else (a Terminal, a Manager's Thread, omp's own screen) the Terminal is lit and ringed over
    /// a plain shell, nothing is warmed and no agent is noted (`split_terminal_page`), so that Return is the shell that the split gave before and another tile puts that agent's
    /// Thread in the same pane. A split that carries a line to type or a program (`split_with`, `split_into_program`, which do not come here), a split on another computer, a split
    /// where `new_tab = "terminal"` says that what is new is a shell, and a split where no agent can be started are a shell as they were. Whether the new pane is the page is the answer.
    pub(super) fn split_as_page(&mut self, axis: Axis, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.config.new_tab() != crate::config::NewTabOpens::Thread {
            return false;
        }
        self.split_page_beside(axis, window, cx)
    }

    /// What a split of a Thread does where a new tab is a Thread, for a scripted run (`startpage split`, and `startpage split down` for the pane under it), whose new tab is a
    /// Terminal unless the config says otherwise.
    pub fn start_page_split_here(&mut self, axis: Axis, window: &mut Window, cx: &mut Context<Self>) {
        self.split_page_beside(axis, window, cx);
    }

    /// A Terminal can have focus in a bot tab. It stays a Terminal, but a new Thread
    /// chosen beside it can use the tab's bot when there is a single unambiguous owner.
    fn split_bot_parent(&self, target: PaneId, cx: &gpui_kit::App) -> Option<(PaneId, super::assistants::Of)> {
        let tab = self.tabs.get(self.active)?;
        if self.machine.is_some() || self.session.is_manager(target) { return None }
        let seen = self.assistants_seen().snapshot;
        if let Some(tie) = self.tie_of_pane(target, &seen, cx) { return Some((target, tie)) }
        let mut parent: Option<(PaneId, super::assistants::Of)> = None;
        for pane in tab.root.leaves() {
            let terminal = self.panes.get(&pane)?.terminal.read(cx);
            if crate::chat_ui::assistant_room::room_scope(terminal.draft_scope()) { return None }
            if pane == target { continue }
            let Some(tie) = self.tie_of_pane(pane, &seen, cx) else { continue };
            if let Some((_, first)) = &parent {
                if tie.assistant != first.assistant || tie.project != first.project { return None }
                if first.binding.is_some() { continue }
            }
            parent = Some((pane, tie));
        }
        parent
    }

    /// `split_as_page` without the setting.
    fn split_page_beside(&mut self, axis: Axis, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // A float is in no tree, so a split from it is the split of the pane it floats over: that pane's Thread is the one that is split.
        let Some(target) = self.tabs.get(self.active).map(|tab| self.float.lead(tab)) else { return false };
        // An ordinary warm Thread would start before the bot could check its folder, agent and tools.
        // Leave the page cold until a tile is chosen, including when Return accepts the lit agent.
        let parent = self.split_bot_parent(target, cx);
        if parent.is_some() || !self.is_switchable_thread(target, cx) || self.session.is_manager(target) {
            return self.split_terminal_page(axis, parent, window, cx);
        }
        let Some(who) = self.panes.get(&target).and_then(|held| held.terminal.read(cx).chat().map(|log| log.who.clone())) else { return false };
        let cwd = self.current_directory(cx);
        let merged = catalogue::merged(&self.config);
        let dirs = agents::search_dirs_within();
        // An agent that asked to sign in in a Thread here (this Thread may be that one) and has said nothing since is not the one for a new Thread (`as_asked`).
        let signed_out = self.signed_out_here(&merged.entries, cx);
        let state_of = |entry: &catalogue::Entry| as_asked(entry, catalogue::standing(entry, &dirs, &self.found), &signed_out);
        // The Thread's own agent where it can still be started, unless it asks to sign in while another agent can be started with none to do (`has_spare_agent`): a second Thread of it
        // would meet the same card, as a new tab's would. Else the one a new Thread takes in that folder. An agent that asks and is all there is keeps its Thread, and its card.
        let spare = has_spare_agent(&merged.entries, &state_of);
        let own = merged
            .entries
            .iter()
            .find(|entry| {
                if entry.kind != EntryKind::Acp || !same_agent(entry, &who) {
                    return false;
                }
                let state = state_of(entry);
                state.can_start() && !(spare && state == catalogue::State::NeedsSignIn)
            })
            .cloned();
        let entry = own.or_else(|| {
            let last = self.memory_key_of(cwd.as_deref()).and_then(|root| self.projects.agents.of(&root));
            let named = self.settings_in(cwd.as_deref()).default_chat_agent;
            agent_for_new_thread(&merged.entries, named.as_deref(), last, self.projects.agents.latest(), &state_of).cloned()
        });
        let Some(entry) = entry else { return false };
        let line = entry.start_line_with_starts(&self.config);
        let Some(pane) = self.beginning_a_thread(|this| this.start_thread_split(axis, cwd, &entry, line, window, cx)) else { return false };
        self.show_page(pane, window, cx);
        true
    }

    /// The split of a pane that holds no Thread to switch from here (a Terminal, a Manager's Thread, omp's own screen): the new pane is the page too, with the Terminal lit and ringed
    /// (`AgentList::shell_lit`) over the plain shell that a split of it always was, in the folder of the pane in front. The shell is given a Thread that has no agent
    /// (`seed_agentless`, as a new tab with no agent found has), which is only what holds the page: nothing is warmed and no agent is noted as the one used last. Return is the
    /// shell (`pick_agent`, `replace_with_shell`), another tile is that agent's empty Thread in the same pane. Not on another computer (what an agent there is made of is not known
    /// from here) and not where no agent can be started: then the split is the shell and the page is not there. Whether a pane was made is the answer, and it is always the page.
    fn split_terminal_page(
        &mut self, axis: Axis, parent: Option<(PaneId, super::assistants::Of)>, window: &mut Window, cx: &mut Context<Self>,
    ) -> bool {
        if self.machine.is_some() || !self.has_an_agent_to_choose() {
            return false;
        }
        let cwd = self.current_directory(cx);
        let folder = cwd.as_ref().map(|dir| dir.to_string_lossy().into_owned()).unwrap_or_default();
        // Return on a Terminal split still opens a Terminal. Only a Thread tile requests bot access.
        let light_agent = parent.as_ref().is_some_and(|(source, _)| self.float.lead(&self.tabs[self.active]) == *source);
        let Some(pane) = self.split_into(axis, cwd, None, window, cx) else { return true };
        if let Some(held) = self.panes.get_mut(&pane) {
            held.cold_page = light_agent;
            held.bot_split = parent;
            held.terminal.update(cx, |terminal, cx| terminal.seed_agentless(folder, cx));
        }
        self.chat_changed(pane, window, cx);
        self.show_page(pane, window, cx);
        true
    }

    /// Whether the page has an agent among its tiles: one that is here and that is a row of the list (`is_a_row`), which is the page's own rule for showing tiles at all.
    fn has_an_agent_to_choose(&self) -> bool {
        let merged = catalogue::merged(&self.config);
        let dirs = agents::search_dirs_within();
        merged.entries.iter().any(|entry| entry.kind == EntryKind::Acp && is_a_row(entry, &catalogue::standing(entry, &dirs, &self.found)))
    }

    /// The Thread in `pane` is the page now, if it can be: it has said nothing, it is on this computer, it is no Manager's and there is an agent to choose. Whether it is.
    pub(super) fn show_page(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(chat) = self.panes.get(&pane).and_then(|held| held.chat.clone()) else { return false };
        // What the tiles are is asked here, where the window is the one that is being updated: the page asks for them again at every frame, and then it may read the window.
        let Some(list) = self.start_list_for(pane, cx) else { return false };
        let on = chat.update(cx, |chat, cx| chat.set_page(&list, window, cx));
        if let Some(held) = self.panes.get_mut(&pane) {
            held.page = on;
        }
        if on {
            self.focus_current(window, cx);
            self.touch(cx);
            cx.notify();
        }
        on
    }

    /// A page that was saved with no Thread of an agent under it (`SavedAgent::is_bare_page`: the cold page of a new tab, the page of a split of a Terminal) is the page again over the shell
    /// that the layout brought back: the window's own empty Thread is put over the shell as a new tab puts it (`seed_agentless`), and the page is cold where it was (`Pane::cold_page`). It
    /// is shown as soon as that Thread is up (`pending_pages`, `show_saved_page`), once the tab it stands in is there. No agent is started for it: that is for the first tile that is chosen.
    pub(super) fn bring_back_bare_page(&mut self, pane: PaneId, cwd: Option<&str>, cold: bool, cx: &mut Context<Self>) {
        let Some(held) = self.panes.get_mut(&pane) else { return };
        held.cold_page = cold;
        let terminal = held.terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.seed_agentless(cwd.unwrap_or_default().to_string(), cx));
        self.pending_pages.insert(pane);
    }

    /// A Thread that was saved with no agent in it (`SavedAgent::is_agentless_thread`) is that Thread again over the shell that the layout brought back, as a new tab opens it where no agent
    /// was found (`open_agentless_tab`): its room says that none was found, and the agents are chosen from its head. No agent is started for it.
    pub(super) fn bring_back_agentless_thread(&mut self, pane: PaneId, cwd: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(held) = self.panes.get(&pane) else { return };
        let terminal = held.terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.seed_agentless(cwd.unwrap_or_default().to_string(), cx));
        self.chat_changed(pane, window, cx);
    }

    /// The page that a layout was saved with is shown now that its Thread is up. Where a page that has no Thread of an agent under it cannot be shown (no agent can be started now), the pane
    /// says so in one quiet line and stays the Thread with no agent that holds it, and is no longer cold: it never just vanishes.
    pub(super) fn show_saved_page(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        if self.show_page(pane, window, cx) {
            return;
        }
        let bare = self.panes.get(&pane).is_some_and(|held| held.terminal.read(cx).chat().is_some_and(|log| log.agentless));
        if !bare {
            return;
        }
        if let Some(held) = self.panes.get_mut(&pane) {
            held.cold_page = false;
        }
        self.say_plain_for(pane, tr!("Cursio could not bring back the page of this new tab").to_string(), TROUBLED, cx);
    }

    /// The page of `pane` was answered with the agent that the tab is with: the tab is that agent's Thread, and the name of the tab and its mark are the agent's.
    pub(super) fn page_done(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        if let Some(held) = self.panes.get_mut(&pane) {
            held.page = false;
            held.cold_page = false;
            held.bot_split = None;
        }
        self.touch(cx);
        cx.notify();
    }

    /// A tile other than the Thread's own agent was chosen on the page of `pane`. Without ⌥ the tab BECOMES that agent's empty Thread in the same pane, or a Terminal in the
    /// same pane (`pick_agent`, which notes the choice as the agent last used in the folder, and keeps what was typed as the draft of the Thread that follows); with ⌥ a new tab
    /// is made for it in the folder of this one and the page stays as it is.
    pub(super) fn page_pick(&mut self, pane: PaneId, id: &str, alt: bool, window: &mut Window, cx: &mut Context<Self>) {
        // The tile that makes an assistant makes no tab and changes nothing in this one, with ⌥ or without: the sheet comes down over the page, which stays as it is. Leaving the sheet leaves
        // the page; saving it opens the assistant's Thread, which takes the place of this tab where nothing was written in it (`blank_tab_in_front`).
        if id == agent_list::ASSISTANT {
            self.open_assistant_sheet(None, window, cx);
            return;
        }
        if !alt {
            self.pick_agent_as(pane, id, None, false, window, cx);
            return;
        }
        let cwd = self.panes.get(&pane).and_then(|held| held.terminal.read(cx).cwd.clone());
        if self.open_choice(id, cwd, None, window, cx).is_none() {
            // An agent that cannot be started says why in the pane, and its install line is copied, as a press on it does without ⌥.
            self.pick_agent(pane, id, false, window, cx);
        }
    }

    /// The second action of tile `id` was pressed on the page of `pane`: the agent opens in `form` this once, whatever its person chose for it (`pick_agent_as`). Nothing is written to the config.
    pub(super) fn page_pick_in(&mut self, pane: PaneId, id: &str, form: Form, window: &mut Window, cx: &mut Context<Self>) {
        self.pick_agent_as(pane, id, Some(form), false, window, cx);
    }

    /// A new tab with what tile `id` says: the Thread of that agent, started in the folder `cwd` and noted as the agent last used there, or the Terminal. The pane that was
    /// made is the answer; none (and nothing is opened) where the tile names an agent that is not here any more or one that cannot be started. `there` is what the Computer that
    /// this window is of says it has (`Told::found`): the agent is started THERE, so it is that, and no folder or program of this Mac's, that it is judged by; none for a window of
    /// this Mac, and for a Computer that did not say.
    fn open_choice(&mut self, id: &str, cwd: Option<PathBuf>, there: Option<&HashSet<String>>, window: &mut Window, cx: &mut Context<Self>) -> Option<PaneId> {
        self.open_choice_in(id, None, cwd, there, window, cx)
    }

    /// `open_choice` in the form `form` names (the second action of a tile), or, where none is named, in the one the agent's person chose (`agents::opens_in`): the agent's own screen
    /// in a new tab where that is the Terminal and the screen can be started here, else the Thread. The agent is noted as the one used last in the folder either way. In the window of a
    /// Computer (`there`) the same choice is judged by what that Computer has (`computer_start`): an agent whose Thread needs an adapter that the Computer has not opens in its own screen.
    fn open_choice_in(&mut self, id: &str, form: Option<Form>, cwd: Option<PathBuf>, there: Option<&HashSet<String>>, window: &mut Window, cx: &mut Context<Self>) -> Option<PaneId> {
        if id == agent_list::BROWSER {
            // A tab of the Browser kind (`browser_view::pane`): the window has one browser, so where a pane of it stands already a tab that is made for the tile is a second view of
            // the same page, which is what the tile asks for.
            return self.open_browser_tab(cwd, window, cx);
        }
        if id == agent_list::TERMINAL {
            // The shell of `terminal_command`, as New Terminal makes it.
            let program = self.terminal_program(cwd.as_deref(), cx);
            self.open_tab_with_program(cwd, None, program, window, cx);
            return self.tabs.get(self.active).map(|tab| tab.focused);
        }
        let merged = catalogue::merged(&self.config);
        let entry = merged.entries.iter().find(|entry| entry.id == id && entry.kind == EntryKind::Acp).cloned()?;
        let can_start = match there {
            Some(there) => catalogue::probe(&entry, &[], there).can_start(),
            None => catalogue::standing(&entry, &agents::search_dirs_within(), &self.found).can_start(),
        };
        if !can_start {
            return None;
        }
        if there.is_none()
            && let Some(line) = self.screen_line_for(&entry.name, form)
        {
            self.note_agent_used(cwd.as_deref(), &entry.id, cx);
            self.open_tab(cwd, Some(format!("{line}\r")), window, cx);
            return self.tabs.get(self.active).map(|tab| tab.focused);
        }
        // The window of a Computer: the same choice, judged by the programs that Computer has (`computer_start`).
        if let Some(there) = there
            && let computer_start::There::Screen { line, instead } = self.start_on_computer(&entry, form, there)
        {
            self.note_agent_used(cwd.as_deref(), &entry.id, cx);
            self.open_tab(cwd, Some(format!("{line}\r")), window, cx);
            let pane = self.tabs.get(self.active).map(|tab| tab.focused);
            if instead {
                let computer = self.machine.clone().unwrap_or_default();
                self.say_plain_here(tr_f!("{agent} opened in its Terminal: {computer} has no Node.js for its Thread.", agent = &entry.name, computer = &computer), cx);
            }
            return pane;
        }
        let line = entry.start_line_with_starts(&self.config);
        self.beginning_a_thread(|this| this.start_thread_tab(cwd, &entry, line, window, cx))
    }

    /// The page that the window with no tab shows in place of its card: made on the first frame and kept. It is `StartPage` with the window's own keyboard handle, so that the
    /// keys that the empty window hears (⌘T, the palette's) stay heard while the page has the keyboard, and the folder of the first tab is its folder.
    pub(super) fn empty_page_for(&mut self, window: &Window, cx: &mut Context<Self>) -> Entity<StartPage> {
        let theme = self.theme;
        if let Some(held) = &self.empty_page {
            held.page.update(cx, |page, cx| page.set_theme(theme, cx));
            return held.page.clone();
        }
        let me = cx.entity().downgrade();
        let (for_tiles, for_chips, for_menu) = (me.clone(), me.clone(), me);
        let sources = Sources {
            tiles: std::rc::Rc::new(move |cx: &gpui_kit::App| Some(for_tiles.upgrade()?.read(cx).start_list_for_new_tab(super::start_directory().as_deref()))),
            chips: std::rc::Rc::new(move |cx: &gpui_kit::App| for_chips.upgrade().map(|workspace| workspace.read(cx).empty_chips()).unwrap_or_default()),
            menu_open: std::rc::Rc::new(move |cx: &gpui_kit::App| for_menu.upgrade().is_some_and(|workspace| workspace.read(cx).sidebar.menu.is_some())),
        };
        let focus = self.empty_focus.clone();
        let page = cx.new(|_| StartPage::new(theme, focus, sources, 0.0));
        let heard = cx.subscribe_in(&page, window, |this, _, event: &PageEvent, window, cx| match event {
            PageEvent::Chose { id, alt, text } => this.empty_chose(id, *alt, text, window, cx),
            PageEvent::ChoseIn { id, form } => this.empty_chose_in(id, *form, window, cx),
            // The chip's list opens under it (`page_pickers`). The window with no tab has no pane, and a folder chosen there makes its first tab in that folder.
            PageEvent::Folder { at } => this.open_picker(None, super::page_pickers::Picker::Folder, *at, window, cx),
            PageEvent::Kept { text } => {
                if let Some(held) = this.empty_page.as_mut() {
                    held.kept.push_str(text);
                }
            }
            // Backspace takes back the last of what was kept, and nothing that the page did not tell.
            PageEvent::TakenBack { text } => {
                if let Some(held) = this.empty_page.as_mut()
                    && let Some(rest) = held.kept.strip_suffix(text.as_str())
                {
                    held.kept = rest.to_string();
                }
            }
        });
        self.empty_page = Some(EmptyPage { page: page.clone(), kept: String::new(), _heard: heard });
        page
    }

    /// What the page of the window with no tab says of where its first tab will run: the start folder.
    pub(super) fn empty_chips(&self) -> Chips {
        start_page::chips_for(super::start_directory().as_deref(), None)
    }

    /// A tile was chosen on the page of the window with no tab: the tab it names is made, in the start folder, and what was typed is in the field of its Thread. A tab that
    /// cannot be made says so in the window's own line.
    fn empty_chose(&mut self, id: &str, _alt: bool, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        // The tile that makes an assistant opens its sheet over the page and makes no tab: what the page kept stays kept for the agent that is chosen next.
        if id == agent_list::ASSISTANT {
            self.open_assistant_sheet(None, window, cx);
            return;
        }
        // What the page kept for the agent that is chosen next comes before what was typed with the choice.
        let kept = self.empty_page.as_mut().map(|held| std::mem::take(&mut held.kept)).unwrap_or_default();
        self.start_choice(id, super::start_directory(), &format!("{kept}{text}"), window, cx);
    }

    /// The second action of a tile was pressed on the page of the window with no tab: the tab is made in the start folder, in the form that was named.
    fn empty_chose_in(&mut self, id: &str, form: Form, window: &mut Window, cx: &mut Context<Self>) {
        // A tab that opens in a form may have no field: what the page kept is not left for a later choice.
        if let Some(held) = self.empty_page.as_mut() {
            held.kept.clear();
        }
        if self.open_choice_in(id, Some(form), super::start_directory(), None, window, cx).is_none() {
            self.say_here(tr!("That agent cannot be started now").to_string(), true, cx);
        }
    }

    /// The tab that tile `id` names is made in `cwd`, and what was typed is in the field of its Thread: the way of the window with no tab, and of a Computer's window that the shell brings
    /// to the front for a choice that names it (`Shell::start_on`). A tab that cannot be made says so in the window's own line.
    pub(crate) fn start_choice(&mut self, id: &str, cwd: Option<PathBuf>, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        // `New Thread on computer...` (b3539) names no agent: the window of the computer starts the Thread that its own New Thread starts, with the agent that it takes.
        if id == agent_list::NEW_THREAD {
            self.new_chat(window, cx);
            return;
        }
        // `New tab on <Computer>` names nothing either: the tab is what the plus of this window makes.
        if id == agent_list::NEW_TAB {
            self.open_new_tab(window, cx);
            return;
        }
        // The window of a Computer starts an agent THERE, so the agent is judged by the programs that Computer has and not by those of this Mac (`found` is what this Mac has, in every
        // window): the Computer is asked which it has (it is no question for the thread of the window), and the choice is made when it has said. A Computer that does not say, or whose
        // Cursio is older and does not know the word, leaves the choice to this Mac's own look, as it was.
        if self.machine.is_some()
            && id != agent_list::TERMINAL
            && id != agent_list::BROWSER
            && let Some(far) = self.far.clone()
        {
            let (id, text) = (id.to_string(), text.to_string());
            cx.spawn_in(window, async move |this, cx| {
                let told = cx.background_executor().spawn(async move { far.ask(Question::Askers) }).await;
                let there: Option<HashSet<String>> = told.ok().and_then(|told| told.found).map(|found| found.into_iter().collect());
                let _ = this.update_in(cx, |this, window, cx| this.start_choice_judged(&id, cwd, &text, there.as_ref(), window, cx));
            })
            .detach();
            return;
        }
        self.start_choice_judged(id, cwd, text, None, window, cx);
    }

    /// `start_choice`, with what the Computer of the window says it has (`open_choice`).
    fn start_choice_judged(&mut self, id: &str, cwd: Option<PathBuf>, text: &str, there: Option<&HashSet<String>>, window: &mut Window, cx: &mut Context<Self>) {
        // Words that were typed on the page begin a conversation, and that needs a Thread's field: the agent opens as a Thread for them, whatever its person chose.
        let form = (!text.is_empty()).then_some(Form::Chat);
        let Some(pane) = self.open_choice_in(id, form, cwd, there, window, cx) else {
            self.say_here(tr!("That agent cannot be started now").to_string(), true, cx);
            return;
        };
        if text.is_empty() {
            return;
        }
        if let Some(chat) = self.panes.get(&pane).and_then(|held| held.chat.clone()) {
            chat.update(cx, |chat, cx| chat.begin_with_words(text.to_string(), window, cx));
        }
    }
}
