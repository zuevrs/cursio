//! The window's side of the rule of the bar (`calm`): what the rule is given for a Thread now, and the rows below the second hairline of the
//! model's menu, made from what the rule says is there.

use super::*;
use std::rc::Rc;

/// How wide the list of the plan's windows is at least: each window is one sentence (`limits::left_tip`), on one line.
const LEFT_MENU_MIN: f32 = 300.0;
/// What the parts of the plan's card are named from where the chip of the bar and the row of the model's menu open it.
pub(super) const PLAN_LEFT: &str = "chat-plan-left";
/// How wide the list of an option is at least, as the list behind its chip is (`cards::other_menu`).
const OPTION_MENU_MIN: f32 = 260.0;
/// What the rule needs to know of a Thread, as values (`calm::Facts` borrows them): the settings that the agent told, what it says of its
/// context and of its plan, whether it has a door to its own settings sheet, and the buttons of plugins.
pub(super) struct Setup {
    pub(super) who: String,
    pub(super) settings: Vec<chat::Setting>,
    pub(super) footer: chat_options::Footer,
    pub(super) usage: Option<chat::Usage>,
    pub(super) left: Option<LeftChip>,
    pub(super) door: Option<&'static str>,
    pub(super) plugins: Vec<ComposerAction>,
    /// How freely the agent acts, from what it told (`access::plan_of`): the words and the menu of the mode's row in the model's block, and what the chip of the model wears while it is not
    /// the agent's own start. None where the agent has no mode.
    pub(super) access: Option<access::Plan>,
    /// What the ring's tooltip adds of the prompt cache, for a Claude Thread whose cache can be spoken of (`cache_hint`).
    pub(super) cache: Option<super::cache_hint::Tip>,
}

impl Setup {
    /// What the rule is given.
    pub(super) fn facts(&self) -> calm::Facts<'_> {
        calm::Facts { footer: &self.footer, usage: self.usage.as_ref(), left: self.left.as_ref(), door: self.door, plugins: &self.plugins, access: self.access.as_ref() }
    }

    /// What the chip of the model wears for the mode: a quiet mark while it is not the one the agent begins in (`access::mark_of`), none otherwise.
    pub(super) fn mark(&self) -> Option<access::Mark> {
        access::mark_of(&self.who, self.access.as_ref()?, self.footer.mode.as_ref()?)
    }
}

impl ChatView {
    /// Whether the agent of this Thread runs on this computer, where the files that it reads are: the settings of the agent are read for the level that they force only then
    /// (`chat_options::footer_in`); a Thread on another computer has its own files there, which nothing here can read.
    pub(super) fn agent_is_here(&self) -> bool {
        self.local && self.machine.is_none()
    }

    /// `setup` for a question of what the bar would hold and not of what its rows say (`foot_opens_a_menu`): the same facts, under the name its three callers
    /// (`key_steps`, `limits_strip`, `view_hunks`) ask by. It once left out a pass over every item for the ring's invented split; nothing is left to leave out.
    pub(super) fn setup_for_count(&self, cx: &App) -> Setup {
        self.setup(cx)
    }

    /// What the rule of the bar is given for this Thread now. An agent that is not ready, or is over, has no settings to show: its footer
    /// is empty (and what is left of the bar is as it always was), but it may already have said how full its context is. The one that is being
    /// brought back from sleep is not that: its bar is the bar of the sleeping Thread until the agent says something else, so that the chip of the model
    /// does not go and come back, and the words of the field are as wide while it wakes as they are once it is up (b4991).
    pub(super) fn setup(&self, cx: &App) -> Setup {
        let term = self.terminal.read(cx);
        let log = term.chat();
        let ready = log.is_some_and(|log| (log.ready || log.waking) && !log.over);
        // A Thread that came back from the agent's own screen is a new connection, and an agent that is asked to load a session does not always say again what can be changed in it:
        // until it does, the bar holds the options that the Thread had before, as they were (`Terminal::picks`), and what the agent says from then on is what the bar shows. They are not
        // put in the log, so what the window asks of the agent for the person's picks (`fork_carry::to_repeat`) still goes by what the agent has told; an agent that had told none has
        // none held, and none is made up.
        let carried = log.filter(|log| ready && log.settings.is_empty()).and_then(|log| {
            term.picks().filter(|(agent, _)| crate::sessions::Product::named(&log.who).is_some_and(|product| product.key() == *agent))
        });
        let (who, settings, folder) = match log {
            Some(log) if ready => (log.who.clone(), carried.map_or_else(|| log.settings.clone(), |(_, held)| held.to_vec()), log.folder_text_here(self.agent_is_here())),
            _ => (String::new(), Vec::new(), None),
        };
        // The folder says which settings files of the agent are read for the level that they force (`chat_options::footer_in`), where the agent is on this computer. What the agent says its
        // last turn ran at (`Terminal::ran`) is held against the pick, and says so where it is another level (`chat_options::footer_ran`).
        let mut footer = chat_options::footer_ran(&who, &settings, folder.as_deref(), term.ran());
        // What the agent itself recommends for its model and its levels (AIR `recommendedValue`) stands in the control that the chip and the menu are made of, and so do the levels of effort that
        // each of its models says it has (AIR `reasoningEfforts`).
        if let Some(log) = log.filter(|_| ready) {
            footer.recommend(&log.recommended);
            footer.efforts(&log.efforts);
        }
        // omp tells no mode of its own over its own protocol, and how freely it acts is its approval mode, which the window reads from its config: the footer is given that as the agent's mode,
        // so that the chip of the access, its menu and its place in the bar are the ones every agent has (`omp_approval`). An agent that told a mode keeps it.
        if ready && footer.mode.is_none() {
            footer.mode = self.approval_control();
        }
        // The models that the person left out of this agent's list (`[model_hidden]`) are no rows of it, in the menu of the chip and in the first menu's own tab; the one in use is.
        if let Some(model) = footer.model.as_mut() {
            super::model_hidden::leave_out(model, self.hidden_for(&who));
        }
        // What the log has of the context, taken in calmly while a turn runs (`ring_calm`): on the clock of the motions, and as it is where nothing moves (a scripted run, less motion asked for, a clock set by hand).
        let calm = log.is_some_and(|log| log.working.is_some()) && crate::widgets::moves() && !crate::widgets::step_mode();
        let usage = self.memory.ring.shown(log.and_then(|log| log.usage.as_ref()), calm, crate::widgets::now());
        // How much of the plan is left, where the agent has told (what the rail and the card read last: nothing is read for this) and is
        // on this computer, whose limits those are.
        let left = if ready && self.local && self.machine.is_none() {
            // What the agent told is of the account in use: a Thread that runs on another has no plan of its own told, and has no chip and no line for it, not the other account's numbers.
            let account = log.and_then(|log| log.account_told());
            let told = crate::limits::shown_on(&who, account);
            let updated = told.as_ref().and_then(|told| crate::controls::limits_card::updated_words(told.seen_at, crate::limits::now()));
            let plan = told.as_ref().and_then(|told| told.plan.clone());
            left_chip(crate::limits::said_on(&who, account).as_ref()).map(|chip| LeftChip { who: who.clone(), updated, plan, account: account.map(str::to_string), ..chip })
        } else {
            None
        };
        let door = if ready && self.is_omp_thread(cx) { self.settings_door(cx) } else { None };
        let access = access::plan_of(&who, &footer, self.memory.before_plan.as_deref());
        Setup { who, settings, footer, usage, left, door, plugins: self.plugin_actions.clone(), access, cache: self.cache_tip(cx) }
    }
}

/// The card of the plan's limits of the agent in `left` (`controls::limits_card::card_for`, the one drawing of the plan at any state): its mark and name, when it told, and a block for each window it told, as the list beside the row
/// of the plan and as the menu of the chip in the bar. The blocks are `chat-plan-left-{n}`, the first window it told being the first. It is one disabled item of the menu, drawn in
/// `live` at every frame. What the agent told is read again at each frame (`limits::said_on`, `limits::shown_on`) and what the chip knew when the menu opened is only what stands in
/// its place: the numbers that an agent says when it is asked for them again (the sign `chat-plan-left-refresh`, only where `limits::can_ask`) are on the card as soon as they come. What it reads
/// is of the account that the Thread runs on: when the account in use moves to another while the card is open, the card holds what it knew and has no sign (`limits_card::Fallback::account`).
pub(super) fn left_card(left: &LeftChip, live: LiveTheme, stem: &'static str) -> PopupMenuItem {
    let held = crate::controls::limits_card::Fallback { said: left.said.clone(), updated: left.updated.clone(), plan: left.plan.clone(), account: left.account.clone() };
    crate::controls::limits_card::card_item(left.who.clone(), Some(held), None, live, stem)
}

/// The list beside the row of the plan in the model's menu and the menu of the chip in the bar: the card of what the agent told (`left_card`), its parts named from `stem` (the chip and the row say
/// `chat-plan-left`).
pub(super) fn left_menu(left: &LeftChip, live: LiveTheme, stem: &'static str) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    let left = left.clone();
    move |menu, _, _| menu.min_w(px(LEFT_MENU_MIN)).max_w(px(OTHER_MENU_MAX)).item(left_card(&left, live.clone(), stem))
}

/// The popover of the line under the field for an agent that has told no numbers: the same card (`controls::limits_card::card_for`), with what the agent's state says in the place of the windows.
pub(super) fn plan_menu(who: &str, live: LiveTheme, stem: &'static str) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    let who = who.to_string();
    move |menu, _, _| menu.min_w(px(LEFT_MENU_MIN)).max_w(px(OTHER_MENU_MAX)).item(crate::controls::limits_card::card_item(who.clone(), None, None, live.clone(), stem))
}

/// The rows below the second hairline of the model's menu: for each row that the rule says (`calm::Calm::lower`) its words and what it does
/// when it is pressed. A row that the facts do not have is left out. The ordinary rows come first and the buttons of the one fixed row above the levels last
/// (Fast mode, the access, the door to the settings: `model_menu::Foot`), so that the arrows walk the menu in the order that it is drawn in.
pub(super) fn rows(calm: &calm::Calm, facts: &calm::Facts, live: &LiveTheme, view: &WeakEntity<ChatView>) -> Vec<model_menu::Extra> {
    use model_menu::{Extra, Foot, How};
    let footer = facts.footer;
    let mut rows = Vec::new();
    for &lower in &calm.lower {
        let Some(words) = calm::row_words(lower, facts) else { continue };
        let how = match lower {
            calm::Lower::Fast => How::Fast,
            calm::Lower::Mode => match (facts.access, &footer.mode) {
                // The levels, the agent's other values and the switch of the plan, as the chip of the mode had them.
                (Some(plan), _) => How::List(Rc::new(access::menu(plan, live.clone(), view)), access::MENU_MIN),
                (None, Some(mode)) => How::List(Rc::new(mode_menu(mode, live.clone(), view)), MODE_MENU_MIN),
                (None, None) => continue,
            },
            calm::Lower::Other(place) => {
                let Some(other) = footer.others.get(place) else { continue };
                How::List(Rc::new(other_menu(other, live.clone(), view)), OPTION_MENU_MIN)
            }
            calm::Lower::Left => {
                let Some(left) = facts.left else { continue };
                How::List(Rc::new(left_menu(left, live.clone(), PLAN_LEFT)), LEFT_MENU_MIN)
            }
            calm::Lower::Door => {
                let view = view.clone();
                How::Press(Rc::new(move |window, cx| {
                    view.update(cx, |this, cx| this.toggle_settings(window, cx)).ok();
                }))
            }
            calm::Lower::Plugin(place) => {
                let Some(action) = facts.plugins.get(place) else { continue };
                let (view, plugin, command) = (view.clone(), action.plugin.clone(), action.action.clone());
                How::Press(Rc::new(move |_, cx| {
                    let (plugin, action) = (plugin.clone(), command.clone());
                    view.update(cx, |_, cx| cx.emit(ChatEvent::PluginAction { plugin, action })).ok();
                }))
            }
        };
        let foot = match lower {
            calm::Lower::Fast => Some(Foot::Fast),
            calm::Lower::Mode => Some(Foot::Access),
            calm::Lower::Door => Some(Foot::Gear),
            _ => None,
        };
        rows.push(Extra { words, how, foot });
    }
    // The sort is stable: the ordinary rows keep the order of the rule, and the three buttons stand after them in the order of the row.
    rows.sort_by_key(|extra| extra.foot);
    rows
}
