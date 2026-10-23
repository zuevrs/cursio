use super::*;

// ---- the menus of the model, of how much it thinks, and of the mode -----------------------------------------------------------------
// (what the menus are built from is `chat_options::footer`'s, tested in `chat_options.rs`; these read what the window draws of it: how
// high a row is, what stands before and after what, and what a key does in the open menu. Each menu is opened by a click on its chip.)

/// How high a row of one line is in a menu: what every menu gives a row (`controls::MENU_ROW`, which the kit's 2 points between rows
/// make a pitch of 32) and more than the line of a name at 12.5 needs. A row that is taller than this has a second line.
const LINE_ROW: f32 = crate::controls::MENU_ROW;
/// How high one line of small print in a menu is (a note under the name of a mode, the note under the levels).
pub(super) const NOTE_LINE: f32 = 15.0;

/// What each of the seven agents says of its settings (omp twice: with a model that reasons and with one that does not), as the window
/// is told it: what to call the case, who the agent is, and the settings, as `learn_settings` made them of its real payload.
pub(super) fn the_seven() -> Vec<(&'static str, &'static str, Vec<chat::Setting>)> {
    use crate::chat_options::fixtures;
    vec![
        ("omp, a model that does not reason", "omp", fixtures::learned(&fixtures::omp_non_reasoning())),
        ("omp, a model that reasons", "omp", fixtures::learned(&fixtures::omp_reasoning())),
        ("Claude Code", "Claude", fixtures::learned(&fixtures::claude_code())),
        ("Codex", "Codex", fixtures::learned(&fixtures::codex())),
        ("Cursor Agent", "Cursor", fixtures::learned(&fixtures::cursor_select())),
        ("OpenCode", "OpenCode", fixtures::learned(&fixtures::opencode())),
        ("Pi", "Pi", fixtures::learned(&fixtures::pi())),
        ("dsh", "dsh", fixtures::learned(&fixtures::dsh())),
    ]
}

/// A model setting as a stand-in agent says it: a list of `(group, value, name, note)` and the value in use. No agent runs.
pub(super) fn models_of(list: &[(&str, &str, &str, &str)], current: &str) -> chat::Setting {
    chat::Setting {
        id: "model".into(),
        name: "Model".into(),
        category: "model".into(),
        current: current.into(),
        choices: list
            .iter()
            .map(|(group, value, name, note)| chat::Choose { value: (*value).into(), name: (*name).into(), note: (*note).into(), group: (*group).into() })
            .collect(),
        note: String::new(),
    }
}

/// How much it thinks, as the stand-in says it.
pub(super) fn levels_of(current: &str) -> chat::Setting {
    let choices = ["low", "medium", "high"]
        .iter()
        .map(|level| chat::Choose { value: (*level).into(), name: level.to_uppercase()[..1].to_string() + &level[1..], note: String::new(), group: String::new() })
        .collect();
    chat::Setting { id: "effort".into(), name: "Effort".into(), category: "thought_level".into(), current: current.into(), choices, note: String::new() }
}

/// How much it thinks, as the stand-in says it, with the levels that it is given (`(value, name, note)`) and the one in use: the setting
/// that a stand-in agent of `FAKE_LEVEL_SET` makes. Three to six that go from less to more are a track in the menu of the model, and
/// what does not is the rows of before.
pub(super) fn levels_among(id: &str, list: &[(&str, &str, &str)], current: &str) -> chat::Setting {
    let choices = list
        .iter()
        .map(|(value, name, note)| chat::Choose { value: (*value).into(), name: (*name).into(), note: (*note).into(), group: String::new() })
        .collect();
    chat::Setting { id: id.into(), name: "Effort".into(), category: "thought_level".into(), current: current.into(), choices, note: String::new() }
}

/// The thirty models of a gateway, in groups, as the stand-in of the scripts lists them (`FAKE_MODELS=30`): a few say what they are for.
pub(super) fn thirty_models() -> chat::Setting {
    let list = [
        ("Anthropic", "anthropic/claude-opus-4-5", "Claude Opus 4.5", "The most capable, for work that has many parts"),
        ("Anthropic", "anthropic/claude-sonnet-4-5", "Claude Sonnet 4.5", "Everyday coding"),
        ("Anthropic", "anthropic/claude-haiku-4-5", "Claude Haiku 4.5", "Quick and light"),
        ("Anthropic", "anthropic/claude-sonnet-4", "Claude Sonnet 4", ""),
        ("Anthropic", "anthropic/claude-opus-4-1", "Claude Opus 4.1", ""),
        ("Anthropic", "anthropic/claude-3-7-sonnet-thinking", "Claude 3.7 Sonnet (thinking)", "Shows how it reasons before it answers"),
        ("OpenAI", "openai/gpt-5.2", "GPT-5.2", ""),
        ("OpenAI", "openai/gpt-5.2-mini", "GPT-5.2 mini", "Quick and light"),
        ("OpenAI", "openai/gpt-5.1-codex", "GPT-5.1 Codex", "Tuned for long coding sessions"),
        ("OpenAI", "openai/gpt-5", "GPT-5", ""),
        ("OpenAI", "openai/o3", "o3", "Reasons for a long time on hard problems"),
        ("OpenAI", "openai/o4-mini", "o4-mini", ""),
        ("OpenAI", "openai/gpt-4.1", "GPT-4.1", ""),
        ("Google", "google/gemini-3-pro", "Gemini 3 Pro", ""),
        ("Google", "google/gemini-3-flash", "Gemini 3 Flash", "Quick and light"),
        ("Google", "google/gemini-2.5-pro", "Gemini 2.5 Pro", ""),
        ("Google", "google/gemini-2.5-flash", "Gemini 2.5 Flash", ""),
        ("DeepSeek", "deepseek/deepseek-v4", "DeepSeek V4", ""),
        ("DeepSeek", "deepseek/deepseek-v4-flash", "DeepSeek V4 Flash", "Quick and light"),
        ("DeepSeek", "deepseek/deepseek-reasoner", "DeepSeek R1", "Reasons before it answers"),
        ("DeepSeek", "deepseek/deepseek-chat", "DeepSeek V3", ""),
        ("Qwen", "qwen/qwen3-coder", "Qwen3 Coder", ""),
        ("Qwen", "qwen/qwen3-max", "Qwen3 Max", ""),
        ("Qwen", "qwen/qwq-32b", "QwQ 32B", ""),
        ("Mistral", "mistral/devstral-medium", "Devstral Medium", ""),
        ("Mistral", "mistral/codestral", "Codestral", ""),
        ("Others", "xai/grok-4", "Grok 4", ""),
        ("Others", "xai/grok-code-fast", "Grok Code Fast", "Quick and light"),
        ("Others", "moonshot/kimi-k2", "Kimi K2", ""),
        ("Others", "zai/glm-4.6", "GLM-4.6", ""),
    ];
    assert_eq!(list.len(), 30);
    models_of(&list, "anthropic/claude-sonnet-4-5")
}

/// Which of the settings a chip is for: what the chip is known by to the window (`("setting", at)`).
pub(super) fn chip_of(items: &[chat::Setting], id: &str) -> usize {
    items.iter().position(|setting| setting.id == id).unwrap_or_else(|| panic!("no setting {id} among {items:?}"))
}

/// Tells the chat which agent it has and what that agent says of its settings, opens the menu of the chip `at` (the menu that is open
/// is closed first), and reads what the open menu draws. A chip of the model that has more than one thing to choose among opens the first
/// menu (`Context`, `Effort`, `Model`), and the list that most of these tests read is the list of its `Model` row: it is opened too
/// (`open_part` opens another one).
pub(super) fn open_menu(window: &mut Window, cx: &mut App, terminal: &Entity<Terminal>, view: &Entity<ChatView>, who: &str, items: &[chat::Setting], at: usize) -> Boxes {
    close_menu(window, cx);
    terminal.update(cx, |terminal, cx| {
        let hello = Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) };
        terminal.hears(&[hello, Event::Settings { items: items.to_vec() }], cx);
    });
    view.update(cx, |_, cx| cx.notify());
    window.render_frame(cx);
    window.click(("setting", at), cx);
    window.render_frame(cx);
    crate::probe::forget();
    window.render_frame(cx);
    if boxes_drawn().contains_key("chat-model-row-model") {
        return open_part(window, cx, "model");
    }
    boxes_drawn()
}

/// Opens the list of a row of the first menu of the model's chip (`context`, `effort` or `model`) with a press on the row, and reads what
/// is drawn.
pub(super) fn open_part(window: &mut Window, cx: &mut App, part: &str) -> Boxes {
    click_on(window, cx, &format!("chat-model-row-{part}"));
    drawn_again(window, cx)
}

/// What the menu of the chip `at` draws, for a test that opens one menu after another. The menu that is open is closed in an update of
/// its own: a menu is gone after the update that pressed Escape, and a chip that is clicked while the old menu is still there is a click
/// outside it, which closes the one that was to open.
pub(super) fn menu_boxes(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, who: &str, items: &[chat::Setting], at: usize) -> Boxes {
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        open_menu(window, cx, terminal, view, who, items, at)
    })
    .unwrap()
}

/// Closes the menu that is open with Escape, as a hand does: the list beside a row of the first menu first and the first menu next, so
/// one press more for each. Nothing is pressed when no menu is open: a row of a menu is known as `chat-setting-{id}-{value}`, and the chip
/// that opens it as `chat-setting-{id}`, with one dash fewer; the first menu of the model is `chat-model-menu`.
pub(super) fn close_menu(window: &mut Window, cx: &mut App) {
    for _ in 0..3 {
        let boxes = drawn_again(window, cx);
        let open = boxes.contains_key("chat-model-menu") || names_with(&boxes, "chat-setting-").iter().any(|name| name.matches('-').count() >= 3);
        if !open {
            return;
        }
        window.press("escape", cx);
        window.render_frame(cx);
    }
}

/// What the window draws now, once what was drawn before is forgotten.
pub(super) fn drawn_again(window: &mut Window, cx: &mut App) -> Boxes {
    window.render_frame(cx);
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

/// The names of the boxes that begin with `prefix`, in the order of the screen from the top.
pub(super) fn names_with(boxes: &Boxes, prefix: &str) -> Vec<String> {
    let mut names: Vec<(&String, f32)> = boxes.iter().filter(|(name, _)| name.starts_with(prefix)).map(|(name, at)| (name, at.1)).collect();
    names.sort_by(|a, b| a.1.total_cmp(&b.1));
    names.into_iter().map(|(name, _)| name.clone()).collect()
}

/// Where the pointer is put, as a hand puts it: over the middle of what is drawn under `name`.
pub(super) fn point_at(window: &mut Window, cx: &mut App, name: &str) {
    let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is drawn"));
    let position = gpui_kit::point(px(x), px(y));
    window.dispatch_event(gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers: gpui_kit::Modifiers::none() }), cx);
    window.render_frame(cx);
}

/// The place in the open menu of the row that is lit, which a key lit (a menu has its rows in the order they were given: the field of the
/// search is the first of them when there is one, then the labels and the rows).
pub(super) fn lit_row(window: &Window) -> Option<usize> {
    let lit: Vec<usize> = gpui_kit::base::test_support::snapshots(window)
        .iter()
        .filter(|row| row.role() == Some(gpui_kit::Role::MenuItem) && row.selected() == Some(true))
        .filter_map(|row| match row.path().last() {
            Some(gpui_kit::ElementId::Integer(at)) => Some(*at as usize),
            _ => None,
        })
        .collect();
    assert!(lit.len() <= 1, "one row is lit at a time: {lit:?}");
    lit.first().copied()
}

#[gpui_kit::test]
fn every_model_in_the_menu_is_one_line_with_a_brain_after_the_name_of_each_that_thinks(cx: &mut TestAppContext) {
    // The values of the models that think, by agent: the one in use where the agent has levels to choose among, and any whose name says
    // that it reasons (`chat_options::model_thinks`). What is said of a model in more words is its tooltip, and is never a second line.
    let thinking: [&[&str]; 8] = [
        &[],
        &["llm-router/glm-5.3-flashx"],
        &["default"],
        &["gpt-5.4", "o3"],
        &["claude-4.5-sonnet"],
        &["anthropic/claude-sonnet-4-5"],
        &["anthropic/claude-sonnet-4-5"],
        &["deepseek/deepseek-chat", "deepseek/deepseek-reasoner"],
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    for ((agent, who, items), thinking) in the_seven().into_iter().zip(thinking) {
        let control = crate::chat_options::footer(who, &items).model.expect("every agent has the chip of the model");
        let boxes = menu_boxes(cx, handle, &terminal, &view, who, &items, chip_of(&items, &control.id));
        assert!(!control.rows.is_empty(), "{agent}: it has models to choose among");
        for row in &control.rows {
            let slug = crate::probe::slug(&row.value, || "value".to_string());
            let name = format!("chat-setting-{}-{slug}", control.id);
            let there = *boxes.get(&name).unwrap_or_else(|| panic!("{agent}: no row {name} in the open menu: {boxes:?}"));
            assert!((there.3 - LINE_ROW).abs() <= 0.5, "{agent}: {name} is one line, {LINE_ROW} high, and is {} high", there.3);
            assert_eq!(row.thinks, thinking.contains(&row.value.as_str()), "{agent}: {}: the model of it says whether it thinks", row.value);
            let brain = boxes.get(&format!("chat-menu-{}-{slug}-brain", control.id)).copied();
            assert_eq!(brain.is_some(), row.thinks, "{agent}: a brain is after the name of {} when it thinks, and only then: {boxes:?}", row.value);
            if let Some(brain) = brain {
                let title = *boxes.get(&format!("chat-menu-{}-{slug}-title", control.id)).unwrap_or_else(|| panic!("{agent}: the name of {} is known: {boxes:?}", row.value));
                let small = crate::controls::ICON_SMALL;
                assert!((brain.2 - small).abs() <= 0.5 && (brain.3 - small).abs() <= 0.5, "{agent}: the brain is {small} points, the small picture beside words: {brain:?}");
                let gap = brain.0 - (title.0 + title.2);
                assert!((0.0..=12.0).contains(&gap), "{agent}: the brain is after the name, close to it, {gap} from its end: {brain:?} {title:?}");
                assert!(((brain.1 + brain.3 / 2.0) - (title.1 + title.3 / 2.0)).abs() <= 1.5, "{agent}: the brain is in the middle of the line: {brain:?} {title:?}");
                assert!(brain.0 + brain.2 <= there.0 + there.2 + 0.5, "{agent}: the brain is inside the row: {brain:?} {there:?}");
            }
        }
        // The rows of one group are one under the other with no gap, a line each.
        let tops: Vec<f32> = control.rows.iter().map(|row| boxes[&format!("chat-setting-{}-{}", control.id, crate::probe::slug(&row.value, || "value".to_string()))].1).collect();
        assert!(tops.windows(2).all(|pair| pair[1] > pair[0]), "{agent}: the models are in the order the agent lists them: {tops:?}");
    }
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

#[gpui_kit::test]
fn a_group_of_models_is_told_once_by_a_quiet_label_before_its_first_row_and_a_menu_without_groups_has_no_label(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    for (agent, who, items) in the_seven() {
        let id = crate::chat_options::footer(who, &items).model.expect("a model").id;
        let boxes = menu_boxes(cx, handle, &terminal, &view, who, &items, chip_of(&items, &id));
        let labels = names_with(&boxes, "chat-model-group-");
        if who != "dsh" {
            assert!(labels.is_empty(), "{agent}: its models are not in groups, so no label is told: {labels:?}");
            continue;
        }
        // dsh groups its models in DeepSeek (V3, R1) and Anthropic (Sonnet): each label stands once, above the first row of its group.
        assert_eq!(labels, ["chat-model-group-deepseek", "chat-model-group-anthropic"], "{agent}: a label for each group, in the order of the agent");
        let top = |name: &str| boxes.get(name).unwrap_or_else(|| panic!("{agent}: no {name} in {boxes:?}")).1;
        let (v3, r1, sonnet) = ("chat-setting-model-deepseek-deepseek-chat", "chat-setting-model-deepseek-deepseek-reasoner", "chat-setting-model-anthropic-claude-sonnet-4-5");
        let order = || format!("{:?}", [("deepseek", top("chat-model-group-deepseek")), ("v3", top(v3)), ("r1", top(r1)), ("anthropic", top("chat-model-group-anthropic")), ("sonnet", top(sonnet))]);
        assert!(top("chat-model-group-deepseek") < top(v3) && top(v3) < top(r1), "{agent}: the label is above the first row of its group: {}", order());
        assert!(top(r1) < top("chat-model-group-anthropic") && top("chat-model-group-anthropic") < top(sonnet), "{agent}: and the next label is between the groups: {}", order());
        // A label is a line of its own, no taller than a row, and its words begin where the names of the rows do.
        let (label, title) = (boxes["chat-model-group-deepseek"], boxes["chat-menu-model-deepseek-deepseek-chat-title"]);
        assert!(label.3 <= LINE_ROW + 0.5, "{agent}: a label is a line: {label:?}");
        assert!((label.0 - title.0).abs() <= 0.5, "{agent}: a label begins where the names do: {label:?} {title:?}");
    }
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

#[gpui_kit::test]
fn what_a_model_is_for_is_the_tooltip_of_its_row_and_a_row_that_has_no_such_words_has_no_tooltip(cx: &mut TestAppContext) {
    use crate::chat_options::fixtures;
    // Claude Code says what each of its models is for; Cursor Agent says nothing of its own.
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let cases = [("Claude", fixtures::learned(&fixtures::claude_code()), "chat-setting-model-opus", true), ("Cursor", fixtures::learned(&fixtures::cursor_select()), "chat-setting-model-gpt-5-2", false)];
    for (who, items, row, tip) in cases {
        let at = chip_of(&items, "model");
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(860.0), px(760.0)));
            window.bounds_changed(cx);
            let boxes = open_menu(window, cx, &terminal, &view, who, &items, at);
            assert!((boxes[row].3 - LINE_ROW).abs() <= 0.5, "{who}: the row is one line whatever is said of it: {:?}", boxes[row]);
            assert!(!boxes.contains_key("tooltip"), "{who}: nothing is said before the pointer is on a row");
            point_at(window, cx, row);
        })
        .unwrap();
        // The tooltip of the window comes after the pointer has rested on a row.
        rested(cx);
        cx.update_window(handle, |_, window, cx| {
            let boxes = drawn_again(window, cx);
            assert_eq!(boxes.contains_key("tooltip"), tip, "{who}: {row} has a tooltip where the agent says what the model is for, and none where it does not: {boxes:?}");
            if tip {
                let (tooltip, there) = (boxes["tooltip"], boxes[row]);
                // It comes 12 points under the pointer, which is on the middle of the row: beside the row, or under the line of the row's
                // words (half a line is 8 points), so that it hides no word of its row. A row of 30 points has its last 3 under it.
                assert!(tooltip.0 >= there.0 + there.2 - 1.0 || tooltip.0 + tooltip.2 <= there.0 + 1.0 || tooltip.1 + tooltip.3 <= there.1 + 1.0 || tooltip.1 >= there.1 + there.3 / 2.0 + 8.0, "{who}: the tooltip is not over the words of its row: {tooltip:?} {there:?}");
                assert!((boxes[row].3 - LINE_ROW).abs() <= 0.5, "{who}: and the row did not grow a line for it: {:?}", boxes[row]);
            }
            close_menu(window, cx);
        })
        .unwrap();
    }
}

/// The pointer put at a point of the window, as a hand puts it, and the frame that follows.
pub(super) fn point_to(window: &mut Window, cx: &mut App, x: f32, y: f32) {
    let position = gpui_kit::point(px(x), px(y));
    window.dispatch_event(gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers: gpui_kit::Modifiers::none() }), cx);
    window.render_frame(cx);
}

/// Waited for, as a hand rests: past the half second GPUI keeps before it builds a tooltip and the tenth of one that the window adds,
/// and past the time that the tooltip is kept out of sight by the clock of the window's motion (`widgets::now`), which is not the test's.
pub(super) fn rested(cx: &mut TestAppContext) {
    let time = std::time::Duration::from_millis(1500);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
}

/// A bar of 360 points that has the sandbox, the approval, the ring and the voice behind its three dots.
pub(super) fn crowded_bar() -> Vec<Event> {
    let items = vec![
        setting("mode", "Mode", "mode", "auto", "Auto (balanced)"),
        setting("model", "Model", "model", "opus", "Claude 4.5 Opus (extended)"),
        setting("effort", "Effort", "thought_level", "high", "High effort"),
        setting("sandbox", "Sandbox", "other", "ws", "workspace-write"),
        setting("approval", "Approval", "other", "ask", "on-request"),
    ];
    vec![Event::Settings { items }, Event::Usage { used: 42_000, size: 100_000, cost: None }]
}

#[gpui_kit::test]
fn the_dots_have_no_tooltip_over_the_list_they_opened_whether_the_press_came_before_the_tooltip_or_after(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, crowded_bar());
    // The control: a pointer that rests on the dots with nothing pressed is told what they are.
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 360.0);
        point_at(window, cx, "chat-more");
    })
    .unwrap();
    rested(cx);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_again(window, cx);
        assert!(boxes.contains_key("tooltip"), "a pointer at rest on the dots is told what they are: {:?}", names_with(&boxes, ""));
        // A press after the tooltip came: the list opens, and the window takes the tooltip away with the press.
        click_on(window, cx, "chat-more");
        let open = drawn_again(window, cx);
        assert!(open.contains_key("chat-setting-sandbox-ws"), "the press opened the list: {:?}", names_with(&open, "chat-"));
        assert!(!open.contains_key("tooltip"), "the tooltip is gone with the press: {:?}", names_with(&open, ""));
        window.press("escape", cx);
        point_to(window, cx, 4.0, 4.0);
    })
    .unwrap();
    rested(cx);
    // A press that came before the tooltip did: the pointer arrives and the press is on it at once, as a hand clicks what it aims at.
    cx.update_window(handle, |_, window, cx| {
        let shut = drawn_again(window, cx);
        assert!(!shut.contains_key("chat-setting-sandbox-ws") && !shut.contains_key("tooltip"), "the list is shut and the pointer is away: {:?}", names_with(&shut, ""));
        point_at(window, cx, "chat-more");
        click_on(window, cx, "chat-more");
        let open = drawn_again(window, cx);
        assert!(open.contains_key("chat-setting-sandbox-ws"), "the press opened the list: {:?}", names_with(&open, "chat-"));
    })
    .unwrap();
    // GPUI builds the tooltip half a second after the pointer came, and the list is open then.
    rested(cx);
    cx.update_window(handle, |_, window, cx| {
        let open = drawn_again(window, cx);
        assert!(open.contains_key("chat-setting-sandbox-ws"), "the list is still open: {:?}", names_with(&open, "chat-"));
        assert!(!open.contains_key("tooltip"), "the dots say nothing over the list they opened: {:?}", names_with(&open, ""));
        window.press("escape", cx);
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_tooltip_of_the_dots_does_not_come_back_as_their_list_closes_under_a_pointer_that_has_not_moved_and_comes_when_it_has_rested_again(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, crowded_bar());
    // The press that opens the list and the press that shuts it, one after the other, with the pointer where it came: GPUI is still
    // waiting for the half second after which it builds the tooltip, and the list is shut by then.
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 360.0);
        point_at(window, cx, "chat-more");
        click_on(window, cx, "chat-more");
        let open = drawn_again(window, cx);
        assert!(open.contains_key("chat-setting-sandbox-ws"), "the first press opened the list: {:?}", names_with(&open, "chat-"));
        click_on(window, cx, "chat-more");
        let shut = drawn_again(window, cx);
        assert!(!shut.contains_key("chat-setting-sandbox-ws"), "the second press shut it: {:?}", names_with(&shut, "chat-"));
    })
    .unwrap();
    rested(cx);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_again(window, cx);
        assert!(!boxes.contains_key("tooltip"), "no tooltip at the moment the list closes, under a pointer that has not moved: {:?}", names_with(&boxes, ""));
        // The pointer goes away and comes back to the dots, a little off the place where it pressed, and rests.
        point_to(window, cx, 4.0, 4.0);
        let (x, y) = crate::probe::centre("chat-more").expect("the dots are drawn");
        point_to(window, cx, x + 3.0, y);
    })
    .unwrap();
    rested(cx);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_again(window, cx);
        assert!(boxes.contains_key("tooltip"), "the dots say what they are once the pointer has gone and rested on them again: {:?}", names_with(&boxes, ""));
    })
    .unwrap();
}

#[gpui_kit::test]
fn how_much_it_thinks_is_a_part_of_the_menu_of_the_model_as_a_track_a_switch_or_rows_and_the_note_of_omp_under_it(cx: &mut TestAppContext) {
    use crate::chat_options::fixtures;
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    // Claude Code: five levels that go from less to more, none of them needing a note: ONE track, with its label over it, under the models.
    let items = fixtures::learned(&fixtures::claude_code());
    let boxes = menu_boxes(cx, handle, &terminal, &view, "Claude", &items, chip_of(&items, "model"));
    let top = |name: &str| boxes.get(name).unwrap_or_else(|| panic!("no {name} in {boxes:?}")).1;
    let stops = names_with(&boxes, "chat-level-stop-");
    assert!(
        top("chat-setting-model-haiku") < top("chat-level-slider") && top("chat-level-slider") <= top("chat-model-thinking") && top("chat-model-thinking") < top(&stops[0]),
        "the models, then the block of the track that has its label at its head and the stops under it"
    );
    assert_eq!(stops.len(), 5, "a stop for each level the agent has: {stops:?}");
    assert!(names_with(&boxes, "chat-setting-effort-").is_empty(), "and no row for a level: {boxes:?}");
    assert!(names_with(&boxes, "chat-setting-agent-").is_empty(), "the agents are not in this menu: the name of the agent is the door to them: {boxes:?}");
    assert!(!boxes.contains_key("chat-model-levels-note"), "an agent that has levels to choose among says nothing of them");
    assert!(boxes["chat-model-thinking"].3 <= LINE_ROW + 0.5, "the label is a line: {:?}", boxes["chat-model-thinking"]);
    // omp with a model that does not reason: an Off and an Auto are one row with a switch (it says Thinking itself, and has no label over
    // it), and under it the note, small, on at most two lines.
    let items = fixtures::learned(&fixtures::omp_non_reasoning());
    let boxes = menu_boxes(cx, handle, &terminal, &view, "omp", &items, chip_of(&items, "model"));
    let top = |name: &str| boxes.get(name).unwrap_or_else(|| panic!("no {name} in {boxes:?}")).1;
    assert!(!boxes.contains_key("chat-model-thinking") && !boxes.contains_key("chat-level-slider"), "a switch has no label and no track over it: {boxes:?}");
    assert!((boxes["chat-setting-thinking-switch"].3 - LINE_ROW).abs() <= 0.5, "the switch is one row: {:?}", boxes["chat-setting-thinking-switch"]);
    assert!(top("chat-setting-thinking-switch") < top("chat-model-levels-note"), "the note is under the switch");
    let note = boxes["chat-model-levels-note"];
    assert!(note.3 <= 2.0 * NOTE_LINE + 0.5 && note.3 >= NOTE_LINE - 0.5, "the note is one or two lines of small print, none cut: {note:?}");
    // Levels that do not go from less to more, or that are more than a track holds, are the rows of before: a label and a row each.
    for (what, list) in [
        ("seven levels", vec![("a", "Low", ""), ("b", "Medium", ""), ("c", "High", ""), ("d", "Max", ""), ("e", "Ultra", ""), ("f", "Extreme", ""), ("g", "Insane", "")]),
        ("levels of no order", vec![("slow", "Slow", ""), ("fast", "Fast", ""), ("faster", "Faster", "")]),
    ] {
        let items = vec![models_of(&[("", "a", "Alpha", ""), ("", "b", "Beta", "")], "a"), levels_among("effort", &list, list[0].0)];
        let boxes = menu_boxes(cx, handle, &terminal, &view, "Claude", &items, 0);
        assert!(!boxes.contains_key("chat-level-slider") && names_with(&boxes, "chat-level-stop-").is_empty(), "{what}: no track: {boxes:?}");
        let rows = names_with(&boxes, "chat-setting-effort-");
        assert_eq!(rows, list.iter().map(|(value, _, _)| format!("chat-setting-effort-{value}")).collect::<Vec<_>>(), "{what}: a row for each level, in the agent's order");
        assert!(rows.iter().all(|row| (boxes[row].3 - LINE_ROW).abs() <= 0.5), "{what}: every level is one line");
        assert!(boxes["chat-setting-model-b"].1 < boxes["chat-model-thinking"].1 && boxes["chat-model-thinking"].1 < boxes[&rows[0]].1, "{what}: the models, a label, the levels");
    }
    // An agent with no setting for how much it thinks has no such part: no label, no track, no level, no note.
    let items = vec![models_of(&[("", "a", "Alpha", ""), ("", "b", "Beta", "")], "a")];
    let boxes = menu_boxes(cx, handle, &terminal, &view, "omp", &items, 0);
    assert!(boxes.contains_key("chat-setting-model-a") && boxes.contains_key("chat-setting-model-b"), "its models are there: {boxes:?}");
    assert!(!boxes.contains_key("chat-model-thinking") && !boxes.contains_key("chat-model-levels-note") && !boxes.contains_key("chat-level-slider"), "and no part for how much it thinks: {boxes:?}");
    assert!(names_with(&boxes, "chat-setting-effort-").is_empty() && names_with(&boxes, "chat-setting-thinking-").is_empty(), "no level: {boxes:?}");
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

#[gpui_kit::test]
fn the_label_and_the_note_among_the_levels_cannot_be_chosen_and_a_level_can(cx: &mut TestAppContext) {
    use crate::chat_options::fixtures;
    // The link is down, so that a choice that was made shows as a note of the window that it did not go; a click on the label of the
    // levels or on the note under them is no choice and leaves the menu as it was. The switch of omp is one row, a press on it is a choice
    // and shuts the menu as every row does; a stop of the track is a choice too, and the menu stays open (the knob may be moved again);
    // and a row of the levels that are not a track shuts it.
    let omp = fixtures::learned(&fixtures::omp_non_reasoning());
    let (_guard, handle, terminal, view) = chat_window(cx, false, vec![]);
    // Each step is an update of the window: a menu is closed after the update that chose in it.
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        open_menu(window, cx, &terminal, &view, "omp", &omp, chip_of(&omp, "model"));
        click_on(window, cx, "chat-model-levels-note");
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_again(window, cx);
        assert!(boxes.contains_key("chat-setting-thinking-switch"), "the menu is still open after a click on the note: {boxes:?}");
        assert!(notes(&terminal, cx).is_empty(), "and nothing was asked of the agent: {:?}", notes(&terminal, cx));
        click_on(window, cx, "chat-setting-thinking-switch");
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(notes(&terminal, cx), [NOT_SENT_RECONNECTING], "the switch is a choice: the agent is asked");
        let boxes = drawn_again(window, cx);
        assert!(!boxes.contains_key("chat-setting-thinking-switch"), "and the menu is closed by it: {boxes:?}");
    })
    .unwrap();
    // The track: the label is no choice, a stop is.
    let claude = fixtures::learned(&fixtures::claude_code());
    cx.update_window(handle, |_, window, cx| {
        open_menu(window, cx, &terminal, &view, "Claude", &claude, chip_of(&claude, "model"));
        click_on(window, cx, "chat-model-thinking");
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_again(window, cx);
        assert!(boxes.contains_key("chat-level-slider"), "the menu is still open after a click on the label of the track: {boxes:?}");
        forget_told();
        click_on(window, cx, "chat-level-stop-max");
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(said_so(), [chat::Input::Set { id: "effort".into(), value: "max".into() }], "a stop is a choice: the agent is asked, once");
        assert!(drawn_again(window, cx).contains_key("chat-level-slider"), "and the menu stays open");
    })
    .unwrap();
    // The rows of levels that are no track.
    let items = vec![models_of(&[("", "a", "Alpha", ""), ("", "b", "Beta", "")], "a"), levels_among("effort", &[("slow", "Slow", ""), ("fast", "Fast", ""), ("faster", "Faster", "")], "slow")];
    cx.update_window(handle, |_, window, cx| {
        open_menu(window, cx, &terminal, &view, "Claude", &items, 0);
        click_on(window, cx, "chat-model-thinking");
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        assert!(drawn_again(window, cx).contains_key("chat-setting-effort-fast"), "the menu is still open after a click on the label of the rows");
        forget_told();
        click_on(window, cx, "chat-setting-effort-fast");
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(said_so(), [chat::Input::Set { id: "effort".into(), value: "fast".into() }], "a row is a choice");
        assert!(!drawn_again(window, cx).contains_key("chat-setting-effort-fast"), "and the menu is closed by it");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_search_is_there_with_thirty_models_and_not_with_three_and_the_rest_of_the_menu_looks_the_same(cx: &mut TestAppContext) {
    use crate::chat_options::fixtures;
    // Each step is a window update of its own: what the menu does when it opens and when a word is typed (the keyboard goes to the
    // field, the menu is made again for the words) is done after the update it was begun in.
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let three = fixtures::learned(&fixtures::omp_non_reasoning());
    let items = vec![thirty_models(), levels_of("medium")];
    // Three: omp's own list. No field.
    let few = menu_boxes(cx, handle, &terminal, &view, "omp", &three, chip_of(&three, "model"));
    assert!(!few.contains_key("chat-model-search"), "three models are no list to search: {few:?}");
    // Thirty: the same menu with a field at its head.
    let many = menu_boxes(cx, handle, &terminal, &view, "omp", &items, chip_of(&items, "model"));
    let field = *many.get("chat-model-search").unwrap_or_else(|| panic!("thirty models have a field to search in: {many:?}"));
    let first = "chat-model-group-anthropic";
    assert!(field.1 + field.3 <= many[first].1 + 1.0, "the field is at the head, above the first label: {field:?} {:?}", many[first]);
    // The same rows: as high, and in the same place from the left; the same labels; the same part for how much it thinks.
    let (a, b) = (few["chat-setting-model-llm-router-deepseek"], many["chat-setting-model-anthropic-claude-opus-4-5"]);
    assert!((a.3 - b.3).abs() <= 0.5 && (a.0 - b.0).abs() <= 0.5, "a row of three and a row of thirty look the same: {a:?} {b:?}");
    assert!(many["chat-model-thinking"].3 <= LINE_ROW + 0.5, "the label of the part for thinking is a line, as it is where there are three models");
    assert!((many["chat-level-slider"].2 - b.2).abs() <= 0.5 && many["chat-level-stop-low"].3 >= crate::controls::HIT, "and the track is as wide as the rows, with stops that are pressed: {:?} {b:?} {:?}", many["chat-level-slider"], many["chat-level-stop-low"]);
    assert!((field.3 - 28.0).abs() <= 0.5 && field.0 >= b.0 - 1.0, "the field is a line like the rest, in the column of the rows: {field:?} {b:?}");
    // The keyboard is in the field when the menu has opened: what is typed is what is searched for.
    cx.update_window(handle, |_, window, cx| window.input("gemini", cx)).unwrap();
    let narrowed = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    let rows = names_with(&narrowed, "chat-setting-model-");
    let gemini = ["gemini-3-pro", "gemini-3-flash", "gemini-2-5-pro", "gemini-2-5-flash"].map(|model| format!("chat-setting-model-google-{model}"));
    assert_eq!(rows, gemini, "typing narrows the list to what has the word, in the order of the agent");
    assert_eq!(names_with(&narrowed, "chat-model-group-"), ["chat-model-group-google"], "a group that has no row left has no label, and one that has keeps it");
    assert!(narrowed.contains_key("chat-model-search"), "the field stays: {narrowed:?}");
    // A menu that is narrowed has the rows that match and nothing else: Enter takes a model, and nothing that is not one can be lit.
    assert!(
        !narrowed.contains_key("chat-model-thinking") && !narrowed.contains_key("chat-level-slider") && names_with(&narrowed, "chat-level-stop-").is_empty(),
        "no levels while words are typed: {narrowed:?}"
    );
    // What is left is as high and as wide as a row is, and no row has moved from its column, though the row that was checked is gone
    // from the list (the menu keeps the place of the check, and is as wide as it was).
    assert!(
        rows.iter().all(|row| (narrowed[row].3 - LINE_ROW).abs() <= 0.5 && (narrowed[row].0 - b.0).abs() <= 0.5 && (narrowed[row].2 - b.2).abs() <= 0.5),
        "the rows that are left are the rows they were: {:?} against a row of the whole list {b:?}",
        rows.iter().map(|row| narrowed[row]).collect::<Vec<_>>()
    );
    // A word that nothing has says so, and has no row to choose.
    cx.update_window(handle, |_, window, cx| window.input(" zzz", cx)).unwrap();
    let nothing = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    assert!(names_with(&nothing, "chat-setting-model-").is_empty() && nothing.contains_key("chat-model-nothing"), "a query that nothing has: {nothing:?}");
    assert!(names_with(&nothing, "chat-setting-").iter().all(|name| name.matches('-').count() < 3), "and nothing to choose: {nothing:?}");
    // The words taken back, the whole menu is back: thirty models and the levels.
    cx.update_window(handle, |_, window, cx| {
        for _ in 0.."gemini zzz".len() {
            window.press("backspace", cx);
        }
    })
    .unwrap();
    let back = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    assert_eq!(names_with(&back, "chat-setting-model-").len(), 30, "every model is back: {back:?}");
    assert!(back.contains_key("chat-model-thinking") && names_with(&back, "chat-level-stop-").len() == 3, "and so is the rest of the menu: {back:?}");
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

#[gpui_kit::test]
fn in_the_search_the_arrows_move_over_the_rows_and_not_the_labels_enter_chooses_the_lit_row_and_escape_closes_the_menu(cx: &mut TestAppContext) {
    // The link is down, so that a choice shows as the note of the window that it did not go: it says that something was chosen, and
    // the row that was lit says what.
    let items = vec![thirty_models(), levels_of("medium")];
    let (_guard, handle, terminal, view) = chat_window(cx, false, vec![]);
    let at = chip_of(&items, "model");
    // The menu in the order it was given (0 is the field): [0 field] [1 label Google] [2 Gemini 3 Pro] ...; each step is an update of the
    // window, since what a menu does for a key or a word is done after the update it was begun in.
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        open_menu(window, cx, &terminal, &view, "omp", &items, at);
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(matches!(lit_row(window), None | Some(0)), "no row is lit before a word is typed or a key pressed: the first is not chosen for the user ({:?})", lit_row(window));
        window.input("flash", cx);
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        // Flash is in three models of two groups: [1 Google] [2 Gemini 3 Flash] [3 Gemini 2.5 Flash] [4 DeepSeek] [5 DeepSeek V4 Flash].
        let boxes = drawn_again(window, cx);
        assert_eq!(names_with(&boxes, "chat-model-group-"), ["chat-model-group-google", "chat-model-group-deepseek"]);
        assert_eq!(names_with(&boxes, "chat-setting-model-").len(), 3, "three models have the word: {boxes:?}");
        assert_eq!(lit_row(window), Some(2), "the first row that is left is lit, as Enter is to take it");
        window.press("down", cx);
        assert_eq!(lit_row(window), Some(3), "down goes to the next row");
        window.press("down", cx);
        assert_eq!(lit_row(window), Some(5), "and over the label of the group, which is no row");
        window.press("up", cx);
        assert_eq!(lit_row(window), Some(3), "up goes back");
        assert!(notes(&terminal, cx).is_empty(), "nothing is chosen by moving");
        window.press("enter", cx);
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(notes(&terminal, cx), [NOT_SENT_RECONNECTING], "Enter chooses the row that is lit");
        let boxes = drawn_again(window, cx);
        assert!(!boxes.contains_key("chat-model-search"), "and closes the menu: {boxes:?}");
        // Escape closes it with nothing chosen.
        open_menu(window, cx, &terminal, &view, "omp", &items, at);
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| window.input("grok", cx)).unwrap();
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_again(window, cx);
        assert_eq!(names_with(&boxes, "chat-setting-model-"), ["chat-setting-model-xai-grok-4", "chat-setting-model-xai-grok-code-fast"]);
        window.press("escape", cx);
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_again(window, cx);
        assert!(!boxes.contains_key("chat-model-search") && names_with(&boxes, "chat-setting-model-").is_empty(), "Escape closes the menu: {boxes:?}");
        assert_eq!(notes(&terminal, cx), [NOT_SENT_RECONNECTING], "and chooses nothing");
    })
    .unwrap();
}

#[gpui_kit::test]
fn what_a_script_types_is_for_the_search_while_the_menu_has_the_keyboard_and_for_the_message_when_it_has_not(cx: &mut TestAppContext) {
    // The `type` step of a script says words as an input method does: to whatever has the keyboard. With the menu of the model open that
    // is the field of its search, and the message that is being written is not where the words go; and once the menu is shut, they are.
    let items = vec![thirty_models(), levels_of("medium")];
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    menu_boxes(cx, handle, &terminal, &view, "omp", &items, chip_of(&items, "model"));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_text("flash", window, cx))).unwrap();
    let narrowed = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    assert_eq!(names_with(&narrowed, "chat-setting-model-").len(), 3, "the words went into the search: {narrowed:?}");
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(view.read(cx).draft(cx), "", "and none of them into the message");
        close_menu(window, cx);
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_again(window, cx);
        assert!(!boxes.contains_key("chat-model-search"), "the menu is shut: {boxes:?}");
        view.update(cx, |view, cx| view.type_text("hello", window, cx));
    })
    .unwrap();
    cx.update_window(handle, |_, _, cx| {
        assert_eq!(view.read(cx).draft(cx), "hello", "with the menu shut the words are the message's");
        assert!(view.read(cx).model_search.as_ref().is_none_or(|field| field.upgrade().is_none()), "and the field of the search went with its menu");
    })
    .unwrap();
}

#[gpui_kit::test]
fn each_mode_is_a_dot_and_its_name_on_one_line_with_its_note_under_it_on_two_lines_at_most_and_none_cut(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    // The notes by length: the longest one of all the seven is omp's Plan, which is two lines in this menu and was cut in the old one.
    let mut longest: Option<(usize, f32, String)> = None;
    let mut widest = 0.0f32;
    for (agent, who, items) in the_seven() {
        let Some(mode) = crate::chat_options::footer(who, &items).mode else {
            assert_eq!(who, "Pi", "{agent}: only Pi has no mode");
            continue;
        };
        let boxes = menu_boxes(cx, handle, &terminal, &view, who, &items, chip_of(&items, &mode.id));
        for row in &mode.rows {
            let slug = crate::probe::slug(&row.value, || "value".to_string());
            let (line, dot, title) = (format!("chat-setting-{}-{slug}", mode.id), format!("chat-menu-{}-{slug}-dot", mode.id), format!("chat-menu-{}-{slug}-title", mode.id));
            let (line, dot, title) = (boxes[&line], boxes[&dot], boxes[&title]);
            // The dot is before the name and in the middle of its line, and the name is one line.
            assert!(dot.0 + dot.2 <= title.0 + 0.5, "{agent}: {}: the dot is before the name: {dot:?} {title:?}", row.value);
            assert!(((dot.1 + dot.3 / 2.0) - (title.1 + title.3 / 2.0)).abs() <= 1.5, "{agent}: {}: the dot is in the middle of the line of the name: {dot:?} {title:?}", row.value);
            assert!(title.3 <= 22.0, "{agent}: {}: the name is one line: {title:?}", row.value);
            widest = widest.max(line.2);
            let note = boxes.get(&format!("chat-menu-{}-{slug}-note", mode.id)).copied();
            assert_eq!(note.is_some(), !row.note.is_empty(), "{agent}: {}: a note is under the name where the agent has words for it: {boxes:?}", row.value);
            let Some(note) = note else { continue };
            assert!(note.1 >= title.1 + title.3 - 0.5, "{agent}: {}: the note is under the name: {note:?} {title:?}", row.value);
            assert!((note.0 - title.0).abs() <= 0.5, "{agent}: {}: and begins where the name does: {note:?} {title:?}", row.value);
            assert!(
                note.3 >= NOTE_LINE - 0.5 && note.3 <= 2.0 * NOTE_LINE + 0.5,
                "{agent}: {}: the note of {} characters is one or two lines of small print, none cut: note {note:?} row {line:?} title {title:?}",
                row.value,
                row.note.chars().count()
            );
            assert!(note.0 + note.2 <= line.0 + line.2 + 0.5, "{agent}: {}: the note stays in its row: {note:?} {line:?}", row.value);
            if longest.as_ref().is_none_or(|(chars, ..)| row.note.chars().count() > *chars) {
                longest = Some((row.note.chars().count(), note.3, format!("{agent}: {}", row.value)));
            }
        }
    }
    let (chars, height, which) = longest.expect("the seven have notes");
    assert!(height > NOTE_LINE + 0.5 && height <= 2.0 * NOTE_LINE + 0.5, "the longest note ({which}, {chars} characters) is whole on two lines: {height} high");
    assert!((200.0..=360.0).contains(&widest), "the menu is as wide as its rows need, between 260 and 360 with its padding: a row is {widest} wide");
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

#[gpui_kit::test]
fn a_menu_that_is_shut_leaves_no_box_of_its_rows_to_be_found_by_a_script(cx: &mut TestAppContext) {
    use crate::chat_options::fixtures;
    // What a script lists (`controls`) is what was drawn last, and only the chat's own render says what is not drawn any more: it forgets
    // names by their beginnings. The name, the dot, the note and the brain of a row have names of their own, and they must go with the menu
    // as its rows do: a shut menu was found with its notes below the window (where the layout lint of the scripts looked) and a script
    // could still "see" `chat-menu-mode-plan-title` after Plan was chosen.
    let parts = |boxes: &Boxes| -> Vec<String> {
        boxes.keys().filter(|name| ["-dot", "-title", "-note", "-brain"].iter().any(|part| name.contains(part))).cloned().collect()
    };
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let claude = fixtures::learned(&fixtures::claude_code());
    let omp = fixtures::learned(&fixtures::omp_reasoning());
    for (agent, who, items, setting) in [("Claude Code's model and its levels", "Claude", &claude, "model"), ("Claude Code's mode", "Claude", &claude, "mode"), ("omp's mode", "omp", &omp, "mode")] {
        let open = menu_boxes(cx, handle, &terminal, &view, who, items, chip_of(items, setting));
        assert!(!parts(&open).is_empty(), "{agent}: the open menu has the parts of its rows: {open:?}");
        cx.update_window(handle, |_, window, cx| window.press("escape", cx)).unwrap();
        // The menu is gone after the update that pressed Escape; the chat is drawn again after it, as it is after anything it is told.
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |_, cx| cx.notify());
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .unwrap();
        let shut = boxes_drawn();
        assert!(names_with(&shut, "chat-setting-").iter().all(|name| name.matches('-').count() < 3), "{agent}: no row of the shut menu is left: {shut:?}");
        assert!(parts(&shut).is_empty(), "{agent}: the shut menu leaves the parts of its rows: {:?}", parts(&shut));
    }
}

#[gpui_kit::test]
fn the_pill_under_the_box_is_not_known_where_it_was_once_it_is_let_go_of(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, three_turns(true));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        click_named(window, cx, "msg-box-4");
        // A file that the person changed after the turn: going on would overwrite it, and the pill asks before.
        view.update(cx, |view, cx| {
            view.revert_confirm = Some((4, 0, vec!["a.txt".to_string()]));
            cx.notify();
        });
        let asked = frames_of(window, cx);
        assert!(asked.contains_key("revert-confirm-4") && asked.contains_key("revert-cancel-4"), "the pill is drawn: {:?}", asked.keys().collect::<Vec<_>>());
        click_named(window, cx, "revert-cancel-4");
        assert!(view.read(cx).revert_confirm.is_none(), "Cancel on the pill lets it be");
        assert!(the_edit_of(&view, cx).is_some(), "and leaves the box with its words");
        assert_eq!(terminal.read(cx).chat().unwrap().items.len(), 12, "and the list whole");
        // A script reads what was last drawn: what is gone must not be listed, or it is clicked where it was.
        let after = boxes_drawn();
        assert!(!after.contains_key("revert-confirm-4") && !after.contains_key("revert-cancel-4"), "the pill that is gone is still known: {:?}", after.keys().collect::<Vec<_>>());
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_ring_round_the_box_is_drawn_while_the_keyboard_is_in_its_words_and_not_after_it_left(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, three_turns(false));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        let ringed = |view: &Entity<ChatView>, cx: &App| view.read(cx).editing.as_ref().map(|edit| edit.keyed);
        assert_eq!(ringed(&view, cx), None, "nothing is open at rest");
        click_named(window, cx, "msg-box-3");
        let _ = frames_of(window, cx);
        assert_eq!(ringed(&view, cx), Some(true), "the keyboard is in the words of the box that opened, so the ring is drawn");
        // The keyboard goes to the field under the conversation: the box stays open, and the ring is not drawn round it.
        view.update(cx, |view, cx| {
            let field = view.focus.clone();
            window.focus(&field, cx);
        });
        let _ = frames_of(window, cx);
        assert_eq!(ringed(&view, cx), Some(false), "no ring while the keyboard is elsewhere");
        assert!(the_edit_of(&view, cx).is_some(), "and the box is still open");
        // Back in the words, the ring is back.
        view.update(cx, |view, cx| {
            let words = view.editing.as_ref().expect("open").field.clone();
            words.update(cx, |input, cx| input.focus(window, cx));
        });
        let _ = frames_of(window, cx);
        assert_eq!(ringed(&view, cx), Some(true), "the keyboard came back to the words");
    })
    .unwrap();
}

#[gpui_kit::test]
fn revert_to_here_and_edit_send_emit_restart_from_when_local_and_not_when_remote(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, three_turns(false));
    // What each `RestartFrom` carried: how many items are kept and what is said again (words and files), if anything.
    type Said = Option<(String, Vec<String>)>;
    let restarts: std::rc::Rc<std::cell::RefCell<Vec<(usize, Said)>>> = Default::default();
    let recorded = restarts.clone();
    cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::RestartFrom { keep, say } = event {
                recorded.borrow_mut().push((*keep, say.clone()));
            }
        })
        .detach();
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        let _ = frames_of(window, cx);
        // Local revert emits RestartFrom { keep: 6, say: None }.
        view.update(cx, |view, cx| view.revert_to_here(6, false, window, cx));
        // Local edit_send emits RestartFrom { keep: 3, say: Some(("second revised", vec!["/tmp/a.rs"])) }.
        view.update(cx, |view, cx| view.edit_send(3, "second revised".into(), vec!["/tmp/a.rs".into()], window, cx));
    })
    .unwrap();
    assert_eq!(
        restarts.borrow().as_slice(),
        &[(6, None), (3, Some(("second revised".into(), vec!["/tmp/a.rs".into()])))]
    );
    // Remote (`!local`) neither revert_to_here nor edit_send emits RestartFrom.
    restarts.borrow_mut().clear();
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&three_turns(false), cx));
        view.update(cx, |view, cx| {
            view.local = false;
            view.sync(cx);
            view.revert_to_here(6, false, window, cx);
            view.edit_send(3, "remote edit".into(), Vec::new(), window, cx);
        });
    })
    .unwrap();
    assert!(restarts.borrow().is_empty(), "remote chat does not emit RestartFrom: {:?}", restarts.borrow());
}


/// What a note says is the chat's own small words, set as the library sets text, so a drag along it selects it as it does the agent's
/// words; a note alone brings no bar over the selection (see `selection::bar_for`), since there is nothing to quote or ask of it.
#[gpui_kit::test]
fn a_drag_along_a_note_selects_its_words_and_brings_no_bar(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "go".into(), queued: false, files: Vec::new() },
        Event::Note { text: "Handed off to Codex".into(), bad: false },
        Event::Said { text: "The answer is forty-two, said plainly.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
        let note = frames_of(window, cx).get("chat-note-1").copied().expect("the note is drawn, and named by the place that it has");
        let y = note.1 + note.3 / 2.0;
        // Along its line, from its start to a little past the middle.
        window.drag(gpui_kit::point(px(note.0 + 1.0), px(y)), gpui_kit::point(px(note.0 + 160.0), px(y)), cx);
        assert!(gpui_kit::base::TextSelection::has_selection(window, cx), "the words of a note are selected by a drag, as the agent's are");
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(view.read(cx).picked.is_none(), "a note alone brings no bar");
    })
    .unwrap();
}

// ---- the footer of Codex 2.2.2, one family of chips (chat_footer_codex)

#[gpui_kit::test]
fn codex_2_2_2_has_its_model_and_its_mode_in_the_bar_what_is_as_it_is_by_default_behind_the_three_dots_and_fast_mode_in_the_menu_of_the_model(cx: &mut TestAppContext) {
    use crate::chat_options::fixtures;
    let items = fixtures::learned(&fixtures::codex_new());
    let said = vec![Event::Settings { items }, Event::User { text: "split the parser".into(), queued: false, files: Vec::new() }];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let shut = drawn_at(window, cx, 860.0);
        // The model, and the mode that edits without asking with its quiet marker, and the three dots for what is as it is by default.
        for name in ["chat-setting-model", "chat-setting-mode", "chat-opt-mode-mark", "chat-more"] {
            assert!(shut.contains_key(name), "{name} is in the bar: {:?}", names_with(&shut, "chat-"));
        }
        for name in ["chat-setting-collaboration_mode", "chat-setting-fast-mode", "chat-opt-fast-mode-mark"] {
            assert!(!shut.contains_key(name), "{name} is as it is by default and not in the bar: {:?}", names_with(&shut, "chat-"));
        }
        let (model, mode, mark) = (shut["chat-setting-model"], shut["chat-setting-mode"], shut["chat-opt-mode-mark"]);
        assert_eq!((model.3, mode.3), (slots::HEIGHT, slots::HEIGHT), "the chips are one height");
        assert!((mark.2 - 6.0).abs() < 0.5 && (mark.3 - 6.0).abs() < 0.5, "the marker is a small dot: {mark:?}");
        assert!(mark.0 >= mode.0 && mark.0 + mark.2 <= mode.0 + mode.2, "and it is in the chip of the mode: {mark:?} {mode:?}");

        // The three dots list what is not in the bar and is not the model's, each as its own menu in the order of the agent: the collaboration
        // mode, a choice with its words once at its head. Fast mode is not here: it is one row of the menu of the model (`fast_mode_home`).
        click_on(window, cx, "chat-more");
        let open = drawn_again(window, cx);
        for row in ["chat-setting-collaboration_mode-default", "chat-setting-collaboration_mode-plan", "chat-menu-collaboration_mode-note"] {
            assert!(open.contains_key(row), "{row} is in the list: {:?}", names_with(&open, "chat-"));
        }
        assert!(
            names_with(&open, "chat-setting-fast").is_empty() && names_with(&open, "chat-menu-fast").is_empty(),
            "Fast mode is a row of the menu of the model and not of the list: {:?}",
            names_with(&open, "chat-")
        );
        window.press("escape", cx);

        // Fast mode turned on: it is in the bar, a short word with the marker, and the other is still not.
        let mut on = fixtures::learned(&fixtures::codex_new());
        on.iter_mut().find(|setting| setting.id == "fast-mode").unwrap().current = "true".into();
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Settings { items: on }], cx));
        view.update(cx, |view, cx| view.sync(cx));
        let lit = drawn_again(window, cx);
        assert!(lit.contains_key("chat-setting-fast-mode") && lit.contains_key("chat-opt-fast-mode-mark"), "Fast mode is on: {:?}", names_with(&lit, "chat-"));
        assert!(!lit.contains_key("chat-setting-collaboration_mode"), "the collaboration mode is not: {:?}", names_with(&lit, "chat-"));
        let (fast, mode) = (lit["chat-setting-fast-mode"], lit["chat-setting-mode"]);
        assert_eq!((fast.3, fast.1), (mode.3, mode.1), "it is a chip like the mode: as high, on the same row");
        assert!(fast.0 > mode.0 + mode.2, "after the mode, in the order of the agent: {fast:?} {mode:?}");
        assert!(fast.2 < 100.0, "a short word and not `Fast mode: On`: {fast:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn chat_rows_overlap_never_draws_sticky_prompt_over_short_turns_or_inter_turn_notes(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "@claude coordinate the team.".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Understood.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
        Event::Checkpoint { scope: "s1".into(), root: "/tmp".into(), turn: 1, files: 0 },
        Event::Note { text: "Started claude in a new pane beside this one.".into(), bad: false },
        Event::Note { text: "Subagent pane 1048577 (reviewer) is waiting for you.".into(), bad: false },
        Event::User {
            text: "[cursio] pane 1048577 (reviewer) is waiting for the person: Question: Ship it?\nWait for or handle this subagent.".into(),
            queued: false,
            files: Vec::new(),
        },
        Event::Said { text: "Noted.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
        Event::Checkpoint { scope: "s1".into(), root: "/tmp".into(), turn: 2, files: 0 },
        Event::Note { text: "Subagent pane 1048578 (fixer) failed (exit 1).".into(), bad: true },
        Event::User {
            text: "[cursio] pane 1048578 (fixer) failed (exit 1).\nLast lines:\n...\nDecide whether to retry, inspect, or report.".into(),
            queued: false,
            files: Vec::new(),
        },
        Event::Said { text: "Noted.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, said);
    let check_height = |window: &mut Window, cx: &mut App, h: f32| {
        window.resize(gpui_kit::size(px(1018.0), px(h)));
        window.bounds_changed(cx);
        let mut boxes = Default::default();
        for _ in 0..3 {
            boxes = frames_of(window, cx);
        }
        // Collect vertical spans of all visible message boxes, answers, and sticky prompt card.
        let mut rows: Vec<_> = boxes
            .iter()
            .filter(|(name, b)| {
                b.3 > 0.0
                    && (*name == "chat-sticky-prompt"
                        || name.starts_with("msg-box-")
                        || name.starts_with("chat-said-"))
            })
            .map(|(name, b)| (name.as_str(), *b))
            .collect();
        rows.sort_by(|a, b| a.1.1.partial_cmp(&b.1.1).unwrap());
        for pair in rows.windows(2) {
            let (name_a, a) = pair[0];
            let (name_b, b) = pair[1];
            assert!(
                a.1 + a.3 <= b.1 + 1.0,
                "at window height {h}, {name_a} ({a:?}) overlaps {name_b} ({b:?})"
            );
        }
    };
    cx.update_window(handle, |_, window, cx| {
        // Height 230 gives a ~195px transcript in standalone ChatView (matching `golden_manager_feed_chat` / `apart-a3.png`);
        // heights 310 and 395 give ~275px and ~360px transcripts (matching `apart-a4.png` and taller).
        check_height(window, cx, 230.0);
        check_height(window, cx, 310.0);
        check_height(window, cx, 395.0);
    })
    .unwrap();
}

/// A drag that begins in a note and is let go over the answer under it takes the words of both, the note's first: the notes are rows of
/// the list like the others, and the selection goes over the rows in the order that they stand in. The bar is the answer's, where the
/// drag was let go, and it holds all that was selected.
#[gpui_kit::test]
fn a_drag_from_a_note_down_over_the_answer_takes_the_words_of_both_in_order(cx: &mut TestAppContext) {
    let note = "Handed off to Codex";
    let said = vec![
        Event::User { text: "go".into(), queued: false, files: Vec::new() },
        Event::Note { text: note.into(), bad: false },
        Event::Said { text: "The answer is forty-two, said plainly.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
        let boxes = frames_of(window, cx);
        let at = boxes.get("chat-note-1").copied().expect("the note is drawn, and named by the place that it has");
        let (_, line) = crate::probe::centre("chat-said-2").expect("the answer is drawn");
        // From the first letter of the note to the middle of the answer's line.
        window.drag(gpui_kit::point(px(at.0 + 1.0), px(at.1 + at.3 / 2.0)), gpui_kit::point(px(at.0 + 160.0), px(line)), cx);
        assert!(gpui_kit::base::TextSelection::has_selection(window, cx), "both are selected");
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let words = view.read(cx).picked.as_ref().map(|picked| picked.text.clone()).expect("the bar is up over the answer, where the drag was let go");
        let (first, second) = (words.find("Handed off to Codex"), words.find("The answer"));
        assert!(first.is_some() && second.is_some() && first < second, "the note's words and then the answer's, in order: {words:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_suggestion_is_a_quiet_one_line_chip_with_a_cross_that_turns_it_away_and_changes_nothing_else(cx: &mut TestAppContext) {
    // A command of many lines that failed, as a heredoc is, and a file that was read: what the field offers to add.
    let heredoc = "python3 - <<'PY'\nimport os\nprint(os.getcwd())\nPY";
    let said = vec![
        Event::Hello { who: "Codex".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-quiet".into()) },
        Event::User { text: "Check it".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::ToolBegan { id: "t-read".into(), title: "Read src/chat_ui.rs".into(), kind: "read".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "t-read".into(), title: "Read src/chat_ui.rs".into(), ok: true, details: vec![Detail::File("src/chat_ui.rs".into())], stopped: false },
        Event::ToolBegan { id: "t-exec".into(), title: heredoc.into(), kind: "execute".into(), parent: None, agent: None, args: None },
        Event::ToolEnded { id: "t-exec".into(), title: heredoc.into(), ok: false, details: vec![Detail::Exit(1)], stopped: false },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let seen = drawn_at(window, cx, 860.0);
        let chip = *seen.get("chat-suggest-error").unwrap_or_else(|| panic!("the failed command is offered: {:?}", names_with(&seen, "chat-")));
        // One line: the chip is CHIP high (PILL + 2.0: the 24 of its cross and a point of dashed outline above and below; before the
        // ghost chips it was a pill of PILL with no outline), and the command in it is a line of its words, not the lines of a heredoc.
        assert!((chip.3 - CHIP).abs() <= 0.5, "the chip is {} high, not {CHIP}: {chip:?}", chip.3);
        let command = seen["chat-suggest-error-command"];
        assert!(command.3 < 20.0, "the command is one line, not {} high: {command:?}", command.3);
        assert!(chip.2 <= SUGGESTION_MAX + 0.5, "and the chip is no wider than a chip is: {chip:?}");
        // The cross is at the end of the chip, in its outline, and is the 24 of a control that a hand can hit.
        let cross = seen["chat-suggest-error-dismiss"];
        assert!(cross.0 > chip.0 + chip.2 / 2.0 && cross.0 + cross.2 <= chip.0 + chip.2 + 0.5, "the cross is at the end of the chip: {cross:?} {chip:?}");
        assert!((cross.3 - PILL).abs() <= 0.5, "{cross:?}");
        assert!(seen.contains_key("chat-suggest-file-0") && seen.contains_key("chat-suggest-file-0-dismiss"), "the file has its chip and its cross: {:?}", names_with(&seen, "chat-suggest"));

        // The cross turns the failed command away: no chip, nothing added to the draft, and the file's chip is as it was.
        click_on(window, cx, "chat-suggest-error-dismiss");
        let after = drawn_again(window, cx);
        assert!(!after.contains_key("chat-suggest-error") && !after.contains_key("chat-suggest-error-dismiss"), "the chip is gone: {:?}", names_with(&after, "chat-suggest"));
        assert_eq!(view.read(cx).draft(cx), "", "a cross adds nothing to the draft");
        assert!(after.contains_key("chat-suggest-file-0"), "and takes only what it is the cross of: {:?}", names_with(&after, "chat-suggest"));

        // And the file's cross turns the file away without attaching it.
        click_on(window, cx, "chat-suggest-file-0-dismiss");
        let last = drawn_again(window, cx);
        assert!(!last.contains_key("chat-suggest-file-0"), "{:?}", names_with(&last, "chat-suggest"));
        assert!(view.read(cx).attached().is_empty(), "a cross does not attach the file");
    })
    .unwrap();
}
/// A setting as an agent lists it, with the values that it may have.
pub(super) fn slash_setting(id: &str, name: &str, category: &str, current: &str, choices: &[(&str, &str)]) -> chat::Setting {
    chat::Setting {
        id: id.into(),
        name: name.into(),
        category: category.into(),
        current: current.into(),
        choices: choices.iter().map(|(value, name)| chat::Choose { value: (*value).into(), name: (*name).into(), note: String::new(), group: String::new() }).collect(),
        note: String::new(),
    }
}

/// What a session of Claude says it can change: its models, how much it thinks, and its modes (one of them is plan).
pub(super) fn claude_settings(mode: &str) -> Event {
    Event::Settings {
        items: vec![
            slash_setting("model", "Model", "model", "sonnet", &[("sonnet", "Claude Sonnet 4.5"), ("opus", "Claude Opus 4.1"), ("haiku", "Claude Haiku 4.5")]),
            slash_setting("effort", "Thinking", "thought_level", "high", &[("low", "Low"), ("medium", "Medium"), ("high", "High")]),
            slash_setting("mode", "Mode", "mode", mode, &[("default", "Default"), ("acceptEdits", "Accept Edits"), ("plan", "Plan")]),
        ],
    }
}

/// A conversation with one finished turn in it.
pub(super) fn one_turn() -> Vec<Event> {
    vec![
        Event::User { text: "first".into(), queued: false, files: Vec::new() },
        Event::Said { text: "An answer.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// The notes of the window's own that say something quietly (not an error).
pub(super) fn quiet_notes(terminal: &Entity<Terminal>, cx: &App) -> Vec<String> {
    let log = terminal.read(cx).chat().expect("a conversation");
    log.items
        .iter()
        .filter_map(|item| match item {
            Item::Note { text, bad: false } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// A window of an agent that is up, with no skills: the folders of the agents are read from the home of whoever runs the test, which is
/// not what these are about.
pub(super) fn slash_window(cx: &mut TestAppContext, said: Vec<Event>) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, handle, terminal, view) = chat_window(cx, true, said);
    view.update(cx, |view, _| {
        view.mentions.skilling = false;
        view.mentions.skills = Some(Arc::new(Vec::new()));
    });
    (guard, handle, terminal, view)
}

/// What the window asks of its owner, by short names: a test reads them in order, once the update that asked is over (GPUI hands an
/// event to its listeners when the outermost update ends, not before).
pub(super) fn watch_events(view: &Entity<ChatView>, cx: &mut TestAppContext) -> (std::rc::Rc<std::cell::RefCell<Vec<String>>>, impl Sized + use<>) {
    let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let kept = seen.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            let name = match event {
                ChatEvent::NewChat => "new".to_string(),
                ChatEvent::OpenTerminal => "terminal".to_string(),
                ChatEvent::Review => "review".to_string(),
                ChatEvent::ForkFrom(ix) => format!("fork {ix}"),
                ChatEvent::RestartFrom { keep, say } => format!("restart {keep} {}", say.is_some()),
                _ => "other".to_string(),
            };
            kept.borrow_mut().push(name);
        })
    });
    (seen, listening)
}

pub(super) fn write_and_send(view: &Entity<ChatView>, text: &str, window: &mut Window, cx: &mut App) {
    view.update(cx, |view, cx| {
        view.composer.update(cx, |input, cx| input.set_value(text, window, cx));
        view.send(window, cx);
    });
}

#[gpui_kit::test]
fn a_typed_model_that_names_one_is_switched_and_is_never_said_to_the_model(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, vec![claude_settings("default")]);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        write_and_send(&view, "/model opus", window, cx);
        assert_eq!(said_so(), [chat::Input::Set { id: "model".into(), value: "opus".into() }], "the model is switched and no word of it is said");
        assert_eq!(view.read(cx).draft(cx), "", "the field is emptied, as a message that was sent empties it");
        assert_eq!(quiet_notes(&terminal, cx), ["Model set to Claude Opus 4.1."]);
        assert_eq!(view.read(cx).recall.said, ["/model opus"], "and the arrow up brings it back");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_model_that_many_fit_is_chosen_from_the_list_under_the_field_and_nothing_is_said_before(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, vec![claude_settings("default")]);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        // Three fit `claude`: the words stay in the field, the three are listed, and nothing is switched or said.
        write_and_send(&view, "/model claude", window, cx);
        assert!(said_so().is_empty(), "{:?}", said_so());
        assert_eq!(view.read(cx).draft(cx), "/model claude");
        assert_eq!(view.read(cx).offers().unwrap().0, ["Claude Sonnet 4.5", "Claude Opus 4.1", "Claude Haiku 4.5"]);
        // The second is chosen: the model is set, and the list and the field are done with.
        view.update(cx, |view, cx| view.offer_accept(Some(1), window, cx));
        assert_eq!(said_so(), [chat::Input::Set { id: "model".into(), value: "opus".into() }]);
        assert_eq!(view.read(cx).draft(cx), "");
        assert!(view.read(cx).offers().is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_model_row_of_the_menu_lists_the_models_and_how_much_they_think(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, vec![claude_settings("default")]);
    forget_told();
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text("/mod", window, cx))).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(view.read(cx).offers().unwrap().0, ["/model", "/mode", "/models", "/modelpreset"], "the window's two, then the screens of the agent's that begin so");
        view.update(cx, |view, cx| view.offer_accept(Some(0), window, cx));
        assert_eq!(view.read(cx).draft(cx), "/model ", "the command asks which, and is not run");
        assert_eq!(view.read(cx).offers().unwrap().0, ["Claude Sonnet 4.5", "Claude Opus 4.1", "Claude Haiku 4.5", "Low", "Medium", "High"]);
        assert!(said_so().is_empty());
        // How much it thinks is among them, and is set in the same way.
        view.update(cx, |view, cx| view.offer_accept(Some(3), window, cx));
        assert_eq!(said_so(), [chat::Input::Set { id: "effort".into(), value: "low".into() }]);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_new_thread_is_asked_for_by_the_window_and_the_word_is_not_said(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, one_turn());
    let (seen, _listening) = watch_events(&view, cx);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        write_and_send(&view, "/new", window, cx);
        assert!(said_so().is_empty(), "nothing goes to the agent: {:?}", said_so());
        assert_eq!(view.read(cx).draft(cx), "");
    })
    .unwrap();
    assert_eq!(*seen.borrow(), ["new"]);
    cx.update_window(handle, |_, window, cx| write_and_send(&view, "/clear", window, cx)).unwrap();
    assert_eq!(*seen.borrow(), ["new", "new"], "clear is the other name of it");
    assert!(said_so().is_empty());
}

#[gpui_kit::test]
fn a_command_of_the_agents_screen_that_is_typed_is_never_said_to_the_model_and_the_thread_says_where_it_is(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, one_turn());
    let (seen, _listening) = watch_events(&view, cx);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        // Mended by build11_agent_settings_sheet: `/settings` was the example of such a command, and Claude Code has a sheet of its own
        // for it now (the window's row is the one that opens, `agent_sheet_doors`); `/setup` is a screen of its terminal still.
        write_and_send(&view, "/setup", window, cx);
        assert!(said_so().is_empty(), "`/setup` does not reach the model: {:?}", said_so());
        assert_eq!(view.read(cx).draft(cx), "");
        assert_eq!(quiet_notes(&terminal, cx), ["/setup is a screen of Claude's terminal. Choose it from the / menu to open it."]);
    })
    .unwrap();
    assert!(seen.borrow().is_empty(), "a typed command is not a choice in the list: the terminal is not opened behind the person's back");
}

#[gpui_kit::test]
fn a_command_of_the_agents_screen_that_is_chosen_in_the_list_opens_the_terminal(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, one_turn());
    let (seen, _listening) = watch_events(&view, cx);
    forget_told();
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text("/set", window, cx))).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(view.read(cx).offers().unwrap().0, ["/settings", "/setup"]);
        // Mended by build11_agent_settings_sheet: the first row is the window's own `/settings` (the sheet) now, and the command of the
        // agent's terminal that is chosen is the second.
        view.update(cx, |view, cx| view.offer_accept(Some(1), window, cx));
        assert!(said_so().is_empty(), "{:?}", said_so());
        assert_eq!(view.read(cx).draft(cx), "");
    })
    .unwrap();
    assert_eq!(*seen.borrow(), ["terminal"]);
}

#[gpui_kit::test]
fn an_agent_with_no_terminal_of_its_own_has_nowhere_to_go_for_a_screen_and_no_new_thread(cx: &mut TestAppContext) {
    // Not one of the eight (a custom ACP server): dsh and Gemini CLI have a screen of their own since `fix16_agent_dsh_gemini`.
    let mut said = vec![Event::Hello { who: "Helper".into(), cwd: "/w".into(), ready: true, session: Some("s-helper".into()) }];
    said.extend(one_turn());
    let (_guard, handle, terminal, view) = slash_window(cx, said);
    let (seen, _listening) = watch_events(&view, cx);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        // Mended by build11_agent_settings_sheet: dsh has a sheet that opens its folder (`/settings` is the window's row for it now), so
        // `/setup` is the example of a command that only a terminal has.
        write_and_send(&view, "/setup", window, cx);
        write_and_send(&view, "/new", window, cx);
        assert!(said_so().is_empty(), "{:?}", said_so());
        // Thread has its capital (fix6_thread_capital).
        assert_eq!(quiet_notes(&terminal, cx), ["/setup is not available in a Thread with Helper.", "Helper has no terminal to start a new Thread in."]);
        // Choosing the row in the list says the same, and opens nothing.
        view.update(cx, |view, cx| view.add_text("/the", window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(view.read(cx).offers().unwrap().0, ["/theme"]);
        view.update(cx, |view, cx| view.offer_accept(Some(0), window, cx));
        assert_eq!(quiet_notes(&terminal, cx).last().map(String::as_str), Some("/theme is not available in a Thread with Helper."));
    })
    .unwrap();
    assert!(seen.borrow().is_empty(), "nothing was opened or started: {:?}", seen.borrow());
}

#[gpui_kit::test]
fn undo_takes_the_last_message_back_into_the_field_and_the_conversation_goes_back_to_before_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, one_turn());
    let (seen, _listening) = watch_events(&view, cx);
    let at = cx.update(|cx| terminal.read(cx).chat().unwrap().items.iter().rposition(|item| matches!(item, Item::User { .. })).unwrap());
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        write_and_send(&view, "/undo", window, cx);
        assert!(said_so().is_empty(), "{:?}", said_so());
        assert_eq!(view.read(cx).draft(cx), "first", "his words are back in the field, to be changed and said again");
    })
    .unwrap();
    assert_eq!(*seen.borrow(), [format!("restart {at} false")], "the agent starts again from before the message, with nothing to say");
}

#[gpui_kit::test]
fn diff_checkpoint_and_fork_are_asked_of_the_window_by_name_and_by_their_other_names(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, one_turn());
    let (seen, _listening) = watch_events(&view, cx);
    let at = cx.update(|cx| terminal.read(cx).chat().unwrap().items.iter().rposition(|item| matches!(item, Item::User { .. })).unwrap());
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        for text in ["/diff", "/changes", "/fork"] {
            write_and_send(&view, text, window, cx);
        }
        assert!(said_so().is_empty(), "{:?}", said_so());
    })
    .unwrap();
    assert_eq!(*seen.borrow(), ["review".to_string(), "review".to_string(), format!("fork {at}")], "a fork is of the last message");
}

#[gpui_kit::test]
fn plan_switches_the_mode_of_the_agent_both_ways_and_says_so(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, vec![claude_settings("default")]);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        write_and_send(&view, "/plan", window, cx);
        assert_eq!(said_so(), [chat::Input::Set { id: "mode".into(), value: "plan".into() }]);
        // The agent has said that it is in plan mode now: the same word goes back.
        terminal.update(cx, |terminal, cx| terminal.hears(&[claude_settings("plan")], cx));
        write_and_send(&view, "/plan", window, cx);
        assert_eq!(said_so()[1], chat::Input::Set { id: "mode".into(), value: "default".into() });
        assert_eq!(quiet_notes(&terminal, cx), ["Plan mode on.", "Plan mode off."]);
        // With words after it, plan mode is on and the words wait in the field to be said.
        terminal.update(cx, |terminal, cx| terminal.hears(&[claude_settings("default")], cx));
        write_and_send(&view, "/plan add a retry", window, cx);
        assert_eq!(said_so()[2], chat::Input::Set { id: "mode".into(), value: "plan".into() });
        assert_eq!(view.read(cx).draft(cx), "add a retry");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_command_of_the_window_that_this_thread_cannot_run_says_why_and_is_not_said_either(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, vec![claude_settings("default")]);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        // No fast mode in this thread, and no message yet to go back to.
        write_and_send(&view, "/fast", window, cx);
        write_and_send(&view, "/undo", window, cx);
        assert!(said_so().is_empty(), "{:?}", said_so());
        assert_eq!(quiet_notes(&terminal, cx), ["Claude has no fast mode to switch.", "There is no message yet to go back to."]);
        // Words that name no model leave the field as it is, and say so.
        write_and_send(&view, "/model zzz", window, cx);
        assert_eq!(view.read(cx).draft(cx), "/model zzz");
        assert_eq!(quiet_notes(&terminal, cx).last().map(String::as_str), Some("No model has these words."));
        assert!(said_so().is_empty());
    })
    .unwrap();
}

#[gpui_kit::test]
fn what_is_not_the_windows_goes_to_the_agent_as_it_was_typed(cx: &mut TestAppContext) {
    let commands = vec![chat::Command { name: "review".into(), about: "Review a change".into(), hint: None }];
    let (_guard, handle, _terminal, view) = slash_window(cx, vec![claude_settings("default"), Event::Commands { items: commands }]);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        for text in ["/review the diff", "/compact keep the tests", "hello /model", "/model\nuse opus"] {
            write_and_send(&view, text, window, cx);
        }
        let said: Vec<String> = said_so().into_iter().filter_map(|input| if let chat::Input::Say { text, .. } = input { Some(text) } else { None }).collect();
        assert_eq!(said, ["/review the diff", "/compact keep the tests", "hello /model", "/model\nuse opus"]);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_bare_slash_lists_three_parts_with_a_quiet_head_over_each_and_the_rows_keep_their_names(cx: &mut TestAppContext) {
    let commands = vec![chat::Command { name: "review".into(), about: "Review a change".into(), hint: None }];
    let mut said = vec![claude_settings("default"), Event::Commands { items: commands }];
    said.extend(one_turn());
    let (_guard, handle, _terminal, view) = slash_window(cx, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        view.update(cx, |view, cx| view.add_text("/", window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let rows = view.read(cx).offers().unwrap().0;
        // Mended by build11_agent_settings_sheet: `/settings` is a row of the window for Claude Code now (its sheet), after the window's own.
        assert_eq!(rows, ["/model", "/thinking", "/mode", "/plan", "/compact", "/new", "/fork", "/undo", "/diff", "/settings", "/review"]);
        let mut drawn = false;
        for _ in 0..4 {
            window.render_frame(cx);
            crate::probe::forget();
            window.render_frame(cx);
            if crate::probe::all().contains("offer-0:") {
                drawn = true;
                break;
            }
        }
        assert!(drawn, "the rows are drawn, under the names that they had");
        assert!(crate::probe::all().contains("chat-offers:"), "and the list under its own");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_thread_whose_agent_ended_has_its_band_where_the_field_was_and_the_list_above_it_does_not_move(cx: &mut TestAppContext) {
    let mut said = vec![claude_settings("default")];
    said.extend(one_turn());
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    let before = cx.update_window(handle, |_, window, cx| drawn_boxes(window, cx)).unwrap();
    assert!(before.contains_key("chat-field") && !before.contains_key("chat-ended"), "{before:?}");
    // The program of the pane ends: the engine says so.
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::Note { text: "the agent ended (exit code 3)".into(), bad: true }, Event::Over], cx)
        })
    });
    let after = cx.update_window(handle, |_, window, cx| drawn_boxes(window, cx)).unwrap();
    // The band is the card of the field, where it was, as wide and as high; what the field drew is not drawn.
    assert!(same_box(before["chat-field"], after["chat-ended"]), "the field {:?}, the band {:?}", before["chat-field"], after["chat-ended"]);
    for name in ["chat-field", "chat-input", "chat-edge", "chat-pill"] {
        assert!(!after.contains_key(name), "{name} is not drawn while the band stands in the field's place: {after:?}");
    }
    // The list above it, the row under it and the head of the pane stay where they were.
    assert!(same_box(before["chat-transcript"], after["chat-transcript"]), "{:?} then {:?}", before["chat-transcript"], after["chat-transcript"]);
    if let (Some(then), Some(now)) = (before.get("chat-footer-bar"), after.get("chat-footer-bar")) {
        assert!(same_box(*then, *now), "{then:?} then {now:?}");
    }
    // One line and two buttons, no pill that says the same: the old pill is the band now.
    assert!(after.contains_key("chat-ended-line") && after.contains_key("chat-ended-resume") && after.contains_key("chat-ended-terminal"), "{after:?}");
    let (band, line) = (after["chat-ended"], after["chat-ended-line"]);
    assert!(line.0 >= band.0 && line.1 >= band.1 && line.0 + line.2 <= band.0 + band.2 && line.1 + line.3 <= band.1 + band.3, "{line:?} in {band:?}");
    cx.update_window(handle, |_, _, cx| assert_eq!(view.read(cx).state_line(cx), "ended: Claude stopped (exit code 3)")).unwrap();
}

#[gpui_kit::test]
fn stop_returns_waiting_messages_to_composer_after_existing_text(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(
        cx,
        true,
        vec![
            Event::User { text: "running turn".into(), queued: false, files: Vec::new() },
            Event::Working { doing: Some("thinking".into()), secs: 0 },
            Event::User { text: "first waiting".into(), queued: true, files: Vec::new() },
            Event::User { text: "second waiting".into(), queued: true, files: Vec::new() },
        ],
    );
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |v, cx| {
            v.composer.update(cx, |input, cx| input.set_value("already typed", window, cx));
            v.empty = false;
        });
        terminal.update(cx, |t, cx| {
            t.hears(
                &[
                    Event::Unqueued { at: 0 },
                    Event::Unqueued { at: 0 },
                    Event::QueueDropped {
                        texts: vec!["first waiting".into(), "second waiting".into()],
                    },
                    Event::Working { doing: None, secs: 0 },
                ],
                cx,
            );
            cx.notify();
        });
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, _window, cx| {
        view.read_with(cx, |v, cx| {
            let expected = "already typed\n\nfirst waiting\n\nsecond waiting";
            assert_eq!(v.draft(cx), expected);
            assert_eq!(v.composer.read(cx).cursor_position(), super::end_of(expected));
        });
        terminal.read_with(cx, |t, _| {
            let queued = t
                .chat()
                .unwrap()
                .items
                .iter()
                .filter(|item| matches!(item, crate::chat::Item::User { queued: true, .. }))
                .count();
            assert_eq!(queued, 0, "waiting strip must be empty after Stop");
        });
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_room_stays_where_it_is_while_the_list_of_offers_is_over_it_in_a_tall_window_and_nothing_is_left_behind_when_it_is_gone(cx: &mut TestAppContext) {
    let commands = vec![chat::Command { name: "review".into(), about: "Review a change".into(), hint: None }];
    // A conversation that nothing was said in: the room is the field in the middle with a row over it (the agent told its commands, so
    // it has no starters).
    let (_guard, handle, _terminal, view) = slash_window(cx, vec![claude_settings("default"), Event::Commands { items: commands }]);
    let field_at = cx
        .update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(1000.0), px(760.0)));
            window.bounds_changed(cx);
            let before = frames_of(window, cx);
            assert!(before.contains_key("chat-state-room"), "the room is drawn before anything is typed: {:?}", names_with(&before, "chat-"));
            assert!(!before.contains_key("chat-offers"), "and no list is");
            view.update(cx, |view, cx| view.add_text("/", window, cx));
            before["chat-field"].1
        })
        .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let open = frames_of(window, cx);
        assert!(open.contains_key("chat-offers"), "the list is drawn: {:?}", names_with(&open, "chat-"));
        // Mended with the new room (build10_new_thread): the old room was left out because the list would cut its mark. The new one is the
        // field in the middle with the row over it, and a list over it cuts nothing in a window this tall (the field comes down only when
        // the list would reach the head: `window_tests/new_room.rs`), so the room stays where it is, and the list stands over the row.
        assert!(open.contains_key("chat-state-room"), "the room stays in a tall window: {:?}", names_with(&open, "chat-"));
        assert!((open["chat-field"].1 - field_at).abs() <= 0.5, "and so does the field: {} then {field_at}", open["chat-field"].1);
        view.update(cx, |view, cx| view.offer_close(cx));
        let gone = frames_of(window, cx);
        assert!(!gone.contains_key("chat-offers"), "the list is gone");
        assert!(gone.contains_key("chat-state-room") && (gone["chat-field"].1 - field_at).abs() <= 0.5, "and the room is as it was: {:?}", names_with(&gone, "chat-"));
    })
    .unwrap();
}
