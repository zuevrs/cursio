//! What a spoken conversation (`voice::turns`) asks of a Thread, and the one way it hands words over.
//!
//! The words of a conversation are a message of the person like any other, but they do not come from the field. The composer, its draft, the files and chips in it, the selection, the
//! queue and the history of what was sent are never touched, and the Thread's own checks are made again at the last moment (`voice_facts`, `say_by_voice`). It is not the typed way
//! with other words: that way lets a question of the agent go and steers with the message, makes a worktree from the first words, holds words for an agent that is not up and runs
//! commands, and a spoken message does none of those. It goes to an agent that is up and idle, with nothing waiting, or it does not go. The one thing it shares with the typed way is
//! the place beside a turn at work, and only where the person pressed for it on words that were kept for that turn (`say_by_voice_as`).

use super::*;
mod controls;
use crate::session::Attempt;
use gpui_kit::component::menu::ContextMenuExt as _;
use crate::voice::turns::{Agent, Call, Delivery, Facts, Refusal, verdict_by};

#[cfg(test)]
thread_local! {
    /// What a conversation handed to a Thread since `forget_spoken`, each message as it was given: where a test is about the window around the conversation, which sees no agent.
    static SPOKEN: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// What conversations handed to Threads since `forget_spoken` (a test's own thread).
#[cfg(test)]
pub(crate) fn spoken() -> Vec<String> {
    SPOKEN.with(|spoken| spoken.borrow().clone())
}

#[cfg(test)]
pub(crate) fn forget_spoken() {
    SPOKEN.with(|spoken| spoken.borrow_mut().clear());
}

/// The agent of the Thread, when it is one that a conversation can be held with. Told by the name that the agent gave (`who`), as every other lookup of an agent by name is
/// (`vendors::by_name`).
pub(crate) fn voice_agent_of(who: &str) -> Option<Agent> {
    Agent::from_key(crate::vendors::by_name(who).map_or(who, |id| id.spec().key))
}

impl ChatView {
    #[cfg(any(target_os = "macos", windows))]
    pub(crate) fn ask_live_owner(&self, cx: &App) -> Option<String> {
        let terminal = self.terminal.read(cx);
        let log = terminal.chat()?;
        let said = log.declared.as_ref()?;
        if !self.local || !log.ready || log.over || log.login || log.asleep || log.awaiting_declaration
            || !said.spoke || said.agent != "codex" || !said.account_watched || !said.account.is_empty() { return None }
        let request = crate::codex_bridge::thread_request()?;
        terminal.send_chat(&crate::chat::Input::ReadCodexThread { request: request.clone() }).then_some(request)
    }

    #[cfg(any(target_os = "macos", windows))]
    pub(crate) fn live_owner(&self, request: &str, cx: &App) -> Result<Option<crate::codex_bridge::ConfirmedThread>, ()> {
        let log = self.terminal.read(cx).chat().ok_or(())?;
        let said = log.declared.as_ref().ok_or(())?;
        if !self.local || !said.account.is_empty() || !said.account_watched { return Err(()) }
        if !said.codex_thread.as_ref().is_some_and(|(asked, _)| asked == request) { return Ok(None) }
        log.confirmed_codex_thread(request).cloned().map(Some).ok_or(())
    }

    /// The agent of this Thread that a conversation can be held with, if it is one.
    pub(crate) fn voice_agent(&self, cx: &App) -> Option<Agent> {
        self.terminal.read(cx).chat().and_then(|log| voice_agent_of(&log.who))
    }

    /// What the Thread is, as a conversation asks (`Facts`): every reason that the typed way would stop a message is one of them, so that words that cannot go are kept for the
    /// person at once and are never queued, steered in or put to the composer.
    pub(crate) fn voice_facts(&self, cx: &App) -> Facts {
        self.facts_with(self.isolation_now(cx).is_some_and(|isolation| isolation.worktree || isolation.making.is_some()), cx)
    }

    /// `voice_facts` for the Thread that window control knows as `entity` (`attended::thread_name` of the id of this view), and the agent is not ready for words while the window is lent to this Thread and the
    /// client of its agent has not been offered the tool under that very yes (`station::tool_wait_of`): a turn that begins now may begin without the tool, and the person said Go to give the agent a window.
    /// What is said then is kept as words that did not go, and goes by itself, once, when the client has the tool under the same yes (`Facts::lent_under` is what the call tells that from a Stop and from
    /// another Go by); after a Stop or another Go the person sends it again by a press. No time is waited. Where the window is not lent, or the card gives the agent no tool to wait for, this is
    /// `voice_facts` with the yes of the lease: words go as they always did.
    pub(crate) fn voice_facts_for(&self, entity: u64, cx: &App) -> Facts {
        let mut facts = self.voice_facts(cx);
        let who = self.terminal.read(cx).chat().map(|log| log.who.clone()).unwrap_or_default();
        let (awaited, lent_under) = crate::screen::attended_host::station::tool_wait_of(&who, &crate::screen::attended::thread_name(entity));
        facts.lent_under = lent_under;
        if facts.lent_under.is_some() {
            let owner = crate::screen::attended::thread_name(entity);
            facts.changed_button = crate::screen::attended_ui::with(|ui| ui.changed_button(&owner));
        }
        if facts.ready && awaited {
            facts.ready = false;
            facts.awaits_tool = true;
        }
        facts
    }

    /// Whether the agent of this Thread is at work: a turn is running, or a message waits for one (the same two things `facts_with` counts as working and queued). It is what the screen
    /// control is told (`attended::Ears::agent_works`), so that a person who speaks over an agent in motion holds its window back, and one who gives an agent at rest its order does not.
    /// A Thread that has no agent's log says nothing, and what is not said is taken as at work.
    pub(crate) fn agent_at_work(&self, cx: &App) -> Option<bool> {
        let log = self.terminal.read(cx).chat().filter(|log| !log.agentless)?;
        Some(log.working.is_some() || waiting_at_end(log) + self.held.len() > 0)
    }

    /// `voice_facts` for a caller that has read already whether the first message of this Thread waits for a choice of where its work goes (`first_choice`). A window that asks many Threads
    /// from inside one of its own updates cannot have each of them read it again: `isolation_now` reads the window.
    pub(crate) fn facts_with(&self, first_choice: bool, cx: &App) -> Facts {
        let terminal = self.terminal.read(cx);
        let Some(log) = terminal.chat().filter(|log| !log.agentless) else {
            return Facts { takes_text: false, ..Facts::open() };
        };
        // What waits for the agent to be up, or for its first words, is before a spoken message: it never jumps the line.
        let waiting = waiting_at_end(log) + self.held.len();
        let working = log.working.is_some();
        Facts {
            takes_text: true,
            link_up: terminal.takes_a_line_now(),
            ready: log.ready && !log.asleep && !self.restarting && !terminal.picks_wait && !terminal.pointer_waits,
            over: log.over,
            working,
            queued: waiting,
            // The card of the question and the line of the log say the same, and either is enough: what is said does not answer it.
            ask_waits: log.asked().is_some() || self.ask_now(cx).is_some(),
            budget_stops: self.words_wait(),
            first_choice,
            // Where a message may go beside the turn, as the session says it (only asked while a turn is at work: there is nothing to be beside before).
            at_work: if working { self.voice_at_work(false, cx) } else { Default::default() },
            awaits_tool: false,
            lent_under: None,
            changed_button: (0, None),
        }
    }

    /// The Thread's own Stop, for the panel of a conversation: what its button and Escape do, and nothing of the voice's.
    pub(crate) fn stop_for_voice(&mut self, cx: &mut Context<Self>) {
        self.press_stop(cx);
    }

    /// Hands `words` to the agent as a message of the person, by a way that is not the field's, and says whether the line took them. What became of them on the line is told
    /// afterwards (`Terminal::spoken_outcome`) for the attempt that is returned; nothing is ever said again by this.
    #[cfg(test)]
    pub(crate) fn say_by_voice(&mut self, words: &str, account_moved: bool, cx: &mut Context<Self>) -> Result<Attempt, Refusal> {
        self.say_by_voice_as(words, account_moved, Delivery::Turn, cx)
    }

    /// `say_by_voice` by the place that the person asked for. The plain place is a turn of its own, which a Thread at work refuses. Words that were kept for a turn at work go behind it (`Queue`)
    /// or into it (`Steer`) only because the person pressed the one or the other, and only where the session of the Thread says it takes them there at this moment; where it does not, or has
    /// stopped saying so, they are refused as busy and stay kept, never put into the other place instead. A Thread that has become free takes them as a turn of their own.
    /// The conversation asks for the place of the message too and says it by `say_by_voice_placed`; this is that without the place, for the tests that only ask whether the words went.
    #[cfg(test)]
    pub(crate) fn say_by_voice_as(&mut self, words: &str, account_moved: bool, delivery: Delivery, cx: &mut Context<Self>) -> Result<Attempt, Refusal> {
        self.say_by_voice_placed(words, account_moved, delivery, None, cx).map(|(attempt, _)| attempt)
    }

    /// `say_by_voice` as the call with the number `call` says it: the message is the call's own, which is what a conversation's hand-over is (`say_by_voice_placed`).
    #[cfg(test)]
    pub(crate) fn say_by_voice_in(&mut self, words: &str, account_moved: bool, call: Call, cx: &mut Context<Self>) -> Result<Attempt, Refusal> {
        self.say_by_voice_placed(words, account_moved, Delivery::Turn, Some(call), cx).map(|(attempt, _)| attempt)
    }

    /// `say_by_voice_as`, and where the Thread will show the message among the messages of the person's (`Sends::place_of`, the first is 1), asked of the book right after the hand-over while it holds the
    /// message as open: a conversation keeps it for the line that it leaves when it ends, to find its first message by (`chat::call_note`). None where the book holds nothing of it. `call` is the
    /// conversation that says it: the book keeps the number with the message and the Thread with the row that shows it, so that the strip of a later call never takes this one's words for its own
    /// when the agent tells them late (`ChatLog::first_spoken_row_in`). A message that no call said has none, and is the words of no call.
    pub(crate) fn say_by_voice_placed(&mut self, words: &str, account_moved: bool, delivery: Delivery, call: Option<Call>, cx: &mut Context<Self>) -> Result<(Attempt, Option<usize>), Refusal> {
        // The cost is read again: another Thread of the Task may have spent the budget since this one looked, as it is before a press of Return.
        self.budget_look_again(cx);
        let delivery = verdict_by(&self.voice_facts_for(cx.entity_id().as_u64(), cx), words, delivery)?;
        // And what the session can do is asked again, as it is at this moment: where the account moved, the words would begin the agent again in a session of its own, which is not the one
        // that the conversation is in.
        let delivery = match self.session_actions(account_moved, cx) {
            Some(view) => session_actions::way_of_saying(&view, words, delivery)?,
            None => delivery,
        };
        // The words go as the typed way sends them, with the indent of their first line kept (`with_indent`): `trim` took it off that line and left it on the others.
        let words = super::view_draft::with_indent(words);
        let words = words.as_str();
        // The brief of a restart goes with the first message that is told, as the typed way has it, and goes back where it was if the line did not take the message.
        self.take_up_the_pointer(cx);
        let saved_prelude = self.restart_prelude.clone();
        let outbound = crate::chat_restart::take_prelude(&mut self.restart_prelude, words);
        let (outbound, share) = crate::shell::strip_voice::shared_turn(&self.share_owner(cx), outbound);
        // Into a turn that is at work a message goes as the field's own steer does: told as one that waits at the end of the strip, and then taken in at the place it has there.
        let steer_at = (delivery == Delivery::Steer).then(|| (self.terminal.read(cx).chat().map_or(0, waiting_at_end), outbound.clone()));
        let input = chat::Input::Say { text: outbound, files: Vec::new() };
        if chat::too_long_to_say(&input) {
            self.restart_prelude = saved_prelude;
            return Err(Refusal::Declined(tr!("The words are too long to be sent as one message").to_string()));
        }
        let items_before = self.terminal.read(cx).chat().map_or(0, |log| log.items.len());
        let attempt = Attempt::next();
        #[cfg(test)]
        SPOKEN.with(|spoken| spoken.borrow_mut().push(words.to_string()));
        #[cfg(all(test, feature = "offscreen"))]
        {
            window_tests::told(&input);
            window_tests::told_by(self.terminal.read(cx).chat().and_then(|log| log.session.clone()), &input);
        }
        // The same book and the same file as a typed message have (`unsent.rs`), written before the line is asked: a spoken message that the agent may not have is offered over the field with
        // the same ways, and a refused one leaves nothing behind.
        self.keep_request(crate::send_policy::Origin::Spoken, attempt, words.to_string(), Vec::new(), Vec::new(), 0, cx);
        if let Some(call) = call {
            self.terminal.update(cx, |terminal, _| terminal.sends_mut().said_in_call(attempt, call.0));
        }
        if !self.terminal.read(cx).send_chat_marked(&input, attempt) {
            self.let_go_of_request(attempt, cx);
            self.restart_prelude = saved_prelude;
            return Err(Refusal::LinkDown);
        }
        self.share_turn_sent(share, cx);
        self.terminal.update(cx, |terminal, _| terminal.follow_spoken(attempt));
        // Asked here, before anything is looked at again (`sync` lets the book go of what the rows show): the message is open in it now, and its place is what the Thread will count it at.
        let place = self.terminal.read(cx).sends().place_of(attempt, &self.who_now(cx));
        if let Some((at, text)) = steer_at {
            self.tell(&chat::Input::SendNow { at, text }, cx);
        }
        // What was said is at the end of the conversation, and the reader of it goes on from there as after any message.
        if let Some(len) = self.terminal.read(cx).chat().map(|log| log.items.len()) {
            let prev = self.read_mark.unwrap_or(len).min(len);
            self.read_mark = Some(unread::mark_after(prev, len, true, true, motion::Came::You));
        }
        let from_end = !self.list.read(cx).is_scrolled_up();
        self.rest.latest.sent(from_end, false, items_before);
        self.rest.top.sent(false, items_before);
        self.sync(cx);
        cx.notify();
        Ok((attempt, place))
    }
}

/// How wide the rows of the microphone's menu are at least, in points.
const MENU_LEAST: f32 = 220.0;

/// How much room the menu that the menu key opens needs over the button to rise there, in points: two rows and the menu's edge.
const MENU_HIGH: f32 = 72.0;

/// The rows of the microphone's menu: the two ways to begin a conversation with the agent of this Thread, the one that the wave begins by ticked. Each asks the window and does nothing else; no
/// microphone is opened by the menu itself: hands-free listens once the window has begun the conversation, which a press on a row is, and hold to talk listens while the key or the button of the
/// conversation's panel is held. The menu of the right button and the one that the menu key opens (`open_voice_menu_by_key`) are made of these.
fn menu_rows(active: Option<controls::Active>, view: WeakEntity<ChatView>, agent: String, theme: Theme) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    move |menu, _, _| rows_in(menu, &view, &agent, theme, active.as_ref())
}

/// The two rows, put in `menu`. The tick is the one that the gear's `Mode` has (`call_gear`): the way that was chosen last, which is the way that the wave begins by.
fn rows_in(menu: PopupMenu, view: &WeakEntity<ChatView>, agent: &str, theme: Theme, active: Option<&controls::Active>) -> PopupMenu {
    if let Some(active) = active { return active.rows(menu, view, theme) }
    let chosen = render::call_is_hands_free();
    let row = |words: String, name: &'static str, hands_free: bool| {
        let view = view.clone();
        crate::controls::menu_item(move |_, _| {
            let look = crate::controls::MenuLook { icon: Some(if hands_free == chosen { assets::CHECK } else { assets::BLANK }), ..Default::default() };
            named(crate::controls::menu_line(words.clone(), look, true, theme), move || name.to_string())
        })
        .on_click(move |_, window, cx| {
            // The menu that a key opened is a small menu of the Thread: it goes, and the keyboard goes back to the button, before the window is asked. The menu of the right button has none of that to put away.
            view.update(cx, |this, cx| {
                this.close_small_menu(window, cx);
                this.converse(hands_free, cx);
            })
            .ok();
        })
    };
    menu.item(row(tr_f!("Talk with {agent}", agent = agent), "chat-voice-converse", false))
        .item(row(tr_f!("Talk with {agent}, hands-free", agent = agent), "chat-voice-converse-free", true))
        .min_w(px(MENU_LEAST))
}

#[cfg(test)]
thread_local! {
    /// A test that is about the wave says so here: the wave is a control of the bar, and a window of a test that is about something else keeps the bar it always had. The thread is the test's own.
    static WAVE_IN_TEST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A test says that the wave is drawn in the windows of this thread, or not (`WAVE_IN_TEST`).
#[cfg(test)]
pub(super) fn wave_in_test(on: bool) {
    WAVE_IN_TEST.with(|cell| cell.set(on));
}

/// Window tests explicitly opt into the additional composer control.
fn wave_offered() -> bool {
    #[cfg(test)]
    if !WAVE_IN_TEST.with(std::cell::Cell::get) {
        return false;
    }
    true
}

impl ChatView {
    /// Re-rendering can replace a control between down and up. Retain the original
    /// hit box and owner across frames, but consume each press only once.
    pub(super) fn voice_guard(&self, stop: &'static str, window: &mut Window, cx: &mut Context<Self>) -> VoiceGuard {
        let key = (stop, cx.entity_id().as_u64());
        let state = window.use_keyed_state(key, cx, |_, _| {
            std::rc::Rc::new(std::cell::RefCell::new(None::<VoicePress>))
        });
        let pending = state.read(cx).clone();
        let stale = pending.borrow().as_ref().is_some_and(|press| !press.belongs_to(self, window, cx));
        if stale {
            pending.borrow_mut().take();
        }
        let held = pending.clone();
        let seen = std::rc::Rc::new(std::cell::Cell::new(None));
        let bounds = seen.clone();
        let current = seen.clone();
        let measure = gpui_kit::canvas(move |rect, _, _| seen.set(Some(rect)), |_, _, _, _| {})
            .absolute().top_0().left_0().size_full().into_any_element();
        let down = cx.listener(move |this, event: &gpui_kit::MouseDownEvent, window, cx| {
            let Some(rect) = bounds.get() else { return };
            if event.button != gpui_kit::MouseButton::Left || !rect.contains(&event.position) {
                return;
            }
            *held.borrow_mut() = Some(VoicePress {
                stop,
                rect,
                draft: this.draft(cx),
                files: this.files.clone(),
                agent: this.voice_menu_agent(cx),
                owner: this.who_now(cx),
                call: this.call.as_ref().map(controls::owner),
                focus: window.focused(cx),
            });
        });
        let accept = move |this: &ChatView, event: &ClickEvent, window: &mut Window, cx: &mut App| {
            let held = pending.borrow_mut().take();
            match event {
                ClickEvent::Mouse(click) => held.is_some_and(|press| {
                    press.stop == stop && Some(press.rect) == current.get()
                        && press.rect.contains(&click.down.position) && press.rect.contains(&click.up.position)
                        && press.belongs_to(this, window, cx)
                        && (stop == "chat-voice-call" || this.focus.contains_focused(window, cx))
                }),
                _ => {
                    let original = if stop == "chat-voice-disc" {
                        this.stop_handle(stop, cx).is_focused(window)
                    } else {
                        crate::controls::stop_here(window).as_deref() == Some(stop)
                    };
                    original && (stop == "chat-voice-call" || this.focus.contains_focused(window, cx))
                }
            }
        };
        VoiceGuard { measure, down: Box::new(down), accept: Box::new(accept) }
    }

    /// Mount once per Thread. The header uses the same press guard, focus
    /// stop and context menu as the original composer entry.
    pub(crate) fn wave_button(&self, theme: Theme, ink: gpui_kit::Hsla, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let agent = self.voice_menu_agent(cx).filter(|_| wave_offered())?;
        let on = self.call_is_on();
        let guard = self.voice_guard("chat-voice-call", window, cx);
        let words = controls::tooltip(self, talk_words(on, &agent));
        let owner = self.call.as_ref().map(controls::owner);
        let click = cx.listener(move |this, event: &ClickEvent, window, cx| {
            if owner != this.call.as_ref().map(controls::owner) || !(guard.accept)(this, event, window, cx) {
                return;
            }
            if on {
                this.call_pressed(crate::call_panel::CallPanelEvent::End, window, cx);
            } else {
                this.converse_as_chosen(cx);
            }
        });
        let tip = move |window: &mut Window, cx: &mut App| widgets::tip_of(words.clone(), None, theme)(window, cx);
        let id = "chat-voice-call";
        if let Some(model) = &self.call {
            let time = voice_orb::timer(model.elapsed.map_or(0, |elapsed| elapsed.as_secs()));
            let pill = div().id(id).relative().flex_none().flex().items_center().gap(px(S2))
                .h(px(slots::HEIGHT)).px(px(S3)).rounded_full().cursor_pointer()
                .text_size(px(THREAD_META)).text_color(theme.text).bg(theme.chip)
                .hover(move |style| style.bg(design::hover(&theme, Tone::Raised)))
                .child(widgets::dot(if model.is_paused() { theme.waiting } else { theme.done }, 6.0))
                .child(time).child(guard.measure).tooltip(tip);
            let pill = crate::controls::key_stop(pill, &self.stop_handle(id, cx), id, &theme)
                .on_mouse_down(MouseButton::Left, guard.down).on_click(click);
            return Some(self.mic_with_menu(named(pill, || id.to_string()), theme, cx));
        }
        let button = round_button(id, assets::AUDIO_LINES, Theme { text_dim: ink, ..theme }, slots::HEIGHT)
            .stop(id).tooltip(tip).child(guard.measure)
            .on_mouse_down(MouseButton::Left, guard.down).on_click(click);
        Some(self.mic_with_menu(named(button, || id.to_string()), theme, cx))
    }

    /// The microphone with the menu of its right button where a conversation can be held with this Thread's agent. The left button is dictation as it always was; the menu has the two ways to begin
    /// a conversation. An agent that a conversation is not held with has no menu, and its microphone is untouched. The same menu is opened by the menu key (Shift-F10, Menu) while the keyboard is on the
    /// button, which is the one way to the hands-free row that needs no pointer (`open_voice_menu_by_key`).
    pub(super) fn mic_with_menu(&self, mic: impl IntoElement, theme: Theme, cx: &mut Context<Self>) -> AnyElement {
        let Some(agent) = self.voice_menu_agent(cx) else { return mic.into_any_element() };
        let view = cx.entity().downgrade();
        // The frame that draws the button writes down where it stands, so that the menu hangs from it: a build for people has no table of where the controls are (`probe`).
        let seen: std::rc::Rc<std::cell::Cell<Option<gpui_kit::Bounds<gpui_kit::Pixels>>>> = Default::default();
        let (stands, keyed) = (seen.clone(), agent.clone());
        div()
            .id("chat-voice-menu")
            .flex_none()
            .relative()
            // The keyboard is in this element only when it is on the microphone or on the wave. A key that opened nothing goes on to the window, whose menu key would open the menu of the pane.
            .on_action(cx.listener(move |this, _: &crate::actions::ContextMenu, window, cx| {
                if !this.open_voice_menu_by_key(&keyed, stands.get(), window, cx) {
                    cx.propagate();
                }
            }))
            .context_menu(menu_rows(controls::Active::of(self), view, agent, theme))
            .child(gpui_kit::canvas(move |bounds, _, _| seen.set(Some(bounds)), |_, _, _, _| {}).absolute().top_0().left_0().size_full())
            .child(mic)
            .into_any_element()
    }

    /// The menu key (`ContextMenu`: Shift-F10 and Menu) with the keyboard on the microphone or on the wave opens the menu that their right button opens, with its first row lit (`open_popup_from`): Down
    /// and Up choose, Enter takes the row, and Escape or a pick gives the keyboard back to the button. It stands on the button's top and rises, right edge to right edge, as the menus of the other
    /// buttons at the end of the field do, and hangs from the button's foot where the window has no room over it. `seen` is where the button was drawn; with none there is nothing to put the menu
    /// at, and the key is not taken. Nothing is opened for the person by this: the rows only ask the window, as they do for the pointer.
    fn open_voice_menu_by_key(&mut self, agent: &str, seen: Option<gpui_kit::Bounds<gpui_kit::Pixels>>, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(bounds) = seen else { return false };
        let high = f32::from(window.viewport_size().height);
        let up = f32::from(bounds.origin.y) > MENU_HIGH.min(high / 2.0);
        let right = bounds.origin.x + bounds.size.width;
        let (corner, at) = if up {
            (gpui_kit::Anchor::BottomRight, gpui_kit::point(right, bounds.origin.y - px(S1)))
        } else {
            (gpui_kit::Anchor::TopRight, gpui_kit::point(right, bounds.origin.y + bounds.size.height + px(S1)))
        };
        let agent = agent.to_string();
        let active = controls::Active::of(self);
        self.open_popup_from("chat-voice-popup", at, corner, move |menu, view, theme| rows_in(menu, &view, &agent, theme, active.as_ref()), window, cx);
        true
    }

    /// What the agent is called in the menu, when a conversation can be held with it in this build.
    pub(super) fn voice_menu_agent(&self, cx: &App) -> Option<String> {
        // Where this system has the two devices of a conversation behind their ports (a Mac, a Windows PC): never as a button that cannot work.
        if !crate::voice::call::is_supported() {
            return None;
        }
        self.terminal.read(cx).chat().filter(|log| !log.agentless && !log.over)?;
        if let Some(one) = self.addressee(cx).filter(|one| !one.name.trim().is_empty()) {
            return Some(one.name);
        }
        let who = self.terminal.read(cx).chat().map(|log| log.who.clone())?;
        Some(crate::vendors::by_name(&who).map_or(who, |id| id.spec().display_name.to_string()))
    }

    /// A row of the microphone's menu was pressed: the window is asked for the conversation (`shell/call.rs`), and the way of the row is the way that the wave begins by from now on.
    pub(super) fn converse(&mut self, hands_free: bool, cx: &mut Context<Self>) {
        // An overflow row or a context menu can outlive the frame that offered it.
        if self.call_is_on() || self.dictation.is_some() || self.voice_menu_agent(cx).is_none() {
            return;
        }
        render::call_way_chosen(hands_free);
        cx.emit(ChatEvent::Converse { hands_free });
    }

    /// The wave, or its row of the overflow, was pressed: the conversation begins in the way that the person chose last, which is hands-free until they chose to hold to talk.
    pub(super) fn converse_as_chosen(&mut self, cx: &mut Context<Self>) {
        self.converse(render::call_is_hands_free(), cx);
    }
}

/// What the wave and its row of the overflow say that a press does: ends the conversation that is on, or begins one in the way that is chosen, hands-free or not, with the agent.
pub(super) fn talk_words(on: bool, agent: &str) -> String {
    if on {
        tr!("End the call").to_string()
    } else if render::call_is_hands_free() {
        tr_f!("Talk with {agent}, hands-free", agent = agent)
    } else {
        tr_f!("Talk with {agent}", agent = agent)
    }
}

struct VoicePress {
    stop: &'static str,
    rect: gpui_kit::Bounds<gpui_kit::Pixels>,
    draft: String,
    owner: crate::send_policy::Who,
    files: Vec<super::Attached>,
    agent: Option<String>,
    call: Option<controls::Owner>,
    focus: Option<gpui_kit::FocusHandle>,
}

impl VoicePress {
    fn belongs_to(&self, view: &ChatView, window: &Window, cx: &App) -> bool {
        self.call == view.call.as_ref().map(controls::owner)
            && self.focus == window.focused(cx)
            && self.owner == view.who_now(cx)
            && self.agent == view.voice_menu_agent(cx)
            && self.files == view.files
            && self.draft == view.draft(cx)
    }
}

pub(super) struct VoiceGuard {
    pub measure: AnyElement,
    pub down: Box<dyn Fn(&gpui_kit::MouseDownEvent, &mut Window, &mut App)>,
    pub accept: Box<dyn Fn(&ChatView, &ClickEvent, &mut Window, &mut App) -> bool>,
}
