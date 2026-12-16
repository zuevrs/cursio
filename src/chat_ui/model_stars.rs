//! Favourite models: a star on each row of a Thread's list of models (`build138_thread_send_models`, item I05 of `research31c_monocode_bb_synara`).
//!
//! A press on the star marks the model, or takes the mark off. The press on the rest of the row still picks the model: the star is a second control
//! with a name of its own (`chat-model-star-{value}`) whose press does not reach the row. A starred model stands first in its group of the list
//! (`starred_first`), where the list is made, and not while it is open: a row never slides away from under the pointer that pressed its star.
//!
//! The marks are kept for each AGENT, by the key of its card (`vendors`), because a model's value means something to the agent that gave it and to
//! no other. They stand in the config (`[model_stars]`); the window writes them when a Thread tells it (`ChatEvent::ModelStars`), and tells every
//! Thread that is open what the file says now (`ChatView::set_model_stars`). An agent that is no card has no key to keep marks under, and its
//! rows have no star.

use super::*;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use model_search::Line;
use crate::design::{Form, Shaped};

/// How big the place of a star is in the row of a model: the button of a row, so that a press has the size of any other small button.
pub(super) const STAR_BOX: f32 = crate::controls::ICON_BUTTON;

/// The models that were starred for ONE agent, shared by the lists that a Thread's model menu makes: a list that is open draws the star of a row
/// as it is now, so a press shows at once.
pub(super) struct Stars {
    agent: &'static str,
    values: RefCell<Vec<String>>,
}

/// The stars of one agent, as the lists hold them.
pub(super) type StarList = Rc<Stars>;

impl Stars {
    pub(super) fn new(agent: &'static str, values: &[String]) -> StarList {
        Rc::new(Stars { agent, values: RefCell::new(values.to_vec()) })
    }

    /// The key of the agent's card that the stars are kept under.
    pub(super) fn agent(&self) -> &'static str {
        self.agent
    }

    pub(super) fn has(&self, value: &str) -> bool {
        self.values.borrow().iter().any(|star| star == value)
    }

    pub(super) fn values(&self) -> Vec<String> {
        self.values.borrow().clone()
    }

    /// A press on the star of `value`: the stars as they are now, where the press changed them.
    pub(super) fn press(&self, value: &str) -> Option<Vec<String>> {
        let now = toggled(&self.values.borrow(), value);
        if now == *self.values.borrow() {
            return None;
        }
        *self.values.borrow_mut() = now.clone();
        Some(now)
    }

    fn set(&self, values: &[String]) {
        if *self.values.borrow() != values {
            *self.values.borrow_mut() = values.to_vec();
        }
    }
}

/// The stars after a press on the star of `value`: taken off where it was starred, put last where it was not. The most that one agent holds
/// (`config::MOST_STARS`) is never passed: a star past it is not made.
pub(super) fn toggled(stars: &[String], value: &str) -> Vec<String> {
    if stars.iter().any(|star| star == value) {
        return stars.iter().filter(|star| *star != value).cloned().collect();
    }
    if value.is_empty() || stars.len() >= crate::config::MOST_STARS {
        return stars.to_vec();
    }
    let mut now = stars.to_vec();
    now.push(value.to_string());
    now
}

/// The lines of a list of models with each starred model first in its group: a group is the run of rows that stands under one label (or, where the
/// agent has no groups, the whole list), and inside a run the starred rows keep the order the agent gave them, and so do
/// the rest. Nothing else is moved, so a list with no star is the list it was.
pub(super) fn starred_first<'a>(lines: Vec<Line<'a>>, stars: &[String]) -> Vec<Line<'a>> {
    if stars.is_empty() {
        return lines;
    }
    fn flush<'a>(run: &mut Vec<Line<'a>>, out: &mut Vec<Line<'a>>, stars: &[String]) {
        let (first, rest): (Vec<Line<'a>>, Vec<Line<'a>>) =
            run.drain(..).partition(|line| matches!(line, Line::Model(row) if stars.contains(&row.value)));
        out.extend(first);
        out.extend(rest);
    }
    let mut out = Vec::with_capacity(lines.len());
    let mut run: Vec<Line<'a>> = Vec::new();
    for line in lines {
        if matches!(line, Line::Model(_)) {
            run.push(line);
        } else {
            flush(&mut run, &mut out, stars);
            out.push(line);
        }
    }
    flush(&mut run, &mut out, stars);
    out
}

/// What a Thread knows of the stars of every agent it has met: a list for each agent, made when it is first asked for. The lists are shared, so a
/// Thread that was switched to another agent and back finds the stars it left, and a press in one list shows in the other lists of the Thread.
#[derive(Default)]
pub(super) struct Book {
    lists: RefCell<BTreeMap<&'static str, StarList>>,
}

impl Book {
    /// A book that says what the config says.
    pub(super) fn of(stars: &BTreeMap<String, Vec<String>>) -> Book {
        let book = Book::default();
        book.take(stars);
        book
    }

    /// The stars of the agent whose card's key is `agent`.
    pub(super) fn list(&self, agent: &'static str) -> StarList {
        self.lists.borrow_mut().entry(agent).or_insert_with(|| Stars::new(agent, &[])).clone()
    }

    /// Makes every list say what the config says now: a list that the config has nothing for is made empty (a star taken off in another Thread).
    pub(super) fn take(&self, stars: &BTreeMap<String, Vec<String>>) {
        for (agent, list) in self.lists.borrow().iter() {
            list.set(stars.get(*agent).map_or(&[], Vec::as_slice));
        }
        for (key, values) in stars {
            if let Some(vendor) = crate::vendors::by_key(key) {
                self.list(vendor.spec().key).set(values);
            }
        }
    }
}

/// The star of a row of a model, drawn after its name: a filled star where the model is starred, and where it is not an outline that shows when the
/// row is pointed at. The place is there for every row of a list that has stars, so that a row never moves for it: at the right edge of the row, whatever the row
/// says (the second text of a row whose name repeats is on a line of its own under the name, `repeats`, and takes no room from the star).
pub(super) fn with_star(row: gpui::Stateful<Div>, stars: &StarList, value: &str, title: &str, view: &WeakEntity<ChatView>, theme: Theme) -> gpui::Stateful<Div> {
    let slug = crate::probe::slug(value, || "value".to_string());
    let on = stars.has(value);
    let group = SharedString::from(format!("model-row-{slug}"));
    let words = if on { tr_f!("Remove the star from {title}", title = title) } else { tr_f!("Star {title}", title = title) };
    let drawn = glyph(if on { assets::STAR_FILLED } else { assets::STAR }, crate::controls::ICON_SMALL, if on { theme.text_dim } else { theme.text_faint });
    // A starred row says so to a script by a part of its own, so that the order of the rows and the marks are read from one dump.
    let drawn = if on { named(div().flex_none().child(drawn), { let slug = slug.clone(); move || format!("chat-model-star-on-{slug}") }).into_any_element() } else { drawn.into_any_element() };
    let (stars, value, view) = (stars.clone(), value.to_string(), view.clone());
    let star = div()
        .id(SharedString::from(format!("chat-model-star-{slug}")))
        .flex_none()
        .size(px(STAR_BOX))
        .flex()
        .items_center()
        .justify_center()
        .shaped(Form::Chip)
        .ml_auto()
        .when(!on, |this| this.opacity(0.0).group_hover(group.clone(), |style| style.opacity(1.0)))
        .role(gpui_kit::Role::Button)
        .aria_label(SharedString::from(words.clone()))
        .tooltip(widgets::tip_of(words, None, theme))
        // The press is the star's alone: the row under it picks a model on a press, and a press that reached it would pick this one.
        .on_mouse_down(gpui_kit::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            let Some(now) = stars.press(&value) else { return };
            let agent = stars.agent();
            view.update(cx, |this, cx| this.model_stars_changed(agent, now, cx)).ok();
            window.refresh();
        })
        .child(drawn);
    row.group(group).child(named(star, move || format!("chat-model-star-{slug}")))
}

impl ChatView {
    /// The stars of the agent that this Thread is with. None where it is none of the cards: it has no key to keep stars under, and no star is drawn.
    pub(super) fn stars_here(&self, cx: &App) -> Option<StarList> {
        let who = &self.terminal.read(cx).chat()?.who;
        let vendor = crate::vendors::by_name(who)?;
        Some(self.stars.list(vendor.spec().key))
    }

    /// The models that this Thread's agent lists, told to the Settings row of the model for small jobs (`small_jobs`) so that it can say that a model
    /// it was set to is no longer listed. An agent that is none of the cards, or that lists no model, tells nothing. What the agent says of how much it thinks goes with them, kept beside its models
    /// (`small_jobs::heard`), so that the foot of its tab in the first menu has its levels where no Thread of it is open (`model_menu::next_foot`).
    pub(super) fn model_list_seen(&self, cx: &App, control: &chat_options::ModelControl) {
        let Some(log) = self.terminal.read(cx).chat() else { return };
        let Some(vendor) = crate::vendors::by_name(&log.who) else { return };
        crate::small_jobs::seen(vendor.spec().key, control.rows.iter().map(|row| (row.value.clone(), row.title.clone())).collect());
        // A Thread that has said no settings yet tells nothing: that is no word of "no levels".
        if !log.settings.is_empty() {
            crate::small_jobs::heard(vendor.spec().key, crate::small_jobs::levels_in(&log.settings));
        }
    }

    /// A star was pressed in a list of this Thread: the window writes it to the config and tells the other Threads.
    pub(super) fn model_stars_changed(&mut self, agent: &'static str, values: Vec<String>, cx: &mut Context<Self>) {
        cx.emit(ChatEvent::ModelStars { agent, values });
    }

    /// What the config says of the stars now, as the window gives it when the file changed or a star was pressed in another Thread.
    pub fn set_model_stars(&mut self, stars: &BTreeMap<String, Vec<String>>) {
        self.stars.take(stars);
    }

    /// What the stars of the agent are now, for a script's report: the values in the order they were starred (`chat_report`, `stars:`).
    pub fn star_values(&self, cx: &App) -> Vec<String> {
        self.stars_here(cx).map(|list| list.values()).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chat_options::{ModelControl, ModelRow};

    fn row(value: &str, group: &str) -> ModelRow {
        ModelRow { value: value.into(), title: value.into(), tip: None, thinks: false, group: group.into(), current: false }
    }

    fn control(rows: Vec<ModelRow>) -> ModelControl {
        ModelControl {
            id: "model".into(),
            chip: String::new(),
            level: None,
            mark: String::new(),
            searchable: false,
            rows,
            levels_id: None,
            levels_title: String::new(),
            levels: Vec::new(),
            levels_note: None,
            fast: None,
            context: None,
            forced: None,
            ran: None,
            recommended: Vec::new(),
            efforts: Vec::new(),
        }
    }

    fn strings(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| word.to_string()).collect()
    }

    /// The plan of a list as words: a group as `[name]`, a model as its value, so that the order is one line to read.
    fn told(lines: &[Line<'_>]) -> Vec<String> {
        lines
            .iter()
            .map(|line| match line {
                Line::Group(name) => format!("[{name}]"),
                Line::Model(row) => row.value.clone(),
                Line::Nothing => "nothing".to_string(),
                _ => "other".to_string(),
            })
            .collect()
    }

    #[test]
    fn a_press_stars_a_model_last_and_a_second_press_takes_it_off() {
        let one = toggled(&[], "sonnet");
        assert_eq!(one, ["sonnet"]);
        let two = toggled(&one, "haiku");
        assert_eq!(two, ["sonnet", "haiku"], "in the order they were starred");
        assert_eq!(toggled(&two, "sonnet"), ["haiku"], "taken off, the others stay where they were");
        assert!(toggled(&toggled(&two, "sonnet"), "haiku").is_empty());
        assert_eq!(toggled(&two, ""), two, "no value is no model");
    }

    #[test]
    fn a_star_past_the_most_that_an_agent_holds_is_not_made() {
        let full: Vec<String> = (0..crate::config::MOST_STARS).map(|n| format!("model-{n}")).collect();
        assert_eq!(toggled(&full, "one-more"), full, "the list does not grow");
        let fewer = toggled(&full, "model-3");
        assert_eq!(fewer.len(), crate::config::MOST_STARS - 1, "a star can always be taken off");
        assert_eq!(toggled(&fewer, "one-more").len(), crate::config::MOST_STARS, "and then there is room again");
    }

    #[test]
    fn a_list_shared_by_the_menus_of_a_thread_says_a_press_at_once_and_keeps_the_order() {
        let stars = Stars::new("claude", &strings(&["sonnet"]));
        assert!(stars.has("sonnet") && !stars.has("haiku"));
        assert_eq!(stars.press("haiku"), Some(strings(&["sonnet", "haiku"])));
        assert!(stars.has("haiku"), "the list that the menu draws from says it now");
        assert_eq!(stars.press("sonnet"), Some(strings(&["haiku"])));
        assert_eq!(stars.press(""), None, "a press that changes nothing is told to nobody");
        assert_eq!(stars.agent(), "claude");
    }

    #[test]
    fn the_starred_models_stand_first_in_their_group_and_nothing_else_moves() {
        let control = control(vec![
            row("opus", "Anthropic"),
            row("sonnet", "Anthropic"),
            row("haiku", "Anthropic"),
            row("gpt-5", "OpenAI"),
            row("gpt-5-mini", "OpenAI"),
            row("o3", "OpenAI"),
        ]);
        let plan = model_search::plan(&control, "");
        assert_eq!(told(&plan), ["[Anthropic]", "opus", "sonnet", "haiku", "[OpenAI]", "gpt-5", "gpt-5-mini", "o3"]);
        let starred = starred_first(model_search::plan(&control, ""), &strings(&["haiku", "o3", "sonnet"]));
        assert_eq!(
            told(&starred),
            ["[Anthropic]", "sonnet", "haiku", "opus", "[OpenAI]", "o3", "gpt-5", "gpt-5-mini"],
            "inside a group the starred rows keep the agent's order, the rest keep it too, and a group's label stays over its own rows"
        );
        let search = starred_first(model_search::plan(&control, "gpt"), &strings(&["gpt-5-mini"]));
        assert_eq!(told(&search), ["[OpenAI]", "gpt-5-mini", "gpt-5"], "a search is put in the same order");
    }

    #[test]
    fn a_list_with_no_star_is_the_list_it_was_and_a_star_that_is_no_row_marks_nothing() {
        let control = control(vec![row("a", ""), row("b", ""), row("c", "")]);
        let plain = told(&model_search::plan(&control, ""));
        assert_eq!(told(&starred_first(model_search::plan(&control, ""), &[])), plain);
        assert_eq!(told(&starred_first(model_search::plan(&control, ""), &strings(&["gone"]))), plain, "a model the agent no longer lists is no row");
        assert_eq!(told(&starred_first(model_search::plan(&control, ""), &strings(&["c"]))), ["c", "a", "b"], "no groups: the whole run");
        assert_eq!(told(&starred_first(model_search::plan(&control, "zzz"), &strings(&["c"]))), ["nothing"], "a search that finds none still says so");
    }

    #[test]
    fn fast_mode_is_no_line_of_the_list_so_the_stars_move_models_and_nothing_else() {
        // MENDED to the new fact: Fast mode and its rule stood over the models and did not move; Fast mode is no line of the list now (`model_menu::foot_row`).
        let mut control = control(vec![row("a", ""), row("b", "")]);
        control.fast = Some(chat_options::OtherControl {
            id: "fast-mode".into(),
            name: "Fast mode".into(),
            kind: chat_options::OtherKind::Switch { on: false, on_value: "true".into(), off_value: "false".into() },
            note: None,
            rows: Vec::new(),
            chip: None,
            marked: false,
        });
        let lines = starred_first(model_search::plan(&control, ""), &strings(&["b"]));
        assert_eq!(told(&lines), ["b", "a"], "the list is the models, the starred one first");
    }

    #[test]
    fn the_book_says_what_the_config_says_and_forgets_what_it_no_longer_does() {
        let mut said = BTreeMap::new();
        said.insert("claude".to_string(), strings(&["sonnet", "haiku"]));
        said.insert("not-an-agent".to_string(), strings(&["x"]));
        let book = Book::of(&said);
        assert_eq!(book.list("claude").values(), ["sonnet", "haiku"]);
        assert!(book.list("codex").values().is_empty(), "an agent that the config says nothing of has none");
        let held = book.list("claude");
        said.remove("claude");
        said.insert("codex".to_string(), strings(&["gpt-5"]));
        book.take(&said);
        assert!(held.values().is_empty(), "a list that a menu holds follows the config: a star taken off in another Thread is off here");
        assert_eq!(book.list("codex").values(), ["gpt-5"]);
        assert!(Rc::ptr_eq(&held, &book.list("claude")), "the same list is given again, so that open menus and new ones agree");
    }
}
