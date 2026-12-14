//! The one door of a hand-off: a popover that says what it does. It names the agents the session can go to, and, for a conversation, how
//! much of it goes along (`HandoffMode`), with a line under the switch of what that carries. The name of an agent in the head of its
//! pane opens it, and so do the line "Hand off to…" of the pane's menu, the palette's "Hand Off This Session" and the row of a session in
//! the list.
//!
//! It is the library's menu (`PopupMenu`) in the slot of the pane's menu (`pane_menu`): the agents are rows of the menu, so the keys move
//! over them, a click on one is the choice and puts the door away; the captions, the switch and the note are rows that are not to be
//! chosen (the menu does not take them for itself), which is what keeps a click on the switch from putting the door away.

use super::handoff::{Carry, Target};
use super::*;
use crate::design;
use crate::handoff::{HandoffMode, door_note};
use crate::sessions::{self, Product};
use gpui_kit::{AnyElement, Div, relative};

/// How wide the door is.
const WIDTH: f32 = 264.0;
/// How wide what is in a row of it is: the menu pads its rows by 4 pt and a row pads what is in it by 8 pt, each side.
const INNER: f32 = WIDTH - 24.0;

/// What a door is the door of.
#[derive(Clone)]
pub(super) enum Door {
    /// The agent in a pane. A conversation has the level of what goes along on the switch; the screen of an agent carries all of it.
    Pane(PaneId),
    /// A session that is over, from its row in the list: it is read from its file, and all of it goes along.
    Row(Box<sessions::Past>),
    /// The Thread in a pane, which goes on with another agent in the same pane: the list of agents of `chat_ui::agent_list`, with one line at its foot of
    /// what a choice carries (the level itself is this door's switch and Settings' `switch_carries`). The Thread's own menu (the row `Agent`) and the name
    /// of the agent in its room open the same list.
    Agents(PaneId),
}

/// What the door is made of.
pub(super) struct Spec {
    /// The agents it can be handed to, one row each.
    pub targets: Vec<Target>,
    /// The conversation whose level is on the switch; none where there is none (the switch is not shown, and all of it goes along).
    pub chat: Option<Entity<ChatView>>,
    /// Whether the folder of the session is on this computer (what is read of it for a brief is read here).
    pub local: bool,
    /// What goes along where nothing was chosen on the switch for this conversation: what Settings say (`switch_carries`), all of it unless they were changed.
    pub default: HandoffMode,
    pub theme: Theme,
}

/// The level that a chat carries when it is handed off: what its switch says, `default` where nothing was chosen on it, and all of it where it has none.
fn level_of(chat: Option<&Entity<ChatView>>, default: HandoffMode, cx: &gpui_kit::App) -> HandoffMode {
    chat.map_or(HandoffMode::Full, |chat| chat.read(cx).handoff_choice_with(default, cx).0)
}

/// A quiet heading of a part of the door: a few words in the faintest ink.
fn heading(words: &'static str, theme: Theme) -> Div {
    div().w_full().h(px(24.0)).flex().items_center().text_size(px(11.0)).text_color(theme.text_faint).child(words)
}

/// An agent the session can go to: its tile and its name, a row of the menu tall.
fn target_row(ix: usize, label: &str, theme: Theme) -> AnyElement {
    let face = match mark::auto_logo(label) {
        Some(path) => widgets::Face::Logo(path),
        None => widgets::Face::Initials(rail::monogram(label)),
    };
    let name = probe::slug(label, || "agent".to_string());
    // The width is SAID (build126, t4): a row of the menu is as wide as what is in it, so `w_full` followed a name that was longer than the door and
    // the row, with its name uncut, ran out of the door at 553 points (the same as the note under the switch, which says its own width).
    probe::named(
        div()
            .w(px(INNER))
            .h(px(controls::MENU_ROW))
            .flex()
            .items_center()
            .gap(px(design::SM))
            .text_size(px(12.5))
            .text_color(theme.text)
            .child(mark::tile(20.0, mark::auto_rgb(label), face, None, theme, ("handoff-door-mark", ix)))
            .child(div().flex_1().min_w_0().truncate().child(SharedString::from(label.to_string()))),
        move || format!("handoff-door-to-{name}"),
    )
    .into_any_element()
}

/// The three levels as one switch: the one that is chosen is a raised pill in the track. A click on one is `choose`.
fn level_row(mode: HandoffMode, choose: impl Fn(HandoffMode, &mut Window, &mut gpui_kit::App) + Clone + 'static, theme: Theme) -> Div {
    let mut track = controls::segmented(theme).w(px(INNER));
    for (ix, level) in HandoffMode::ALL.into_iter().enumerate() {
        let choose = choose.clone();
        let segment = controls::segment(("handoff-door-mode", ix), tr!(level.word()), level == mode, theme)
            .flex_1()
            .justify_center()
            .on_click(move |_, window, cx| choose(level, window, cx));
        track = track.child(probe::named(segment, move || format!("handoff-door-mode-{}", level.key())));
    }
    track
}

/// What the chosen level carries, in a few quiet lines under the switch. A row of the menu is as wide as what is in it, so the width is
/// said (the menu's, less what is round its rows), or the words would not wrap and would run out of the door.
fn note_row(words: String, theme: Theme) -> Div {
    div().w(px(INNER)).pb(px(design::XS)).text_size(px(11.5)).line_height(relative(1.4)).text_color(theme.text_dim).child(SharedString::from(words))
}

/// The door as a menu of the library. `pick` is what is done when an agent is chosen, and `changed` when the switch was used (the window
/// is drawn again, so that the switch and the note say the level that was chosen).
pub(super) fn door_menu(
    spec: Spec,
    pick: impl Fn(Product, &mut Window, &mut gpui_kit::App) + Clone + 'static,
    changed: impl Fn(&mut gpui_kit::App) + Clone + 'static,
    window: &mut Window,
    cx: &mut gpui_kit::App,
) -> Entity<PopupMenu> {
    let Spec { targets, chat, local, default, theme } = spec;
    crate::controls::build_menu(window, cx, None, move |mut menu, _, _| {
        // Fixed, so that a note that is long wraps and does not widen the door.
        menu = menu.min_w(px(WIDTH)).max_w(px(WIDTH));
        // `handoff-door` is the head of the door: the scripts know the door by it.
        menu = menu.item(crate::controls::menu_item(move |_, _| probe::named(heading(tr!("Hand off to"), theme), || "handoff-door".to_string())).disabled(true));
        for (ix, target) in targets.into_iter().enumerate() {
            let (product, label, pick) = (target.product, target.label, pick.clone());
            menu = menu.item(
                crate::controls::menu_item(move |_, _| target_row(ix, &label, theme)).on_click(move |_, window, cx| pick(product, window, cx)),
            );
        }
        menu = menu.separator();
        menu = menu.item(crate::controls::menu_item(move |_, _| heading(tr!("What goes along"), theme)).disabled(true));
        // A conversation says how much of it goes along; a screen has no say in it.
        if let Some(chat) = chat.clone() {
            let choose = {
                let chat = chat.clone();
                move |level: HandoffMode, _: &mut Window, cx: &mut gpui_kit::App| {
                    chat.update(cx, |chat, cx| chat.set_handoff_mode(level, cx));
                    changed(cx);
                }
            };
            menu = menu.item(
                crate::controls::menu_item(move |_, cx| level_row(level_of(Some(&chat), default, cx), choose.clone(), theme)).disabled(true),
            );
        }
        let chat = chat.clone();
        menu.item(crate::controls::menu_item(move |_, cx| note_row(door_note(level_of(chat.as_ref(), default, cx), local), theme)).disabled(true))
    })
}

impl Workspace {
    /// Which agent in a pane the hand-off door is for, including while the pane is in flight between Thread and Terminal (`held`).
    fn door_product(&self, id: PaneId, cx: &gpui_kit::App) -> Option<Product> {
        self.switch_of(id, cx)
            .map(|switch| switch.product)
            .or_else(|| self.panes.get(&id)?.held().and_then(|held| Product::named(&held.agent)))
    }

    /// Whether the agent in a pane has a door of a hand-off: it is an agent that a session is read from, and there is another one that can be started.
    pub(super) fn has_door(&self, id: PaneId, cx: &gpui_kit::App) -> bool {
        self.door_product(id, cx).is_some_and(|product| !self.hand_off_targets(Some(product)).is_empty())
    }

    /// Whether the name of the agent in the pane's head, and in the row over the field of an empty Thread, is a door: a Thread that can be
    /// switched to another agent has the list of agents (`is_switchable_thread`) always, and any other pane has the door of a hand-off where it has one.
    pub(super) fn has_head_door(&self, id: PaneId, cx: &gpui_kit::App) -> bool {
        self.is_switchable_thread(id, cx) || self.agent_opening_as_thread(id).is_some() || self.has_door(id, cx)
    }

    /// The agent whose Thread a switch is opening in the pane `id`, before that Thread has said a word. The cover of the switch (`switch_cover`) draws the head of
    /// the pane from the first picture, when the program of the pane has said nothing of a Thread yet (`Terminal::chat` is none), so `is_switchable_thread` is
    /// false for a pane that is about to be one; the head is told by what the pane is becoming, so that it is the head of the pictures that come after (b693,
    /// `fix179` t7). None for a pane that no switch holds, for one that is switched to the agent's own screen (that opens no Thread) and for one on another
    /// computer (a Thread there is not one that this window switches).
    fn agent_opening_as_thread(&self, id: PaneId) -> Option<&str> {
        let held = self.panes.get(&id)?.held()?;
        (held.to == Form::Chat && self.machine.is_none()).then_some(held.agent.as_str())
    }

    /// Whether the name in the pane's head is DRAWN as a door (a caret after its words, a press that opens the list of agents or the hand-off): it is where the
    /// pane has a door at all (`has_head_door`), except in a Thread whose foot already has the row `Agent` of the model's menu (`foot_has_agent_row`). That row
    /// opens the same list (`chat_ui::agent_list`), and the head says who the Thread is with and nothing more (b632, the owner's "not sure the Thread's head
    /// needs the agent-switch dropdown if the panel below has it"). Where the foot has no such row the name stays the door, so that no Thread is left with
    /// no way on to another agent: an agent whose chip opens one list or none, a Thread whose agent is not up and is not on its way (ended, none found, waiting
    /// for a sign-in: it has no foot to hold the row) and one on another computer. A Thread whose agent IS on its way has the head that its foot will have
    /// (b693, `fix179` t7). The screen of an agent's own keeps its hand-off door, and the row over the field of an empty Thread keeps its door
    /// (`has_head_door`).
    pub(super) fn head_name_is_door(&self, id: PaneId, cx: &gpui_kit::App) -> bool {
        self.has_head_door(id, cx) && !self.foot_has_agent_row(id, cx)
    }

    /// Whether the foot of the Thread in a pane has, or will have, the row `Agent`, as the pane's own bar will draw it: asked of the Thread, which is where the
    /// rule is. It never asks the window for the list itself (a list is the whole catalogue, made for a menu): `is_switchable_thread` is what the list says
    /// first (`agent_list_for`).
    ///
    /// While the agent is on its way (`takes_words_while_starting`: not up, not over, not signing in, an agent chosen) the foot has no chip, because nothing is
    /// known yet of what the agent can change. A head that went by that was the door for the length of the start and the plain label from the moment the agent
    /// was up, and the cover over a switch showed it as a head that was not the same in every picture (b693). So the head is told by what the foot WILL be,
    /// never by what it is while it starts: the shape that this agent's foot had the last time it was up (`foot_menus`, kept as the foot said it), and the
    /// shape that nearly every agent has, the row, where none was seen. From the moment the agent is up the foot's own word is the head's again, and an agent
    /// that is not coming (over, waiting for a sign-in, none chosen) is not on its way: its head is the door that it always was. The same holds before the Thread
    /// has said its first word, for a pane that a switch is opening as one: it has the shape that the Thread will have, from the first picture of the cover.
    pub(super) fn foot_has_agent_row(&self, id: PaneId, cx: &gpui_kit::App) -> bool {
        if !self.is_switchable_thread(id, cx) {
            // A pane that a switch is opening as a Thread has no conversation to ask yet: its head is the one that its Thread will have (`agent_opening_as_thread`),
            // told by the same memory as a Thread that is starting, so that the first pictures of the cover and the ones after them wear the same head.
            return self.agent_opening_as_thread(id).is_some_and(|agent| self.foot_menus.borrow().get(agent).copied().unwrap_or(true));
        }
        let Some(pane) = self.panes.get(&id) else { return false };
        let Some(chat) = pane.chat.as_ref() else { return false };
        let Some((starting, up, who)) = pane.terminal.read(cx).chat().map(|log| (crate::chat_states::takes_words_while_starting(log), log.ready && !log.over, log.who.clone())) else {
            return false;
        };
        if starting {
            return self.foot_menus.borrow().get(&who).copied().unwrap_or(true);
        }
        let has = chat.read(cx).foot_opens_a_menu(cx);
        if up && !who.is_empty() && self.foot_menus.borrow().get(&who) != Some(&has) {
            self.foot_menus.borrow_mut().insert(who, has);
        }
        has
    }

    /// Whether a menu of this pane is open (its door, the list of agents or the menu of its head): the tip of a control of the pane would stand over it.
    pub(super) fn pane_menu_is_open(&self, id: PaneId) -> bool {
        self.pane_menu.as_ref().is_some_and(|menu| menu.pane == id)
    }

    /// Where the door of a hand-off for a pane opens under its head: under the tile, a hair below the head.
    pub(super) fn head_door_at(&self, id: PaneId) -> gpui_kit::Point<gpui_kit::Pixels> {
        let (x, y) = self
            .layout
            .panes
            .iter()
            .find(|(pane_id, _)| *pane_id == id)
            .map_or((design::pane_head().left, design::pane_head().height + 2.0), |(_, rect)| {
                (rect.x + design::pane_head().left, rect.y + self.head_in_card(id, *rect) + 2.0)
            });
        gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y))
    }

    /// Opens the door of the agent in the focused pane of the active tab, under its head: what the palette's "Hand Off This Session..."
    /// opens at once.
    pub(super) fn open_front_hand_off_door(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) else { return };
        let at = self.head_door_at(id);
        self.open_hand_off_door(id, at, window, cx);
    }

    /// What the name of the agent in a pane's head opens, and the row over the field of an empty Thread: the list of agents for a Thread that
    /// can be switched (`open_agents_door`), the door of a hand-off for any other pane.
    pub(super) fn open_head_door(&mut self, id: PaneId, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_switchable_thread(id, cx) {
            self.open_agents_door(id, at, window, cx);
        } else {
            self.open_hand_off_door(id, at, window, cx);
        }
    }

    /// Opens the list of agents that the Thread in a pane can go on with (`agent_list`), with its top left at `at`. The keyboard goes to it, to be
    /// given back when it is closed.
    pub(super) fn open_agents_door(&mut self, id: PaneId, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_switchable_thread(id, cx) {
            return;
        }
        self.note_focus(id, cx);
        self.open_door(Door::Agents(id), at, window, cx);
    }

    /// Opens the door of the agent in a pane, with its top left at `at`. The keyboard goes to it, to be given back when it is closed.
    pub(super) fn open_hand_off_door(&mut self, id: PaneId, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        if !self.has_door(id, cx) {
            let words = if self.door_product(id, cx).is_some() { tr!("There is no other agent here to hand this session to") } else { tr!("No agent session here to hand off") };
            self.say_why(id, words.to_string(), true, cx);
            return;
        }
        self.note_focus(id, cx);
        self.open_door(Door::Pane(id), at, window, cx);
    }

    /// The same for a session that is over, from its row in the list.
    pub(super) fn open_hand_off_door_of_session(&mut self, past: sessions::Past, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        if self.hand_off_targets(Some(past.product)).is_empty() {
            cx.emit(WorkspaceEvent::Tell(tr!("There is no other agent here to hand this session to").to_string()));
            return;
        }
        self.open_door(Door::Row(Box::new(past)), at, window, cx);
    }

    fn open_door(&mut self, door: Door, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        // The pane the menu is kept for: the one the door is of, and for a session of the list the one that has the keyboard.
        let (pane, from, chat) = match &door {
            Door::Pane(id) => (Some(*id), self.door_product(*id, cx), self.panes.get(id).and_then(|pane| pane.chat.clone())),
            Door::Row(past) => (self.tabs.get(self.active).map(|tab| tab.focused), Some(past.product), None),
            Door::Agents(id) => (Some(*id), None, None),
        };
        let Some(pane) = pane else { return };
        let popup = if let Door::Agents(id) = &door {
            match self.agents_popup(*id, window, cx) {
                Some(popup) => popup,
                None => return,
            }
        } else {
            let targets = self.hand_off_targets(from);
            if targets.is_empty() {
                return;
            }
            // The changes a level carries are read before the door is shown, so that they are there when it is chosen.
            let default = self.switch_default();
            if let Some(chat) = &chat {
                chat.update(cx, |chat, cx| chat.prepare_handoff_with(default, cx));
            }
            let this = cx.entity().downgrade();
            let pick = {
                let (this, door) = (this.clone(), door.clone());
                move |to: Product, window: &mut Window, cx: &mut gpui_kit::App| {
                    this.update(cx, |this, cx| this.door_pick(&door, to, at, window, cx)).ok();
                }
            };
            let changed = move |cx: &mut gpui_kit::App| {
                this.update(cx, |_, cx| cx.notify()).ok();
            };
            let spec = Spec { targets, chat, local: self.machine.is_none(), default, theme: self.theme };
            door_menu(spec, pick, changed, window, cx)
        };
        let let_go = cx.subscribe_in(&popup, window, |this, _, _: &DismissEvent, window, cx| this.close_pane_menu(window, cx));
        let focus = popup.focus_handle(cx);
        window.focus(&focus, cx);
        self.pane_menu_focus = Some(focus);
        self.pane_menu = Some(PaneMenu {
            pane,
            at: (f32::from(at.x), f32::from(at.y)),
            says: String::new(),
            door: Some(door),
            popup,
            _let_go: let_go,
        });
        self.files_menu = None;
        self.mark_menu = None;
        cx.notify();
    }

    /// An agent was chosen in the door: the door is put away and the session goes to it.
    fn door_pick(&mut self, door: &Door, to: Product, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        match door {
            Door::Pane(id) => self.carry_do(Carry::HandOff(to), *id, at, window, cx),
            Door::Row(past) => {
                self.close_pane_menu(window, cx);
                self.hand_off_row(past, to, window, cx);
            }
            // The list of agents makes its own choice (`agents_popup`): a row of it is an agent of the catalogue, not a `Product`.
            Door::Agents(_) => {}
        }
    }

    /// What `describe` says of the door while it is open: whose it is, the agents it has and, for a conversation, the level on its switch.
    pub(super) fn door_describe(&self, door: &Door, cx: &gpui_kit::App) -> String {
        let (whose, from, chat) = match door {
            Door::Pane(id) => (format!("pane {id}"), self.door_product(*id, cx), self.panes.get(id).and_then(|pane| pane.chat.clone())),
            Door::Row(past) => (format!("session {}", past.id), Some(past.product), None),
            Door::Agents(id) => {
                return match self.agent_list_for(*id, cx) {
                    Some(list) => format!("agent list: open (pane {id}): {}\n", crate::chat_ui::agent_list::describe(&list)),
                    None => format!("agent list: open (pane {id}): none\n"),
                };
            }
        };
        let names: Vec<String> = self.hand_off_targets(from).into_iter().map(|target| target.label).collect();
        let level = match &chat {
            Some(chat) => format!("goes along: {}", level_of(Some(chat), self.switch_default(), cx).word()),
            None => "goes along: Everything (no switch)".to_string(),
        };
        format!("hand-off door: open ({whose}): {}; {level}\n", names.join(", "))
    }
}

#[cfg(all(test, feature = "offscreen"))]
mod tests {
    use super::*;
    use crate::testkit::wire::pane_info_for_test;
    use super::super::popover_kit::{click, drawn, spots, theme, window};
    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::TestAppContext;
    use std::cell::RefCell;

    /// The door as a view of its own in a window of GPUI's test platform, where the pane's menu would have it. It counts how many times the
    /// menu said it was let go of (what puts the door away in the window).
    struct Hung {
        popup: Entity<PopupMenu>,
        chat: Option<Entity<ChatView>>,
        let_go: Rc<Cell<usize>>,
        _told: Subscription,
    }

    impl Hung {
        fn new(popup: Entity<PopupMenu>, chat: Option<Entity<ChatView>>, cx: &mut Context<Self>) -> Self {
            let let_go = Rc::new(Cell::new(0));
            let told = cx.subscribe(&popup, {
                let let_go = let_go.clone();
                move |_, _, _: &DismissEvent, _| let_go.set(let_go.get() + 1)
            });
            Hung { popup, chat, let_go, _told: told }
        }
    }

    impl Render for Hung {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            popover_kit::layer("pane-menu", &self.popup, (40.0, 60.0), Rc::new(|_, _| {}))
        }
    }

    fn target(label: &str, product: Product) -> Target {
        Target { product, label: label.to_string(), command: "stand-in".to_string(), chat: false }
    }

    /// A conversation that has begun, over a stand-in pane whose session is closed and unregistered so no reader OS thread can
    /// wake the test scheduler.
    fn a_chat(window: &mut Window, cx: &mut Context<Hung>) -> Entity<ChatView> {
        let session = Session::connect(false).expect("a server inside the test");
        session.close();
        let info = PaneInfo { process: "cursio".into(), ..pane_info_for_test(3) };
        let theme = theme();
        let terminal = cx.new(|cx| Terminal::attach(&session, &info, theme.term, cx));
        session.unregister(info.id);
        let said = [
            crate::chat::Event::Reset,
            crate::chat::Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) },
            crate::chat::Event::User { text: "split the parser".into(), queued: false, files: Vec::new() },
        ];
        terminal.update(cx, |terminal, cx| terminal.hears(&said, cx));
        cx.new(|cx| ChatView::new(terminal, theme, "Menlo".into(), true, window, cx))
    }

    #[gpui_kit::test]
    fn the_door_has_a_row_for_each_agent_it_was_given_and_the_one_that_is_clicked_is_picked(cx: &mut TestAppContext) {
        let picked: Rc<RefCell<Vec<Product>>> = Rc::default();
        let (_guard, handle, view) = window(cx, |window, cx| {
            let targets = vec![target("Codex", Product::Codex), target("Claude Code", Product::Claude)];
            let rows = picked.clone();
            let popup = door_menu(Spec { targets, chat: None, local: true, default: HandoffMode::Full, theme: theme() }, move |to, _, _| rows.borrow_mut().push(to), |_| {}, window, cx);
            Hung::new(popup, None, cx)
        });
        // The head, one row for each agent (and none for the one the session is with: it was not given), and no switch where there is no
        // conversation to say how much of it goes along.
        assert_eq!(drawn(cx, handle, "handoff-door"), ["handoff-door", "handoff-door-to-claude-code", "handoff-door-to-codex"]);
        click(cx, handle, "handoff-door", "handoff-door-to-codex");
        assert_eq!(*picked.borrow(), [Product::Codex], "the click on a row is the choice of that agent, once");
        assert_eq!(cx.update(|cx| view.read(cx).let_go.get()), 1, "and it ends the door");
    }

    #[gpui_kit::test]
    fn a_click_on_the_switch_of_a_conversation_sets_what_it_carries_and_leaves_the_door_where_it_is(cx: &mut TestAppContext) {
        let picked: Rc<RefCell<Vec<Product>>> = Rc::default();
        let (_guard, handle, view) = window(cx, |window, cx| {
            let chat = a_chat(window, cx);
            let targets = vec![target("Codex", Product::Codex)];
            let rows = picked.clone();
            let spec = Spec { targets, chat: Some(chat.clone()), local: true, default: HandoffMode::Full, theme: theme() };
            let popup = door_menu(spec, move |to, _, _| rows.borrow_mut().push(to), |_| {}, window, cx);
            Hung::new(popup, Some(chat), cx)
        });
        let chat = cx.update(|cx| view.read(cx).chat.clone()).expect("the conversation");
        let level = |cx: &mut TestAppContext| cx.update(|cx| chat.read(cx).handoff_choice(cx).0);
        assert_eq!(level(cx), HandoffMode::Full, "what nobody chose carries all of it, as it always did");
        assert_eq!(
            drawn(cx, handle, "handoff-door"),
            ["handoff-door", "handoff-door-mode-full", "handoff-door-mode-plan", "handoff-door-mode-summary", "handoff-door-to-codex"]
        );
        let let_go = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).let_go.get());
        click(cx, handle, "handoff-door", "handoff-door-mode-plan");
        assert_eq!(level(cx), HandoffMode::PlanOnly, "the switch set the level of the conversation");
        // The door is still there: a click on the switch is not a choice of an agent and does not put the door away.
        assert_eq!(drawn(cx, handle, "handoff-door").len(), 5);
        assert_eq!((let_go(cx), picked.borrow().len()), (0, 0), "no agent was chosen by it, and the menu was not let go of");
        click(cx, handle, "handoff-door", "handoff-door-mode-full");
        assert_eq!(level(cx), HandoffMode::Full, "and the switch goes back");
        assert_eq!(let_go(cx), 0);
        click(cx, handle, "handoff-door", "handoff-door-to-codex");
        assert_eq!((picked.borrow().clone(), let_go(cx)), (vec![Product::Codex], 1), "a row is the choice, and it ends the door");
    }

    #[gpui_kit::test]
    fn the_door_and_what_stands_in_it_fit_the_door_at_three_widths_of_the_window(cx: &mut TestAppContext) {
        let (_guard, handle, _view) = window(cx, |window, cx| {
            let chat = a_chat(window, cx);
            // A name that is longer than a row has room for ends in an ellipsis and does not make the door wider.
            let long = "An agent whose name is much longer than a row of the door has room for";
            let targets = vec![target("Codex", Product::Codex), target(long, Product::Claude)];
            let spec = Spec { targets, chat: Some(chat.clone()), local: false, default: HandoffMode::SummaryAndDiff, theme: theme() };
            Hung::new(door_menu(spec, |_, _, _| {}, |_| {}, window, cx), Some(chat), cx)
        });
        for width in [300.0_f32, 410.0, 700.0] {
            cx.update_window(handle, |_, window, cx| {
                window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)));
                window.render_frame(cx);
            })
            .unwrap();
            cx.run_until_parked();
            let seen = spots(cx, handle, "");
            let door = seen.get("pane-menu").copied().unwrap_or_else(|| panic!("the door is drawn at {width}: {:?}", seen.keys().collect::<Vec<_>>()));
            // The menu keeps 4 points of its own on each side of its rows.
            let inner = door[2] - 8.0;
            let mut looked_at = 0;
            for (name, child) in seen.iter().filter(|(name, _)| name.starts_with("handoff-door")) {
                looked_at += 1;
                assert!(child[2] <= inner + 0.5, "{name} is {} wide at {width}: wider than the inside of the door, {inner}", child[2]);
                assert!(child[0] >= door[0] - 0.5 && child[0] + child[2] <= door[0] + door[2] + 0.5, "{name} stands out of the door at {width}: {child:?} in {door:?}");
            }
            assert!(looked_at >= 6, "the head, the rows, the switch and its segments were looked at at {width}: {looked_at}");
        }
    }

    /// The door opens at the size it keeps: every frame that draws it, for three seconds, has the size of the first (the rule of the head's cards, `card_first_frame_tests`).
    #[gpui_kit::test]
    fn the_door_opens_at_the_size_it_keeps(cx: &mut TestAppContext) {
        let (_guard, handle, _view) = window(cx, |window, cx| {
            let chat = a_chat(window, cx);
            let targets = vec![target("Codex", Product::Codex), target("Claude Code", Product::Claude)];
            let spec = Spec { targets, chat: Some(chat.clone()), local: true, default: HandoffMode::Full, theme: theme() };
            Hung::new(door_menu(spec, |_, _, _| {}, |_| {}, window, cx), Some(chat), cx)
        });
        crate::probe::forget_exact("pane-menu");
        let mut drawn_in = 0;
        for _ in 0..30 {
            cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
            if let Some((_, _, w, h, ..)) = crate::probe::drawn_of("pane-menu") {
                let first = crate::probe::first_size("pane-menu").expect("a door that is drawn has a first frame");
                assert!((first.0 - w).abs() <= 0.5 && (first.1 - h).abs() <= 0.5, "the door opened at {first:?} and is {:?} now", (w, h));
                drawn_in += 1;
            }
            cx.executor().advance_clock(std::time::Duration::from_millis(100));
            crate::widgets::advance_clock(std::time::Duration::from_millis(100));
            cx.run_until_parked();
        }
        assert!(drawn_in >= 3, "the door was drawn in {drawn_in} frames: too few to say that it keeps its size");
    }
}
