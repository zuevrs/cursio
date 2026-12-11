//! How freely the agent acts, as the one chip of the bar that is always there for an agent that has a mode (a lock, a menu of three levels and a switch of the plan,
//! as the composers that show it at once have them).
//!
//! The agents word this each in its own way (Claude's `acceptEdits`, Codex's `workspace-write`, Gemini's `autoEdit`), and a person who switches between them thinks in
//! three levels: it asks before commands and file changes, it applies edits and asks before the rest, it asks about nothing. This file is the ONE table that says which
//! value of which agent's option is which level (`TABLE`), the rule that makes the chip and its rows from what an agent told (`plan_of`: data, no window), and the chip and the
//! menu that draw it. It is a table of facts of the agents' own words and never a guess: a value that is not in it (Claude's `auto` and `dontAsk`, Codex's `Auto review`, Cursor's
//! `agent`) shows the agent's own words on the chip and no level, and is a row of its own under the levels, in the agent's own words with its own note (`Plan::others`): the chip is
//! the one door to the mode, since the menu of the model has no row for it, so every value that the agent has is a row here and a Thread that stands in one of them can be put
//! back. The start lines of an agent and what they allow are `vendors::power`'s, which this does not touch: that table is about what a helper may be started with, this one is
//! about what a person sees and chooses. omp has no mode among the options it tells a window: how freely it acts is `tools.approvalMode` of its own config, which the Thread reads and writes itself and
//! gives the footer as the agent's mode (`omp_approval`), so its chip is made by this table like the others.
//!
//! A row sends the agent's own option change by the path the model's menu rows use (`ChatView::set`), so the Thread keeps the same quiet note (`Mode set to Accept Edits.`). This
//! never answers a helper's ask and never raises the power of a helper above its Manager: those are the server's (`server_power`), and a change of mode here is the person's own.

use super::cards::{ModeTone, mode_chip_look, switch_look};
use super::*;
use crate::chat_options::{Footer, ModeControl, ModeRow, OtherKind};
use crate::controls::card_kit::Lead;
use crate::vendors::VendorId;

/// How freely an agent acts, in the three words of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(super) enum Level {
    /// It asks before a command and before a file is changed.
    Supervised,
    /// It applies edits as it goes and asks before the rest.
    AutoEdits,
    /// It runs commands and edits and asks about nothing.
    Full,
}

impl Level {
    /// The levels, from the most careful to the freest: the order of the rows of the menu.
    pub(super) const ALL: [Level; 3] = [Level::Supervised, Level::AutoEdits, Level::Full];

    /// The word on the chip and the title of the row.
    pub(super) fn word(self) -> &'static str {
        match self {
            Level::Supervised => tr!("Supervised"),
            Level::AutoEdits => tr!("Auto-accept edits"),
            Level::Full => tr!("Full access"),
        }
    }

    /// What the level allows, as one line under its title.
    pub(super) fn allows(self) -> &'static str {
        match self {
            Level::Supervised => tr!("Ask before commands and file changes."),
            Level::AutoEdits => tr!("Apply edits, ask before other actions."),
            Level::Full => tr!("Run commands and edits without asking."),
        }
    }

    /// The picture of the level: a lock, a pencil and an open lock.
    pub(super) fn picture(self) -> &'static str {
        match self {
            Level::Supervised => assets::LOCK,
            Level::AutoEdits => assets::PENCIL,
            Level::Full => assets::LOCK_OPEN,
        }
    }
}

/// What the switch of the plan says it does.
pub(super) const PLAN_WORDS: &str = tr_const!("Propose a plan before changing anything.");

/// One fact of an agent: its option, one of the option's values, and the level that value is.
#[derive(Clone, Copy, Debug)]
pub(super) struct Fact {
    pub(super) agent: VendorId,
    pub(super) option: &'static str,
    pub(super) value: &'static str,
    pub(super) level: Level,
}

const fn fact(agent: VendorId, option: &'static str, value: &'static str, level: Level) -> Fact {
    Fact { agent, option, value, level }
}

/// Which value of which option of which agent is which level. Each row is the agent's own word for it (the stand-ins of `chat_options::fixtures` carry them) and is checked against
/// the kind that the agent's card names for the same value (`vendors::mode_look`, in the tests here): a value that two agents word differently has a row for each, and a value that
/// names no level of the three (Claude's `auto`, where a judge of its own decides, and `dontAsk`; Codex's `agent`, `Auto review`) has none.
pub(super) const TABLE: &[Fact] = &[
    fact(VendorId::Claude, "mode", "default", Level::Supervised),
    fact(VendorId::Claude, "mode", "acceptEdits", Level::AutoEdits),
    fact(VendorId::Claude, "mode", "bypassPermissions", Level::Full),
    // Codex's first presets: Read Only asks before edits and commands, `auto` (its Default) edits and runs in the workspace, Full Access asks nothing.
    fact(VendorId::Codex, "mode", "read-only", Level::Supervised),
    fact(VendorId::Codex, "mode", "auto", Level::AutoEdits),
    fact(VendorId::Codex, "mode", "full-access", Level::Full),
    // Its newest presets: the same three by their new names, and `agent` (Auto review) is a judge's.
    fact(VendorId::Codex, "mode", "workspace-write", Level::AutoEdits),
    fact(VendorId::Codex, "mode", "agent-full-access", Level::Full),
    fact(VendorId::Gemini, "mode", "default", Level::Supervised),
    fact(VendorId::Gemini, "mode", "autoEdit", Level::AutoEdits),
    fact(VendorId::Gemini, "mode", "yolo", Level::Full),
    // omp's `tools.approvalMode`, which the window reads from omp's config and gives the footer as its mode (`omp_approval`). By omp's own table of what each value auto-approves: `always-ask` reads and asks
    // before a write and a command, `write` reads and writes and asks before a command, `yolo` asks about nothing. `always-ask-cached` asks for more than the first does (it asks before a file it has not
    // been granted is read too), so it is no level and shows omp's own words.
    fact(VendorId::Omp, super::omp_approval::ID, "always-ask", Level::Supervised),
    fact(VendorId::Omp, super::omp_approval::ID, "write", Level::AutoEdits),
    fact(VendorId::Omp, super::omp_approval::ID, "yolo", Level::Full),
];

/// Where an agent has its plan, as a value to switch on.
#[derive(Clone, Copy, Debug)]
pub(super) struct PlanAt {
    pub(super) agent: VendorId,
    pub(super) option: &'static str,
    pub(super) value: &'static str,
}

/// The agents that have levels and a plan beside them, and where the plan is: in the mode for Claude and Gemini, in a `collaboration_mode` of its own for the newest Codex (whose mode is
/// the level). An agent that has a `plan` and no levels (Cursor Agent, OpenCode, dsh, and omp over `acp`, which tells a Default and a Plan) has it as a row of its own list of modes, which its chip
/// opens; omp on its own protocol has no plan to switch, its chip is the approval's levels alone.
pub(super) const PLANS: &[PlanAt] = &[
    PlanAt { agent: VendorId::Claude, option: "mode", value: "plan" },
    PlanAt { agent: VendorId::Codex, option: "collaboration_mode", value: "plan" },
    PlanAt { agent: VendorId::Gemini, option: "mode", value: "plan" },
];

/// The level that a value of an option of an agent is, where the table has it.
pub(super) fn level_of(agent: VendorId, option: &str, value: &str) -> Option<Level> {
    TABLE.iter().find(|fact| fact.agent == agent && fact.option == option && fact.value == value).map(|fact| fact.level)
}

/// A value of the agent's option as the agent worded it, and whether it is the one that is on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Choice {
    pub(super) value: String,
    pub(super) title: String,
    pub(super) current: bool,
}

/// A row of the menu for one level: the value that sends it, in the agent's own words for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct LevelRow {
    pub(super) level: Level,
    pub(super) value: String,
    pub(super) title: String,
    pub(super) current: bool,
}

/// The switch of the plan: the option it writes, what it is now, and what each way of it sends, with the words the agent has for each (the Thread's note of the change says them).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct PlanSwitch {
    pub(super) option: String,
    /// The plan is on: the option's value is the plan's.
    pub(super) on: bool,
    pub(super) on_value: String,
    pub(super) on_title: String,
    pub(super) off_value: String,
    pub(super) off_title: String,
    /// The plan is a value of the mode itself, so that what the mode was before is to be remembered and given back (`Plan::before`): it is no level of its own.
    pub(super) in_mode: bool,
}

/// What the chip says and what its menu holds, made from what the agent told.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Plan {
    /// The option the chip is of, and the value that is on: what a row writes over.
    pub(super) option: String,
    pub(super) current: String,
    /// The level of the value that is on, where the table has it.
    pub(super) level: Option<Level>,
    /// The words on the chip: the level's, or the agent's own for a value that has none.
    pub(super) words: String,
    /// The levels the agent has, from the most careful to the freest: one row each.
    pub(super) rows: Vec<LevelRow>,
    /// The other values of the mode, each as the agent worded it (a value that the table has no level for, or a second value of a level that has its row): a row under the levels,
    /// so that the chip has a door to every value the agent has. None of them is the plan's value where the plan is a switch of the mode, and none where the menu is the agent's own
    /// list (`own`).
    pub(super) others: Vec<ModeRow>,
    pub(super) plan: Option<PlanSwitch>,
    /// Where the table knows none of the agent's values, the menu is the agent's own list of its modes, as it was.
    pub(super) own: Option<ModeControl>,
}

/// What a value is worded as in the chip when the table has no level for it: the agent's own title of it, else the agent's own name of the mode that is on.
fn own_words(control: &ModeControl, choices: &[Choice]) -> String {
    choices.iter().find(|choice| choice.current).map_or_else(|| control.chip.clone(), |choice| choice.title.clone())
}

/// The agent's option that the chip is of: its mode. (An agent that has no mode and has a sandbox or an approval keeps the chips of those, as they were: they are shown when they differ
/// from the usual.)
pub(super) fn is_in(footer: &Footer) -> bool {
    footer.mode.is_some()
}

/// The mode of the agent as choices.
fn choices_of(control: &ModeControl) -> Vec<Choice> {
    control.rows.iter().map(|row| Choice { value: row.value.clone(), title: row.title.clone(), current: row.current }).collect()
}

/// The value that the mode goes back to when the plan is switched off and nothing is remembered: the agent's plain way of working (`Default`, `Agent`, `Build`), else the first value
/// that is not the plan.
fn usual_of<'a>(choices: &'a [Choice], plan: &str) -> Option<&'a Choice> {
    let plain = |words: &str| crate::chat_options::is_usual(words) || ["agent", "build"].contains(&words.trim().to_lowercase().as_str());
    choices
        .iter()
        .filter(|choice| choice.value != plan)
        .find(|choice| plain(&choice.value) || plain(&choice.title))
        .or_else(|| choices.iter().find(|choice| choice.value != plan))
}

/// What the chip and the menu of the access are for an agent named `who` that told `footer`; none for an agent with no mode. `before` is the value that the mode had before the plan was
/// switched on, where the window remembers one (`ChatView::access_pick`).
pub(super) fn plan_of(who: &str, footer: &Footer, before: Option<&str>) -> Option<Plan> {
    let control = footer.mode.as_ref()?;
    let agent = crate::vendors::by_name(who);
    let choices = choices_of(control);
    let current = choices.iter().find(|choice| choice.current);
    let level = agent.zip(current).and_then(|(agent, choice)| level_of(agent, &control.id, &choice.value));
    // One row for each level, as the agent worded it: the value that is on where two of its values are the same level, else the first.
    let mut rows = Vec::new();
    if let Some(agent) = agent {
        for wanted in Level::ALL {
            let of_level = || choices.iter().filter(move |choice| level_of(agent, &control.id, &choice.value) == Some(wanted));
            if let Some(choice) = of_level().find(|choice| choice.current).or_else(|| of_level().next()) {
                rows.push(LevelRow { level: wanted, value: choice.value.clone(), title: choice.title.clone(), current: choice.current });
            }
        }
    }
    // The switch of the plan stands beside the levels. An agent whose values have no level has its own list of modes (the plan is a row of it), which is what its chip opens.
    let plan = if rows.is_empty() { None } else { agent.and_then(|agent| plan_switch(agent, footer, control, &choices, before)) };
    let own = (rows.is_empty() && !control.rows.is_empty()).then(|| control.clone());
    // What the levels and the plan do not carry is a row under them, as the agent worded it: the menu of the model has no row of the mode, so a value that is no level (and the
    // plan's, which is the switch) would have no way back to it. An agent with no level has its own list, which carries every value.
    let plan_value = plan.as_ref().filter(|switch| switch.in_mode).map(|switch| switch.on_value.as_str());
    let others: Vec<ModeRow> = if rows.is_empty() {
        Vec::new()
    } else {
        control.rows.iter().filter(|row| !rows.iter().any(|level| level.value == row.value) && Some(row.value.as_str()) != plan_value).cloned().collect()
    };
    let words = level.map_or_else(|| own_words(control, &choices), |level| level.word().to_string());
    Some(Plan { option: control.id.clone(), current: current.map_or_else(String::new, |choice| choice.value.clone()), level, words, rows, others, plan, own })
}

/// The switch of the plan for an agent that has one: a value of the mode, or of the `collaboration_mode` option of the newest Codex.
fn plan_switch(agent: VendorId, footer: &Footer, mode: &ModeControl, choices: &[Choice], before: Option<&str>) -> Option<PlanSwitch> {
    let at = PLANS.iter().find(|at| at.agent == agent)?;
    if at.option == mode.id {
        let on_row = choices.iter().find(|choice| choice.value == at.value)?;
        let on = on_row.current;
        // Off goes back to what the mode was before the plan, where that is still one of its values, and else to the agent's plain way.
        let remembered = before.and_then(|value| choices.iter().find(|choice| choice.value == value && choice.value != at.value));
        let off = remembered.or_else(|| usual_of(choices, at.value))?;
        return Some(PlanSwitch {
            option: mode.id.clone(),
            on,
            on_value: on_row.value.clone(),
            on_title: on_row.title.clone(),
            off_value: off.value.clone(),
            off_title: off.title.clone(),
            in_mode: true,
        });
    }
    // The newest Codex keeps the plan in an option of its own: a choice of two among which `plan` is one.
    let other = footer.others.iter().find(|other| other.id == at.option && matches!(other.kind, OtherKind::Values))?;
    let on_row = other.rows.iter().find(|row| row.value == at.value)?;
    let off = other.rows.iter().find(|row| row.value != at.value)?;
    Some(PlanSwitch {
        option: other.id.clone(),
        on: on_row.current,
        on_value: on_row.value.clone(),
        on_title: on_row.title.clone(),
        off_value: off.value.clone(),
        off_title: off.title.clone(),
        in_mode: false,
    })
}

// ---- the menu

/// How wide the menu is: wide enough for the longest of its lines on one, and no wider than the pane has room for (`model_menu::within`).
const MENU_MIN: f32 = 280.0;
/// 24 more than it was (340): the words of a row stand in one column after the picture, and a note keeps the room it had.
const MENU_MAX: f32 = 364.0;

/// How tall the menu is, said from its plan before it opens (`newroom::menus`, which a menu of the footer is held to): the library's padding, each row at its lines (`mode_rows::row_height`:
/// the name and, where it has words, ONE line of them, cut where it is long, so that no width and no pane makes a row taller), the gap between rows and the hairline before the plan.
pub(super) fn tall(plan: &Plan, room: Option<f32>) -> f32 {
    if let Some(control) = &plan.own {
        return newroom::menus::mode(control, room);
    }
    let mut rows: Vec<f32> = plan.rows.iter().map(|row| mode_rows::row_height(row.level.allows())).collect();
    // The rows of the other values are the agent's own (`cards::mode_item`): each at its own note.
    rows.extend(plan.others.iter().map(|row| mode_rows::row_height(&row.note)));
    if plan.plan.is_some() {
        rows.push(mode_rows::row_height(tr!(PLAN_WORDS)));
    }
    let rule = if plan.rows.is_empty() || plan.plan.is_none() { 0.0 } else { 5.0 };
    (10.0 + rows.iter().sum::<f32>() + 2.0 * rows.len().saturating_sub(1) as f32 + rule + 4.0).min(newroom::MENU_HIGH)
}

/// A level as a row of the kit of cards: its picture, its word and the one line of what it allows. The row is named as the row of the same value is in the agent's own list of modes
/// (`chat-setting-{option}-{value}`, its parts `chat-menu-{option}-{value}-dot|title|note`), so that a script that chooses a value by name chooses it here.
fn level_element(option: &str, row: &LevelRow, room: Option<f32>, live: LiveTheme) -> impl Fn(&mut Window, &mut App) -> Div + 'static {
    let slug = crate::probe::slug(&row.value, || "value".to_string());
    let key = format!("chat-setting-{option}-{slug}");
    let stem = format!("chat-menu-{option}-{slug}");
    let level = row.level;
    move |window, _| {
        let theme = live.get();
        let ink = if level == Level::Full { theme.warn } else { theme.text_dim };
        let body = mode_rows::menu_row(window, Lead::Glyph(level.picture(), ink), level.word().into(), level.allows().into(), &stem, mode_rows::note_most(MENU_MAX, room)).build(&theme);
        named(body, {
            let key = key.clone();
            move || key.clone()
        })
    }
}

/// The row of the plan: its picture, `Plan`, the line of what it does and a switch at its right end. A press anywhere on it turns the plan on or off. It is named as the plan's value is in
/// the agent's own list (`chat-setting-{option}-plan`), and the switch itself is `chat-access-plan-track`.
fn plan_element(switch: &PlanSwitch, room: Option<f32>, live: LiveTheme) -> impl Fn(&mut Window, &mut App) -> Div + 'static {
    let slug = crate::probe::slug(&switch.on_value, || "plan".to_string());
    let key = format!("chat-setting-{}-{slug}", switch.option);
    let stem = format!("chat-menu-{}-{slug}", switch.option);
    let on = switch.on;
    move |window, _| {
        let theme = live.get();
        let track = named(switch_look(on, theme), || "chat-access-plan-track".to_string());
        let body = mode_rows::menu_row(window, Lead::Glyph(assets::LIST, theme.text_dim), tr!("Plan").into(), tr!(PLAN_WORDS).into(), &stem, mode_rows::note_most(MENU_MAX, room) - SWITCH_W - S2).tail(track).build(&theme);
        named(body, {
            let key = key.clone();
            move || key.clone()
        })
    }
}

/// The menu of the access: a row for each level the agent has (the one that is on checked), a hairline, and the switch of the plan where the agent has a plan. Where the table knows none of
/// the agent's values and the agent has no plan, it is the agent's own list of modes (`cards::mode_menu`), as it was. It has no title: the chip says what it is.
pub(super) fn menu(plan: &Plan, live: LiveTheme, view: &WeakEntity<ChatView>) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    let plan = plan.clone();
    let view = view.clone();
    let current = plan.current.clone();
    move |mut menu, window, cx| {
        if let Some(control) = &plan.own {
            return super::cards::mode_menu(control, live.clone(), &view)(menu, window, cx);
        }
        let room = model_menu::room_of(view.upgrade().and_then(|chat| chat.read(cx).rest.marks.pane_span()));
        menu = menu.min_w(px(model_menu::within(MENU_MIN, room))).max_w(px(model_menu::within(MENU_MAX, room))).max_h(px(newroom::MENU_HIGH)).scrollable(true);
        for row in &plan.rows {
            let (view, option, value) = (view.clone(), plan.option.clone(), row.value.clone());
            let called = chat::setting_notes::Called { what: chat::setting_notes::WHAT_MODE, title: row.title.clone() };
            menu = menu.item(crate::controls::menu_item(level_element(&plan.option, row, room, live.clone())).checked(row.current).on_click(move |_, _, cx| {
                view.update(cx, |this, cx| this.access_pick(option.clone(), value.clone(), Some(called.clone()), cx)).ok();
            }));
        }
        // The values that are no level, as the agent's own list of modes has them: its words, its note and the kind its card names for the value.
        if !plan.others.is_empty() {
            let look = super::mode_rows::look_for(&view, cx);
            for row in &plan.others {
                menu = menu.item(super::cards::mode_item(&view, &plan.option, row, look, room, live.clone()));
            }
        }
        if let Some(switch) = &plan.plan {
            if !plan.rows.is_empty() {
                menu = menu.item(PopupMenuItem::separator());
            }
            let (view, switch_now, current) = (view.clone(), switch.clone(), current.clone());
            menu = menu.item(crate::controls::menu_item(plan_element(switch, room, live.clone())).on_click(move |_, _, cx| {
                view.update(cx, |this, cx| this.access_plan(&switch_now, plan_before(&switch_now, &current), cx)).ok();
            }));
        }
        menu
    }
}

/// What the mode was when the plan was switched on, to be given back when it is switched off: the value that was on, only where the plan is a value of the mode and the switch is turned on.
fn plan_before(switch: &PlanSwitch, current: &str) -> Option<String> {
    (switch.in_mode && !switch.on && current != switch.on_value).then(|| current.to_string())
}

impl ChatView {
    /// A level was chosen: the agent is asked, in its own word for it, and what the plan was is forgotten (a level chosen is the way out of the plan).
    pub(super) fn access_pick(&mut self, option: String, value: String, called: Option<chat::setting_notes::Called>, cx: &mut Context<Self>) {
        self.memory.before_plan = None;
        self.set(option, value, called, cx);
    }

    /// The switch of the plan was pressed: the plan goes on, remembering what the mode was (`before`), or off, back to what it was where that is known. The note that the Thread keeps is
    /// the one the mode's own list would have written (`Mode set to Plan.`), and the other option (`collaboration_mode`) leaves none, as the rows of the other options leave none.
    pub(super) fn access_plan(&mut self, switch: &PlanSwitch, before: Option<String>, cx: &mut Context<Self>) {
        let (value, title) = if switch.on { (&switch.off_value, &switch.off_title) } else { (&switch.on_value, &switch.on_title) };
        if switch.on {
            self.memory.before_plan = None;
        } else if before.is_some() {
            self.memory.before_plan = before;
        }
        let called = switch.in_mode.then(|| chat::setting_notes::Called { what: chat::setting_notes::WHAT_MODE, title: title.clone() });
        self.set(switch.option.clone(), value.clone(), called, cx);
    }

    /// The chip of the access for what the agent told, as an entry of the bar (`slots`): the picture of the level and its word, and a caret; a press opens the menu. It is named as the
    /// mode's chip always was (`chat-opt-mode`, its frame `chat-setting-mode`) and `chat-access` besides, so the word on it is `chat-access-words`.
    pub(super) fn access_entry(&self, cx: &mut Context<Self>, setup: &calm_rows::Setup, at: usize, live: LiveTheme, view: &WeakEntity<ChatView>, room: Option<f32>) -> Option<slots::Entry> {
        let theme = self.theme;
        let plan = plan_of(&setup.who, &setup.footer, self.memory.before_plan.as_deref())?;
        // The colour of a warning is for the level that asks about nothing, by the table: the words of a value that the table does not know do not colour the chip.
        let tone = if plan.level == Some(Level::Full) { ModeTone::Free } else { ModeTone::Quiet };
        let (ink, fill, hover) = mode_chip_look(tone, theme);
        // The chip of the one kind of the foot line (`field::foot_ink`) takes the ink of its button for its words and its picture, so that they light up under the pointer; the mode that
        // does what it likes has the colour of a warning of its own on a fill of it.
        let own_ink = fill.a > 0.0;
        // The picture of the chip: the level's own, or for a value the table has no level for what the agent's own card says it is (a shield, the agent's mark, or nothing).
        let mark = |before_words: bool| -> Vec<AnyElement> {
            match plan.level {
                Some(level) => {
                    let picture = if own_ink { glyph(level.picture(), crate::controls::ICON_SMALL, ink) } else { field::foot_picture(level.picture(), crate::controls::ICON_SMALL, theme) };
                    // Before the words its box has the margin that keeps them one distance from its ink, as every picture of the line has (`field::ink_margin`); alone it has none and stays in the middle of its chip.
                    let margin = if before_words { field::ink_margin(level.picture()) } else { 0.0 };
                    vec![named(div().flex_none().mr(px(margin)).child(picture), || "chat-opt-mode-mark".to_string()).into_any_element()]
                }
                // The value that the agent's option holds and its name for it; omp's approval is no option of the session, so the chip's own words stand for it.
                None => {
                    let (value, name) = setup.settings.iter().find(|setting| setting.id == plan.option).map_or((plan.current.as_str(), plan.words.as_str()), |setting| (setting.current.as_str(), setting.current_name()));
                    mode_rows::chip_lead(mode_rows::look_of(&setup.who), &plan.option, value, name, ink, theme).into_iter().collect()
                }
            }
        };
        let mut parts = mark(true);
        let words = field::foot_words(SharedString::from(plan.words.clone())).min_w_0().truncate();
        parts.push(named(if own_ink { words.text_color(ink) } else { words }, || "chat-access-words".to_string()).into_any_element());
        let tall = tall(&plan, room);
        let chip = self.setting_chip_wished(cx, at, &plan.option, parts, fill, hover, tall, menu(&plan, live.clone(), view), self.row.access_now.clone());
        let chip = named(named(chip, || "chat-access".to_string()), || "chat-opt-mode".to_string());
        // Where the bar has no room for the words of the level and has for its picture, the chip is the picture alone (`slots::compact_helps`): the same chip, the same names and the same
        // menu, and the tip says the level and what it allows, as the words did.
        let marks = mark(false);
        let compact = (!marks.is_empty()).then(|| {
            let small = self.setting_chip_wished(cx, at, &plan.option, marks, fill, hover, tall, menu(&plan, live.clone(), view), self.row.access_now.clone());
            let tip = widgets::tip_of(plan.words.clone(), plan.level.map(Level::allows), theme);
            let small = div().id(("chat-access-small", at)).flex_none().tooltip(tip).child(small);
            named(named(small, || "chat-access".to_string()), || "chat-opt-mode".to_string()).into_any_element()
        });
        // In a list among others the menu needs a name over it, as the mode's did.
        let rows = menu(&plan, live.clone(), view);
        let listed_live = live;
        let listed = move |menu: PopupMenu, window: &mut Window, cx: &mut Context<PopupMenu>| rows(menu.item(quiet_label(tr!("Access"), "chat-more-mode".to_string(), listed_live.clone())), window, cx);
        let entry = slots::Entry::new(slots::Slot::Mode, chip.into_any_element()).listed(listed);
        Some(match compact {
            Some(small) => entry.compact(small),
            None => entry,
        })
    }
}

