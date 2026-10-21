//! What the menu of the model lists for a query, and the field that a long list has at its head.
//!
//! `plan` is the whole of the list (the models, then the part for how much the model thinks) as plain data, so that what a query leaves
//! of it is tested without a window; `model_menu` in `chat_ui.rs` turns each line of it into a row.
//!
//! The search is a field that is a ROW of the same menu that lists the models (`with_field`), not a `Popover` that holds the library's
//! `Command`. One menu draws the models with three and with thirty and the field is all that differs: the rows, the check, the hover and
//! the frame are the menu of the mode's and of every other setting's, "Switch agent" at the end of it stays the plain items it is, and
//! Escape closes it as it closes every menu, where a `Command` has rows, a check at the other end and a frame of its own, and clears its
//! query before it closes. The price is that the field scrolls with the rows (a menu has no head that stays) and that a menu cannot be told
//! which row to light: `highlight` says how that is done without.

use super::*;
use std::rc::Rc;

/// How high the well of the field is. Its corners are the small ones of the ladder, as every field inside a menu's own corner of 10.
const FIELD: f32 = 28.0;

/// One line of the menu of the model, in the order it is drawn.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Line<'a> {
    /// The name of a group of models, before the first of its rows.
    Group(&'a str),
    Model(&'a chat_options::ModelRow),
    /// The rule between the models and how much the model thinks.
    Rule,
    /// The label of the part about how much the model thinks, over the rows of its levels (`level_slider::Form::Rows`).
    Thinking,
    Level(&'a chat_options::LevelRow),
    /// How much the model thinks as a track with a stop for each level, which has its own label (`level_slider::Form::Slider`).
    Slider,
    /// How much the model thinks as one row with a switch, for a model that has two levels, one of them off (`level_slider::Form::Switch`).
    Switch,
    /// What the agent cannot say with a level, in small print: it cannot be chosen.
    Note(&'a str),
    /// Fast mode as one row with a switch, the last part of the menu, under how much the model thinks (`ModelControl::fast`).
    Fast(&'a chat_options::OtherControl),
    /// What a query that no model has says.
    Nothing,
}

/// The words of a query: lower case, apart at any space. A query of nothing but spaces has none, and every row stays.
fn words_of(query: &str) -> Vec<String> {
    query.split_whitespace().map(str::to_lowercase).collect()
}

/// Whether the menu is being searched: some word is typed.
pub(super) fn searching(query: &str) -> bool {
    !words_of(query).is_empty()
}

/// Whether a model is one that the words ask for: every word is somewhere in its name, in its value (what an agent calls it, which is
/// often `provider/id`) or in the name of its group, so that `anthropic` finds the models of a group and `4.5 son` finds a Sonnet.
fn matches(row: &chat_options::ModelRow, words: &[String]) -> bool {
    let hay = format!("{} {} {}", row.title, row.value, row.group).to_lowercase();
    words.iter().all(|word| hay.contains(word.as_str()))
}

/// What the menu lists for `query`: the models that stay, in the order the agent has them (a group is told once, before the first of
/// its rows that stay, and told again when the agent lists its rows apart: the label is for the rows under it), then, set apart, the
/// levels of how much the model thinks and the note under them, and under those Fast mode where the agent has one. While a query is typed
/// the levels and Fast mode are not listed: they are not what is searched for, and a menu that is narrowed has the rows that match and
/// nothing else. A part that the agent has nothing for is not there.
pub(super) fn plan<'a>(control: &'a chat_options::ModelControl, query: &str) -> Vec<Line<'a>> {
    let words = words_of(query);
    let mut out = Vec::with_capacity(control.rows.len() + control.levels.len() + 6);
    let mut under = "";
    for row in control.rows.iter().filter(|row| matches(row, &words)) {
        if row.group != under && !row.group.is_empty() {
            out.push(Line::Group(&row.group));
        }
        under = &row.group;
        out.push(Line::Model(row));
    }
    if !words.is_empty() {
        if out.is_empty() {
            out.push(Line::Nothing);
        }
        return out;
    }
    let thinks = control.levels_id.is_some() && (!control.levels.is_empty() || control.levels_note.is_some());
    if (thinks || control.fast.is_some()) && !out.is_empty() {
        out.push(Line::Rule);
    }
    if thinks {
        match level_slider::form_of(control) {
            level_slider::Form::Slider => out.push(Line::Slider),
            level_slider::Form::Switch { .. } => out.push(Line::Switch),
            level_slider::Form::Rows => {
                out.push(Line::Thinking);
                out.extend(control.levels.iter().map(Line::Level));
            }
        }
        if let Some(note) = &control.levels_note {
            out.push(Line::Note(note));
        }
    }
    if let Some(fast) = &control.fast {
        out.push(Line::Fast(fast));
    }
    out
}

/// A menu that begins with a field to search in. `fill` puts the rest of the menu in for what is typed so far (nothing, when it opens);
/// it is the same for every query, so that the menu has one shape and the field is all that is added. When the words change the menu is
/// made again, with the field the same one, and the first row that is left is the one that is lit: Enter takes it. `view` is the chat,
/// which is told where the field is once the keyboard is in it, for a script's `type` to say its words there.
pub(super) fn with_field(
    menu: PopupMenu,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
    live: LiveTheme,
    view: WeakEntity<ChatView>,
    fill: impl Fn(PopupMenu, &str) -> PopupMenu + 'static,
) -> PopupMenu {
    let field = cx.new(|cx| Field::new("Search models", live.get(), 12.5, window, cx));
    let focus = field.read(cx).focus.clone();
    let known = field.downgrade();
    // The field is given to what makes the menu each time, not kept by it: what the field's listener holds lives as long as the field, and
    // a field that held itself would never be let go of when its menu is shut.
    let build = Rc::new(move |menu: PopupMenu, query: &str, field: &Entity<Field>| fill(menu.item(field_item(field, live.clone())), query));
    {
        let build = build.clone();
        cx.subscribe_in(&field, window, move |menu: &mut PopupMenu, field, _: &FieldEvent, window, cx| {
            let query = field.read(cx).text().to_string();
            menu.rebuild(window, cx, |menu, _, _| build(menu, &query, field));
            highlight(searching(&query), window, cx);
        })
        .detach();
    }
    // The menu takes the keyboard for itself as it opens, after it is made: the field has it after that, so that what is typed is what
    // is searched for, and the first press of the arrow down begins at the first row.
    window.defer(cx, move |window, cx| {
        focus.focus(window, cx);
        press_down(1, window, cx);
        view.update(cx, |chat, _| chat.model_search = Some(known)).ok();
    });
    build(menu, "", &field)
}

/// Lights the first row that is left, as the arrows would. The menu cannot be told which row to light, and it starts at its first item
/// when the arrow down is pressed with none lit, which here is the row of the field, that cannot be chosen: the second press goes to the
/// first row. With nothing typed no row is lit for the user: the field's row is where the arrows begin.
fn highlight(has_words: bool, window: &mut Window, cx: &mut Context<PopupMenu>) {
    let presses = if has_words { 2 } else { 1 };
    window.defer(cx, move |window, cx| press_down(presses, window, cx));
}

fn press_down(times: usize, window: &mut Window, cx: &mut App) {
    for _ in 0..times {
        window.dispatch_action(Box::new(gpui_kit::base::actions::SelectDown), cx);
    }
}

/// The row of the field: a well that the words go into, with the magnifier before them. It cannot be chosen and is not lit when it is
/// pointed at; it is `chat-model-search` to a script.
fn field_item(field: &Entity<Field>, live: LiveTheme) -> PopupMenuItem {
    let field = field.clone();
    PopupMenuItem::element(move |_, _| {
        let theme = live.get();
        let well = div()
            .w_full()
            .h(px(FIELD))
            .mb(px(S1))
            .px(px(S2))
            .flex()
            .items_center()
            .gap(px(S2 - 2.0))
            .rounded(px(crate::design::R_SMALL))
            .bg(theme.sunken)
            .edged(design::edge_on(&theme, theme.sunken))
            .child(glyph(assets::SEARCH, crate::controls::ICON, theme.text_faint))
            .child(div().flex_1().min_w_0().child(field.clone()));
        named(well, || "chat-model-search".to_string())
    })
    .disabled(true)
    // An icon that shows nothing: a menu keeps the place before its words that a check takes only while some row is checked, and the
    // row that is checked may be searched away. With this one the rows stay where they are as the words are typed.
    .icon(gpui_kit::component::Icon::empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chat_options::{LevelRow, ModelControl, ModelRow};

    fn row(value: &str, title: &str, group: &str) -> ModelRow {
        ModelRow { value: value.into(), title: title.into(), tip: None, thinks: false, group: group.into(), current: false }
    }

    fn level(value: &str) -> LevelRow {
        LevelRow { value: value.into(), label: value.into(), tip: None, current: false }
    }

    /// The levels of a list, the one at `at` the level that is on.
    fn levels(words: &[&str], at: usize) -> Vec<LevelRow> {
        words.iter().enumerate().map(|(place, word)| LevelRow { current: place == at, ..level(word) }).collect()
    }

    fn control(rows: Vec<ModelRow>, levels: Vec<LevelRow>, note: Option<&str>) -> ModelControl {
        ModelControl {
            id: "model".into(),
            chip: String::new(),
            level: None,
            mark: String::new(),
            searchable: rows.len() > 8,
            rows,
            levels_id: (!levels.is_empty() || note.is_some()).then(|| "effort".to_string()),
            levels_title: "Thinking".into(),
            levels,
            levels_note: note.map(str::to_string),
            fast: None,
        }
    }

    /// The same, for an agent that has a Fast mode that is off.
    fn with_fast(control: ModelControl) -> ModelControl {
        let fast = chat_options::OtherControl {
            id: "fast-mode".into(),
            name: "Fast mode".into(),
            kind: chat_options::OtherKind::Switch { on: false, on_value: "true".into(), off_value: "false".into() },
            note: Some("1.5x speed".into()),
            rows: Vec::new(),
            chip: None,
            marked: false,
        };
        ModelControl { fast: Some(fast), ..control }
    }

    fn models() -> Vec<ModelRow> {
        vec![
            row("anthropic/claude-sonnet-4-5", "Claude Sonnet 4.5", "Anthropic"),
            row("anthropic/claude-haiku-4-5", "Claude Haiku 4.5", "Anthropic"),
            row("openai/gpt-5.2", "GPT-5.2", "OpenAI"),
            row("openai/o3", "o3", "OpenAI"),
            row("deepseek/deepseek-reasoner", "DeepSeek R1", "DeepSeek"),
        ]
    }

    /// The plan in words: `[Group]` for a label, the title of a model, `-` for the rule, `(Thinking)` for the label of the levels, `>level`
    /// for a level, `(slider)` and `(switch)` for the two forms that take the place of that label and its levels, `"note"` for the note,
    /// `(fast)` for the row of Fast mode, `<none>` for what is said when nothing matches.
    fn told(lines: &[Line]) -> Vec<String> {
        lines
            .iter()
            .map(|line| match line {
                Line::Group(name) => format!("[{name}]"),
                Line::Model(row) => row.title.clone(),
                Line::Rule => "-".to_string(),
                Line::Thinking => "(Thinking)".to_string(),
                Line::Level(level) => format!(">{}", level.value),
                Line::Slider => "(slider)".to_string(),
                Line::Switch => "(switch)".to_string(),
                Line::Note(note) => format!("\"{note}\""),
                Line::Fast(_) => "(fast)".to_string(),
                Line::Nothing => "<none>".to_string(),
            })
            .collect()
    }

    #[test]
    fn with_nothing_typed_every_model_stays_and_each_group_is_told_once_before_its_first_row() {
        let control = control(models(), Vec::new(), None);
        let all = ["[Anthropic]", "Claude Sonnet 4.5", "Claude Haiku 4.5", "[OpenAI]", "GPT-5.2", "o3", "[DeepSeek]", "DeepSeek R1"];
        assert_eq!(told(&plan(&control, "")), all);
        assert_eq!(told(&plan(&control, "   ")), all, "a query of spaces is no query");
    }

    #[test]
    fn a_group_that_has_no_row_left_is_not_told_and_one_that_has_keeps_its_label() {
        let control = control(models(), Vec::new(), None);
        assert_eq!(told(&plan(&control, "sonnet")), ["[Anthropic]", "Claude Sonnet 4.5"]);
        assert_eq!(told(&plan(&control, "5")), ["[Anthropic]", "Claude Sonnet 4.5", "Claude Haiku 4.5", "[OpenAI]", "GPT-5.2"]);
        assert_eq!(told(&plan(&control, "zzz")), ["<none>"], "nothing matches: no label stands alone, and the menu says so");
    }

    #[test]
    fn every_word_must_be_somewhere_in_the_name_the_value_or_the_group() {
        let control = control(models(), Vec::new(), None);
        assert_eq!(told(&plan(&control, "claude 4.5")), ["[Anthropic]", "Claude Sonnet 4.5", "Claude Haiku 4.5"]);
        assert_eq!(told(&plan(&control, "haiku sonnet")), ["<none>"], "both words are asked for");
        assert_eq!(told(&plan(&control, "OPENAI")), ["[OpenAI]", "GPT-5.2", "o3"], "the case does not matter, and the group is searched too");
        assert_eq!(told(&plan(&control, "reasoner")), ["[DeepSeek]", "DeepSeek R1"], "the value is searched, not only the name");
    }

    #[test]
    fn rows_without_a_group_have_no_label_and_a_group_that_comes_back_is_told_again() {
        let plain = control(vec![row("a", "A", ""), row("b", "B", "")], Vec::new(), None);
        assert_eq!(told(&plan(&plain, "")), ["A", "B"]);
        let apart = control(vec![row("a", "A", "One"), row("b", "B", "Two"), row("c", "C", "One")], Vec::new(), None);
        assert_eq!(told(&plan(&apart, "")), ["[One]", "A", "[Two]", "B", "[One]", "C"]);
    }

    #[test]
    fn how_much_it_thinks_follows_the_models_set_apart_by_a_rule_and_a_note_ends_it() {
        // Two levels, one of them off, are one row with a switch; with the note of omp under it. Three that go from less to more are a track.
        let two = levels(&["off", "auto"], 0);
        let omp = control(vec![row("a", "A", ""), row("b", "B", "")], two.clone(), Some("not a reasoning model"));
        assert_eq!(told(&plan(&omp, "")), ["A", "B", "-", "(switch)", "\"not a reasoning model\""]);
        let cursor = control(vec![row("a", "A", "")], two, None);
        assert_eq!(told(&plan(&cursor, "")), ["A", "-", "(switch)"], "no note where the agent says none");
        let claude = control(vec![row("a", "A", "")], levels(&["default", "low", "medium", "high", "max"], 3), None);
        assert_eq!(told(&plan(&claude, "")), ["A", "-", "(slider)"], "the track is one line: it has its own label and no row for a level");
    }

    #[test]
    fn levels_that_a_track_cannot_say_are_the_rows_of_before_with_their_label() {
        let more = |words: &[&str]| told(&plan(&control(vec![row("a", "A", "")], levels(words, 0), None), ""));
        assert_eq!(more(&["low", "medium", "high", "max", "ultra", "extreme", "insane"]), ["A", "-", "(Thinking)", ">low", ">medium", ">high", ">max", ">ultra", ">extreme", ">insane"], "seven levels are more than a track holds");
        assert_eq!(more(&["slow", "fast", "faster"]), ["A", "-", "(Thinking)", ">slow", ">fast", ">faster"], "words that say no order are not put along a track");
        assert_eq!(more(&["high", "low", "medium"]), ["A", "-", "(Thinking)", ">high", ">low", ">medium"], "nor are levels that the agent lists from more to less");
        assert_eq!(more(&["low", "high"]), ["A", "-", "(Thinking)", ">low", ">high"], "two levels that are not an on and an off stay rows");
        assert_eq!(more(&["default", "auto", "high"]), ["A", "-", "(Thinking)", ">default", ">auto", ">high"], "one level with a place on the scale is no scale");
        assert_eq!(more(&["low"]), ["A", "-", "(Thinking)", ">low"], "a list of one is a row");
        let none_lit = control(vec![row("a", "A", "")], vec![level("low"), level("medium"), level("high")], None);
        assert_eq!(told(&plan(&none_lit, "")), ["A", "-", "(Thinking)", ">low", ">medium", ">high"], "a track needs a level that is on to put its knob at");
    }

    #[test]
    fn a_track_is_for_what_has_three_to_six_levels_in_order_and_the_agents_own_choice_is_no_stop_on_the_scale() {
        let track = |words: &[&str]| told(&plan(&control(vec![row("a", "A", "")], levels(words, 1), None), ""));
        for words in [
            &["low", "medium", "high"][..],
            &["default", "low", "medium", "high", "max"],
            &["provider default", "low", "medium", "high"],
            &["off", "auto", "minimal", "low", "medium", "high"],
            &["off", "minimal", "low", "medium", "high", "xhigh"],
            &["low", "medium", "high", "xhigh"],
            &["off", "low", "high", "max"],
        ] {
            assert_eq!(track(words), ["A", "-", "(slider)"], "{words:?}");
        }
    }

    #[test]
    fn a_part_for_thinking_that_has_only_the_note_is_there_and_so_is_one_with_no_models_before_it() {
        let only_note = control(vec![row("a", "A", "")], Vec::new(), Some("only a note"));
        assert_eq!(told(&plan(&only_note, "")), ["A", "-", "(Thinking)", "\"only a note\""], "the note alone is a part of the menu");
        let no_models = control(Vec::new(), vec![level("low"), level("high")], None);
        assert_eq!(told(&plan(&no_models, "")), ["(Thinking)", ">low", ">high"], "no rule stands above what is first");
    }

    #[test]
    fn an_agent_with_nothing_to_choose_has_an_empty_plan_and_a_query_leaves_no_part_for_thinking() {
        assert!(plan(&control(Vec::new(), Vec::new(), None), "").is_empty(), "no models and no levels: nothing is listed");
        let both = control(models(), vec![level("low"), level("high")], Some("a note"));
        assert!(told(&plan(&both, "")).contains(&"(Thinking)".to_string()));
        assert!(!told(&plan(&both, "gpt")).iter().any(|line| line == "(Thinking)" || line.starts_with('>') || line == "-"), "a narrowed menu has the rows that match");
        assert_eq!(told(&plan(&control(Vec::new(), vec![level("low")], None), "low")), ["<none>"], "levels are not searched");
    }

    #[test]
    fn fast_mode_is_the_last_part_of_the_menu_under_how_much_it_thinks_and_no_rule_stands_above_what_is_first() {
        let two = levels(&["off", "auto"], 0);
        let models = || vec![row("a", "A", ""), row("b", "B", "")];
        // Under the track, the switch and the rows of the levels, and under the note that ends them: it is the last of the menu.
        let track = with_fast(control(models(), levels(&["low", "medium", "high"], 1), None));
        assert_eq!(told(&plan(&track, "")), ["A", "B", "-", "(slider)", "(fast)"]);
        let switch = with_fast(control(models(), two.clone(), Some("not a reasoning model")));
        assert_eq!(told(&plan(&switch, "")), ["A", "B", "-", "(switch)", "\"not a reasoning model\"", "(fast)"], "under the note too");
        let rows = with_fast(control(models(), levels(&["low", "high"], 0), None));
        assert_eq!(told(&plan(&rows, "")), ["A", "B", "-", "(Thinking)", ">low", ">high", "(fast)"]);
        // An agent that says nothing of how much it thinks has the rule between the models and Fast mode: the one rule of the menu.
        let none = with_fast(control(models(), Vec::new(), None));
        assert_eq!(told(&plan(&none, "")), ["A", "B", "-", "(fast)"]);
        // With no model to list it is the first and the only row, and nothing is above it.
        assert_eq!(told(&plan(&with_fast(control(Vec::new(), Vec::new(), None)), "")), ["(fast)"]);
        assert_eq!(told(&plan(&with_fast(control(Vec::new(), levels(&["low", "high"], 0), None)), "")), ["(Thinking)", ">low", ">high", "(fast)"]);
        // The agent that has none has no such row, whatever else the menu has.
        assert!(!told(&plan(&control(models(), two, None), "")).contains(&"(fast)".to_string()));
    }

    #[test]
    fn fast_mode_is_not_listed_while_a_query_is_typed_it_is_not_what_is_searched_for() {
        let fast = with_fast(control(models(), levels(&["low", "medium", "high"], 1), None));
        assert_eq!(told(&plan(&fast, "sonnet")), ["[Anthropic]", "Claude Sonnet 4.5"]);
        assert_eq!(told(&plan(&fast, "fast")), ["<none>"], "no model has these words: Fast mode is not found by searching the models");
        assert_eq!(told(&plan(&with_fast(control(Vec::new(), Vec::new(), None)), "fast")), ["<none>"]);
    }

    #[test]
    fn the_menu_is_searched_only_where_a_word_is_typed() {
        assert!(!searching("") && !searching("  \t "));
        assert!(searching("gpt") && searching(" gpt "));
    }
}
