//! What a line of the list in the tab Connections says of its agent, whatever Cursio knows of it. The owner's list had twelve lines, a word on one of them and none on the eleven programs that run and
//! have told nothing of a sign-in: an agent that was only found, or that runs and has told nothing, had no word, so the list looked as if it had not looked. Every line says how its agent stands (`Found`
//! where the program was only seen, `Installed` where it runs and nothing says whether it is signed in, `Ready` where something says that it is), and says nothing of a sign-out that nothing has said.
//! The agents are stand-ins in a home of the test's own (`the_page`): nothing is run, nothing of this computer is read.

use super::agent_list::{entries_named, row_of};
use super::agent_page::the_page;
use super::welcome_settings::narrow;
use super::*;
use crate::catalogue::State;
use crate::config::UiScale;
use crate::settings_ui::agent_card::{Connection, Tab};
use crate::settings_ui::catalogue_page::{agent_page::list, rows};
use crate::settings_ui::reader;
use crate::welcome::stand::Stand;
use crate::welcome::Agent;
use gpui_kit::{ElementId, Role};

/// The keys of the cards of the first screen, in the order of the list.
fn keys() -> Vec<&'static str> {
    Agent::all().iter().map(|agent| agent.spec().key).collect()
}

fn agent_of(key: &str) -> Agent {
    Agent::all().iter().copied().find(|agent| agent.spec().key == key).unwrap_or_else(|| panic!("{key} is one of the agents of the first screen"))
}

/// The programs of these agents, as the page that asked each of them its version has them: they ran.
fn ran(cx: &mut TestAppContext, view: &Entity<SettingsView>, which: &[&str]) {
    let told: Vec<(String, Result<(), String>)> = which.iter().map(|key| (entries_named(&[agent_of(key).title()]).remove(0).id, Ok(()))).collect();
    cx.update(|cx| view.update(cx, |view, cx| view.catalogue_told_runs(told, cx)));
}

/// The list of the agents, from its top: the way back from the page of one agent.
fn the_list_again(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Drawn {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.agent_page_pick_everyone(window, cx))).expect("the window is open");
    drawn(cx, handle);
    drawn(cx, handle)
}

/// What the dump says of each line of the list, as `(key, what the line says)`: the word and the button, as they are drawn (`agent_list_describe`).
fn says(seen: &str) -> Vec<(String, String)> {
    let line = seen.lines().find_map(|line| line.trim_start().strip_prefix("agent list says: ")).unwrap_or_else(|| panic!("the dump says what the list says: {seen}"));
    line.split(", ")
        .map(|one| match one.split_once(' ') {
            Some((key, rest)) => (key.to_string(), rest.to_string()),
            None => (one.to_string(), String::new()),
        })
        .collect()
}

fn line_of<'a>(lines: &'a [(String, String)], key: &str) -> &'a str {
    lines.iter().find(|(card, _)| card == key).map(|(_, line)| line.as_str()).unwrap_or_else(|| panic!("{key} has a line: {lines:?}"))
}

/// What the dump says of how many agents stand each way (`agent_list_describe`).
fn counts(seen: &str) -> String {
    seen.lines().find_map(|line| line.trim_start().strip_prefix("agent counts: ")).unwrap_or_else(|| panic!("the dump counts the lines: {seen}")).to_string()
}

#[gpui_kit::test]
fn the_list_the_owner_saw_says_installed_on_each_of_its_eleven_silent_lines_and_ready_only_where_something_says_it(cx: &mut TestAppContext) {
    // Eleven programs that run and have told nothing of a sign-in, and Devin, whose own command says that it is signed in.
    let programs: Vec<&str> = keys().into_iter().filter(|key| *key != "devin").collect();
    let states: Vec<(&str, State)> = programs.iter().map(|key| (*key, State::Found)).collect();
    let (_guard, handle, view, _home) = the_page(cx, "says-owner", &states);
    ran(cx, &view, &programs);
    let boxes = the_list_again(cx, handle, &view);
    let seen = said(cx, &view);
    let lines = says(&seen);
    assert!(lines.len() >= 12, "a line for each agent that is here: {lines:?}");
    for (key, line) in &lines {
        let stand = if key == "devin" { Stand::Ready } else { Stand::Found };
        assert_eq!(line, rows::word_of(stand, None), "{key}: the line says how its agent stands, and nothing else");
        assert!(boxes.has(&format!("agent-list-word-{key}")), "{key}: the word is drawn");
        assert!(!boxes.has(&format!("agent-list-action-{key}")), "{key}: nothing is asked of it, and nothing says that it is signed out");
    }
    // The chips over the list count what the words say.
    let found = lines.iter().filter(|(key, _)| key != "devin").count();
    let counted = counts(&seen);
    assert!(counted.contains(&format!("{} {found}", Connection::Unconfirmed.word())), "{counted}");
    assert!(counted.contains(&format!("{} 1", Connection::Connected.word())), "{counted}");
    assert!(counted.contains(&format!("{} 0", Connection::NeedsSignIn.word())), "no sign-out is made up: {counted}");
}

#[gpui_kit::test]
fn every_way_an_agent_can_stand_is_said_once_by_its_word_or_by_its_button_and_a_program_that_was_only_seen_says_found(cx: &mut TestAppContext) {
    let states = [
        ("claude", State::Ready),
        // Its program is on the disk and has not been run yet.
        ("codex", State::Found),
        // Its program was run and answered, and nothing says whether it is signed in.
        ("pi", State::Found),
        // Its own command says that it is signed out: the button says that, and the line has no word beside it.
        ("opencode", State::NeedsSignIn),
        // Its program was asked and could not be run.
        ("gemini", State::Failed("it ended with exit code 127".into())),
        // It is not here at all: it is behind the line that folds the agents that are not here.
        ("hermes", State::NotFound),
    ];
    let (_guard, handle, view, _home) = the_page(cx, "says-mixed", &states);
    ran(cx, &view, &["pi"]);
    let boxes = the_list_again(cx, handle, &view);
    let lines = says(&said(cx, &view));
    assert_eq!(line_of(&lines, "claude"), rows::word_of(Stand::Ready, None));
    assert_eq!(line_of(&lines, "codex"), rows::word_of(Stand::Seen, None), "a program that was only seen is `Found`");
    assert_eq!(line_of(&lines, "pi"), rows::word_of(Stand::Found, None), "a program that runs, and says nothing of a sign-in, is `Installed`");
    assert_ne!(rows::word_of(Stand::Seen, None), rows::word_of(Stand::Found, None), "the two are told apart");
    assert!(boxes.has("agent-list-word-codex") && boxes.has("agent-list-word-pi"), "the two words are drawn");
    // A known sign-out is the button alone: its word is no second thing to read, and `Installed` is never said of it.
    let signed_out = line_of(&lines, "opencode");
    assert!(signed_out.starts_with('[') && signed_out.ends_with(']'), "the button alone: {signed_out:?}");
    assert!(boxes.has("agent-list-action-opencode") && !boxes.has("agent-list-word-opencode"), "{signed_out:?}");
    // A failed look says so, with the button that looks again; the line of an agent that is not here is folded and counted.
    assert!(line_of(&lines, "gemini").starts_with(rows::word_of(Stand::Failed, None)), "{:?}", line_of(&lines, "gemini"));
    assert!(boxes.has("agent-list-action-gemini"), "a Check that asks again");
    assert!(!boxes.has(&row_of("Hermes Agent")) && boxes.has("agent-list-not-installed"), "an agent that is not here is behind the fold");
    // Nothing is said twice by one line: a line that has a button that says what its word would has no word, and the others have one word.
    for key in keys() {
        let (word, action) = (boxes.has(&format!("agent-list-word-{key}")), boxes.has(&format!("agent-list-action-{key}")));
        let words = boxes.0.keys().filter(|name| name.starts_with(&format!("agent-list-word-{key}"))).count();
        assert!(words <= 1, "{key}: one word at most");
        if word && action {
            assert!(
                [rows::word_of(Stand::Failed, None)].iter().any(|stays| line_of(&lines, key).starts_with(stays)) || line_of(&lines, key).contains("Cursio"),
                "{key}: a word beside a button says more than the button does: {:?}",
                line_of(&lines, key)
            );
        }
    }
}

#[gpui_kit::test]
fn what_the_word_means_is_one_sentence_for_a_reader_of_the_line_and_the_page_of_the_agent_and_none_of_it_is_a_sign_out(cx: &mut TestAppContext) {
    let _heard = reader::hear();
    let (_guard, handle, view, _home) = the_page(cx, "says-reader", &[("codex", State::Found), ("gemini", State::Found), ("claude", State::Ready)]);
    ran(cx, &view, &["gemini"]);
    the_list_again(cx, handle, &view);
    let nodes = cx
        .update_window(handle, |_, window, _| {
            gpui_kit::base::test_support::snapshots(window)
                .iter()
                .filter_map(|node| Some((node.role()?, node.label().map(str::to_string), node.path().to_vec())))
                .collect::<Vec<_>>()
        })
        .expect("the window is open");
    let label_of = |key: &str| -> String {
        let id = ElementId::from(SharedString::from(format!("agent-page-row-{key}")));
        let found = nodes.iter().find(|(role, _, path)| *role == Role::Button && path.last() == Some(&id));
        found.and_then(|(_, label, _)| label.clone()).unwrap_or_else(|| panic!("the line of {key} is a button that a reader finds: {nodes:?}"))
    };
    let heard = |key: &str, stand: Stand, by_files: bool| {
        let meaning = list::stand_meaning(stand, None, by_files).expect("this word has a sentence");
        format!("{}, {}. {}", agent_of(key).title(), rows::word_of(stand, None), meaning)
    };
    // Whether the look at the computer found a sign-in in the files of the card (the page tells every agent that it did): what `Installed` says of Gemini CLI follows it, as the page of the agent does.
    let found_in_files = cx.update(|cx| view.read(cx).agent_signed_in_by_files(agent_of("gemini")));
    assert_eq!(label_of("codex"), heard("codex", Stand::Seen, false));
    assert_eq!(label_of("gemini"), heard("gemini", Stand::Found, found_in_files));
    assert_eq!(label_of("claude"), heard("claude", Stand::Ready, false));
    // A card with no command whose files showed a sign-in says so, and that nothing has confirmed it: the page of the agent says the same of it (`Signed in. A sign-in was found`).
    for stand in [Stand::Seen, Stand::Found, Stand::Ready] {
        let said = list::stand_meaning(stand, None, false).expect("a sentence");
        assert!(!said.is_empty() && !said.to_lowercase().contains("not signed in") && !said.to_lowercase().contains("signed out"), "{stand:?}: {said}");
    }
    assert_ne!(list::stand_meaning(Stand::Found, None, true), list::stand_meaning(Stand::Found, None, false), "a sign-in that was found changes what `Installed` says");
    // The sentence is for the three words that need it; a press at work and the other words have none.
    for stand in [Stand::OneStep, Stand::SignIn, Stand::NotInstalled, Stand::Failed, Stand::Update] {
        assert_eq!(list::stand_meaning(stand, None, false), None, "{stand:?}");
    }
    assert_eq!(list::stand_meaning(Stand::Found, Some("Checking\u{2026}"), false), None);
}

#[gpui_kit::test]
fn the_lines_are_one_stop_of_the_tab_key_that_the_arrows_walk_and_the_way_back_stops_on_the_agent_that_was_open(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "says-keys", &[("hermes", State::NotFound)]);
    let boxes = the_list_again(cx, handle, &view);
    let mut rows_in_order: Vec<(f32, String)> =
        boxes.0.iter().filter(|(name, _)| name.starts_with("agent-page-row-")).map(|(name, spot)| (spot.y, name.clone())).collect();
    rows_in_order.sort_by(|a, b| a.0.total_cmp(&b.0));
    let names: Vec<String> = rows_in_order.into_iter().map(|row| row.1).collect();
    assert!(names.len() >= 8, "the lines of the list are drawn: {names:?}");
    // The Tab key goes through the list in one press: it stops on the line of the agent that was open, and the press after it leaves the list.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.agent_page_show(Tab::Connections, Some(agent_of("codex").id()), window, cx))).expect("the window is open");
    drawn(cx, handle);
    let mut stopped = Vec::new();
    for _ in 0..80 {
        cx.update_window(handle, |_, window, cx| window.focus_next(cx)).expect("the window is open");
        drawn(cx, handle);
        let on = keyboard(cx, &view);
        stopped.push(on.clone());
        if stopped.iter().filter(|name| name.starts_with("agent-page-row-")).count() > 0 && !on.starts_with("agent-page-row-") {
            break;
        }
    }
    let on_rows: Vec<&String> = stopped.iter().filter(|name| name.starts_with("agent-page-row-")).collect();
    assert_eq!(on_rows, [&"agent-page-row-codex".to_string()], "one stop for the whole list, on the line of the agent that was open: {stopped:?}");
    // The arrows, Home and End take the keyboard from line to line; the first and the last are the ends of the list.
    put_keyboard_on(cx, handle, &view, &names[0]);
    key(cx, handle, "down");
    assert_eq!(keyboard(cx, &view), names[1], "an arrow down goes to the next line");
    key(cx, handle, "end");
    assert_eq!(keyboard(cx, &view), *names.last().expect("lines"), "End goes to the last line");
    key(cx, handle, "home");
    assert_eq!(keyboard(cx, &view), names[0], "Home goes to the first");
}

#[gpui_kit::test]
fn a_press_on_a_line_and_the_way_back_keep_the_agent_that_is_selected_and_the_scope_of_the_page(cx: &mut TestAppContext) {
    let (_guard, handle, view, home) = the_page(cx, "says-pick", &[]);
    // A project is open and the page is for it: what the scope says is as it is before and after.
    let project = home.join("project");
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.set_project(Some((project.clone(), "project".to_string())), cx);
            view.choose_scope(project_scope::Scope::This, cx);
        })
    })
    .expect("the window is open");
    let scope = |cx: &mut TestAppContext| cx.update(|cx| (view.read(cx).scope, view.read(cx).scoped().map(|one| one.root.clone())));
    let before = scope(cx);
    the_list_again(cx, handle, &view);
    click(cx, handle, &row_of("Codex"));
    drawn(cx, handle);
    let selected = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).agent_page_selected());
    assert_eq!(selected(cx), (Some(agent_of("codex").id()), Tab::Agent), "a press on a line opens that agent");
    assert_eq!(scope(cx), before, "the scope is as it was");
    // The way back is the list, and the agent is still the one that was selected: its line is where the Tab key stops.
    click(cx, handle, "agent-page-back");
    drawn(cx, handle);
    assert_eq!(selected(cx), (Some(agent_of("codex").id()), Tab::Connections), "the way back keeps the agent selected");
    assert_eq!(scope(cx), before, "and the scope");
    // Another agent chosen directly (a press on its line) is the one selected, and the first is not.
    click(cx, handle, &row_of("Gemini CLI"));
    drawn(cx, handle);
    assert_eq!(selected(cx), (Some(agent_of("gemini").id()), Tab::Agent));
    assert_eq!(scope(cx), before);
}

/// Where the keyboard is, by the name that the window says it by.
fn keyboard(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> String {
    said(cx, view).lines().find_map(|line| line.trim().strip_prefix("keyboard: ")).map(|name| name.trim_end_matches(" (ring)").to_string()).expect("the window says where the keyboard is")
}

fn put_keyboard_on(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) {
    cx.update_window(handle, |_, window, cx| {
        let stop = view.update(cx, |view, cx| view.stop(name, cx));
        window.focus(&stop, cx);
    })
    .expect("the window is open");
    drawn(cx, handle);
}

fn key(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &'static str) {
    let keystroke = gpui_kit::Keystroke::parse(keys).expect("a key");
    cx.update_window(handle, move |_, window, cx| window.dispatch_keystroke(keystroke, cx)).expect("the window is open");
    drawn(cx, handle);
}

/// What the boxes of a line must be in one window: the word and the button of a line are inside it and never meet, and the name keeps room beside its mark. They are the words of every agent that is
/// here, in a long Russian word of a state too.
fn lines_hold(boxes: &Drawn, at: &str, scale: f32) {
    let names: Vec<&String> = boxes.0.keys().filter(|name| name.starts_with("agent-page-row-")).collect();
    assert!(!names.is_empty(), "{at}: the lines are drawn");
    for name in names {
        let key = name.trim_start_matches("agent-page-row-");
        let row = boxes.at(name);
        if boxes.has(&format!("agent-list-word-{key}")) {
            let word = boxes.at(&format!("agent-list-word-{key}"));
            assert!(word.x >= row.x - 1.0 && word.right() <= row.right() + 1.0, "{at}: the word of {key} {word:?} is beyond its line {row:?}");
            assert!(word.x - row.x >= 60.0 * scale, "{at}: the name of {key} keeps its room beside the mark: the word starts {} in", word.x - row.x);
            if boxes.has(&format!("agent-list-action-{key}")) {
                let action = boxes.at(&format!("agent-list-action-{key}"));
                assert!(word.right() <= action.x + 1.0, "{at}: the word of {key} {word:?} meets its button {action:?}");
            }
        }
        if boxes.has(&format!("agent-list-action-{key}")) {
            let action = boxes.at(&format!("agent-list-action-{key}"));
            assert!(action.x >= row.x - 1.0 && action.right() <= row.right() + 1.0, "{at}: the button of {key} {action:?} is beyond its line {row:?}");
        }
    }
}

#[gpui_kit::test]
fn the_words_and_buttons_of_the_lines_never_meet_in_the_windows_the_app_has_at_the_sizes_it_offers_in_english_and_in_russian(cx: &mut TestAppContext) {
    use crate::i18n::Lang;
    let states = [
        ("claude", State::Ready),
        ("codex", State::Found),
        ("pi", State::Found),
        ("opencode", State::NeedsSignIn),
        ("gemini", State::Failed("it ended with exit code 127".into())),
        ("omp", State::Ready),
    ];
    for russian in [false, true] {
        let _speaking = russian.then(|| crate::testkit::i18n::forced::speak(Lang::Ru));
        for scale in [100, UiScale::MOST] {
            let (_guard, handle, view, _home) = the_page(cx, "says-fit", &states);
            ran(cx, &view, &["pi"]);
            crate::scale::set(UiScale(scale), crate::config::Density::Comfortable);
            cx.update_window(handle, |_, window, _| crate::scale::apply(window)).expect("the window is open");
            for width in [860.0, 640.0, 560.0] {
                narrow(cx, handle, width, 900.0);
                let boxes = the_list_again(cx, handle, &view);
                lines_hold(&boxes, &format!("{} {scale}% {width} wide", if russian { "ru" } else { "en" }), scale as f32 / 100.0);
            }
            crate::scale::set(UiScale(UiScale::WHOLE), crate::config::Density::Comfortable);
        }
    }
}
