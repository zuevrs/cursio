//! The shell's side of the queue of what waits for the user (`waiting::Queue`): it is fed from the panes, and from the computers that
//! are watched and not open; the rail's card, the notifications and the counts read it; and an answer from the rail goes through it.

use super::*;
use crate::waiting::{self, Change, Place, Route};
use crate::workspace::notify_actions::{Command, Declined};

/// What the queue made of an answer that is to be sent (`Shell::took_ask`).
pub(super) enum Took {
    /// It took the answer for this ask.
    Ask(waiting::Id),
    /// The queue knows of no ask for the agent (nothing of it is told): the answer goes as it always did.
    Unknown,
    /// Nothing is to be sent: the answer was refused, and the person was told.
    Refused,
}

impl Shell {
    /// Plays a tone through the notifier, with the person's switch for a Focus of the Mac as it stands now (`notifications.focus_mute`): where it is off the
    /// Mac is not asked whether a Focus is on at all. The volume of the tones (`notifications.sound_volume`, b2025) is told here too, so that every way to a tone has it,
    /// and so is the sound that each state plays (`notifications.working_tone` and the three like it, b3507).
    pub(super) fn play_tone(&mut self, state: crate::config::grid::State, note: &notify::Note) -> bool {
        self.notifier.set_focus_mute(self.config.notifications.focus_mute);
        self.notifier.set_volume(self.config.notifications.sound_volume);
        self.notifier.set_tones(self.config.notifications.tones());
        self.notifier.tone(state, note)
    }

    /// `Send a test` of the Notifications page: one notification of Cursio's own, told now as the switches and the volume stand (`Notifier::test`): a banner where banners
    /// are on, and the tone of Done whatever the grid says of Done, with the person's switch for a Focus of the Mac as it is now. It is told whatever the window is doing:
    /// the person is looking at it, and wants to see and hear what an agent's ending would be.
    pub(super) fn test_notification(&mut self, cx: &mut Context<Self>) {
        self.notifier.set_focus_mute(self.config.notifications.focus_mute);
        self.notifier.set_volume(self.config.notifications.sound_volume);
        self.notifier.test(self.config.notifications.enabled, cx);
    }

    /// Plays one sound at once for the Play button beside a state's list in Settings, Notifications (`SettingsEvent::PlayTone`, b3507), at the volume that the window has now. A person
    /// who asks to hear it hears it, whatever the Sound switches of the grid, the gaps between tones and a Focus say (`Notifier::preview`).
    pub(super) fn preview_tone(&mut self, tone: crate::config::SoundTone) {
        self.notifier.set_volume(self.config.notifications.sound_volume);
        self.notifier.preview(tone);
    }

    /// What every agent that waits says it waits for, on every computer: the panes' (what the chat asks, what omp's dialog asks, what the
    /// agent said of itself) and what a computer that is watched and not open says.
    fn waiting_items(&self, cx: &App) -> Vec<waiting::Item> {
        let mut items = Vec::new();
        for machine in &self.list {
            // As the rail has it: what a computer says over its own session is what it has, unless it is watched, and then it is what it was asked.
            if machine.spec.is_some() && self.is_polled(&machine.name, cx) {
                continue;
            }
            if let Slot::Ready { workspace, .. } = &machine.slot {
                items.extend(workspace.read(cx).waiting_items(cx));
            }
        }
        let (asked, _) = self.far_agents(cx);
        for agent in asked.into_iter().filter(|agent| agent.look == Look::Waiting) {
            let Some(machine) = agent.key.0.clone() else {
                continue;
            };
            let words = agent.message.clone().unwrap_or_else(|| Look::Waiting.word().to_string());
            let route = Route::Remote { machine, pane: agent.key.1 };
            let mut item = waiting::Item::new(agent.key.clone(), waiting::Source::Remote, waiting::Kind::of_words(&words), words, route);
            item.agent = agent.name.clone();
            item.place = agent.place.clone();
            item.waited = Duration::from_secs(agent.for_secs);
            if let Some(menu) = self.far_menu_of(&agent.key) {
                item.options = waiting::choices(&menu.options);
            }
            items.push(item);
        }
        items
    }

    /// Puts the queue in order with what is said now, and does what follows from it: the banners, and the counts.
    pub(super) fn sync_asks(&mut self, window: &Window, cx: &mut Context<Self>) {
        let mut items = self.waiting_items(cx);
        // A computer that cannot be reached keeps the asks it had: all that is known of them is that nobody answered them here, so
        // no banner of them is taken away, and none is said again when the computer is back.
        let (_, gone) = self.far_agents(cx);
        let away: Vec<&str> = gone.iter().filter_map(|agent| agent.key.0.as_deref()).collect();
        let kept: Vec<waiting::Item> =
            self.asks_kept.iter().filter(|item| item.key.0.as_deref().is_some_and(|name| away.contains(&name))).cloned().collect();
        self.asks_kept =
            items.iter().filter(|item| item.source == waiting::Source::Remote).cloned().chain(kept.iter().cloned()).collect();
        items.extend(kept);
        let changes = self.asks.sync(items, Instant::now());
        self.told_asks(&changes, window, cx);
        self.show_standings(cx);
        // What the Dock icon counts is the asks of the tabs that speak, so a tab that is muted or let speak again changes it with no ask moving.
        let counted = self.counted_asks(cx);
        if counted != self.asks_counted {
            self.asks_counted = counted;
            self.refresh_attention(window, cx);
        }
    }

    /// The dots of the tabs follow the queue: the window of each computer is told how the queue stands with its panes (and draws itself
    /// again only when that changed).
    fn show_standings(&mut self, cx: &mut Context<Self>) {
        let standings = self.asks.standings();
        for machine in &self.list {
            if let Slot::Ready { workspace, .. } = &machine.slot {
                workspace.update(cx, |workspace, cx| {
                    workspace.set_queue_view(&standings, cx);
                    workspace.set_queue_view_in_agent_windows(&standings, cx);
                });
            }
        }
    }

    /// The system is told of each new ask once (a banner, and its tone), and of a change of the same ask quietly; what is no longer asked is
    /// taken away from the notification center. Only while the window is away, as every notification is, and only where the notifications
    /// are on for the folder of the pane that asks (a project may keep its panes quiet). The banner is the Banner cell of Needs you in the
    /// notification grid and the tone is its Sound cell, each its own: a new ask is toned once, and a change of it never is.
    fn told_asks(&mut self, changes: &[Change], window: &Window, cx: &mut Context<Self>) {
        let away = !notify::window_active(window);
        self.notifier.set_buttons(self.config.notifications.banner_buttons);
        self.notifier.set_volume(self.config.notifications.sound_volume);
        for change in changes {
            match change {
                // The ask of a muted tab stays in the queue (the rail and the dot show it) and is told to nobody: no banner and no sound.
                Change::Raised(id) | Change::Changed(id) if away && !self.ask_is_muted(id, cx) => {
                    let fresh = matches!(change, Change::Raised(_));
                    let (banner, tone) = self.asks_are_told(id, cx);
                    // A tone is for a new ask only: a change of one is told by its banner alone.
                    let toned = tone && fresh;
                    if !banner && !toned {
                        self.notifier.withdraw_ask(id.as_str(), cx);
                        continue;
                    }
                    if let Some((note, allows)) = self.asks.get(id).map(|waiting| self.banner_of(waiting, cx)) {
                        if self.workspace_of(&note.machine).is_none_or(|ws| !ws.read(cx).assistant_allows_notice(note.pane, note.kind, cx)) {
                            self.notifier.withdraw_ask(id.as_str(), cx);
                            continue;
                        }
                        if toned {
                            self.play_tone(crate::config::grid::State::Needs, &note);
                        }
                        if banner {
                            self.dress_banner(&note.machine, note.pane, cx);
                            self.notifier.ask(id.as_str(), note, fresh, allows.as_deref(), cx);
                        }
                    }
                }
                Change::Changed(id) | Change::Removed { id, .. } => self.notifier.withdraw_ask(id.as_str(), cx),
                _ => {}
            }
        }
        self.flash_if_asked(window);
    }

    /// A banner of the system was pressed, on its body or on one of its buttons (`name` is the banner's own, `action_id` the button's, none
    /// for the body): what that asks of the window is done. `Notifier::respond` says whether it is one of ours and, for a button that acts,
    /// still on show. A script cannot press a banner of the system, so it calls this same function (the step `banner`).
    pub fn banner_pressed(&mut self, name: &str, action_id: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(response) = self.notifier.respond(name, action_id) else {
            if notify::address::lost_banner(name, action_id) {
                if let Some((None, old)) = notify::untag(name)
                    && let Some(banner) = crate::assistant_notifications::Banner::previous(name, old)
                    && let Some((pane, anchor)) = {
                        let workspace = self.local();
                        let local = workspace.read(cx);
                        local.restored_assistant_banner(&banner, cx).or_else(|| {
                            local.agent_window_workspaces().into_iter()
                                .find_map(|ws| ws.read(cx).restored_assistant_banner(&banner, cx))
                        })
                    }
                {
                    self.reveal_pane_as(&None, pane, Some(&anchor), window, cx);
                    return;
                }
                self.local().update(cx, |ws, cx| ws.say_here(
                    tr!("This notification expired. Open Notices to check pending tasks.").to_string(), true, cx));
            }
            return;
        };
        match Command::of(&response) {
            Some(Command::Open { machine, pane, anchor }) => self.reveal_pane_as(&machine, pane, anchor.as_ref(), window, cx),
            Some(Command::Answer { ask_id, said, allow }) => self.answer_from_banner(&ask_id, &said, allow, window, cx),
            Some(Command::Continue { machine, pane, thread }) => {
                // Said once: the system takes the banner away with the press, and a late press (a script's) must not say it again.
                let said = self.continue_from_banner(&machine, pane, &thread, cx);
                if said {
                    self.notifier.spend(name);
                }
            }
            Some(Command::ContinueAll { machine, pane, thread }) => {
                // Once, as `Continue`: the first of the Threads is told now and the others a little after, and the button is used up with the press.
                let said = self.continue_all_from_banner(&machine, pane, &thread, cx);
                if said {
                    self.notifier.spend(name);
                }
            }
            None => {}
        }
    }

    /// What a script does for a press on the system's banner, which it cannot make: the last banner that was told with buttons (an ask's, or a
    /// limit's reset) is pressed on `button` (`allow`, `deny`, `continue`, `open`; `click` is the banner's own body) through the function that
    /// the system's callback calls. A banner that is no longer on show is as dead to this as it is to a hand. Whether there was a banner to press.
    pub fn press_banner(&mut self, button: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(name) = self.notifier.last_banner_name().map(str::to_string) else {
            return false;
        };
        self.banner_pressed(&name, (button != "click").then_some(button), window, cx);
        true
    }

    /// `Continue` on the banner of a limit's reset: the Thread of the pane says `continue` to its agent if it still holds the conversation the
    /// banner was told for (`Workspace::continue_from_banner`, which says in a line of the window why it did not). A pane that is gone, or a
    /// computer that is not open, has nothing to say it to: the press is dropped. The window is not brought forward. Whether it was said.
    fn continue_from_banner(&mut self, machine: &Option<String>, pane: u32, thread: &str, cx: &mut Context<Self>) -> bool {
        let Some(workspace) = self.workspace_of(machine) else {
            return false;
        };
        workspace.update(cx, |workspace, cx| workspace.continue_from_banner(pane, thread, cx)).is_ok()
    }

    /// `Continue all` on the banner of a limit's reset: every Thread that was stopped by the same limit as the one of the pane, and still stands
    /// there, is told `continue` (`Workspace::continue_all_from_banner`, which says in a line of the window why it did nothing). A pane that is gone, or a
    /// computer that is not open, has nothing to say it to: the press is dropped. Whether the first word went.
    fn continue_all_from_banner(&mut self, machine: &Option<String>, pane: u32, thread: &str, cx: &mut Context<Self>) -> bool {
        let Some(workspace) = self.workspace_of(machine) else {
            return false;
        };
        workspace.update(cx, |workspace, cx| workspace.continue_all_from_banner(pane, thread, cx)).is_ok()
    }

    /// What the system is told of an ask, and the one line that a yes from its banner would allow, when the ask is a permission of a Thread
    /// that a banner can be answered for (`Workspace::banner_line`). The body of such a banner says that line whole, so that `Allow` is never
    /// pressed for what the banner does not show: it is the words that were always told when they say it already, and the line under the
    /// word of the ask when they do not. Every other ask, and every ask while the buttons are off, is told as it always was.
    fn banner_of(&self, waiting: &waiting::Waiting, cx: &App) -> (notify::Note, Option<String>) {
        // It begins with where the pane is in the window that holds it, and keeps what the pane held, for the press to find it again.
        let place = self.workspace_of(&waiting.key.0).and_then(|workspace| workspace.read(cx).banner_place_anywhere(waiting.key.1, cx));
        let sender = self.workspace_of(&waiting.key.0)
            .and_then(|workspace| workspace.read(cx).notice_sender(waiting.key.1, cx));
        let mut addressed = waiting.clone();
        if let Some(name) = sender.clone() {
            addressed.agent = name;
        }
        let waiting = &addressed;
        let mut note = ask_note(waiting, place);
        if note.anchor.as_ref().is_some_and(|anchor| anchor.recipient.is_some()) || sender.is_some() {
            note.title = tr!("Cursio").to_string();
            note.body = crate::notify::assistant_body(note.kind);
            return (note, None);
        }
        if !self.config.notifications.banner_buttons || waiting.kind != waiting::Kind::Permission {
            return (note, None);
        }
        let Route::Acp { pane, ask } = &waiting.route else {
            return (note, None);
        };
        let Some(line) = self.workspace_of(&pane.0).and_then(|workspace| workspace.read(cx).banner_line(pane.1, *ask, cx)) else {
            return (note, None);
        };
        if !note.body.contains(&line) {
            note.body = notify::address::said(Some(waiting.agent.as_str()), None, &format!("{}: {line}", waiting.kind.word()));
        }
        (note, Some(line))
    }

    /// The note as it is told to the system: its first line says the folder above the project where a project of the windows that go with the pane's own (the first window and the windows
    /// of its agents are one list of Threads to the person) is called as it is, as it does among the tabs of one window (`Workspace::told_apart_anywhere`). A note that is not about a
    /// pane of a window, or that begins with other words, is told as it was made.
    pub(super) fn told_apart(&self, note: &notify::Note, cx: &App) -> notify::Note {
        let title = self.workspace_of(&note.machine).and_then(|workspace| workspace.read(cx).told_apart_anywhere(note.pane, &note.title, cx));
        match title {
            Some(title) => notify::Note { title, ..note.clone() },
            None => note.clone(),
        }
    }

    /// Says to the notifier whose picture the banner that follows wears (`notify::picture`, b3508): the tile that the rail gives the pane the banner is about, where that pane is a program's with a logo and its computer is open. For any
    /// other pane (a shell, a page, one that is gone) it says that there is none, so that a look said for another banner is never worn by this one.
    pub(super) fn dress_banner(&mut self, machine: &Option<String>, pane: u32, cx: &App) {
        let look = self.workspace_of(machine).and_then(|workspace| workspace.read(cx).banner_look(pane, cx));
        self.notifier.dress(notify::tag(machine.as_deref(), pane), look);
    }

    /// A yes or a no that was pressed on a banner, for the ask that the queue names `ask_id` and the banner said `said` of. The Thread gives
    /// it as its own answer if it asks that very ask in those very words (`Workspace::answer_from_banner`); an ask that the queue does not hold
    /// any more is told in a line of the window, and a pane that is gone, or a computer that is not open, has nothing to answer: the press is
    /// dropped. The queue is put in order after an answer, so that the banner of an ask that is answered goes at once.
    fn answer_from_banner(&mut self, ask_id: &str, said: &str, allow: bool, window: &mut Window, cx: &mut Context<Self>) {
        let held = self.asks.ordered().into_iter().find(|waiting| waiting.id.as_str() == ask_id).map(|waiting| waiting.route.clone());
        let Some(route) = held else {
            self.local().update(cx, |workspace, cx| workspace.tell(Declined::Gone.words().to_string(), cx));
            return;
        };
        let Route::Acp { pane, ask } = route else {
            return;
        };
        let Some(workspace) = self.workspace_of(&pane.0) else {
            return;
        };
        let answered = workspace.update(cx, |workspace, cx| workspace.answer_from_banner(pane.1, ask, said, allow, window, cx)).is_ok();
        if answered {
            self.sync_asks(window, cx);
        }
    }

    /// Whether a banner and whether a tone are wanted for the pane that makes this ask: the Banner and the Sound cell of Needs you, under what
    /// the settings say for the folder of the pane. An ask of a computer that is not open, or of a pane that is gone, has the general settings.
    fn asks_are_told(&self, id: &waiting::Id, cx: &App) -> (bool, bool) {
        use crate::config::grid;
        let general = &self.config.notifications;
        let of_folder = self.asks.get(id).and_then(|ask| {
            let workspace = self.workspace_of(&ask.key.0)?;
            Some(workspace.read(cx).settings_of_pane(ask.key.1, cx).notifications)
        });
        let folder = of_folder.as_ref().unwrap_or(general);
        (
            grid::fires_in(grid::State::Needs, grid::Way::Banner, folder, self.config.dock()),
            grid::tone_in(grid::State::Needs, folder, general),
        )
    }

    /// Whether the pane that makes this ask is in a tab that is muted (`workspace/tab_mute.rs`). An ask of a computer that is not open, or of a
    /// pane that is gone, is not.
    fn ask_is_muted(&self, id: &waiting::Id, cx: &App) -> bool {
        self.asks.get(id).is_some_and(|ask| self.key_is_muted(&ask.key, cx))
    }

    /// Whether the pane that a key names is in a tab that is muted.
    fn key_is_muted(&self, key: &rail::Key, cx: &App) -> bool {
        self.workspace_of(&key.0).is_some_and(|workspace| workspace.read(cx).pane_muted(key.1))
    }

    /// How many of the asks in the queue the Dock icon counts: every one but those of the panes of a muted tab, and those of a computer that stays away (`computers_away`): the person
    /// cannot answer what waits there, so it is no call on them. Those stay in the queue (nothing is said again when the computer is back) and are in the number again when it is.
    pub(super) fn counted_asks(&self, cx: &App) -> usize {
        let away = self.computers_away(cx);
        dock_count::counted_asks_of(self.asks.ordered().iter().map(|ask| (ask.key.0.as_deref(), self.key_is_muted(&ask.key, cx))), &away)
    }

    /// The ask that an agent is waiting with now, as it is known to every place.
    pub(super) fn ask_of(&self, key: &rail::Key) -> Option<waiting::Id> {
        self.asks.of_pane(key).map(|waiting| waiting.id.clone())
    }

    /// An answer from the rail goes through the queue just before it is sent: the ask is gone from every place at once, a second answer to
    /// it is refused, and the chat that asked says where the answer came from. The ask is the one the answer was picked for, when that
    /// was known then (a "yes" held for a moment goes to the permission it was meant for, or to none). False when nothing is to be sent:
    /// it was answered a moment ago, or it is not asked any more.
    pub(super) fn take_ask(&mut self, key: &rail::Key, option: usize, cx: &mut Context<Self>) -> bool {
        !matches!(self.took_ask(key, option, cx), Took::Refused)
    }

    /// `take_ask`, saying which ask it took: an answer that goes to a computer ends as that ask's own (`watching::Origin`).
    pub(super) fn took_ask(&mut self, key: &rail::Key, option: usize, cx: &mut Context<Self>) -> Took {
        // What was picked for is used up with this answer, whichever way it goes.
        let picked_for = self.rail_asked.take().filter(|(asked, _)| asked == key).map(|(_, id)| id);
        let Some(id) = picked_for.or_else(|| self.ask_of(key)) else {
            // An answer to this agent is on its way to a computer and has not ended: the ask is gone from the queue and what the agent asks next is not in it yet, so
            // this press has no ask to be refused by. It is refused as any second answer is, and it sends nothing beside the one that is on its way.
            if let Some(refused) = self.asks.on_its_way(key) {
                self.voice.notice(refused.words(), Instant::now());
                self.asks_refused = Some(refused);
                return Took::Refused;
            }
            // An agent that the queue does not know of (nothing of it is told): it is answered as it always was.
            return Took::Unknown;
        };
        match self.asks.answer(&id, Place::Rail, waiting::Pick::Option(option), Instant::now()) {
            Ok(taken) => {
                if let Change::Removed { id, .. } = &taken.change {
                    self.notifier.withdraw_ask(id.as_str(), cx);
                }
                if let Route::Acp { pane, ask } = &taken.carry.route
                    && let Some(workspace) = self.workspace_of(&pane.0)
                {
                    workspace.update(cx, |workspace, cx| workspace.note_answered_from(pane.1, *ask, Place::Rail.words(), cx));
                }
                self.asks_answered += 1;
                Took::Ask(id)
            }
            Err(refused) => {
                self.voice.notice(refused.words(), Instant::now());
                self.asks_refused = Some(refused);
                Took::Refused
            }
        }
    }

    /// Records a free-text reply from the rail against the unified queue when the pane has a queued ask.
    pub(super) fn take_reply(&mut self, key: &rail::Key, text: &str, cx: &mut Context<Self>) -> bool {
        let Some(workspace) = self.workspace_of(&key.0) else {
            return false;
        };
        let Some(result) = answer_reply_in_queue(true, &mut self.rail_asked, &mut self.asks, key, text, Instant::now()) else {
            return true;
        };
        match result {
            Ok(taken) => {
                if let Change::Removed { id, .. } = &taken.change {
                    self.notifier.withdraw_ask(id.as_str(), cx);
                }
                if let Route::Acp { pane, ask } = &taken.carry.route {
                    workspace.update(cx, |workspace, cx| workspace.note_answered_from(pane.1, *ask, Place::Rail.words(), cx));
                }
                self.asks_answered += 1;
                true
            }
            Err(refused) => {
                self.voice.notice(refused.words(), Instant::now());
                self.asks_refused = Some(refused);
                false
            }
        }
    }

    /// What the card says of an answer that is kept for this agent, when nothing reached its computer: which agent it was for, where, and why,
    /// and that it will be sent again. It is drawn from the queue, which keeps the answer, and goes with it.
    pub(super) fn kept_note(&self, agent: &rail::Agent) -> Option<rail::Pending> {
        let kept = self.asks.kept_of(&agent.key)?;
        let waiting::Pick::Option(option) = kept.pick else {
            return None;
        };
        Some(rail::Pending {
            key: agent.key.clone(),
            title: agent.title().to_string(),
            option,
            label: kept.label.clone(),
            hold: 0.0,
            serial: 0,
            stage: rail::Stage::Kept(kept.why.clone()),
        })
    }

    /// A computer answered: what could not be sent to it is sent now, once, one answer at a time (the card has one place for what is on
    /// its way). The asks it was meant for are the same ones (the queue sees to that: its words are the same and it is still asked, and the agent has said nothing since where its
    /// computer says how often it has), and the computer reads what it asks again and presses the choice only when it is the one that was picked.
    pub(super) fn send_kept(&mut self, machine: &str, window: &Window, cx: &mut Context<Self>) {
        if self.rail_pending.as_ref().is_some_and(|held| matches!(held.stage, rail::Stage::Held | rail::Stage::Sending)) {
            return;
        }
        for key in self.asks.kept_on(machine) {
            // The answer was picked while the agent had spoken so many times. Where it has spoken since, what it asks now is another question whatever its words are (a permission for one
            // command is worded as the permission for the next), and what the person chose is not for it: the answer is let go of, and the ask is asked as it was, for them to answer on what
            // the card shows.
            let spoken_since = self.asks.kept_of(&key).and_then(|kept| kept.said).is_some_and(|said| self.status_serial_of(&key, cx).is_some_and(|now| now != said));
            // A press was kept because it was sent with an intent, which only a computer that carries input out once can be sent again with. One that does not say so now is another server, or a build that went back,
            // and the press is not made to it: it may have been made already, and nothing there would know.
            let no_longer_once = self.asks.kept_of(&key).is_some_and(|kept| kept.intent.is_some()) && !self.far_once(&key);
            if spoken_since || no_longer_once {
                self.asks.forget_kept(&key);
                self.voice.notice(tr!("Not sent: its question has changed").to_string(), Instant::now());
                self.refresh_rail(window, cx);
                continue;
            }
            let Some(kept) = self.asks.retry(&key, Instant::now()) else {
                continue;
            };
            let waiting::Pick::Option(option) = kept.pick else {
                continue;
            };
            let title = self.rail.state.read(cx).agents.iter().find(|agent| agent.key == key).map(|agent| agent.title().to_string());
            self.rail_answers += 1;
            let held = rail::Pending {
                key,
                title: title.unwrap_or_else(|| tr!("the agent").to_string()),
                option,
                label: kept.label.clone(),
                hold: 0.0,
                serial: self.rail_answers,
                stage: rail::Stage::Sending,
            };
            // It goes out once, as the answer to the ask it was kept for: how it ends is told to that ask, and the Board never has one kept. It goes with the count that it was picked at, so that
            // Cursio there checks it as the press is made: the agent may have gone on since the computer was last asked. And it goes with the intent that it had the first time, so that Cursio there
            // makes the press once if the first send did get there and only its word back was lost.
            let origin = Origin { board: false, ask: Some(kept.ask), said: kept.said, intent: kept.intent };
            self.send_far(held, FarJob::Choose { option, label: kept.label, said: kept.said }, true, origin, window, cx);
            return;
        }
    }

    /// The card of an agent: what else waits for the user, in the order of the queue. The card of an agent of a computer that is not open also has how many times that agent had said anything when its
    /// computer was last asked (`rail::Stack::said`): the queue keeps its name for an ask while the agent still waits, and an agent that was answered at its keyboard and asks the very same words again
    /// between two looks at its computer is the same ask by that name, so the words that were being written for the one are told from the other by the count.
    pub(super) fn stack_of(&self, key: &rail::Key) -> rail::Stack {
        let mut stack = rail::stack_of(&self.asks, key);
        if self.asks.of_pane(key).is_some_and(|waiting| matches!(waiting.route, Route::Remote { .. })) {
            stack.said = self
                .far
                .watches
                .iter()
                .find(|watch| key.0.as_deref() == Some(watch.name.as_str()))
                .and_then(|watch| watch.rows.iter().find(|row| row.pane == key.1))
                .and_then(|row| row.said);
        }
        stack
    }

    /// The agent after the one of the card, or before it, in the order of the queue: where j and k go while the card is of an agent
    /// that asks. None at the ends, and for an agent that is not in the queue, where the rail's own order goes on.
    pub(super) fn step_asking(&self, by: i32) -> Option<rail::Key> {
        let from = self.rail_card.as_ref()?;
        let order: Vec<rail::Key> = self.asks.ordered().iter().map(|waiting| waiting.key.clone()).collect();
        rail::step_queue(&order, from, by)
    }

    /// The agent that asks first in the queue, other than `not`: where the inbox goes on to once an agent is answered.
    pub(super) fn first_asking(&self, not: &rail::Key) -> Option<rail::Key> {
        self.asks.ordered().iter().map(|waiting| &waiting.key).find(|key| *key != not).cloned()
    }

    /// What the queue holds, for a script to read: how many, and a line for each in order; and how it answered what it was given.
    pub(super) fn asks_report(&self) -> String {
        let mut out = format!("queue: {}\n", self.asks.count());
        for line in self.asks.lines() {
            out.push_str(&format!("ask {line}\n"));
        }
        out.push_str(&format!("answered: {}\n", self.asks_answered));
        if let Some(refused) = &self.asks_refused {
            out.push_str(&format!("refused: {}\n", refused.words()));
        }
        out
    }
}

/// Answers a free-text reply in `asks` only when the target workspace is present (`has_workspace`), leaving
/// `rail_asked` and the queued ask untouched if the workspace is missing.
fn answer_reply_in_queue(
    has_workspace: bool,
    rail_asked: &mut Option<(rail::Key, waiting::Id)>,
    asks: &mut waiting::Queue,
    key: &rail::Key,
    text: &str,
    now: Instant,
) -> Option<Result<waiting::Taken, waiting::Refused>> {
    if !has_workspace {
        return None;
    }
    let picked_for = rail_asked.take().filter(|(asked, _)| asked == key).map(|(_, id)| id);
    let id = picked_for.or_else(|| asks.of_pane(key).map(|waiting| waiting.id.clone()))?;
    Some(asks.answer(&id, Place::Rail, waiting::Pick::Text(text.trim().to_string()), now))
}

/// What the system is told of an ask: where the pane is in the title, the project and the tab (`place` is what the window that holds the pane says, with what the pane
/// held; where no window holds it, as for a computer that is not open, what the queue knows of where it is), and in the body who asks and what.
fn ask_note(waiting: &waiting::Waiting, place: Option<(String, Option<notify::address::Anchor>)>) -> notify::Note {
    let (title, anchor) = match place {
        Some((lead, anchor)) if !lead.is_empty() => (lead, anchor),
        _ => (notify::address::lead(notify::address::Lead { project: None, place: waiting.machine(), tab: waiting.place.as_deref() }), None),
    };
    let word = waiting.kind.word();
    let what = if waiting.title.to_lowercase().starts_with(&word.to_lowercase()) {
        waiting.title.clone()
    } else {
        format!("{word}: {}", waiting.title)
    };
    notify::Note {
        machine: waiting.machine().map(str::to_string),
        pane: waiting.pane(),
        kind: notify::Kind::Waiting,
        title: if title.is_empty() { tr!("Cursio").to_string() } else { title },
        body: notify::address::said(Some(waiting.agent.as_str()), None, &what),
        anchor,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::waiting::{Item, Kind, Queue, Source};

    fn before(line: &str, first: &str, second: &str) -> bool {
        matches!((line.find(first), line.find(second)), (Some(at), Some(later)) if at < later)
    }

    #[test]
    fn what_the_system_is_told_of_an_ask_says_where_the_pane_is_first_and_then_who_asks_and_what() {
        // Mended to the new fact: the agent is no longer part of the title. The first line is where the pane is (the project and the tab that its window says, or for a computer
        // that is not open the computer and the place that the queue knows), and who asks stands in the body with what is asked.
        let key = (Some("devbox".to_string()), 4);
        let mut item = Item::new(key.clone(), Source::Status, Kind::Permission, "Run cargo test", Route::Keys { pane: key.clone() });
        item.agent = "Claude".into();
        item.place = Some("api".into());
        let mut queue = Queue::default();
        queue.sync(vec![item], Instant::now());
        let note = ask_note(queue.of_pane(&key).unwrap(), None);
        assert_eq!((note.machine.as_deref(), note.pane, note.kind), (Some("devbox"), 4, notify::Kind::Waiting));
        assert!(before(&note.title, "devbox", "api") && !note.title.contains("Claude"), "{}", note.title);
        assert!(before(&note.body, "Claude", "Permission: Run cargo test") && !note.body.contains("devbox"), "{}", note.body);
        assert_eq!(note.anchor, None, "a computer that is not open has no project or Thread to find again");
        // The window that holds the pane says its first line and what the pane held, and they are used as they are.
        let held = notify::address::Anchor { project: Some("/w/api".into()), thread: Some("s-4".to_string()), recipient: None };
        let note = ask_note(queue.of_pane(&key).unwrap(), Some(("api \u{b7} fix login".to_string(), Some(held.clone()))));
        assert_eq!((note.title.as_str(), note.anchor), ("api \u{b7} fix login", Some(held)));
        // The agent's own words that already begin with what it is are not said twice.
        let key = (None, 1);
        let item = Item::new(key.clone(), Source::Status, Kind::Question, "Question: Which mode?", Route::Keys { pane: key.clone() });
        let mut queue = Queue::default();
        queue.sync(vec![item], Instant::now());
        let note = ask_note(queue.of_pane(&key).unwrap(), None);
        assert_eq!((note.title.as_str(), note.body.as_str()), ("Cursio", "Question: Which mode?"));
        // The tag of the notification is the pane's, and its name is the ask's: a click finds the pane from either.
        assert_eq!(notify::untag(&format!("cursio:{}", queue.of_pane(&key).unwrap().id)), Some((None, 1)));
    }

    #[test]
    fn reply_with_missing_workspace_does_not_consume_queued_ask() {
        let now = Instant::now();
        let key = (Some("gone-box".to_string()), 7);
        let item = Item::new(key.clone(), Source::Status, Kind::Question, "Branch name?", Route::Keys { pane: key.clone() });
        let mut queue = Queue::default();
        queue.sync(vec![item], now);
        let ask_id = queue.of_pane(&key).unwrap().id.clone();
        let mut rail_asked = Some((key.clone(), ask_id.clone()));

        let res = answer_reply_in_queue(false, &mut rail_asked, &mut queue, &key, "main", now);
        assert!(res.is_none());
        assert_eq!(rail_asked.as_ref().map(|(_, id)| id), Some(&ask_id), "rail_asked must remain intact when workspace is gone");
        assert!(queue.of_pane(&key).is_some(), "queued ask must not be consumed when workspace is gone");

        let res = answer_reply_in_queue(true, &mut rail_asked, &mut queue, &key, "main", now);
        assert!(matches!(res, Some(Ok(_))));
        assert!(queue.of_pane(&key).is_none(), "queued ask is consumed once workspace is present");
    }
}
