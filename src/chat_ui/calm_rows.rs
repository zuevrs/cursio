//! The window's side of the rule of the bar (`calm`): what the rule is given for a Thread now, and the rows below the second hairline of the
//! model's menu, made from what the rule says is there.

use super::*;
use std::rc::Rc;

/// How wide the list of the plan's windows is at least: each window is one sentence (`limits::left_tip`), on one line.
const LEFT_MENU_MIN: f32 = 300.0;
/// How wide the list of an option is at least, as the list behind its chip is (`cards::other_menu`).
const OPTION_MENU_MIN: f32 = 260.0;
/// How wide the list of the context is at least, as the menu of the ring is (`cursor::usage_menu`).
const CONTEXT_MENU_MIN: f32 = 270.0;

/// What the rule needs to know of a Thread, as values (`calm::Facts` borrows them): the settings that the agent told, what it says of its
/// context and of its plan, whether it has a door to its own settings sheet, and the buttons of plugins.
pub(super) struct Setup {
    pub(super) who: String,
    pub(super) settings: Vec<chat::Setting>,
    pub(super) footer: chat_options::Footer,
    pub(super) usage: Option<chat::Usage>,
    pub(super) breakdown: (u64, u64, u64),
    pub(super) left: Option<LeftChip>,
    pub(super) door: Option<&'static str>,
    pub(super) plugins: Vec<ComposerAction>,
}

impl Setup {
    /// What the rule is given.
    pub(super) fn facts(&self) -> calm::Facts<'_> {
        calm::Facts { footer: &self.footer, usage: self.usage.as_ref(), left: self.left.as_ref(), door: self.door, plugins: &self.plugins }
    }
}

impl ChatView {
    /// Whether the agent of this Thread runs on this computer, where the files that it reads are: the settings of the agent are read for the level that they force only then
    /// (`chat_options::footer_in`); a Thread on another computer has its own files there, which nothing here can read.
    pub(super) fn agent_is_here(&self) -> bool {
        self.local && self.machine.is_none()
    }

    /// What the rule of the bar is given for this Thread now. An agent that is not ready, or is over, has no settings to show: its footer
    /// is empty (and what is left of the bar is as it always was), but it may already have said how full its context is.
    pub(super) fn setup(&self, cx: &App) -> Setup {
        self.setup_with(cx, |log| {
            if self.render_summary.told == log.told && self.render_summary.len == log.items.len() {
                self.render_summary.context_breakdown
            } else {
                cursor::context_breakdown(&log.items)
            }
        })
    }

    /// `setup` for a question of what the bar would hold and not of what its rows say (`foot_opens_a_menu`): the breakdown of the context costs a pass over
    /// every item when what was told since the last frame is not summed yet, and a question that is asked at each frame of the window must not make it.
    pub(super) fn setup_for_count(&self, cx: &App) -> Setup {
        self.setup_with(cx, |_| (50, 30, 20))
    }

    fn setup_with(&self, cx: &App, breakdown_of: impl FnOnce(&chat::ChatLog) -> (u64, u64, u64)) -> Setup {
        let term = self.terminal.read(cx);
        let log = term.chat();
        let ready = log.is_some_and(|log| log.ready && !log.over);
        let (who, settings, folder) = match log {
            Some(log) if ready => (log.who.clone(), log.settings.clone(), log.folder_text_here(self.agent_is_here())),
            _ => (String::new(), Vec::new(), None),
        };
        // The folder says which settings files of the agent are read for the level that they force (`chat_options::footer_in`), where the agent is on this computer. What the agent says its
        // last turn ran at (`Terminal::ran`) is held against the pick, and says so where it is another level (`chat_options::footer_ran`).
        let footer = chat_options::footer_ran(&who, &settings, folder.as_deref(), term.ran());
        let usage = log.and_then(|log| log.usage.clone());
        let breakdown = log.map(breakdown_of).unwrap_or((50, 30, 20));
        // How much of the plan is left, where the agent has told (what the rail and the card read last: nothing is read for this) and is
        // on this computer, whose limits those are.
        let left = if ready && self.local && self.machine.is_none() {
            let updated = crate::limits::shown().of(&who).and_then(|told| crate::controls::limits_card::updated_words(told.seen_at, crate::limits::now()));
            left_chip(crate::limits::said_for(&who).as_ref()).map(|chip| LeftChip { who: who.clone(), updated, ..chip })
        } else {
            None
        };
        let door = if ready && self.is_omp_thread(cx) { self.settings_door(cx) } else { None };
        Setup { who, settings, footer, usage, breakdown, left, door, plugins: self.plugin_actions.clone() }
    }
}

/// How wide the meter of the quiet line under the field is, and how thick: a thin pill beside the words, the thickness of the rail's meters.
const STRIP_METER: f32 = 36.0;
const STRIP_METER_THICK: f32 = 4.0;

impl ChatView {
    /// The plan under the field, quietly (`design39_rich_cards_modes_limits_hover`, the owner's picture b01, MonoCode's line at the foot of its window): a small meter of the window that
    /// is the most used and the words `5h 46%` and `Week 71%` with a middle dot between, for a Thread whose agent told its limits on this computer, and only where the chip of the bar does not say them (`calm::plan`:
    /// it does from the danger level, and always for an agent with no model to choose). A press opens the card of the plan over it (`left_card`), the same card as the chip's. Nothing
    /// is read for it but what the chip and the card read. None where nothing was told or where the chip stands in the bar.
    pub(super) fn limits_strip(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = self.theme;
        let setup = self.setup_for_count(cx);
        let left = setup.left.as_ref()?;
        if calm::plan(&setup.facts()).has(slots::Slot::Left) {
            return None;
        }
        let tightest = crate::limits::tightest(&left.said)?;
        let words = crate::controls::limits_card::strip_words(&left.said);
        let meter = crate::controls::limits_card::meter(tightest, Some(STRIP_METER), STRIP_METER_THICK, crate::design::Tone::Raised, &theme);
        let bare = theme.pill_hover.opacity(0.0);
        let look = ButtonCustomVariant::new(cx).color(bare).foreground(dim(theme)).hover(theme.pill_hover).active(crate::design::press(&theme));
        let button = Button::new("chat-footer-limits-pill")
            .custom(look)
            .compact()
            .with_size(Size::XSmall)
            .h(px(CHIP))
            .px(px(S2))
            .rounded(px(design::R_SMALL))
            .text_size(px(META))
            .tab_stop(true)
            .key_context(crate::controls::stop_context("chat-footer-limits"))
            .child(div().flex().items_center().gap(px(S2)).child(meter).child(SharedString::from(words)));
        let tip = widgets::tip_with("Plan limits".to_string(), left.tip.clone(), theme);
        let chip = widgets::list_button("chat-footer-limits", button, Anchor::BottomLeft, left_menu(left, self.card_theme.clone()), tip);
        Some(named(chip, || "chat-footer-limits".to_string()).into_any_element())
    }
}

/// The card of the plan's limits of the agent in `left` (`controls::limits_card`): its mark and name, when it told, and a block for each window it told, as the list beside the row
/// of the plan and as the menu of the chip in the bar. The blocks are `chat-plan-left-{n}`, the first window it told being the first. It is one disabled item of the menu, drawn in
/// `live` at every frame. What the agent told is read again at each frame (`limits::said_for`, `limits::shown`) and what the chip knew when the menu opened is only what stands in
/// its place: the numbers that Codex says when it is asked for them again (the sign `chat-plan-left-refresh`, only where `limits::can_ask`) are on the card as soon as they come.
pub(super) fn left_card(left: &LeftChip, live: LiveTheme) -> PopupMenuItem {
    let (who, said, updated) = (left.who.clone(), left.said.clone(), left.updated.clone());
    PopupMenuItem::element(move |_, _| {
        let theme = live.get();
        let name = crate::sessions::Product::named(&who).map_or(who.clone(), |product| product.name().to_string());
        let mark = crate::welcome_ui::agent_tile(theme, &name, crate::controls::card_kit::TILE, None).into_any_element();
        let said = crate::limits::said_for(&who).unwrap_or_else(|| said.clone());
        let told_at = crate::limits::shown().of(&who).and_then(|told| crate::controls::limits_card::updated_words(told.seen_at, crate::limits::now()));
        let updated = told_at.or_else(|| updated.clone());
        let ask = crate::limits::can_ask(&who).then(crate::limits::ask_state);
        let tail: Vec<AnyElement> = ask
            .iter()
            .map(|ask| crate::controls::limits_card::sign("chat-plan-left", &who, *ask == crate::limits::Ask::Asking, crate::design::Tone::Floating, theme))
            .collect();
        crate::controls::limits_card::body(crate::controls::limits_card::Facts { name: &name, said: &said, updated, ask }, mark, tail, "chat-plan-left", crate::design::Tone::Floating, &theme)
    })
    .disabled(true)
}

/// The list beside the row of the plan in the model's menu, and the menu of the chip in the bar: the card of what the agent told (`left_card`).
pub(super) fn left_menu(left: &LeftChip, live: LiveTheme) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    let left = left.clone();
    move |menu, _, _| menu.min_w(px(LEFT_MENU_MIN)).max_w(px(OTHER_MENU_MAX)).item(left_card(&left, live.clone()))
}

/// The rows below the second hairline of the model's menu: for each row that the rule says (`calm::Calm::lower`) its words and what it does
/// when it is pressed. A row that the facts do not have is left out.
pub(super) fn rows(
    calm: &calm::Calm,
    facts: &calm::Facts,
    breakdown: (u64, u64, u64),
    can_compact: bool,
    live: &LiveTheme,
    view: &WeakEntity<ChatView>,
) -> Vec<model_menu::Extra> {
    use model_menu::{Extra, How};
    let footer = facts.footer;
    let mut rows = Vec::new();
    for &lower in &calm.lower {
        let Some(words) = calm::row_words(lower, facts) else { continue };
        let how = match lower {
            calm::Lower::Mode => {
                let Some(mode) = &footer.mode else { continue };
                How::List(Rc::new(mode_menu(mode, live.clone(), view)), MODE_MENU_MIN)
            }
            calm::Lower::Other(place) => {
                let Some(other) = footer.others.get(place) else { continue };
                How::List(Rc::new(other_menu(other, live.clone(), view)), OPTION_MENU_MIN)
            }
            calm::Lower::Usage => {
                let Some(usage) = facts.usage else { continue };
                How::List(Rc::new(cursor::usage_menu(usage.clone(), breakdown, live.clone(), can_compact, view.clone())), CONTEXT_MENU_MIN)
            }
            calm::Lower::Left => {
                let Some(left) = facts.left else { continue };
                How::List(Rc::new(left_menu(left, live.clone())), LEFT_MENU_MIN)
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
        rows.push(Extra { words, how, door: matches!(lower, calm::Lower::Door) });
    }
    rows
}
