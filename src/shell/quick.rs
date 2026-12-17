//! The shell's side of the quick-entry bar (`quick_entry` decides, `quick_entry_ui` draws). It opens the bar as a panel that takes the
//! keyboard and nothing else: Cursio's window does not come forward, and the app the user was in stays in front. It tells the bar who
//! can be sent to, and sends what the bar asks to send: words to an agent in the background, an answer to what one asks, a new chat, or
//! a new task (a new Thread whose chip is on `New worktree`).

use super::*;
use crate::quick_entry::{self, Agent as Row, Ask, Capture, Chip, Chips, Draft, Framed, Hands, Kind as Way, Lands, Plan, Recent, Target};
use crate::quick_entry_ui::{QuickEntryView, QuickEvent};

/// How often the bar is told who can be sent to, while it is up: an ask that comes, or is answered, changes who the words go to.
const REFRESH: Duration = Duration::from_millis(400);

/// The bar, while it is on the screen.
pub(super) struct QuickPanel {
    handle: gpui_kit::AnyWindowHandle,
    view: Entity<QuickEntryView>,
    /// Cursio's own window had the keyboard when the bar was asked for: it is to have it back.
    window_had_keyboard: bool,
    /// What the folder of the tab in front is called, looked for once when the bar was opened.
    project: Option<String>,
    _events: Subscription,
    _tick: Task<()>,
}

/// What is kept of the bar from one time to the next: the words that were left in it, and who was sent to last.
#[derive(Default)]
pub(super) struct Quick {
    panel: Option<QuickPanel>,
    draft: Draft,
    recent: Recent,
    /// What the bar has handed away for a moment: the screen (a frame is drawn on it) and the microphone (its words are typed in the field).
    pub(super) capture: Capture,
    /// The key that opens the bar from anywhere, as the system has given it, or what is wrong with it (`register_quick_entry_key`).
    #[cfg(target_os = "macos")]
    pub(super) hotkey: Option<Hotkey>,
    pub(super) problem: Option<String>,
    #[cfg(target_os = "macos")]
    registration: Option<hotkey::Registration>,
}

impl Shell {
    // ---- the key -----------------------------------------------------------------------------------------------------------

    /// The key of the config (`[quick_entry] key`) is put with the system in the place of the one there was: none when it is empty or
    /// the shortcuts are let go of while one is recorded. A key that cannot be had is told in the menu and in the settings, as the
    /// other shortcuts' are (`problems`).
    #[cfg(target_os = "macos")]
    pub(super) fn register_quick_entry_key(&mut self) {
        self.quick.registration = None;
        self.quick.hotkey = None;
        self.quick.problem = None;
        if self.shortcuts_paused {
            return;
        }
        let wanted = quick_entry::wanted_key(&self.config.quick_entry.key);
        if let quick_entry::WantedKey::Key(key) = &wanted {
            match hotkey::register(hotkey::Slot::QuickEntry, *key, summon::quick_entry_key) {
                Ok(registration) => {
                    self.quick.registration = Some(registration);
                    self.quick.hotkey = Some(*key);
                    return;
                }
                Err(error) => {
                    eprintln!("cursio: the shortcut {} is not available: {error}", key.describe());
                    self.quick.problem = quick_entry::key_problem(&wanted, &error);
                    return;
                }
            }
        }
        if let quick_entry::WantedKey::Invalid(why) = &wanted {
            eprintln!("cursio: [quick_entry] key: {why}");
            self.quick.problem = quick_entry::key_problem(&wanted, "");
        }
    }

    // ---- opening and closing -----------------------------------------------------------------------------------------

    /// The command: the bar comes up over every window, or goes away when it is up.
    pub(super) fn toggle_quick_entry(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(panel) = &self.quick.panel {
            let kept = panel.view.read(cx).draft(cx);
            self.close_quick_entry(Some(kept), false, window, cx);
        } else {
            self.open_quick_entry(window, cx);
        }
    }

    fn open_quick_entry(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let front = self.workspace().unwrap_or_else(|| self.local());
        let theme = front.read(cx).theme;
        let project = front.read(cx).quick_project(cx);
        let dark = theme.appearance == theme::Appearance::Dark;
        let (screen, main_height) = crate::panel::screen(self.scripted);
        let frame = quick_entry::bar_frame(screen, quick_entry::window_height());
        let options = crate::panel::options(frame, main_height, true);
        let window_had_keyboard = notify::window_active(window);
        // Whoever has the keyboard now is to have it back when the bar goes.
        #[cfg(target_os = "macos")]
        if !self.scripted {
            crate::macos::remember_front();
        }
        let scripted = self.scripted;
        let opened = crate::panel::open(options, &[], dark, cx, |window, cx| {
            cx.new(|cx| QuickEntryView::new(theme, scripted, window, cx))
        });
        let (handle, view) = match opened {
            Ok(opened) => opened,
            Err(error) => {
                eprintln!("cursio: could not draw the quick-entry bar: {error:#}");
                return;
            }
        };
        // The system keeps a window where it can; the bar is to be where it was worked out to be.
        if let Ok(Some(native)) = handle.update(cx, |_, window, _| crate::panel::Native::of(window)) {
            native.show(&crate::panel::Look { frame, shapes: Vec::new(), parts: None });
        }
        let events = cx.subscribe_in(&view, window, Self::on_quick);
        let tick = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(REFRESH).await;
                if this.update(cx, |this, cx| this.refresh_quick_entry(cx)).is_err() {
                    return;
                }
            }
        });
        let (draft, chips) = (self.quick.draft.text().to_string(), self.quick.draft.chips().clone());
        self.quick.panel = Some(QuickPanel { handle, view: view.clone(), window_had_keyboard, project, _events: events, _tick: tick });
        // The queue of asks is put in order first: the agent that has waited longest is the default, and it is to be the right one at once.
        self.sync_asks(window, cx);
        self.refresh_quick_entry(cx);
        if !draft.is_empty() {
            let _ = handle.update(cx, |_, window, cx| view.update(cx, |view, cx| view.preset(&draft, window, cx)));
        }
        if !chips.is_empty() {
            let _ = handle.update(cx, |_, _, cx| view.update(cx, |view, cx| view.preset_chips(chips, cx)));
        }
        // Cursio's own window is away, and is to stay so. When the app was hidden to send it away, opening a window brings the app
        // back, and the window with it, a moment later.
        #[cfg(target_os = "macos")]
        if !self.visible && !self.scripted {
            crate::macos::keep_away(window);
            cx.spawn_in(window, async move |this, cx| {
                for _ in 0..3 {
                    cx.background_executor().timer(Duration::from_millis(60)).await;
                    let _ = this.update_in(cx, |this, window, _| {
                        if !this.visible {
                            crate::macos::keep_away(window);
                        }
                    });
                }
            })
            .detach();
        }
        cx.notify();
    }

    /// Puts the bar away, with the words that are in it and the files on it kept as the draft (`kept`), and the keyboard back to where it
    /// was (`quick_entry::hands_back` says where): Cursio's window if it had it, else the program the user was in. `bringing` says that
    /// Cursio's window is about to come forward, and then nothing is given back. A dictation that the bar began ends with it.
    pub(super) fn close_quick_entry(&mut self, kept: Option<(String, Chips)>, bringing: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.quick.panel.take() else {
            return;
        };
        if let Some((text, chips)) = kept {
            self.quick.draft.keep(&text);
            self.quick.draft.keep_chips(chips);
        }
        if self.quick.capture.bar_gone(self.voice.listening()) {
            self.command(Command::Dictate, window, cx);
        }
        let _ = panel.handle.update(cx, |_, window, _| window.remove_window());
        match quick_entry::hands_back(panel.window_had_keyboard, self.visible, bringing, self.scripted) {
            Hands::Window => window.activate_window(),
            // The app came to the front only because of the bar: the program the user was in is given the keyboard again (it does
            // nothing when the user has gone elsewhere on their own).
            #[cfg(target_os = "macos")]
            Hands::Front => crate::macos::give_back(),
            _ => {}
        }
        cx.notify();
    }

    // ---- who can be sent to ----------------------------------------------------------------------------------------------

    /// The bar is told who can be sent to, and who waits for what.
    fn refresh_quick_entry(&mut self, cx: &mut Context<Self>) {
        let Some(panel) = &self.quick.panel else {
            return;
        };
        let (handle, view, project) = (panel.handle, panel.view.clone(), panel.project.clone());
        let (agents, faces) = self.quick_agents(cx);
        let recent = self.quick.recent.keys().to_vec();
        let theme = self.workspace().unwrap_or_else(|| self.local()).read(cx).theme;
        let _ = handle.update(cx, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.set_theme(theme, cx);
                view.set_agents(agents, faces, recent, project, window, cx);
            });
        });
        self.quick_voice_moved(cx);
    }

    /// The agents that a message can go to now: the live panes of the computers that are open, as the rail has them, with how each
    /// stands with the queue of asks and what each that waits asks. A computer that is only watched has no pane here to type in.
    fn quick_agents(&self, cx: &App) -> (Vec<Row>, Vec<rail::Agent>) {
        let standings = self.asks.standings();
        let (mut rows, mut faces) = (Vec::new(), Vec::new());
        for mut agent in self.rail_agents(cx) {
            if agent.outside.is_some()
                || agent.is_gone()
                || crate::workspace::elsewhere::is_elsewhere(agent.key.1)
                || self.is_far(&agent.key, cx)
            {
                continue;
            }
            let Some(workspace) = self.workspace_of(&agent.key.0) else {
                continue;
            };
            let way = if workspace.read(cx).pane_chats(agent.key.1) { Way::Chat } else { Way::Terminal };
            let look = rail::look_by_queue(agent.look, standings.get(&agent.key));
            let waiting = self.asks.of_pane(&agent.key);
            let (secs, ask) = if look == Look::Waiting {
                (waiting.map_or(agent.for_secs, |waiting| waiting.since.elapsed().as_secs()), Some(self.quick_ask(&agent, waiting, way, cx)))
            } else {
                (agent.for_secs, None)
            };
            rows.push(Row {
                pane: agent.key.clone(),
                name: agent.title().to_string(),
                place: agent.place.clone(),
                kind: way,
                look,
                secs,
                ask,
            });
            agent.look = look;
            faces.push(agent);
        }
        (rows, faces)
    }

    /// What a waiting agent asks, as the bar tells it: the question, its choices, and whether words can answer it. The queue has them for
    /// the asks of chats and of omp; what an agent says only of itself is read from its screen.
    fn quick_ask(&self, agent: &rail::Agent, waiting: Option<&crate::waiting::Waiting>, way: Way, cx: &App) -> Ask {
        let menu = self.quick_menu(&agent.key, cx);
        let typed = menu.as_ref().is_some_and(|menu| menu.kind == menu::Kind::Text);
        let choices: Vec<String> = match waiting {
            _ if typed => Vec::new(),
            Some(waiting) if !waiting.options.is_empty() => waiting.options.iter().map(|choice| choice.label.clone()).collect(),
            _ => menu.as_ref().map(|menu| menu.options.clone()).unwrap_or_default(),
        };
        let question = waiting
            .map(|waiting| waiting.title.clone())
            .filter(|title| !title.is_empty())
            .or_else(|| menu.as_ref().and_then(|menu| menu.question.clone()))
            .or_else(|| agent.message.clone())
            .unwrap_or_else(|| tr!("Needs you").to_string());
        let words = quick_entry::words_answer(way, &choices, typed, waiting.is_some_and(|waiting| waiting.free_text));
        Ask { question, choices, words }
    }

    /// The menu that a pane shows on its screen, as a card of the rail reads it.
    fn quick_menu(&self, key: &rail::Key, cx: &App) -> Option<menu::Menu> {
        let workspace = self.workspace_of(&key.0)?;
        let workspace = workspace.read(cx);
        let screen = workspace.pane_screen_marked(key.1, cx).unwrap_or_default();
        workspace.pane_ask(key.1, cx).as_ref().and_then(crate::tsp::Ask::menu).or_else(|| menu::find(&screen))
    }

    // ---- what the bar asks -------------------------------------------------------------------------------------------------

    pub(super) fn on_quick(&mut self, _: &Entity<QuickEntryView>, event: &QuickEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            QuickEvent::Close { text, chips } => self.close_quick_entry(Some((text.clone(), chips.clone())), false, window, cx),
            QuickEvent::Send { target, text, chips, bring } => self.send_quick(target, text, chips, *bring, window, cx),
            QuickEvent::Choose { target, option } => self.choose_quick(target, *option, window, cx),
            QuickEvent::Frame { text, chips } => self.quick_frame(text, chips, window, cx),
            QuickEvent::Dictate => self.quick_dictate(window, cx),
        }
    }

    // ---- what the bar hands away for a moment: the screen, and the microphone ---------------------------------------------------

    /// The frame button: the bar goes away, with its draft, and the frame comes up over the screen as the key for it would bring it. What is
    /// framed comes back to the bar as a chip (`quick_comes_back`), and Escape brings it back as it went.
    fn quick_frame(&mut self, text: &str, chips: &Chips, window: &mut Window, cx: &mut Context<Self>) {
        if !self.quick.capture.frame() {
            return;
        }
        // The bar comes back aimed where it was: the agent it was aimed at is the one used last, which is what the bar offers first.
        let aimed = self.quick.panel.as_ref().and_then(|panel| panel.view.read(cx).target().pane().cloned());
        if let Some(pane) = aimed {
            self.quick.recent.note(&pane);
        }
        self.close_quick_entry(Some((text.to_string(), chips.clone())), false, window, cx);
        self.open_region(true, window, cx);
    }

    /// The frame that the bar asked for is over: the bar comes back with its draft, and the picture as a chip. Whether it was the bar's frame:
    /// one that the shortcut brought is not (it goes to a pane).
    pub(super) fn quick_comes_back(&mut self, ended: Framed, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(back) = self.quick.capture.framed(ended) else {
            return false;
        };
        let mut note = back.note;
        if let Some(path) = back.chip {
            match Chip::of(&path) {
                Ok(chip) => {
                    self.quick.draft.add_chip(chip);
                }
                Err(why) => note = Some(why),
            }
        }
        self.open_quick_entry(window, cx);
        if let Some(note) = note {
            self.quick_says(note, cx);
        }
        true
    }

    /// The microphone button: a tap listens, and what is said is typed in the bar's field until the microphone is closed; a tap while it
    /// listens closes it. The same tap as the menu's Dictate is, so the system is asked for leave the same way.
    fn quick_dictate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.voice.listening() {
            self.quick.capture.dictate();
        }
        self.command(Command::Dictate, window, cx);
    }

    /// Words that were dictated, typed in the field of the bar when the bar asked for them and is up. A send word that ends them is not typed (`voice.send_words`, as in a pane) and sends what the
    /// bar holds as Return does; the switch that presses Return after every dictation is the panes' and is not asked here. Whether they were taken.
    pub(super) fn quick_dictated(&mut self, words: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let heard = crate::dictation::typing(words, false, &self.config.voice.send_words);
        let Some(panel) = &self.quick.panel else {
            // The bar was put away while it listened, and the last of what it heard comes now: it is for the draft that was kept. A bar that is gone sends nothing: a send word is left out.
            if self.quick.capture.words_go_to_draft() {
                self.quick.draft.dictate(&heard.text);
                return true;
            }
            return false;
        };
        if !self.quick.capture.words_go_to_bar(true) {
            return false;
        }
        let (handle, view) = (panel.handle, panel.view.clone());
        let text = quick_entry::dictated(&view.read(cx).text(cx), &heard.text);
        let _ = handle.update(cx, |_, window, cx| view.update(cx, |view, cx| view.type_text(&text, window, cx)));
        if heard.send {
            // The field tells the bar what was typed in the effects that follow this call, and a change of the field puts away the line that the bar says: the send comes after
            // them, so that a send that cannot be done keeps its line.
            cx.defer_in(window, |this, window, cx| {
                let Some(view) = this.quick.panel.as_ref().map(|panel| panel.view.clone()) else { return };
                let (target, (text, chips)) = (view.read(cx).target(), view.read(cx).draft(cx));
                this.send_quick(&target, &text, &chips, false, window, cx);
            });
        }
        true
    }

    /// Whether the bar has the talk that is going on (it asked for it and is up, or was put away in the middle of it): its words are the bar's and the draft's, so no sound of the talk is held for a
    /// second try over a pane's field.
    pub(super) fn quick_has_the_talk(&self) -> bool {
        self.quick.capture.words_go_to_bar(self.quick.panel.is_some()) || self.quick.capture.words_go_to_draft()
    }

    /// The dictation moved on (or the bar was drawn again): the bar's ask is over when the microphone closed, and the button says whether it
    /// is there and whether it listens.
    pub(super) fn quick_voice_moved(&mut self, cx: &mut Context<Self>) {
        let listening = self.voice.listening();
        self.quick.capture.listening(listening);
        let Some(panel) = &self.quick.panel else {
            return;
        };
        let (handle, view, shown) = (panel.handle, panel.view.clone(), self.config.voice.enabled);
        let _ = handle.update(cx, |_, _, cx| view.update(cx, |view, cx| view.set_dictation(shown, listening, cx)));
    }

    /// One line in the bar, for what could not be sent: the words stay where they are.
    fn quick_says(&mut self, why: String, cx: &mut Context<Self>) {
        if let Some(panel) = &self.quick.panel {
            panel.view.update(cx, |view, cx| view.say(why, cx));
        }
    }

    /// Return (or Command and Return): what the words come to for this target is done, and the bar goes away. When it cannot be done the
    /// bar says why and keeps the words.
    fn send_quick(&mut self, target: &Target, text: &str, chips: &Chips, bring: bool, window: &mut Window, cx: &mut Context<Self>) {
        let mut forward = bring;
        let who = target.label();
        let done: Result<Option<rail::Key>, String> = match quick_entry::plan(target, text, !chips.is_empty()) {
            Plan::Nothing => return,
            Plan::Refuse(why) => Err(why),
            Plan::Say { pane, text } => self.quick_say(&pane, &text, &who, chips, cx).map(|()| Some(pane)),
            Plan::Reply { pane, text } => self.quick_reply(&pane, &text, cx).map(|()| Some(pane)),
            Plan::NewChat { text } => self.quick_new_chat(&text, &who, chips, window, cx).map(Some),
            Plan::NewTask { text } => {
                // The new Thread is in the window: it comes forward whatever was asked.
                forward = true;
                self.quick_new_task(&text, &who, chips, window, cx).map(|()| None)
            }
        };
        match done {
            Err(why) => self.quick_says(why, cx),
            Ok(pane) => {
                if let Some(pane) = &pane {
                    self.quick.recent.note(pane);
                }
                self.quick.draft.sent();
                self.close_quick_entry(None, forward, window, cx);
                if forward {
                    match &pane {
                        Some(pane) => self.reveal_pane(&pane.0, pane.1, window, cx),
                        None => self.show(window, cx),
                    }
                }
            }
        }
    }

    /// A message to an agent that works or is idle, in the background, with the files on the bar: a chat takes them with the message, a
    /// program in a terminal is typed their paths (`quick_entry::carry` decides). An agent on another computer cannot read them.
    fn quick_say(&mut self, key: &rail::Key, text: &str, who: &str, chips: &Chips, cx: &mut Context<Self>) -> Result<(), String> {
        let Some(workspace) = self.workspace_of(&key.0) else {
            return Err(tr!("That computer is not open").to_string());
        };
        let lands = workspace.read(cx).quick_lands(key.1, cx);
        let carry = quick_entry::carry(lands, key.0.is_some(), who, chips)?;
        workspace.update(cx, |workspace, cx| workspace.say_to_agent(key.1, text, &carry, cx))
    }

    /// Words that answer what an agent asks. They go through the queue of asks first, as an answer from the rail does: one that was given
    /// a moment ago, or an ask that is gone, is not typed over.
    fn quick_reply(&mut self, key: &rail::Key, text: &str, cx: &mut Context<Self>) -> Result<(), String> {
        let Some(workspace) = self.workspace_of(&key.0) else {
            return Err(tr!("That computer is not open").to_string());
        };
        // A chat's question is answered through the chat (the rail's reply is typed into a terminal and would not answer it). The queue is
        // told after, so that a send that failed uses nothing of the ask up and the words can be sent again.
        if workspace.read(cx).pane_chats(key.1) {
            workspace.update(cx, |workspace, cx| workspace.answer_chat_with_words(key.1, text, cx))?;
            self.asks_refused = None;
            let _ = self.take_reply(key, text, cx);
            self.move_on(key, cx);
            return Ok(());
        }
        self.asks_refused = None;
        if !self.take_reply(key, text, cx) {
            return Err(self.asks_refused.take().map_or_else(|| tr!("That is not asked any more").to_string(), |refused| refused.words()));
        }
        workspace.update(cx, |workspace, cx| workspace.reply_to(key.1, text, cx));
        self.move_on(key, cx);
        Ok(())
    }

    /// A chat in the project of the tab in front, with the words as its first message, said as soon as the agent is ready.
    fn quick_new_chat(&mut self, text: &str, who: &str, chips: &Chips, window: &mut Window, cx: &mut Context<Self>) -> Result<rail::Key, String> {
        let (workspace, machine) = match self.workspace() {
            Some(workspace) => (workspace, (self.active != 0).then(|| self.list[self.active].name.clone())),
            None => {
                self.select(0, window, cx);
                (self.local(), None)
            }
        };
        // Whether its agent takes pictures is known when it is ready: what it cannot take is left out, with a line in the chat.
        let carry = quick_entry::carry(Lands::Chat { pictures: true }, machine.is_some(), who, chips)?;
        let pane = workspace.update(cx, |workspace, cx| workspace.new_chat_saying(text, carry, window, cx))?;
        Ok((machine, pane))
    }

    /// A new Thread for a task (the chip on `New worktree`), with the words as what the agent is to do, and the paths of the files on the bar after
    /// them: the field of the Thread takes words only here.
    fn quick_new_task(&mut self, text: &str, who: &str, chips: &Chips, window: &mut Window, cx: &mut Context<Self>) -> Result<(), String> {
        let (workspace, far) = match self.workspace() {
            Some(workspace) => (workspace, self.active != 0),
            None => {
                self.select(0, window, cx);
                (self.local(), false)
            }
        };
        let carry = quick_entry::carry(Lands::Words, far, who, chips)?;
        // Where the task will work is not known yet: the paths are written whole.
        let words = quick_entry::typed_words(text, &carry.typed, std::path::Path::new(""));
        workspace.update(cx, |workspace, cx| workspace.open_task_thread(Some(&words), None, window, cx))
    }

    /// A digit, or a numbered button of the amber line: this choice of what the waiting agent asks. What is asked is read again first, as
    /// the rail does it: when it is not on the screen any more, nothing is typed.
    fn choose_quick(&mut self, target: &Target, option: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Target::Waiting { pane, .. } = target else {
            return;
        };
        if self.quick_menu(pane, cx).is_none_or(|menu| menu.options.get(option).is_none()) {
            self.quick_says(tr!("That question is not on its screen any more").to_string(), cx);
            return;
        }
        self.asks_refused = None;
        let goes_on = self.send_answer(pane, option, None, cx);
        if let Some(refused) = self.asks_refused.take() {
            self.quick_says(refused.words(), cx);
            return;
        }
        self.quick.recent.note(pane);
        // A box that was ticked, or the first of several questions: the bar stays, and says the next at its next look.
        if !goes_on {
            self.close_quick_entry(None, false, window, cx);
            self.move_on(pane, cx);
        }
    }

    // ---- for the scripts -------------------------------------------------------------------------------------------------------

    /// For tests: the bar, as a test window.
    pub fn quick_window(&self) -> Option<gpui_kit::AnyWindowHandle> {
        self.quick.panel.as_ref().map(|panel| panel.handle)
    }

    pub fn quick_view(&self) -> Option<Entity<QuickEntryView>> {
        self.quick.panel.as_ref().map(|panel| panel.view.clone())
    }

    /// What there is to say of the bar, a line each.
    pub fn quick_report(&self, cx: &App) -> String {
        let mut out = String::new();
        match &self.quick.panel {
            Some(panel) => {
                out.push_str("bar: up\n");
                out.push_str(&panel.view.read(cx).report(cx));
            }
            None => out.push_str("bar: away\n"),
        }
        out.push_str(&format!("draft: {}\n", self.quick.draft.text().replace('\n', "\\n")));
        let kept: Vec<String> = self.quick.draft.chips().iter().map(Chip::name).collect();
        out.push_str(&format!("draft files: {}\n", kept.join(" ")));
        out.push_str(&format!("window: {}\n", if self.visible { "shown" } else { "away" }));
        let recent: Vec<String> = self.quick.recent.keys().iter().map(|(machine, pane)| format!("{}:{pane}", machine.as_deref().unwrap_or("-"))).collect();
        out.push_str(&format!("recent: {}\n", recent.join(" ")));
        out
    }
}

#[cfg(all(test, feature = "offscreen"))]
mod dictation_tests;
