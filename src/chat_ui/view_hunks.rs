use super::*;
use crate::reasons::{Reason, Spot};
use gpui_kit::RenderOnce;
use std::rc::Rc;

/// The key that opens the first menu of the model from the field, as a tip says it: Command-/ on a Mac (as Cursor's does), Control-/ on a PC. No row of the key table has it (the
/// Thread's own handler reads it, `render::opens_the_models`, as it reads the plan's), and the table binds it nowhere.
pub(super) fn model_menu_key() -> &'static str {
    crate::keymap::live::chord_or("\u{2318}/", "ctrl-/")
}

/// What the chip of the model says when it is rested on: the action and its key, the name whole under it where the chip says less of it or none (`chat_options::chip_name`; the mark alone says none), and the level in the
/// agent's own words, which the bars say only as a shape: on the row of the key that goes to the next level where the agent lists levels to go through (so that the key stands by the thing it
/// changes), or as a quiet line where it has none; and then the mode where it is not the one the agent begins in. At the agent's own level, which the chip says nothing of, the key has the
/// row to itself, as it always had.
fn chip_tip(control: &chat_options::ModelControl, mark: Option<&access::Mark>, key: String, names: bool, hide: bool, theme: Theme) -> impl Fn(&mut Window, &mut App) -> gpui_kit::AnyView + 'static {
    let (rows, says) = chip_tip_lines(control, &key, crate::keymap::live::tip_keys("thread-next-thinking", "\u{2325}T"), names, hide);
    widgets::tip_stack_of(rows, says, mark.map(|mark| SharedString::from(mark.words.clone())), theme)
}

/// The rows and the quiet lines of that tip (`widgets::tip_stack_of`), given the keys that go to the next level where the agent has such keys (`next_keys`), and whether the chip says the
/// name in its own words (`names`: not the mark alone, nor the chip that the layout cuts, which say none of it or not all). The name of a model that is the person's own is a mask while the
/// window hides what is private (`hide`), here as in the chip. Where the agent lists the model under a provider the tip says it with the name, whole, whatever the chip says (`OpenCode Go \u{b7} Hy4 flash`).
pub(super) fn chip_tip_lines(control: &chat_options::ModelControl, key: &str, next_keys: Option<String>, names: bool, hide: bool) -> (Vec<widgets::TipRow>, Vec<String>) {
    let mut says = Vec::new();
    // Where another model of the agent has the name of the one in use, the chip says where it comes from after the name (`chip_route`) and the tip says all of that, as far as it is safe to say.
    let route = model_menu::chip_route(control);
    // Where the agent lists the model in use under a provider (`ModelRow::group`: the agent's own groups, or the provider that an id `provider/model` names, and nothing that a name suggests) the tip
    // says it before the name (`OpenCode Go \u{b7} Hy4 flash`), unless the name says it already or a route says where the model comes from. What is sent is the row's value, which this never touches.
    let name = control.name_in_use();
    let provider = if route.is_some() {
        None
    } else {
        control.rows.iter().find(|row| row.current).map(|row| row.group.trim()).filter(|group| !group.is_empty() && !crate::fold::lower(name).contains(&crate::fold::lower(group)))
    };
    let (shown, whole) = match &route {
        Some(route) => (format!("{} \u{b7} {}", control.chip, route.short), format!("{} \u{b7} {}", control.name_in_use(), route.whole)),
        None => (control.chip.clone(), name.to_string()),
    };
    if !names || whole != shown || provider.is_some() {
        // The name is masked as it was (by itself, so that a provider that is a known family does not make a model of the person's own look like one), and the provider goes before it only where the name is shown.
        let words = crate::privacy::chip_words(hide, control, whole);
        let masked = hide && words == crate::privacy::custom_word();
        says.push(match provider {
            Some(provider) if !masked => format!("{} \u{b7} {words}", if hide { crate::privacy::hide_emails(provider) } else { std::borrow::Cow::Borrowed(provider) }),
            _ => words,
        });
    }
    let mut rows = vec![(SharedString::from(tr!("Switch model")), Some(SharedString::from(key.to_string())))];
    // The words of a switch (`Thinking off`) stand alone; a level is said under the name of the option that it is a level of (`Effort: High`).
    let level = level_words(control).map(|level| if level.starts_with("Thinking ") { level } else { format!("{}: {}", control.levels_title, level) });
    let cycles = control.levels_id.is_some() && control.levels.len() > 1 && control.forced.is_none();
    match (level, next_keys.filter(|_| cycles)) {
        (Some(level), Some(keys)) => rows.push((SharedString::from(level), Some(SharedString::from(keys)))),
        (Some(level), None) => says.push(level),
        (None, Some(keys)) => rows.push((SharedString::from(tr!("Next level")), Some(SharedString::from(keys)))),
        (None, None) => {}
    }
    (rows, says)
}

/// What an undo of a turn is about (`ChatView::turn_hunks_to_put_back`): the folder of the Thread; the hunks to put back, each with the words of its tool; where in the last part each of those stands; and every hunk of the turn
/// that is the person's, as (tool id, hunk, row).
pub(super) type TurnHunks = (PathBuf, Vec<(Option<String>, chat_tools::ToolHunk)>, Vec<usize>, Vec<(String, usize, usize)>);

/// The marks of the hunks that were kept or put back (`ChatView::hunk_states`, by the id of the tool, or by its row where it has none) once the list is cut before the row `keep`
/// (a rewind): the marks of the tools in the rows that are cut go, and those of the rows that stay are as they were. A tool that has no id is known by its row, so its mark would be
/// inherited by whatever tool stands in that row after the rewind.
pub(super) fn marks_before(states: &mut HashMap<(String, usize), chat_tools::HunkState>, items: &[Item], keep: usize) {
    let known = |at: usize, item: &Item| match item {
        Item::Tool(tool) => Some(if tool.id.is_empty() { at.to_string() } else { tool.id.clone() }),
        _ => None,
    };
    // A tool that has a row before the cut stays, whatever its id says of the rows after it.
    let stays: std::collections::HashSet<String> = items.iter().enumerate().take(keep).filter_map(|(at, item)| known(at, item)).collect();
    let cut: std::collections::HashSet<String> = items.iter().enumerate().skip(keep).filter_map(|(at, item)| known(at, item)).filter(|id| !stays.contains(id)).collect();
    states.retain(|(id, _), _| !cut.contains(id));
}

/// A chip that opens a menu of its own, with the tooltip of the control that keeps out of that menu's way (`widgets::TipGate`): what it says is not drawn over the menu that it opened,
/// nor at the place where the pointer was pressed. The model's chip is no `widgets::ListButton` (its menu is a `ModelMenuButton`), so it asks for the gate itself and is told by the Thread
/// whether a menu of the footer is open (`placing.menu`).
#[derive(IntoElement)]
struct TippedChip {
    id: gpui_kit::ElementId,
    open: bool,
    tip: TipMaker,
    chip: AnyElement,
}

/// What makes the view of a tip when the pointer rests on its control.
type TipMaker = Rc<dyn Fn(&mut Window, &mut App) -> gpui_kit::AnyView>;

impl RenderOnce for TippedChip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let gate = widgets::gate_of(self.id.clone(), window, cx);
        let mut now = gate.get();
        now.seen_open(self.open, widgets::pointer(window));
        gate.set(now);
        // The card stands over the chip, centred on it, whatever the width of the window: the chip is at the right of the field, and a card that is taller than a line would otherwise stand at its
        // left, over the words that are being written, as soon as the chip is narrow enough to have its middle in the last quarter of the window.
        let anchor = widgets::Anchor::default().beside(widgets::TipSide::Above);
        anchor.gated(&gate);
        let tip = self.tip;
        let mut frame = div().id(self.id).flex_none().max_w_full();
        anchor.hang(frame.interactivity(), move |window, cx| tip(window, cx));
        frame.child(self.chip).child(anchor.mark())
    }
}

/// How the chip of the model is made: whole (its mark, its name, how much it thinks and the caret of the menu it opens); with its mark and its name only, which is what the card gives up
/// first where the room is short, the bars and the caret together (`slots::Form::Name`, and the way of the stacked bar, `slots::plan_with_bare`); with its mark alone (`slots::Form::Mark`);
/// whole with the name as the row has room for it (`slots::Form::Full`); and with its mark and its name alone, the name whole as far as the agent says it, for the row that has less room than
/// the short chip needs and cuts it (`slots::Entry::cut`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Chip {
    Whole,
    Name,
    Mark,
    Full,
    Cut,
}

impl ChatView {
    /// Where an ask was answered from, when it was not here (the rail): its line says so.
    pub(super) fn answered_from(&self, ask: u64, cx: &App) -> Option<String> {
        self.terminal.read(cx).chat().and_then(|log| log.answered_from_of(ask)).map(str::to_string)
    }

    /// Changes a setting of the session: the agent is asked, and what it says is what it is. Where the agent was told, the Thread keeps a quiet note of the change
    /// in the words of the typed commands (`called`: what the value is of and the title it has in the menu; none for a setting that the Thread does not say).
    pub(super) fn set(&mut self, id: String, value: String, called: Option<chat::setting_notes::Called>, cx: &mut Context<Self>) {
        self.change(&id, &value, called.as_ref(), false, cx);
    }

    /// The agent is told that the setting `id` is to be `value`, and the Thread says so (`ChatLog::note_setting`) where the agent was told: whether it was. Where it
    /// could not be told, `tell` has said why and nothing is written. `typed` is a command, which answers for the value in use too; a press on a lit row does not.
    pub(super) fn change(&mut self, id: &str, value: &str, called: Option<&chat::setting_notes::Called>, typed: bool, cx: &mut Context<Self>) -> bool {
        // omp's approval mode is a setting of omp's own config and no option of the session: it is written there, and the Thread says it when that is done (`omp_approval`).
        if id == omp_approval::ID {
            return self.approval_pick(value, cx);
        }
        // A level that the agent's own settings force is not asked for: the agent would take no notice (`vendors::forced_effort`), and the menu says why it has no slider.
        // A command that was typed says so in a plain note, and nothing is sent.
        if let Some(forced) = self.forced_level_of(id, cx) {
            if typed {
                let words = tr_f!("The level stays at {}. {}.", forced.name, forced.words);
                self.terminal.update(cx, |terminal, cx| terminal.note_plainly(&words, cx));
            }
            return false;
        }
        // What the setting was when it was asked, as the agent last said it: the engine tells its settings at once, so it is read before.
        let before = self.terminal.read(cx).chat().and_then(|log| log.setting_value(id).map(str::to_string));
        if !self.tell(&chat::Input::Set { id: id.to_string(), value: value.to_string() }, cx) {
            return false;
        }
        self.keep_the_level_picked(id, value, cx);
        let routed = called.and_then(|called| self.called_with_route(id, value, called, cx));
        let Some(called) = routed.as_ref().or(called) else { return true };
        let noted = self.terminal.update(cx, |terminal, cx| terminal.chat_note_setting(id, value, called, before.as_deref(), typed, cx));
        if noted == chat::setting_notes::Noted::TookAway {
            self.retracted += 1;
        }
        self.sync(cx);
        // What `sync` did not use (it went another way) is not kept for a later look, which could take a loss of rows for this one.
        self.retracted = 0;
        if noted == chat::setting_notes::Noted::Added {
            self.list.update(cx, |list, cx| list.scroll_to_end(cx));
        }
        true
    }

    /// The note of a model that is picked, with where it comes from after its name (`GPT-5 · Azure OpenAI`) where another model of the agent has that name, as the chip says it once the model is in use. Without
    /// it the Thread would say `Model set to GPT-5.` for either of the two, and a switch from one to the other would leave a line that is the same as the one before it. None for a model that has no twin
    /// and for every other setting, which are called as they were.
    fn called_with_route(&self, id: &str, value: &str, called: &chat::setting_notes::Called, cx: &App) -> Option<chat::setting_notes::Called> {
        if called.what != chat::setting_notes::WHAT_MODEL {
            return None;
        }
        let control = self.setup(cx).footer.model.filter(|control| control.id == id)?;
        let route = model_menu::chip_route_for(&control.rows, value)?;
        Some(chat::setting_notes::Called { what: called.what, title: format!("{} \u{b7} {}", called.title, route.short) })
    }

    /// The person picked `value` for the option `id`: where that is the agent's levels of effort, the level is kept for the agent, and its next Thread starts at it (`small_jobs::picked`).
    /// Only a pick by hand comes here (a menu, the slider, a key or a typed command), never what the agent says back.
    fn keep_the_level_picked(&self, id: &str, value: &str, cx: &App) {
        let Some(log) = self.terminal.read(cx).chat() else { return };
        if !crate::small_jobs::levels_in(&log.settings).is_some_and(|levels| levels.id == id) {
            return;
        }
        if let Some(card) = crate::vendors::by_name(&log.who) {
            crate::small_jobs::level_picked(card.spec().key, value);
        }
    }

    /// The level that the agent's own settings force on this Thread, where `id` is the option of it (`chat_options::footer_in`): none for any other option and for a Thread whose
    /// agent has nothing forced.
    fn forced_level_of(&self, id: &str, cx: &App) -> Option<chat_options::ForcedLevel> {
        let log = self.terminal.read(cx).chat()?;
        chat_options::footer_in(&log.who, &log.settings, log.folder_text_here(self.agent_is_here()).as_deref()).model?.forced.filter(|forced| forced.id == id)
    }

    // ---- what can be changed

    /// The chips of the settings, as the controls of the bar under the field (see `slots`), in the order that the bar draws them: the
    /// model, which is ONE chip with how much it thinks inside it (`Claude Sonnet 4.5 High`, the last word dimmer) and one menu for both
    /// and, below a second hairline of that menu, everything else that the agent is set to (`calm`); then, only where the rule says the bar
    /// has them (`calm::plan`: at rest the bar shows what the person DOES, and what the agent is set to only when it is not the usual): how
    /// much of the agent's plan is left where it is nearly gone (`left_entry`, which is no setting and opens the card of the plan's limits: the bar drops it
    /// first where the room is short), how freely the agent acts where it has a mode (`access`), and any other setting that is not as it is by
    /// default, one chip each. All chips are one family (`setting_chip`). What there is to show and in what words is
    /// `chat_options::footer`'s to say: this draws it. A chip opens the menu of its setting, and where the bar has no room for the chip, the
    /// overflow lists that same menu (the model is never left out, so it has no listing).
    #[cfg(test)]
    pub(super) fn settings_row(&self, cx: &mut Context<Self>) -> Option<Vec<slots::Entry>> {
        if !self.terminal.read(cx).chat().is_some_and(|log| log.ready && !log.over) {
            return None;
        }
        let frame = self.footer_frame(cx);
        let mut entries: Vec<slots::Entry> = self.model_entry(cx, &frame.setup, &frame.extras).into_iter().collect();
        entries.extend(self.settings_entries(cx, &frame.setup, &frame.calm).unwrap_or_default());
        (!entries.is_empty()).then_some(entries)
    }

    /// The chip of the model for the card's row (the owner's A910, way C: it stands between the words and the voice): ONE chip with how much it thinks inside it, in the four
    /// ways the card needs it (`slots::Form` and the old `plan_with_bare`): whole, without the level, with its mark and its level only, and with its mark alone. None where the
    /// agent says nothing of its model.
    pub(super) fn model_entry(&self, cx: &mut Context<Self>, setup: &calm_rows::Setup, extras: &Rc<Vec<model_menu::Extra>>) -> Option<slots::Entry> {
        let control = setup.footer.model.as_ref()?;
        let (live, view) = (self.card_theme.clone(), cx.entity().downgrade());
        let at = setup.settings.iter().position(|setting| setting.id == control.id).unwrap_or(setup.settings.len());
        // Command-. asked for the menu of the access, which is the row `Mode` of this chip's first menu: the chip opens that menu as Command-/ does, with the list of the mode open (`mode_list`).
        // A Thread whose agent has no mode has none to open, and the ask dies with this frame (`serve_key_asks`).
        if self.row.access_now.replace(false) && setup.footer.mode.is_some() {
            self.row.model_by_key.set(true);
            self.row.mode_list.set(true);
            self.want_model_menu();
        }
        self.model_list_seen(cx, control);
        // The chip says the model and, after it, in bars, how much it thinks, and ends in the caret that says it opens a menu. Where the room is short it says less: the card asks for the mark and
        // the name without the bars and without the caret (a model that says no level has the caret to give up too), then for the mark alone (`slots::one_row`), and the bar of the stacked card for
        // the name without them (`slots::plan_with_bare`).
        let mark = setup.mark();
        let whole = self.model_chip(cx, control, at, Chip::Whole, extras, mark.as_ref(), &live, &view);
        let entry = slots::Entry::new(slots::Slot::Model, whole).without_effort(self.model_chip(cx, control, at, Chip::Name, extras, mark.as_ref(), &live, &view));
        let name_chip = Some(self.model_chip(cx, control, at, Chip::Name, extras, mark.as_ref(), &live, &view));
        // A model whose name is longer than the chip says it has a chip of its own for the row that has room for the name (`chat_options::CHIP_ROOM`): the bar cuts it by the room.
        let full = control.chip_with_room().map(|_| self.model_chip(cx, control, at, Chip::Full, extras, mark.as_ref(), &live, &view));
        let cut = self.model_chip(cx, control, at, Chip::Cut, extras, mark.as_ref(), &live, &view);
        Some(entry.shorter(name_chip, self.model_chip(cx, control, at, Chip::Mark, extras, mark.as_ref(), &live, &view)).with_room(full).with_cut(cut))
    }

    /// The controls of the card's row that the rule says (`calm`) for what the Thread is now (`setup`): how freely the agent acts, the plan that is left where it is nearly gone, and
    /// any other setting that is not as it is by default. The model is no part of it (`model_entry`).
    pub(super) fn settings_entries(&self, cx: &mut Context<Self>, setup: &calm_rows::Setup, calm: &calm::Calm) -> Option<Vec<slots::Entry>> {
        let theme = self.theme;
        let live = self.card_theme.clone();
        let (settings, footer) = (&setup.settings, &setup.footer);
        let view = cx.entity().downgrade();
        let bare = theme.pill_hover.opacity(0.0);
        // How wide the list of a chip may be in this pane (a pane under 300 points: `model_menu::room_of`, `cards::menu_room`), for the plan of its height.
        let room = model_menu::room_of(self.rest.marks.pane_span());
        // What a chip is known by to the window is the place of its setting among the others, told by the id that the agent gave it.
        let at_of = |id: &str| settings.iter().position(|setting| setting.id == id).unwrap_or(settings.len());
        let mut entries = Vec::new();
        // How much of the plan is left, after the model, where the agent has told and the rule has it in the bar (nearly gone).
        if calm.has(slots::Slot::Left)
            && let Some(left) = &setup.left
        {
            entries.push(self.left_entry(cx, settings.len() + 1, left, live.clone()));
        }
        for (place, control) in footer.others.iter().enumerate() {
            let Some(words) = &control.chip else {
                // The option is as it is by default. Where the model's menu holds it (below its second hairline, or as Fast mode in its list)
                // the bar says nothing of it and the three dots have none of it; where there is no such menu the list behind the three dots
                // has it, in the agent's order among the others that are shown.
                if calm.has(slots::Slot::Menu(place)) {
                    entries.push(slots::Entry::new(slots::Slot::Menu(place), div().into_any_element()).listed(other_menu(control, live.clone(), &view)));
                }
                continue;
            };
            let mut parts = Vec::new();
            if control.marked {
                parts.push(chip_mark(&control.id, theme).into_any_element());
            }
            parts.push(chip_words(SharedString::from(words.clone())).text_color(theme.text_dim).into_any_element());
            let chip = self.setting_chip(
                cx,
                at_of(&control.id),
                &control.id,
                parts,
                bare,
                theme.pill_hover,
                newroom::menus::other(control, room),
                other_menu(control, live.clone(), &view),
            );
            entries.push(slots::Entry::new(slots::Slot::Other(place), chip.into_any_element()).listed(other_menu(control, live.clone(), &view)));
        }
        if entries.is_empty() {
            return None;
        }
        Some(entries)
    }

    /// Whether the chip of the model in the foot opens the first menu (`model_menu::Opens::Menu`): the agent is up and has a chip, and has more to choose
    /// among than one list (the rows of the model's parts) or something else that it is set to (the rows below the second hairline). It looks at what the bar
    /// is made of (`setup`, the rule of the bar, the rows of the menu) and draws nothing, so that the window can ask it for the head of the pane at each of its
    /// own frames; the rows below the hairline are only counted, and the breakdown of the context, which nothing says here, is not summed.
    pub fn foot_opens_a_menu(&self, cx: &App) -> bool {
        let setup = self.setup_for_count(cx);
        let Some(control) = &setup.footer.model else { return false };
        let facts = setup.facts();
        let calm = calm::plan(&facts);
        let extras = calm_rows::rows(&calm, &facts, &self.card_theme, &WeakEntity::new_invalid());
        // The line that says a level that the agent's own settings force (`model_menu::quiet_line`) is a thing for the first menu to say, as a row below the hairline is.
        let own = model_menu::opens_with(&model_menu::rows(control), extras.len() + usize::from(control.forced.is_some()));
        // An agent with one list has the first menu as well where more than one agent is ready (`chip_opens`): what its button last found is the memo's.
        let tabbed = self.agents_source().and(self.placing.tabbed.get().map(|(_, tabbed)| tabbed));
        matches!(model_menu::opens_in_thread(own, tabbed, false), model_menu::Opens::Menu)
    }

    /// Whether the foot of this Thread has the row `Agent` at the head of the first menu of the model's chip: the window says that the Thread can be
    /// switched from here (`set_agents_source` gives a list now), and the chip opens that menu (`foot_opens_a_menu`). Only the tests ask it this way:
    /// the window cannot, for its source reads the window, which is being drawn when the head asks; the window asks `is_switchable_thread` itself
    /// (`Workspace::foot_has_agent_row`, the same two facts).
    #[cfg(test)]
    pub fn foot_has_agent_row(&self, cx: &App) -> bool {
        self.agents_source().is_some_and(|source| source(cx).is_some()) && self.foot_opens_a_menu(cx)
    }

    /// The chip of the model: the agent's mark, the model's name and, after it and dimmer, with no dot between, how much it thinks
    /// (`form`: the card asks for the chip with less where the room is short, `Chip`). What it opens is for `model_menu::opens` to
    /// say: nothing (a label), the one list that the agent has to show, or the first menu with a row for each of the parts.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn model_chip(
        &self,
        cx: &mut Context<Self>,
        control: &chat_options::ModelControl,
        at: usize,
        form: Chip,
        extras: &Rc<Vec<model_menu::Extra>>,
        mark: Option<&access::Mark>,
        live: &LiveTheme,
        view: &WeakEntity<ChatView>,
    ) -> AnyElement {
        let theme = self.theme;
        let bare = theme.pill_hover.opacity(0.0);
        // A menu that was asked for by its key and has been dismissed since is asked for no more.
        if self.placing.wish.get() == agent_tabs::Wish::Idle {
            self.row.model_by_key.set(false);
        }
        // The three inks of the chip are quieter while the agent works, as Cursor's follow-up input draws them (`field::working`); the chevron is the button's own foreground,
        // which the button reads from the row for as long as this chip is made.
        let inks = field::working::chip_inks(theme, self.field_working(cx));
        self.row.caret.set(Some(inks.caret));
        // An agent that says nothing of its models has itself to show in this chip: it is named as the model all the same.
        let id = if control.id.is_empty() { "model" } else { control.id.as_str() };
        let mut parts = vec![widgets::disc(14.0, crate::mark::auto_rgb(&control.mark), agent_face(&control.mark), None, theme).into_any_element()];
        // The mark alone says no name; every other form does, and the sign of how much it thinks is the first thing that the card gives up where the room is short (`Form::Name`).
        if form != Chip::Mark {
            // A name that the layout is to cut (the row's room for it, `Full`, or what is left of the row, `Cut`) is given whole and the layout cuts it: in its middle where it is an id, so that its end, which
            // tells it from the others, stays, and at its end where it is a shorter name (`chat_options::cut_in_middle`). The short chip is cut by a count of letters, and in its middle (`chat_options::chip_name`).
            let words = if matches!(form, Chip::Full | Chip::Cut) { control.chip_with_room().unwrap_or_else(|| control.chip.clone()) } else { control.chip.clone() };
            // A model whose name another model of the agent has too says where it comes from after its name, so that the chip tells which of the two the Thread runs on.
            let route = model_menu::chip_route(control);
            let joined = match &route {
                Some(route) => format!("{words} \u{b7} {}", route.short),
                None => words.clone(),
            };
            // The name of a model that is the person's own is a mask while the window hides what is private (`hide_private`, the app's word).
            let shown = crate::privacy::chip_words(crate::privacy::hidden(cx), control, joined.clone());
            let name = match route.as_ref().filter(|_| shown == joined) {
                // Where the room is short the name gives way first and the route that tells the model from its twin stays (`routed_words`).
                Some(route) => routed_words(words, &route.short),
                // Words that end in a route (a mask that hides the name does not leave the route apart) are cut in their middle, so that the end that tells the model from its twin stays where the room is short.
                None if route.is_some() || chat_options::cut_in_middle(&shown) => chip_words(shown).text_ellipsis_middle(),
                None => chip_words(shown),
            };
            let name = name.text_color(inks.name);
            // The name is words in the text of the look, as the words of an answer are: the sheet that edits a look is told so where it is pressed, and does not take it for the ground behind it.
            let name = name.children(crate::window_spots::mark(crate::theme::custom::spots::Owner::TEXT));
            parts.push(named(name, || "chat-model-name".to_string()).into_any_element());
        }
        if matches!(form, Chip::Whole | Chip::Full) {
            match effort_card::sign_of(control) {
                effort_card::Sign::Nothing => {}
                // Levels that make no track (a switch, two of them) have no bars to be lit: the chip says the agent's word, as it always did.
                effort_card::Sign::Word(level) => {
                    let level = field::lifted(SharedString::from(level), META).flex_none().text_color(inks.effort);
                    parts.push(named(level, || "chat-model-level".to_string()).into_any_element());
                }
                effort_card::Sign::Bars(bars) => {
                    // The quiet ink while the level is where the agent usually works, the ink of the name once it was moved away from there.
                    let bars = effort_card::bars_element(bars, if bars.away { inks.name } else { inks.effort });
                    parts.push(named(bars, || "chat-model-level".to_string()).into_any_element());
                }
            }
        }
        // The mode, while it is not the one the agent begins in: a quiet mark after the words, in every form of the chip, since it is the one thing of the mode that the bar says.
        if let Some(mark) = mark {
            parts.push(access::mark_element(mark, theme));
        }
        // The caret says the chip opens a menu, and it is the first thing but the bars that the chip gives up where the room is short (Cursor's trigger drops its chevron in a narrow composer).
        let (mark_only, caret) = (form == Chip::Mark, matches!(form, Chip::Whole | Chip::Full));
        let rows = model_menu::rows(control);
        // Where the window can switch the agent of the Thread, a first menu has the row `Agent` at its head, or the row of tabs where more than one agent is ready. An agent that has only one
        // list to show keeps the chip that opens that list at once where it is the only one that is ready (the way a model is chosen in two presses; the door of its agent is then the name in
        // the head and the row over the field of an empty Thread), and has the first menu with its tabs, as every agent has, where more are (`chip_opens`).
        let opens = self.chip_opens(model_menu::opens_with(&rows, extras.len() + usize::from(control.forced.is_some())), view, cx);
        let agents = self.agents_source().filter(|_| matches!(opens, model_menu::Opens::Menu));
        let chip = match opens {
            // Nothing to choose from and nothing else that the agent is set to: the name of the agent is a label, with no caret and no menu
            // (to go on with another agent is the door at its name in the head).
            model_menu::Opens::Nothing => self.badge_chip(cx, at, id, parts, mark_only),
            model_menu::Opens::List(part) => {
                self.setting_chip_as(cx, at, id, parts, bare, theme.pill_hover, newroom::menus::list(part, control), model_menu::chip_list_menu(part, control, live.clone(), view), mark_only, caret)
            }
            model_menu::Opens::Menu => {
                let button = self.chip_button_as(cx, at, id, parts, bare, theme.pill_hover, mark_only, caret);
                let told = view.clone();
                // How tall the menu will be is said by its plan, and where it opens by what room the chip has (`newroom::menu_place_of`). The list of a menu with its row of tabs gives
                // rows up before the menu gives up its place over the chip (`menu_fit`).
                let (way, rows, tall) = if agents.is_some() && self.menu_tabbed() {
                    // The menu is as tall as the Thread's own tab is (`own` rows, its agent's list) and the tab of another agent that lists more grows it, up to the rows that the window leaves over the chip
                    // (`agent_tabs::GROW_ROWS` at the most): the place is asked for that tallest state (`menu_fit` over `least..=most`), and the height that the menu is held to is the own tab's.
                    let (least, own) = (agent_tabs::LEAST_ROWS, agent_tabs::list_rows(control));
                    let most = agent_tabs::GROW_ROWS.max(own);
                    // The tabs of the other agents have a foot of their own now (`model_menu::next_foot`), and the menu is planned for the tallest of them, so that none is cut off or moves the chip's menu.
                    let others = self.other_feet(cx);
                    let below = self.below_of(extras, effort_card::takes_a_card(control) || others.iter().any(|(foot, _)| effort_card::takes_a_card(foot)));
                    let tallest = |rows: usize| others.iter().fold(newroom::menus::first_tabbed_below(control, below, rows), |tall, (foot, quiet)| tall.max(newroom::menus::first_tabbed(foot, *quiet, rows)));
                    let (way, rows, _) = self.menu_fit(at, least..=most, tallest);
                    // A window with no place for the menu over its chip or under it, whatever its rows, gives the lists no more than the own tab has, as it always did (the clamp that follows holds to the room).
                    let (way, rows, _) = if way == newroom::MenuPlace::Glide && rows > own { self.menu_fit(at, least..=own.max(least), tallest) } else { (way, rows, 0.0) };
                    (way, Some(rows), tallest(rows.min(own.max(least))))
                } else {
                    let tall = newroom::menus::first_below(control, self.below_of(extras, effort_card::takes_a_card(control)), agents.is_some());
                    (self.menu_way(at, tall), None, tall)
                };
                // A menu that has no place over its chip or under it is clamped to the room there is, and the field stays (`menu_clamped`).
                let (way, limit) = self.menu_clamped(at, way, tall);
                // The chip is inside the card of the field, and the menu clears the card's edge, not the chip's (`newroom::model_menu_gap`).
                let menu = model_menu::ModelMenuButton::new(("model-menu", at), button, way.anchor(), control, extras.clone(), live.clone(), view)
                    .gap(newroom::model_menu_gap(way, self.row.shape, self.card_now()))
                    .agents(agents)
                    .list_rows(rows)
                    .tabbed_in(self.placing.tabbed.clone(), self.placing.others.clone())
                    .wish_in(self.placing.wish.clone(), self.has_draft(cx) && !self.row.model_by_key.get())
                    .mode_list_in(self.row.mode_list.clone())
                    .on_open_change(move |open, _, cx| {
                        told.update(cx, |this, cx| this.menu_changed(*open, at, way, tall, rows, limit, cx)).ok();
                    });
                self.chip_frame(id, menu)
            }
        };
        self.row.caret.set(None);
        // A press on the chip does not move the keyboard to the chip: the menu opens over what had it (the field of a draft that is being written, with its caret and its selection) and gives it
        // back there when it is done, where a press that took the keyboard first made the menu give it back to the chip. Tab still stops on the chip, and Return on it opens the menu.
        let chip = chip.capture_any_mouse_down(|_, window, _| window.prevent_default());
        // The model is also the picker of the model: the name that the card's control has in words that do not depend on how an agent
        // calls its settings.
        let chip = named(chip, || "chat-model-picker".to_string()).into_any_element();
        // The chip that opens the first menu says what it is and the key that opens that menu from the field (the owner's A959, P4), as long as the menu is shut: the other chips of the
        // card say nothing (their menus have the name of the setting at the head), and a chip that opens one list has no such key (`ask_model_menu_by_key` wishes the first menu).
        if !matches!(opens, model_menu::Opens::Menu) {
            return chip;
        }
        // A menu of the footer is open (the Thread is told by every chip's button, `menu_changed`): none of the tips of the foot is drawn over it.
        let open = self.placing.menu;
        // The tip says the name whole where the chip says less of it or none, the level in words, and the keys; a chip that wears the mark of the mode says the mode under them.
        let hide = crate::privacy::hidden(cx);
        let tip: TipMaker = Rc::new(chip_tip(control, mark, model_menu_key().to_string(), !matches!(form, Chip::Mark | Chip::Cut), hide, theme));
        TippedChip { id: ("model-tip", at).into(), open, tip, chip }.into_any_element()
    }

    /// What the first menu has below its second hairline, for its plan: the ordinary rows, and the fixed row (Fast mode, the access, the door to the settings) as tall as it is in the panel that the menu
    /// is drawn in (`model_menu::panel_width`, where `card` says that the panel is as wide as the block of the levels needs).
    fn below_of(&self, extras: &[model_menu::Extra], card: bool) -> newroom::menus::Below {
        let panel = model_menu::panel_width(card, model_menu::room_of(self.rest.marks.pane_span()));
        newroom::menus::Below { rows: model_menu::ordinary(extras), fixed: model_menu::fixed_height(extras, panel) }
    }

    /// What the model's chip opens in this Thread (his A994, b2224, b2257 and b2320): `own` is what the agent's rows say (`model_menu::opens_with`), and where the window can switch the agent
    /// and more than one agent is ready the chip is the first menu with its row of tabs for an agent that has one list, and for one that has nothing to choose while the window wishes the
    /// first menu opened (`want_model_menu`: a switch asks it for every agent), a list or a label again once it is shut (`model_menu::opens_in_thread`). Whether there are tabs is what the
    /// button of a chip that is the first menu found when it was drawn; a chip that is not one cannot be asked, and the Thread's own draw cannot read the list of agents, so the answer is
    /// asked for after the draw (`refresh_tabbed`, deferred) and the chip is as it is on its own until it comes, which draws the Thread again.
    fn chip_opens(&self, own: model_menu::Opens, view: &WeakEntity<ChatView>, cx: &mut Context<Self>) -> model_menu::Opens {
        if matches!(own, model_menu::Opens::Menu) {
            return own;
        }
        let Some(source) = self.agents_source() else { return own };
        let memo = self.placing.tabbed.clone();
        if memo.get().is_none_or(|(at, _)| at.elapsed() >= newroom::TABS_KEEP) {
            let (asked, others, view) = (memo.clone(), self.placing.others.clone(), view.clone());
            cx.defer(move |cx| model_menu::refresh_tabbed(&asked, &others, &source, &view, cx));
        }
        let tabbed = memo.get().map(|(_, tabbed)| tabbed);
        // A wish that cannot be served is let go here, as the button lets it go when it is drawn: the person has begun to write (a menu would take what they type), or it is old.
        let wish = self.placing.wish.get();
        let typing = self.has_draft(cx) && !self.row.model_by_key.get();
        let kept = wish.at_draw(std::time::Instant::now(), typing).0;
        if wish != agent_tabs::Wish::Idle && (kept == agent_tabs::Wish::Idle || (wish == agent_tabs::Wish::Open && tabbed != Some(true))) {
            self.placing.wish.set(agent_tabs::Wish::Idle);
        }
        let wished = !matches!(self.placing.wish.get(), agent_tabs::Wish::Idle);
        model_menu::opens_in_thread(own, tabbed, wished)
    }

    /// The first menu of the model, asked for by its key from where the words are written (`opens_the_models`): the chip opens it at its next draw, as a press on it does, and it is
    /// not taken back for what is written in the field. A Thread whose chip does not open that menu (a label, or one list where one agent only is ready) has nothing to open. The palette's
    /// row `Change model, effort or mode` asks it the same way, and only over a Thread whose chip does (`foot_opens_a_menu`).
    pub fn ask_model_menu_by_key(&mut self, cx: &mut Context<Self>) {
        if !self.foot_opens_a_menu(cx) {
            self.quiet_once(Reason::NoModelMenu.at(Spot::Note), cx);
            return;
        }
        self.row.model_by_key.set(true);
        self.want_model_menu();
        cx.notify();
    }

    /// The button of a chip of a setting: what it shows (`parts`), in the fill it has and the fill it has when it is pointed at. It has a
    /// caret always: that is what says it is a menu. No tip on it: it would be drawn over the menu, which has the name of the setting at
    /// its head.
    fn chip_button(&self, cx: &mut Context<Self>, at: usize, id: &str, parts: Vec<AnyElement>, fill: gpui_kit::Hsla, hover: gpui_kit::Hsla) -> Button {
        self.chip_button_as(cx, at, id, parts, fill, hover, false, true)
    }

    /// `chip_button`, as the mark alone where `mark_only` (the room at its sides that makes it as wide as it is high, `field::mark_chip_side`), and without its caret where `caret` is not
    /// said: the model's chip that says less where the room is short (`Chip`).
    #[allow(clippy::too_many_arguments)]
    fn chip_button_as(&self, cx: &mut Context<Self>, at: usize, id: &str, parts: Vec<AnyElement>, fill: gpui_kit::Hsla, hover: gpui_kit::Hsla, mark_only: bool, caret: bool) -> Button {
        let theme = self.theme;
        // Every chip is a control of the card's row, 24 high as the controls beside it. The chevron and whatever has no ink of its own are drawn in the quiet words' ink, or in the one that the
        // model's chip has asked for while it is made (`model_chip`).
        let look = ButtonCustomVariant::new(cx).color(fill).foreground(self.row.caret.get().unwrap_or_else(|| dim(theme))).hover(hover).active(crate::design::press(&theme));
        Button::new(("setting", at))
            .custom(look)
            .compact()
            .with_size(Size::XSmall)
            .h(px(slots::HEIGHT))
            .px(px(field::chip_side(slots::HEIGHT, mark_only)))
            .shaped(field::chip_form())
            .text_size(px(META))
            .dropdown_caret(caret)
            .tab_stop(true)
            .key_context(crate::controls::stop_context(format!("chat-setting-{id}")))
            .children(parts)
    }

    /// What every chip of a setting is wrapped in: as wide as what it shows, known as `chat-setting-{id}`.
    fn chip_frame(&self, id: &str, chip: impl IntoElement) -> Div {
        let id = id.to_string();
        named(div().flex_none().max_w_full().child(chip), move || format!("chat-setting-{id}"))
    }

    /// A chip of a setting: what it shows (`parts`), in the fill it has and the fill it has when it is pointed at, that opens `menu` and is
    /// known as `chat-setting-{id}`. It has a caret always: that is what says it is a menu. No tip on it: it would be drawn over the menu,
    /// which has the name of the setting at its head. The chip is as wide as what it shows, whatever the pane: it is never made narrower
    /// to fit (a lint of the layout reads a chip that is narrower than its words as squeezed), and the bar it is in leaves it behind its
    /// overflow instead (`slots`). Only the chip of the model that is wider than the whole row is cut, with an ellipsis (`chip_words`), so
    /// that it cannot push the send out of the card.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn setting_chip(
        &self,
        cx: &mut Context<Self>,
        at: usize,
        id: &str,
        parts: Vec<AnyElement>,
        fill: gpui_kit::Hsla,
        hover: gpui_kit::Hsla,
        tall: f32,
        menu: impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static,
    ) -> Div {
        self.setting_chip_as(cx, at, id, parts, fill, hover, tall, menu, false, true)
    }

    /// `setting_chip`, as the mark alone where `mark_only` and without its caret where `caret` is not said (the model's chip when the card needs the room for the words).
    #[allow(clippy::too_many_arguments)]
    fn setting_chip_as(
        &self,
        cx: &mut Context<Self>,
        at: usize,
        id: &str,
        parts: Vec<AnyElement>,
        fill: gpui_kit::Hsla,
        hover: gpui_kit::Hsla,
        tall: f32,
        menu: impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static,
        mark_only: bool,
        caret: bool,
    ) -> Div {
        self.framed_chip(cx, at, id, parts, fill, hover, tall, menu, mark_only, caret)
    }

    /// The chip of a setting and its drop-down: what `setting_chip` makes.
    #[allow(clippy::too_many_arguments)]
    fn framed_chip(
        &self,
        cx: &mut Context<Self>,
        at: usize,
        id: &str,
        parts: Vec<AnyElement>,
        fill: gpui_kit::Hsla,
        hover: gpui_kit::Hsla,
        tall: f32,
        menu: impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static,
        mark_only: bool,
        caret: bool,
    ) -> Div {
        let button = self.chip_button_as(cx, at, id, parts, fill, hover, mark_only, caret);
        // The field of an empty Thread stands in the middle of the pane, and an open menu is told to it (`newroom`): `tall` is how tall the menu is
        // by its plan (`newroom::menus`), and where it opens is what `menu_way` says of the room over the chip and under it. A menu that has a
        // place leaves the field where it is; one that has none is held to the room there is and scrolls where the room is a row or two short (`menu_clamped`, the owner's A984a), and only
        // one that is far taller than the room brings the field down, as a list of offers does.
        let view = cx.entity().downgrade();
        let (way, limit) = self.menu_clamped(at, self.menu_way(at, tall), tall);
        // Every chip is inside the card of the field, and its list clears the card's edge, as the first menu of the model does (`newroom::model_menu_gap`).
        let gap = Some(newroom::model_menu_gap(way, self.row.shape, self.card_now()));
        let chip = button.dropdown_framed(way.anchor(), menu).gap(gap).on_open_change(move |open, _, cx| {
            view.update(cx, |this, cx| this.menu_changed(*open, at, way, tall, None, limit, cx)).ok();
        });
        self.chip_frame(id, chip)
    }

    /// The chip after the model that says how much of the plan is left (`chip`, what the agent has told): its words and a caret, and a press opens the card of what the agent told
    /// (`calm_rows::left_menu`, `controls::limits_card`: its mark and name, when it told, and a block for each window). A control of the bar like the others, but the first to go where the
    /// room is short, and it has no place behind the overflow (`slots::plan`). It is in the bar only where the plan is nearly gone (`calm::plan`); the words of it at any other time are a
    /// row of the model's menu, and that row opens the same card beside it. `at` is the place that tells it from the other chips (the window knows an open menu by it).
    pub(super) fn left_entry(&self, cx: &mut Context<Self>, at: usize, chip: &LeftChip, live: LiveTheme) -> slots::Entry {
        let theme = self.theme;
        let (ink, fill) = left_chip_look(chip.danger, theme);
        // The one recipe: the wash over the chip's own fill where it has one, the wash alone where it is bare at rest.
        let hover = if chip.danger { design::hover_over(&theme, fill) } else { fill };
        // The plan nearly gone has its own colour; every other chip has the quiet words' ink.
        let parts = vec![chip_words(SharedString::from(chip.words.clone())).text_color(ink).into_any_element()];
        let button = self.chip_button(cx, at, "plan-left", parts, fill, hover);
        // The card's height is told to the window before the menu opens, as every menu of the footer is (`newroom::menus`).
        let tall = newroom::menus::left(&chip.said);
        let view = cx.entity().downgrade();
        let way = self.menu_way(at, tall);
        let gap = newroom::model_menu_gap(way, self.row.shape, self.card_now());
        let button = button.dropdown_framed(way.anchor(), calm_rows::left_menu(chip, live, calm_rows::PLAN_LEFT)).gap(Some(gap)).on_open_change(move |open, _, cx| {
            view.update(cx, |this, cx| this.menu_changed(*open, at, way, tall, None, None, cx)).ok();
        });
        let body = div().flex_none().max_w_full().child(button);
        slots::Entry::new(slots::Slot::Left, named(body, || "chat-plan-left".to_string()).into_any_element())
    }

    /// What the chip of the model is for an agent that has no model to choose and no levels: the same chip, as high and as wide as its
    /// words, but a label: no caret, no fill, nothing under the pointer and no menu, so that it does not promise what it cannot do.
    pub(super) fn badge_chip(&self, cx: &mut Context<Self>, at: usize, id: &str, parts: Vec<AnyElement>, mark_only: bool) -> Div {
        let theme = self.theme;
        let bare = theme.pill_hover.opacity(0.0);
        let look = ButtonCustomVariant::new(cx).color(bare).foreground(dim(theme)).hover(bare).active(bare);
        let badge = Button::new(("setting", at))
            .custom(look)
            .compact()
            .with_size(Size::XSmall)
            .h(px(slots::HEIGHT))
            .px(px(field::chip_side(slots::HEIGHT, mark_only)))
            .shaped(field::chip_form())
            .text_size(px(META))
            .tab_stop(false)
            .children(parts);
        let id = id.to_string();
        named(div().flex_none().max_w_full().child(badge), move || format!("chat-setting-{id}"))
    }

    /// Asks the agent to stop what it is doing, if it is doing something or waits to be answered. Escape and the Stop button do it the same
    /// way; the button is then `Stopping` (its square quieter) until the turn is over (`stopping`).
    pub(super) fn stop(&mut self, cx: &mut Context<Self>) {
        // Counted before anything is asked: a person who says Stop to a Thread that waits for a limit to reset is also saying that it is not to go
        // on by itself, though nothing runs for the agent to stop.
        self.stops_pressed = self.stops_pressed.wrapping_add(1);
        let busy = self.terminal.read(cx).chat().is_some_and(|log| log.working.is_some() || log.asked().is_some());
        if busy && self.tell(&chat::Input::Cancel, cx) {
            self.stop_said(cx);
        }
    }

    /// The door of the line over the rows: its `Stop` ends a turn as the button at the field stops it (`press_stop`). A start that has gone on long has no turn, and its door, which says `Stop waiting` (`live_line::stop_word`),
    /// asks the engine to give the start up (`Engine::stop_the_start`): it is told to nothing but this press, since the key that stops a turn is no sign that a person wants the agent that is on its way up given up.
    pub(super) fn press_line_stop(&mut self, cx: &mut Context<Self>) {
        let starting = self.terminal.read(cx).chat().is_some_and(|log| log.is_starting());
        if starting {
            self.tell(&chat::Input::Cancel, cx);
            cx.notify();
        } else {
            self.press_stop(cx);
        }
    }

    /// `Keep waiting` on the line of an agent that the engine says has been silent for too long (`Event::Silent`): the notice goes and the engine says it again after twice the time.
    pub(super) fn keep_waiting(&mut self, cx: &mut Context<Self>) {
        self.tell(&chat::Input::KeepWaiting, cx);
        cx.notify();
    }

    /// How many times a Stop was asked in this Thread, whether a turn was running or not.
    pub(crate) fn stops_pressed(&self) -> u32 {
        self.stops_pressed
    }

    /// A Stop asked as the key and the button ask it, for the tests of the window that holds the Thread.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn stop_for_test(&mut self, cx: &mut Context<Self>) {
        self.stop(cx);
    }

    /// Opens what a row has to show, or closes it. The row that is pressed stays where the pointer is: a list that follows its end lets go of it, so that what opens grows below the row and does not
    /// carry it up out of sight (`MessageScrollerState::press`). A reader who is near the end without following it is taken to it (`near_end`), after that.
    pub(super) fn toggle(&mut self, key: &str, row: usize, cx: &mut Context<Self>) {
        let near = self.near_the_end(cx);
        self.list.update(cx, |list, cx| list.press(cx));
        if !self.flipped.remove(key) {
            self.flipped.insert(key.to_string());
        }
        self.moves.get_mut().touched(key, widgets::now());
        if let Some(rows) = self.list_rows_of(row) {
            self.list.update(cx, |list, cx| {
                list.remeasure_items(rows, cx);
            });
        }
        self.keep_the_end(near, cx);
        // A call, a helper's strip or a thought that was opened or shut is kept for the Thread (`open_rows`).
        if open_rows::is_kept_key(key) {
            self.keep_open_rows(cx);
        }
        cx.notify();
    }

    /// Opens what each of these rows has to show, or shuts them all when every one is open: the press on the head of the card of a turn's changes, which opens the
    /// diff of each file listed on it, or puts them all away (b3598). Each row is opened or shut as a press on it does it (`toggle`).
    pub(super) fn toggle_all(&mut self, keys: &[String], row: usize, cx: &mut Context<Self>) {
        let shut = keys.iter().all(|key| self.is_open(key, false));
        for key in keys {
            if self.is_open(key, false) == shut {
                self.toggle(key, row, cx);
            }
        }
    }

    pub(crate) fn hunk_state(&self, tool_id: &str, h: usize) -> chat_tools::HunkState {
        self.hunk_states.get(&(tool_id.to_string(), h)).copied().unwrap_or_default()
    }

    pub(crate) fn turn_change_state(&self, footer_ix: usize) -> chat_tools::HunkState {
        self.kept_turns.get(&footer_ix).copied().unwrap_or_default()
    }

    pub(super) fn find_tool_hunk(&self, tool_id: &str, h: usize, cx: &App) -> Option<(PathBuf, Option<String>, chat_tools::ToolHunk)> {
        let term = self.terminal.read(cx);
        let log = term.chat()?;
        let cwd = log.folder().or_else(|| term.cwd.clone()).unwrap_or_default();
        let tool = log.items.iter().enumerate().find_map(|(ix, item)| match item {
            Item::Tool(tool) if tool.id == tool_id || (tool.id.is_empty() && ix.to_string() == tool_id) => Some(tool),
            _ => None,
        })?;
        let (_, said) = chat_tools::words(tool, tool.state);
        let fallback = (!said.is_empty()).then_some(said);
        let hunks = chat_tools::hunks_in(log, tool);
        let hunk = hunks.into_iter().find(|one| one.index == h)?;
        Some((cwd, fallback, hunk))
    }

    pub(crate) fn accept_hunk(&mut self, tool_id: String, h: usize, root: usize, cx: &mut Context<Self>) {
        let prev = self.hunk_state(&tool_id, h);
        if prev == chat_tools::HunkState::Accepted {
            return;
        }
        if prev == chat_tools::HunkState::Rejected && self.local
            && let Some((cwd, fallback, hunk)) = self.find_tool_hunk(&tool_id, h, cx)
            && let Some(raw_path) = hunk.path.as_deref().or(fallback.as_deref())
        {
            let candidate = cwd.join(raw_path.trim().trim_matches(|c: char| matches!(c, '`' | '\'' | '"')));
            // A share or a device of Windows is not asked about (the disk would be the network): `apply_hunk` refuses it in its own words.
            if (crate::os_fs::is_far_from(&candidate, Some(cwd.as_path())) || candidate.exists() || Path::new(raw_path).is_absolute())
                && let Err(err) = chat_tools::apply_hunk(&cwd, fallback.as_deref(), &hunk, false)
            {
                self.terminal.update(cx, |terminal, cx| terminal.note(&err, cx));
                return;
            }
        }
        self.hunk_states.insert((tool_id, h), chat_tools::HunkState::Accepted);
        if let Some(rows) = self.list_rows_of(root) {
            self.list.update(cx, |list, cx| {
                list.remeasure_items(rows, cx);
            });
        }
        cx.notify();
    }

    pub(crate) fn reject_hunk(&mut self, tool_id: String, h: usize, root: usize, cx: &mut Context<Self>) {
        if self.hunk_state(&tool_id, h) == chat_tools::HunkState::Rejected {
            return;
        }
        // The files of a Thread on another computer are not here to be put back: nothing is written, so nothing is marked as put back, as `revert_turn_changes` does for a whole turn.
        if !self.local {
            let words = tr!("Nothing was restored: the files of this Thread are on another computer");
            self.terminal.update(cx, |terminal, cx| terminal.note(words, cx));
            return;
        }
        if let Some((cwd, fallback, hunk)) = self.find_tool_hunk(&tool_id, h, cx)
            && let Some(raw_path) = hunk.path.as_deref().or(fallback.as_deref())
        {
            let cleaned = raw_path.trim().trim_matches(|c: char| matches!(c, '`' | '\'' | '"'));
            let direct = Path::new(cleaned);
            // A file that the turn deleted is not there, and is made again from the lines that were taken out of it (`chat_tools::takes_a_file_away`).
            let exists = if chat_tools::takes_a_file_away(&hunk) {
                true
            } else if direct.is_absolute() {
                // A share or a device of Windows is not asked about (the disk would be the network): `revert_hunk` refuses it in its own words.
                crate::os_fs::is_far_from(direct, Some(cwd.as_path())) || direct.exists()
            } else {
                cwd.join(direct).exists()
                    || cleaned
                        .strip_prefix("a/")
                        .or_else(|| cleaned.strip_prefix("b/"))
                        .is_some_and(|s| cwd.join(s).exists())
            };
            if exists
                && let Err(err) = chat_tools::revert_hunk(&cwd, fallback.as_deref(), &hunk)
            {
                self.terminal.update(cx, |terminal, cx| terminal.note(&err, cx));
                return;
            }
        }
        self.hunk_states.insert((tool_id, h), chat_tools::HunkState::Rejected);
        if let Some(rows) = self.list_rows_of(root) {
            self.list.update(cx, |list, cx| {
                list.remeasure_items(rows, cx);
            });
        }
        cx.notify();
    }

    pub(crate) fn keep_turn_changes(&mut self, footer_ix: usize, cx: &mut Context<Self>) {
        // What was put back is not kept, and what is being put back is not kept meanwhile: the card has no `Keep all` for either (`undo::Standing`), and the key of it refuses them too.
        if !self.turn_standing(footer_ix, cx).offers_ways() {
            return;
        }
        let tool_hunks: Vec<(String, usize, usize)> = self
            .terminal
            .read(cx)
            .chat()
            .map(|log| {
                let end = footer_ix.min(log.items.len());
                let start = super::cards::turn_start(&log.items, end);
                let mut out = Vec::new();
                for (at, item) in log.items[start..end].iter().enumerate() {
                    let row_ix = start + at;
                    if let Item::Tool(tool) = item {
                        let id = if tool.id.is_empty() { row_ix.to_string() } else { tool.id.clone() };
                        for hunk in chat_tools::hunks_of(tool) {
                            out.push((id.clone(), hunk.index, row_ix));
                        }
                    }
                }
                out
            })
            .unwrap_or_default();
        for (id, h, row_ix) in tool_hunks {
            if self.hunk_state(&id, h) == chat_tools::HunkState::Pending {
                self.hunk_states.insert((id, h), chat_tools::HunkState::Accepted);
                if let Some(rows) = self.list_rows_of(row_ix) {
                    self.list.update(cx, |list, cx| {
                        list.remeasure_items(rows, cx);
                    });
                }
            }
        }
        self.kept_turns.insert(footer_ix, chat_tools::HunkState::Accepted);
        self.clear_undo_for_footer(footer_ix, cx);
        if let Some(rows) = self.list_rows_of(footer_ix) {
            self.list.update(cx, |list, cx| {
                list.remeasure_items(rows, cx);
            });
        }
        cx.notify();
    }

    /// Command and Return on an empty field keeps all the changes of the turn that ended last (b3611): the key of `Keep all` on the card at the end of it, the one card that the field is
    /// in reach of. It keeps nothing while a turn is at work or a question waits, when another turn has begun since (that card is an older one), when the turn changed no file, or when
    /// what it changed was kept or put back already, and it says nothing to the agent. Whether it kept.
    pub(super) fn keep_last_turn(&mut self, cx: &mut Context<Self>) -> bool {
        let last = self.terminal.read(cx).chat().and_then(|log| {
            if log.asked().is_some() || log.working.is_some() {
                return None;
            }
            let footer = log.items.iter().rposition(|item| matches!(item, Item::Footer { .. }))?;
            if log.items[footer + 1..].iter().any(|item| matches!(item, Item::User { queued: false, .. })) {
                return None;
            }
            turn_touches_files(&log.items, footer, &govern::folder_of(&log.cwd)).then_some(footer)
        });
        let Some(footer) = last else { return false };
        if self.turn_standing(footer, cx) != undo::Standing::Open {
            return false;
        }
        self.keep_turn_changes(footer, cx);
        true
    }

    /// `Undo all` on the card of a turn's changes: where the turn has checkpoints the files go back through them, git asked and the files written off the thread of the window (`undo::begin_card_undo`:
    /// a second press while it is at work does nothing, and what fails is said and stops there); where it has none, or they cannot be read, the turn's own patches put them back
    /// (`revert_by_patches`). `_window` is the window of the press.
    pub(crate) fn revert_turn_changes(&mut self, footer_ix: usize, _window: &mut Window, cx: &mut Context<Self>) {
        if !self.turn_standing(footer_ix, cx).offers_ways() {
            return;
        }
        // The files of a Thread on another computer are not here to be put back, and a hunk is marked as put back where the undo wrote its file (a turn,
        // when none was left): nothing is written from here, so nothing is marked. A press that does nothing says so.
        if !self.local {
            let words = tr!("Nothing was restored: the files of this Thread are on another computer");
            self.terminal.update(cx, |terminal, cx| terminal.note(words, cx));
            return;
        }
        // Check if this turn has an associated git checkpoint right after its footer.
        let checkpoint_turn = self.terminal.read(cx).chat().and_then(|log| match log.items.get(footer_ix + 1) {
            Some(Item::Checkpoint { turn, scope, root, files }) if *files > 0 => Some(crate::chat_checkpoint::Turn {
                root: PathBuf::from(root),
                scope: scope.clone(),
                n: *turn,
            }),
            _ => None,
        });
        match checkpoint_turn {
            Some(turn) => self.begin_card_undo(turn, cx),
            None => self.revert_by_patches(footer_ix, cx),
        }
    }

    /// What an undo of the turn that ends at `footer_ix` is about, as `revert_by_patches` reads it off the Thread: the folder of the Thread; the hunks that are not put back already and are not of the agent's own files, each with the words of its
    /// tool for where it names no file itself; where in the last part each of those stands; and every hunk of the turn that is the person's, as (tool id, hunk, row).
    pub(super) fn turn_hunks_to_put_back(&self, footer_ix: usize, cx: &App) -> TurnHunks {
        self.terminal
            .read(cx)
            .chat()
            .map(|log| {
                let cwd = log.folder().or_else(|| self.terminal.read(cx).cwd.clone()).unwrap_or_default();
                let end = footer_ix.min(log.items.len());
                let start = super::cards::turn_start(&log.items, end);
                let mut hunks = Vec::new();
                // Where in `ids` the hunk at the same place of `hunks` is.
                let mut hunk_at = Vec::new();
                let mut ids = Vec::new();
                for (at, item) in log.items[start..end].iter().enumerate() {
                    let row_ix = start + at;
                    if let Item::Tool(tool) = item {
                        let id = if tool.id.is_empty() { row_ix.to_string() } else { tool.id.clone() };
                        let (_, said) = chat_tools::words(tool, tool.state);
                        let fallback = (!said.is_empty()).then_some(said);
                        for hunk in chat_tools::hunks_in(log, tool) {
                            // The agent's own file (its plan) is not put back and is not marked as put back: it was never the person's change.
                            if chat_tools::hunk_is_agents_own(&cwd, fallback.as_deref(), &hunk) {
                                continue;
                            }
                            let idx = hunk.index;
                            if self.hunk_state(&id, idx) != chat_tools::HunkState::Rejected {
                                hunks.push((fallback.clone(), hunk));
                                hunk_at.push(ids.len());
                            }
                            ids.push((id.clone(), idx, row_ix));
                        }
                    }
                }
                (cwd, hunks, hunk_at, ids)
            })
            .unwrap_or_default()
    }

    /// The turn's file patches are put back directly on disk (the inverse of each patch, with a check for what was changed since): the way for a turn that kept no checkpoints, and for one whose
    /// checkpoints cannot be read.
    pub(super) fn revert_by_patches(&mut self, footer_ix: usize, cx: &mut Context<Self>) {
        let (cwd, pending_hunks, pending_at, all_ids) = self.turn_hunks_to_put_back(footer_ix, cx);

        // The hunks (by their place in `all_ids`) whose file the undo left as it was: a file that the agent wrote whole and that is not known to be one that the turn made (`chat_tools::ToolHunk::made`),
        // for what is put back of it is nothing and the diffs do not say what it was before. They are not marked as put back, and a turn that has one is not undone. A file that the turn made is taken
        // away and is marked as put back, as the others are.
        let mut left = std::collections::HashSet::new();
        if self.local && !pending_hunks.is_empty() {
            // A file outside the folder is one that a window never writes (`resolve_hunk_path`): its hunks are left, as they were by the checkpoints (`undo::say_what_lies_outside`), and the files of the project are put back
            // all the same, where one hunk of the turn used to refuse the whole undo. They are not marked as put back, and a turn that has one is not undone.
            let outside = chat_tools::hunks_outside_the_folder(&cwd, &pending_hunks);
            let outside_hunks: Vec<(Option<String>, chat_tools::ToolHunk)> = pending_hunks.iter().zip(&outside).filter(|(_, out)| **out).map(|(pair, _)| pair.clone()).collect();
            let outside_words = chat_tools::outside_hunks_words(&outside_hunks);
            left.extend(pending_at.iter().zip(&outside).filter(|(_, out)| **out).map(|(at, _)| *at));
            let pending_at: Vec<usize> = pending_at.iter().zip(&outside).filter(|(_, out)| !**out).map(|(at, _)| *at).collect();
            let pending_hunks: Vec<(Option<String>, chat_tools::ToolHunk)> = pending_hunks.into_iter().zip(&outside).filter(|(_, out)| !**out).map(|(pair, _)| pair).collect();
            let any_exists = pending_hunks.iter().any(|(fallback, hunk)| {
                // A file that the turn deleted is not there, and is made again from the lines that were taken out of it (`chat_tools::takes_a_file_away`).
                if chat_tools::takes_a_file_away(hunk) {
                    return true;
                }
                hunk.path.as_deref().or(fallback.as_deref()).is_some_and(|raw| {
                    let cleaned = raw.trim().trim_matches(|c: char| matches!(c, '`' | '\'' | '"'));
                    let direct = Path::new(cleaned);
                    if direct.is_absolute() {
                        // A share or a device of Windows is not asked about (the disk would be the network): the undo refuses it in its own words.
                        crate::os_fs::is_far_from(direct, Some(cwd.as_path())) || direct.exists()
                    } else {
                        cwd.join(direct).exists()
                            || cleaned
                                .strip_prefix("a/")
                                .or_else(|| cleaned.strip_prefix("b/"))
                                .is_some_and(|s| cwd.join(s).exists())
                    }
                })
            });
            if any_exists {
                match chat_tools::revert_turn_hunks_marking(&cwd, &pending_hunks) {
                    Ok((_, put_back)) => {
                        for words in &outside_words {
                            self.terminal.update(cx, |terminal, cx| terminal.note(words, cx));
                        }
                        left.extend(pending_at.iter().zip(&put_back).filter(|(_, wrote)| !**wrote).map(|(at, _)| *at));
                        // A file that was written whole and is not known to be one that the turn made may have been there before, with something in it that the diffs do not hold: it is left, and
                        // the person is told which and why, once for each file (b2595).
                        let mut said_of: Vec<&str> = Vec::new();
                        for ((fallback, hunk), _) in pending_hunks.iter().zip(&put_back).filter(|(_, wrote)| !**wrote) {
                            if let Some(path) = hunk.path.as_deref().or(fallback.as_deref())
                                && !said_of.contains(&path)
                            {
                                said_of.push(path);
                                let words = chat_tools::left_words(path);
                                self.terminal.update(cx, |terminal, cx| terminal.note(&words, cx));
                            }
                        }
                    }
                    Err(err) => {
                        self.terminal.update(cx, |terminal, cx| terminal.note(&err, cx));
                        return;
                    }
                }
            } else {
                for words in &outside_words {
                    self.terminal.update(cx, |terminal, cx| terminal.note(words, cx));
                }
            }
        }
        for (at, (id, h, row_ix)) in all_ids.into_iter().enumerate() {
            if left.contains(&at) {
                continue;
            }
            self.hunk_states.insert((id, h), chat_tools::HunkState::Rejected);
            if let Some(rows) = self.list_rows_of(row_ix) {
                self.list.update(cx, |list, cx| {
                    list.remeasure_items(rows, cx);
                });
            }
        }
        if left.is_empty() {
            self.kept_turns.insert(footer_ix, chat_tools::HunkState::Rejected);
            self.clear_undo_for_footer(footer_ix, cx);
        }
        if let Some(rows) = self.list_rows_of(footer_ix) {
            self.list.update(cx, |list, cx| {
                list.remeasure_items(rows, cx);
            });
        }
        cx.notify();
    }

    /// Whether what a row shows is shown: what is usual for it (`usual`), turned over if the user did.
    pub(super) fn is_open(&self, key: &str, usual: bool) -> bool {
        usual != self.flipped.contains(key) || self.found_open(key)
    }

    /// `is_open`, and the move that the disclosure is in, when it is in one: it was seen to change a moment ago, whether the user pressed it
    /// or it shut of itself (a thought that ended), and motion is wanted (see `motion::Disclosures`).
    pub(super) fn disclosure(&self, key: &str, usual: bool, tempo: widgets::Tempo) -> (bool, Option<motion::Moving>) {
        let open = self.is_open(key, usual);
        (open, self.looked(key, open, tempo))
    }

    /// The move that a disclosure is in that is `open` as of now, when it is in one.
    pub(super) fn looked(&self, key: &str, open: bool, tempo: widgets::Tempo) -> Option<motion::Moving> {
        self.moves.borrow_mut().look(key, open, tempo, widgets::now(), widgets::moves())
    }

    /// Whether the rows of the run of work that begins at `first` are shown: what the user chose, and, where they did not choose,
    /// what the turn makes of it (`shut`: see `Slot::shut`).
    pub(super) fn run_open(&self, first: usize, shut: bool) -> bool {
        self.fold_open(first, shut) || self.found_in_run(first)
    }

    /// Whether the run that begins at `first` is open as its line was left by a click (or by what it is when it is not clicked), whatever the
    /// find opens for the match that it looks at.
    pub(super) fn fold_open(&self, first: usize, shut: bool) -> bool {
        self.folds.get(&first).copied().unwrap_or(!shut)
    }

    /// What tells the fade-in of the row at `ix` from that of the row that was in its place before, while it is on: the row came a
    /// moment ago, and motion is wanted. A row that came longer ago, or was there when the window began, is as it is.
    pub(super) fn arrival(&self, ix: usize) -> Option<usize> {
        // `arrived` is by the place among the rows that are built, which begin at `from`.
        let (sig, at) = self.arrived.get(&ix.checked_sub(self.from)?)?;
        (widgets::moves() && widgets::now().saturating_duration_since(*at) < ARRIVED).then(|| fade_key(ix, *sig))
    }

    /// Opens a run of work that is one line (`first` is its line, it is of `count` rows), or shuts it. The rows in it were not rows
    /// while it was shut: they are measured as they are now.
    pub(super) fn toggle_fold(&mut self, first: usize, count: usize, cx: &mut Context<Self>) {
        let shut = self.slots.get(first).is_some_and(|slot| slot.shut);
        let open = self.fold_open(first, shut);
        self.folds.insert(first, !open);
        self.moves.get_mut().touched(&format!("fold-{first}"), widgets::now());
        if let Some(rows) = self.list_rows_range(first, count) {
            self.list.update(cx, |list, cx| {
                list.remeasure_items(rows, cx);
            });
        }
        cx.notify();
    }
}
