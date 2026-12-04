//! The window of omp's models over the Thread (`chat_ui::omp_sheets::models`, `build66_omp_overlays` o5): how it opens (typed `/model`, the words after
//! it), what it lists (the models that the menu has, each with what the catalog says of it, and the roles after `@`), and what a choice asks of the
//! window. No agent runs and no folder of the person's own is read: the roles are in a folder of this run's, and the Thread says it is omp.

use super::menus_and_slash::models_of;
use super::omp_sheet_kit::a_profile;
use super::*;
use crate::testkit::acp::omp_rpc::with_test_omp_agent_dir;
use crate::chat::ModelFact;

const OPUS: &str = "anthropic/claude-opus-4-5";
const GLM: &str = "nvidia/glm-5.2";
const GPT: &str = "openai/gpt-5.2";

fn fact(value: &str, name: &str, int: f64, tps: f64, window: u64, price: (f64, f64)) -> ModelFact {
    let (provider, id) = value.split_once('/').unwrap();
    ModelFact {
        value: value.into(),
        provider: provider.into(),
        id: id.into(),
        name: name.into(),
        intelligence: Some(int),
        speed: Some(tps),
        window: Some(window),
        price_in: Some(price.0),
        price_out: Some(price.1),
        reasoning: true,
        ..ModelFact::default()
    }
}

/// What the catalog says of the three models: one is recommended, one is free, one is new.
fn facts() -> Vec<ModelFact> {
    vec![
        ModelFact { recommended: true, ..fact(OPUS, "Claude Opus 4.5", 92.0, 31.0, 200_000, (5.0, 25.0)) },
        ModelFact { pricing: "free".into(), ..fact(GLM, "GLM 5.2", 74.0, 85.0, 131_072, (0.0, 0.0)) },
        ModelFact { new: true, ..fact(GPT, "GPT-5.2", 88.0, 55.0, 400_000, (1.25, 10.0)) },
    ]
}

/// The Thread of omp in the folder `/w`, with one turn, three models (the first is in use) and what the catalog says of them.
fn models_thread(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let mut events = vec![Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: true, session: Some("live-0001".into()) }];
    events.extend(one_turn());
    events.push(Event::Settings {
        items: vec![models_of(&[("anthropic", OPUS, "Claude Opus 4.5", ""), ("nvidia", GLM, "GLM 5.2", ""), ("openai", GPT, "GPT-5.2", "")], OPUS)],
    });
    events.push(Event::ModelFacts { models: facts(), append: false });
    let (guard, handle, terminal, view) = slash_window(cx, events);
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(PathBuf::from("/w"))));
    cx.update(crate::app::bind_keys);
    (guard, handle, terminal, view)
}

/// A folder of this run's own with the roles of an omp profile: `default` is the model in use, `smol` is the free one.
fn roles_home(name: &str) -> PathBuf {
    a_profile(name, &format!("modelRoles:\n  default: {OPUS}\n  smol: {GLM}\n"))
}

fn report(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> String {
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        view.read(cx).picker_sheet_report(cx).expect("the window is open")
    })
    .unwrap()
}

fn is_shut(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> bool {
    cx.update_window(handle, |_, _, cx| view.read(cx).picker_sheet_report(cx).is_none()).unwrap()
}

fn typed(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, home: &Path, text: &str) {
    cx.update_window(handle, |_, window, cx| with_test_omp_agent_dir(home, || write_and_send(view, text, window, cx))).unwrap();
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.press(keys, cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
}

fn type_in_search(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, text: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_text(text, window, cx))).unwrap();
}

#[gpui_kit::test]
fn typed_model_opens_the_window_with_the_models_of_the_menu_and_is_not_said_to_the_model(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = models_thread(cx);
    let home = roles_home("typed");
    forget_told();
    typed(cx, handle, &view, &home, "/model");
    let said = report(cx, handle, &view);
    assert!(said.starts_with("picker omp-models: Switch model | ready"), "{said}");
    assert!(said.contains("| 3 models |"), "{said}");
    assert!(said.contains(&format!("rows [*{OPUS} | {GLM} | {GPT}]")), "the menu's order, the one in use marked: {said}");
    assert!(said.contains(&format!("lit {OPUS}")) && said.contains("glance Claude Opus 4.5"), "the window opens on the model in use: {said}");
    // Mended to the new fact (q1 of `build72_omp_windows_2`): `Task model` was drawn and did nothing, and is not drawn now.
    assert!(said.contains("buttons [Close, Use for session]"), "{said}");
    // Mended to the new fact (q1): nothing is said to the MODEL, but the window asks the agent for its list of models again as it opens.
    assert_eq!(said_so(), [chat::Input::ReadModels], "nothing is said to the model; only the list of models is asked for again: {:?}", said_so());
    cx.update_window(handle, |_, _, cx| {
        assert_eq!(view.read(cx).draft(cx), "", "the field is emptied, as for any command that was run");
        assert!(quiet_notes(&terminal, cx).is_empty(), "no note: the window is the answer");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_arrows_light_the_other_models_and_the_window_says_what_each_is(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = models_thread(cx);
    let home = roles_home("arrows");
    typed(cx, handle, &view, &home, "/model");
    report(cx, handle, &view);
    press(cx, handle, "down");
    let second = report(cx, handle, &view);
    assert!(second.contains(&format!("lit {GLM}")) && second.contains("glance GLM 5.2"), "{second}");
    press(cx, handle, "down");
    assert!(report(cx, handle, &view).contains(&format!("lit {GPT}")));
    press(cx, handle, "up");
    press(cx, handle, "up");
    assert!(report(cx, handle, &view).contains(&format!("lit {OPUS}")), "back to the first");
}

#[gpui_kit::test]
fn typing_narrows_the_list_by_the_name_the_id_and_the_word_free(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = models_thread(cx);
    let home = roles_home("search");
    typed(cx, handle, &view, &home, "/model");
    report(cx, handle, &view);
    type_in_search(cx, handle, &view, "glm");
    let found = report(cx, handle, &view);
    assert!(found.contains("| 1 models |") && found.contains(&format!("rows [{GLM}]")), "{found}");
    press(cx, handle, "escape");
    assert!(report(cx, handle, &view).contains("| 3 models |"), "the first Escape clears the words");
    type_in_search(cx, handle, &view, "free");
    let free = report(cx, handle, &view);
    assert!(free.contains(&format!("rows [{GLM}]")), "a model that costs nothing is found by the word `free`: {free}");
    press(cx, handle, "escape");
    type_in_search(cx, handle, &view, "nothing like it");
    let none = report(cx, handle, &view);
    assert!(none.contains("No models match \"nothing like it\""), "{none}");
    press(cx, handle, "escape");
    press(cx, handle, "escape");
    assert!(is_shut(cx, handle, &view), "the second Escape after the words are cleared shuts the window");
}

#[gpui_kit::test]
fn at_lists_the_roles_of_the_config_and_a_role_has_the_model_that_it_is_set_for(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = models_thread(cx);
    let home = roles_home("roles");
    typed(cx, handle, &view, &home, "/model");
    report(cx, handle, &view);
    type_in_search(cx, handle, &view, "@");
    let roles = report(cx, handle, &view);
    assert!(roles.contains("| 2 models |") && roles.contains("rows [*@default | @smol]"), "the roles that the profile sets, the one of the model in use marked: {roles}");
    press(cx, handle, "down");
    assert!(report(cx, handle, &view).contains("lit @smol"));
}

#[gpui_kit::test]
fn use_for_session_sets_the_model_as_the_thread_always_did_and_says_so(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = models_thread(cx);
    let home = roles_home("use");
    typed(cx, handle, &view, &home, "/model");
    report(cx, handle, &view);
    press(cx, handle, "down");
    forget_told();
    press(cx, handle, "enter");
    assert_eq!(said_so(), [chat::Input::Set { id: "model".into(), value: GLM.into() }], "the model is asked of the agent in the same way as the menu does");
    assert!(is_shut(cx, handle, &view), "the window is put away");
    cx.update_window(handle, |_, _, cx| {
        assert!(quiet_notes(&terminal, cx).iter().any(|note| note.contains("GLM 5.2") && note.contains("this session")), "{:?}", quiet_notes(&terminal, cx));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_role_that_is_chosen_sets_its_model_and_the_model_in_use_asks_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = models_thread(cx);
    let home = roles_home("role-pick");
    typed(cx, handle, &view, &home, "/model @smol");
    let said = report(cx, handle, &view);
    assert!(said.contains("search \"@smol\"") && said.contains("rows [@smol]"), "the words after the command are what the window is searched for: {said}");
    forget_told();
    press(cx, handle, "enter");
    assert_eq!(said_so(), [chat::Input::Set { id: "model".into(), value: GLM.into() }], "the role gives the model it is set for");

    typed(cx, handle, &view, &home, "/model");
    report(cx, handle, &view);
    forget_told();
    press(cx, handle, "enter");
    assert!(said_so().is_empty(), "Return on the model that is in use asks the agent for nothing: {:?}", said_so());
    assert!(is_shut(cx, handle, &view), "and puts the window away");
}

#[gpui_kit::test]
fn words_that_name_one_model_choose_it_and_words_of_many_open_the_window(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = models_thread(cx);
    let home = roles_home("words");
    forget_told();
    typed(cx, handle, &view, &home, "/model glm");
    assert_eq!(said_so(), [chat::Input::Set { id: "model".into(), value: GLM.into() }], "one model is chosen at once, as it always was");
    assert!(is_shut(cx, handle, &view), "and no window is opened for it");

    forget_told();
    typed(cx, handle, &view, &home, "/model 5");
    let many = report(cx, handle, &view);
    assert!(many.contains("search \"5\"") && many.contains("| 3 models |"), "{many}");
    assert_eq!(said_so(), [chat::Input::ReadModels], "only the list is asked for again (mended to q1)");
}

#[gpui_kit::test]
fn a_model_that_the_catalog_says_nothing_of_is_a_row_with_no_figures(cx: &mut TestAppContext) {
    let mut events = vec![Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: true, session: Some("live-0002".into()) }];
    events.extend(one_turn());
    events.push(Event::Settings { items: vec![models_of(&[("lab", "lab/unlisted-1", "Unlisted 1", ""), ("lab", "lab/unlisted-2", "Unlisted 2", "")], "lab/unlisted-1")] });
    let (_guard, handle, _terminal, view) = slash_window(cx, events);
    cx.update(crate::app::bind_keys);
    typed(cx, handle, &view, &PathBuf::from("/nowhere"), "/model");
    let said = report(cx, handle, &view);
    assert!(said.contains("| 2 models |") && said.contains("rows [*lab/unlisted-1 | lab/unlisted-2]"), "{said}");
    assert!(said.contains("glance Unlisted 1"), "{said}");
}

#[gpui_kit::test]
fn a_thread_of_another_agent_keeps_its_own_model_command(cx: &mut TestAppContext) {
    let mut events = vec![Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("c-1".into()) }];
    events.extend(one_turn());
    events.push(Event::Settings { items: vec![models_of(&[("", OPUS, "Opus", ""), ("", "sonnet", "Sonnet", "")], OPUS)] });
    let (_guard, handle, _terminal, view) = slash_window(cx, events);
    forget_told();
    typed(cx, handle, &view, &PathBuf::from("/nowhere"), "/model");
    assert!(is_shut(cx, handle, &view), "the window is omp's: another agent's /model is its own menu");
}

#[gpui_kit::test]
fn the_window_that_the_menu_row_opens_has_the_keyboard_so_the_words_and_escape_are_its(cx: &mut TestAppContext) {
    // The row of the `/` menu is taken, as Return takes it (`offer_accept`): typed `/model` is another way in (`write_and_send`), which never
    // took the keyboard back. A row that left the keyboard in the field under the window made Escape, Return and Tab the field's, and the
    // person's words went under the scrim (found by the scripts of r105, which press the keys of a real window).
    let (_guard, handle, _terminal, view) = models_thread(cx);
    let home = roles_home("menu-row");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text("/model", window, cx))).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let rows = view.read(cx).offers().expect("the menu is up").0;
        let at = rows.iter().position(|row| row == "/model").unwrap_or_else(|| panic!("the menu has the row: {rows:?}"));
        with_test_omp_agent_dir(&home, || view.update(cx, |view, cx| view.offer_accept(Some(at), window, cx)));
    })
    .unwrap();
    let said = report(cx, handle, &view);
    assert!(said.starts_with("picker omp-models: Switch model | ready"), "{said}");
    cx.update_window(handle, |_, window, cx| {
        assert!(view.read(cx).picker_sheet_has_keyboard(window, cx), "the keyboard is in the window's search, not left in the field under it");
    })
    .unwrap();
    type_in_search(cx, handle, &view, "glm");
    assert!(report(cx, handle, &view).contains("| 1 models |"));
    press(cx, handle, "escape");
    assert!(report(cx, handle, &view).contains("| 3 models |"), "Escape is the window's, and clears the words first");
    press(cx, handle, "escape");
    assert!(is_shut(cx, handle, &view), "and the second one puts the window away");
}

/// The Thread of omp that has levels of thinking as well as models, so that its chip opens the first menu and not the list at once.
fn models_and_levels_thread(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let mut events = vec![Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: true, session: Some("live-0003".into()) }];
    events.extend(one_turn());
    events.push(Event::Settings {
        items: vec![
            models_of(&[("anthropic", OPUS, "Claude Opus 4.5", ""), ("nvidia", GLM, "GLM 5.2", ""), ("openai", GPT, "GPT-5.2", "")], OPUS),
            super::menus_and_slash::levels_of("medium"),
        ],
    });
    events.push(Event::ModelFacts { models: facts(), append: false });
    let (guard, handle, terminal, view) = slash_window(cx, events);
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(PathBuf::from("/w"))));
    cx.update(crate::app::bind_keys);
    (guard, handle, terminal, view)
}

#[gpui_kit::test]
fn the_model_row_of_the_menu_of_an_omp_thread_opens_the_window_and_the_menu_keeps_its_other_rows(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = models_and_levels_thread(cx);
    cx.update_window(handle, |_, window, cx| {
        drawn_again(window, cx);
        click_on(window, cx, "chat-model-picker");
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_again(window, cx);
        assert!(boxes.contains_key("chat-model-menu"), "the chip opens the first menu: {:?}", names_with(&boxes, "chat-"));
        assert!(boxes.contains_key("chat-model-row-model") && boxes.contains_key("chat-effort-card"), "the menu keeps its levels: {:?}", names_with(&boxes, "chat-"));
        click_on(window, cx, "chat-model-row-model");
    })
    .unwrap();
    cx.run_until_parked();
    let said = report(cx, handle, &view);
    assert!(said.starts_with("picker omp-models: Switch model | ready"), "the row opens the window of models: {said}");
    cx.update_window(handle, |_, window, cx| {
        assert!(view.read(cx).picker_sheet_has_keyboard(window, cx), "the window took the keyboard after the menu let go of it");
        let boxes = drawn_again(window, cx);
        assert!(!boxes.contains_key("chat-model-menu") && !boxes.contains_key("chat-model-side"), "the menu is done and has no list: {:?}", names_with(&boxes, "chat-model-"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_pointer_resting_on_the_model_row_of_an_omp_thread_opens_no_list_beside_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = models_and_levels_thread(cx);
    cx.update_window(handle, |_, window, cx| {
        drawn_again(window, cx);
        click_on(window, cx, "chat-model-picker");
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        drawn_again(window, cx);
        let (x, y) = crate::probe::centre("chat-model-row-model").expect("the row is drawn");
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position: gpui_kit::point(px(x), px(y)), pressed_button: None, modifiers: gpui_kit::Modifiers::none() }),
            cx,
        );
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_again(window, cx);
        assert!(boxes.contains_key("chat-model-menu") && !boxes.contains_key("chat-model-side"), "the row is lit and has no list: {:?}", names_with(&boxes, "chat-model-"));
    })
    .unwrap();
}

/// An agent that is ready, as the window's list of agents has it.
fn ready_agent(name: &str, in_use: bool) -> crate::chat_ui::agent_list::AgentRow {
    crate::chat_ui::agent_list::AgentRow { id: crate::catalogue::slug(name), name: name.into(), word: String::new(), command: String::new(), note: String::new(), lacks: String::new(), in_use, open: 0 }
}

/// The window's list when omp is the Thread's agent and Claude Code and Codex are ready too, so that the first menu has the row of tabs.
fn omp_and_two_more_ready() -> crate::chat_ui::agent_list::AgentList {
    crate::chat_ui::agent_list::AgentList {
        rows: vec![ready_agent("omp", true), ready_agent("Claude Code", false), ready_agent("Codex", false)],
        current: "omp".into(),
        ..crate::chat_ui::agent_list::AgentList::default()
    }
}

/// His A937d (why does omp have two places to choose the model): the first menu of an omp Thread had the list of the tab and, beside it, a row `Model` that opened omp's own window of
/// models. The tab lists the models, the row is gone, and omp's window stays where its settings have it (`omp settings`, on its `model` tab).
#[gpui_kit::test]
fn the_model_menu_of_an_omp_thread_with_the_row_of_tabs_has_the_list_and_omp_settings_and_no_row_of_the_model(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = models_and_levels_thread(cx);
    super::model_agent_tabs::tell(cx, &view, omp_and_two_more_ready);
    cx.update_window(handle, |_, window, cx| {
        drawn_again(window, cx);
        click_on(window, cx, "chat-model-picker");
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_again(window, cx);
        let names = names_with(&boxes, "chat-");
        assert!(boxes.contains_key("chat-model-menu") && boxes.contains_key("chat-model-tabs") && boxes.contains_key("chat-model-tab-omp"), "the first menu has the row of tabs, omp's lit: {names:?}");
        assert!(!boxes.contains_key("chat-model-row-model"), "no row of the model: the list of the tab is the one place to choose it: {names:?}");
        assert!(names_with(&boxes, "chat-setting-model-").len() >= 3, "the list of the tab has omp's three models: {names:?}");
        assert!(boxes.contains_key("chat-model-row-omp-settings"), "omp's settings, whose model tab is its window of models, are still a row of the menu: {names:?}");
        assert!(boxes.contains_key("chat-effort-card"), "and the levels are still the block under the rows: {names:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_window_asks_omp_for_its_models_again_and_follows_the_models_that_come_back(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = models_thread(cx);
    let home = roles_home("again");
    forget_told();
    typed(cx, handle, &view, &home, "/model");
    assert_eq!(said_so(), [chat::Input::ReadModels], "the list is asked for again as the window opens");
    assert!(report(cx, handle, &view).contains("| 3 models |"));
    // omp answers: a sign-in that was made in its own screen has added a model, which comes as the settings and the facts do.
    let added = "openai/gpt-5.3-codex";
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            let mut models = facts();
            models.push(fact(added, "GPT-5.3 Codex", 90.0, 60.0, 400_000, (1.5, 12.0)));
            terminal.hears(
                &[
                    Event::ModelFacts { models, append: false },
                    Event::Settings {
                        items: vec![models_of(
                            &[("anthropic", OPUS, "Claude Opus 4.5", ""), ("nvidia", GLM, "GLM 5.2", ""), ("openai", GPT, "GPT-5.2", ""), ("openai", added, "GPT-5.3 Codex", "")],
                            OPUS,
                        )],
                    },
                ],
                cx,
            );
            // The pane says so when output has come in, as `Room::hears` does.
            cx.notify();
        })
    });
    cx.run_until_parked();
    let after = report(cx, handle, &view);
    assert!(after.contains("| 4 models |") && after.contains(added), "the window that is open lists the model that came: {after}");
    assert!(after.contains(&format!("lit {OPUS}")), "the light stays on the model in use: {after}");
}

/// The Thread of omp with these models, `(provider/id, name)` each, the first in use: `models_thread` has three of three companies, this has
/// the ones that a test names.
fn models_thread_of(cx: &mut TestAppContext, models: &[(&str, &str)]) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let mut events = vec![Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: true, session: Some("live-0001".into()) }];
    events.extend(one_turn());
    let list: Vec<(&str, &str, &str, &str)> = models.iter().map(|(value, name)| (value.split_once('/').unwrap().0, *value, *name, "")).collect();
    events.push(Event::Settings { items: vec![models_of(&list, models[0].0)] });
    events.push(Event::ModelFacts { models: models.iter().map(|(value, name)| fact(value, name, 70.0, 40.0, 200_000, (1.0, 5.0))).collect(), append: false });
    let (guard, handle, terminal, view) = slash_window(cx, events);
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(PathBuf::from("/w"))));
    cx.update(crate::app::bind_keys);
    (guard, handle, terminal, view)
}

/// The names of the marks of a company that the open window of models draws, as the window names them: `omp-models-row-N-mark-COMPANY`.
fn company_marks(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| frames_of(window, cx).into_keys().filter(|name| name.starts_with("omp-models") && name.contains("-mark-")).collect()).unwrap()
}

#[gpui_kit::test]
fn the_window_of_models_marks_each_row_with_its_company_where_the_models_are_of_two_companies_or_more(cx: &mut TestAppContext) {
    // Claude (Anthropic), GLM (Zhipu: a known company that has no logo in the set), GPT (OpenAI): the same three that the menu's list reads.
    let (_guard, handle, _terminal, view) = models_thread(cx);
    let home = roles_home("company-marks");
    typed(cx, handle, &view, &home, "/model");
    report(cx, handle, &view);
    assert_eq!(
        company_marks(cx, handle),
        ["omp-models-row-0-mark-anthropic", "omp-models-row-2-mark-openai"],
        "a mark for each row whose company has a logo; GLM's row keeps the place of one, with nothing in it"
    );
    // The marks are of the rows that are shown: a search that leaves the third row alone draws the mark of that row.
    type_in_search(cx, handle, &view, "gpt");
    report(cx, handle, &view);
    assert_eq!(company_marks(cx, handle), ["omp-models-row-0-mark-openai"], "the one row that is left has the mark of its company");
}

#[gpui_kit::test]
fn the_window_of_models_of_one_company_has_no_marks_at_all(cx: &mut TestAppContext) {
    // Both are Claude's: the mark of the same company on every row says nothing, as it does not in the menu's list.
    let (_guard, handle, _terminal, view) =
        models_thread_of(cx, &[("anthropic/claude-opus-4-5", "Claude Opus 4.5"), ("anthropic/claude-sonnet-4-5", "Claude Sonnet 4.5")]);
    let home = roles_home("company-marks-one");
    typed(cx, handle, &view, &home, "/model");
    let said = report(cx, handle, &view);
    assert!(said.contains("| 2 models |"), "{said}");
    assert!(company_marks(cx, handle).is_empty(), "no mark: {:?}", company_marks(cx, handle));
}
