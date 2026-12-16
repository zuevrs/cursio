//! The block `Commit and pull request asks` of the Agents page, on the tab Workers & access: the words of the two asks of the Changes view that are put on the agent's line (the table `[prompts]`, the keys
//! `git_commit` and `git_pull_request`: what the file could say before, the Settings say now too). It stands right after `Custom instructions`, in view, behind no fold, so a file that has words of its
//! own for one of the two asks opens nothing. The other asks of the table (`git_commit_push`, `git_review`, `git_fix_comments`, `git_conflicts`) have no place here.

use super::agents_calm::open_tab;
use super::*;
use crate::settings_ui::agent_card::Tab;

#[test]
fn no_fold_of_the_agents_page_opens_for_a_file_that_has_words_for_the_asks_because_the_block_is_in_view_on_its_tab() {
    // Mended to the NEW fact (the tabs): the block stands on the tab Workers & access in view, so words that a file has for the commit or the pull request ask are never behind a line that has to be
    // found, and no fold opens for them. A file that has none opens none either.
    let opens = |file: &str| advanced_set(Page::Agents, &Config::parse(file).expect("a file"), false) == [ADVANCED_AGENTS];
    assert!(!opens("[prompts]\ngit_commit = \"Commit {branch} in small steps.\""), "the block is in view, so words for the commit ask open no fold");
    assert!(!opens("[prompts]\ngit_pull_request = \"Open it against {base}.\""), "the block is in view, so words for the pull request ask open no fold");
    assert!(!opens(""), "an empty file moves nothing");
    assert!(!opens("[prompts]\ngit_review = \"Review {branch}.\""), "the words of an ask that has no block here move nothing");
}

#[gpui_kit::test]
fn the_block_of_the_asks_stands_on_the_tab_workers_and_access_right_after_the_custom_instructions_and_in_no_fold(cx: &mut TestAppContext) {
    // Mended to the NEW fact (the tabs): the custom instructions (a row of the page: a line to type is a row) and the asks (the one block with a name that follows) are on the tab Workers & access,
    // in view; the tab has no fold, and the tab with the list has neither of them.
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    open_tab(cx, handle, &view, Tab::Workers);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::Agents, window, cx);
            assert!(!items.iter().any(|item| matches!(item, Item::Advanced(_))), "the tab Workers & access has no fold");
            let instructions = items.iter().position(|item| matches!(item, Item::Row(row) if row.title == "Custom instructions")).expect("the custom instructions are on the tab");
            let asks = items.iter().position(|item| matches!(item, Item::Block { label, .. } if *label == "Commit and pull request asks")).expect("the block of the asks is on the tab");
            assert!(instructions < asks, "the custom instructions are over the asks");
            let between = items[instructions + 1..asks].iter().filter(|item| matches!(item, Item::Block { label, .. } if !label.is_empty())).count();
            assert_eq!(between, 0, "no other block with a name stands between them");
        })
    })
    .unwrap();
    open_tab(cx, handle, &view, Tab::Connections);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::Agents, window, cx);
            let held = |item: &Item| match item {
                Item::Block { label, .. } => *label == "Commit and pull request asks",
                Item::Row(row) => row.title == "Custom instructions",
                Item::Advanced(group) => group.items.iter().any(|inside| matches!(inside, Item::Block { label, .. } if *label == "Commit and pull request asks")),
                _ => false,
            };
            assert!(!items.iter().any(held), "the tab with the list has neither the instructions nor the asks");
        })
    })
    .unwrap();
}

use super::keyboard_page::touch;
use crate::config::ASK_WORDS_MOST;
use ask_words::Ask;

const COMMIT: &str = "Commit {branch} in small steps.";
const PULL: &str = "Open {branch} against {base}.\nKeep it short.";

fn with_words(commit: Option<&str>, pull: Option<&str>) -> Config {
    let mut config = Config::default();
    config.prompts.git_commit = commit.map(str::to_string);
    config.prompts.git_pull_request = pull.map(str::to_string);
    config
}

fn type_in(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, ask: Ask, text: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_ask_words(ask, text, window, cx))).expect("the window is open");
    drawn(cx, handle);
}

fn held(cx: &mut TestAppContext, view: &Entity<SettingsView>, ask: Ask) -> String {
    cx.update(|cx| view.read(cx).asks.state(ask).read(cx).value().to_string())
}

fn in_one(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> bool {
    cx.update_window(handle, |_, window, cx| view.read(cx).in_ask_words(window, cx)).expect("the window is open")
}

#[gpui_kit::test]
fn the_block_has_a_text_area_for_each_ask_with_use_and_reset_under_it_after_the_instructions(cx: &mut TestAppContext) {
    // Mended to the NEW fact (the tabs): the block is drawn on the tab Workers & access whether or not the file has words for the asks, and no fold is behind it.
    {
        let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
        let boxes = open_tab(cx, handle, &view, Tab::Workers);
        assert!(boxes.has("ask-commit-field") && boxes.has("ask-pull-request-field") && !boxes.has("settings-advanced-agents"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &with_words(Some(COMMIT), None));
    let boxes = open_tab(cx, handle, &view, Tab::Workers);
    assert!(!cx.update(|cx| view.read(cx).expanded_advanced.contains(ADVANCED_AGENTS)), "words that are set open no fold: the block is in view");
    for name in [
        "ask-commit-field",
        "ask-commit-use",
        "ask-commit-clear",
        "ask-pull-request-field",
        "ask-pull-request-use",
        "ask-pull-request-clear",
        "settings-part-commit-and-pull-request-asks",
        "ask-words-about",
    ] {
        assert!(boxes.has(name), "{name}: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    let title = boxes.at("settings-part-commit-and-pull-request-asks");
    let (commit, pull) = (boxes.at("ask-commit-field"), boxes.at("ask-pull-request-field"));
    assert!(title.y < commit.y && commit.bottom() <= pull.y + 1.0, "the title, then the first text area, then the second: {title:?} {commit:?} {pull:?}");
    assert!(commit.h >= 3.0 * 18.0 && pull.h >= 3.0 * 18.0, "three lines of room to begin with: {commit:?} {pull:?}");
    assert!(boxes.at("custom-instructions-clear").bottom() < title.y, "the block comes after the custom instructions");
    // DELETED (a pin of look): that the sentence stood between the title and the first text area, and that `Use` and `Reset` stood in a row of their own under each area. They are inside the area now, and
    // the sentence is the one line under the two. That the block came before the checkpoints went before: More is cut into parts, and the block stands in the part of the Thread, after Undo's.
}

#[gpui_kit::test]
fn the_limit_is_in_the_sentence_beside_the_areas_and_more_than_it_is_cut_where_it_is_typed(cx: &mut TestAppContext) {
    assert_eq!(ASK_WORDS_MOST, 1_000);
    assert!(ask_words::ASK_WORDS_ABOUT.contains("up to 1,000 characters"), "{}", ask_words::ASK_WORDS_ABOUT);
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picks, _listening) = listen(cx, &view);
    type_in(cx, handle, &view, Ask::PullRequest, &"x".repeat(ASK_WORDS_MOST + 300));
    assert_eq!(held(cx, &view, Ask::PullRequest).chars().count(), ASK_WORDS_MOST, "cut at the most");
    assert_eq!(held(cx, &view, Ask::Commit), "", "the other area is as it was");
    assert!(picks.borrow().is_empty(), "typing writes nothing: {:?}", picks.borrow());
}

#[gpui_kit::test]
fn use_picks_what_was_typed_for_its_ask_trimmed_and_keeps_its_lines_and_a_text_of_nothing_writes_nothing_where_there_is_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    open_tab(cx, handle, &view, Tab::Workers);
    let (picks, _listening) = listen(cx, &view);
    type_in(cx, handle, &view, Ask::Commit, &format!("  \n{COMMIT}\n  "));
    touch(cx, handle, &view, "ask-commit-use");
    assert_eq!(*picks.borrow(), [Pick::CommitAsk(COMMIT.to_string())], "trimmed at its ends");
    type_in(cx, handle, &view, Ask::PullRequest, PULL);
    touch(cx, handle, &view, "ask-pull-request-use");
    assert_eq!(picks.borrow().last(), Some(&Pick::PullRequestAsk(PULL.to_string())), "the line between its lines kept, and the pick is the pull request's");
    // What a pick writes is the table [prompts] with the key of that ask, and a file that reads it back has the words.
    let written = crate::config_edit::apply("", &picks.borrow()[0].changes()).expect("the pick makes a file");
    assert!(written.contains("[prompts]") && written.contains("git_commit = "), "{written}");
    assert_eq!(Config::parse(&written).expect("the file reads").prompts.get("git_commit"), Some(COMMIT));
    // Nothing but spaces where the file says nothing: there is nothing to write.
    type_in(cx, handle, &view, Ask::Commit, "   \n \t ");
    touch(cx, handle, &view, "ask-commit-use");
    assert_eq!(picks.borrow().len(), 2, "a text of nothing writes nothing where there is nothing: {:?}", picks.borrow());
}

#[gpui_kit::test]
fn the_areas_start_with_what_the_file_says_and_reset_empties_one_and_takes_its_key_out(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &with_words(Some(COMMIT), Some(PULL)));
    open_tab(cx, handle, &view, Tab::Workers);
    assert_eq!(held(cx, &view, Ask::Commit), COMMIT);
    assert_eq!(held(cx, &view, Ask::PullRequest), PULL);
    let (picks, _listening) = listen(cx, &view);
    // Mended to the NEW fact, not loosened: the first press of Reset only asks (`Sure? Reset it`), and the press after it does what Reset always did.
    touch(cx, handle, &view, "ask-commit-clear");
    assert!(picks.borrow().is_empty() && held(cx, &view, Ask::Commit) == COMMIT, "the first press asks and takes nothing");
    touch(cx, handle, &view, "ask-commit-clear");
    assert_eq!(*picks.borrow(), [Pick::CommitAsk(String::new())]);
    assert_eq!(held(cx, &view, Ask::Commit), "", "the area is empty");
    assert_eq!(held(cx, &view, Ask::PullRequest), PULL, "the other area is as it was");
    // A text of only spaces takes the key out where the file has one.
    type_in(cx, handle, &view, Ask::PullRequest, "  \n  ");
    touch(cx, handle, &view, "ask-pull-request-use");
    assert_eq!(picks.borrow().last(), Some(&Pick::PullRequestAsk(String::new())));
    // The pick that makes no words takes the key out of the file that has it.
    let taken = crate::config_edit::apply("[prompts]\ngit_commit = \"Commit it.\"\n", &Pick::CommitAsk(String::new()).changes()).expect("the pick makes a file");
    assert!(!taken.contains("git_commit"), "{taken}");
}

#[gpui_kit::test]
fn the_keyboard_going_out_of_a_text_area_keeps_what_was_typed_in_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    open_tab(cx, handle, &view, Tab::Workers);
    // The window is in front, as it is where a person types: GPUI tells a field that the keyboard left it only for a window that is the active one.
    cx.update_window(handle, |_, window, _| window.activate_window()).expect("the window is open");
    cx.run_until_parked();
    drawn(cx, handle);
    let (picks, _listening) = listen(cx, &view);
    type_in(cx, handle, &view, Ask::Commit, COMMIT);
    touch(cx, handle, &view, "ask-commit-field");
    // A frame is drawn with the keyboard in the text area: GPUI tells a field that the keyboard left it only after it has drawn it with the keyboard.
    drawn(cx, handle);
    assert!(picks.borrow().is_empty(), "pressing into the text area writes nothing");
    assert!(in_one(cx, handle, &view), "the keyboard is in it");
    // The keyboard goes to the page: that is leaving.
    cx.update_window(handle, |_, window, cx| {
        let focus = view.read(cx).focus.clone();
        window.focus(&focus, cx);
    })
    .expect("the window is open");
    drawn(cx, handle);
    assert_eq!(*picks.borrow(), [Pick::CommitAsk(COMMIT.to_string())]);
}

#[gpui_kit::test]
fn the_keys_of_the_page_are_the_areas_own_while_one_has_the_keyboard(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &with_words(Some("a"), None));
    open_tab(cx, handle, &view, Tab::Workers);
    let (picks, _listening) = listen(cx, &view);
    let closes = Rc::new(RefCell::new(0usize));
    let counted = closes.clone();
    let _closing = cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &SettingsEvent, _| {
            if matches!(event, SettingsEvent::Close) {
                *counted.borrow_mut() += 1;
            }
        })
    });
    // What is typed is not what the file says, so a `Use` that Return made by mistake would be heard as a pick.
    type_in(cx, handle, &view, Ask::Commit, "bee");
    touch(cx, handle, &view, "ask-commit-field");
    let key = |cx: &mut TestAppContext, name: &'static str| {
        cx.update_window(handle, move |_, window, cx| window.dispatch_keystroke(gpui_kit::Keystroke::parse(name).expect("a key"), cx)).expect("the window is open");
        drawn(cx, handle);
    };
    // A slash is a letter to type, and not the way to the search.
    key(cx, "/");
    let in_search = cx.update_window(handle, |_, window, cx| view.read(cx).search.read(cx).focus.is_focused(window)).expect("the window is open");
    assert!(!in_search && in_one(cx, handle, &view), "the slash did not take the keyboard to the search");
    // Return begins a new line and is not `Use`.
    key(cx, "enter");
    assert!(picks.borrow().is_empty(), "Return is not Use here: {:?}", picks.borrow());
    assert!(held(cx, &view, Ask::Commit).contains('\n'), "{:?}", held(cx, &view, Ask::Commit));
    assert!(in_one(cx, handle, &view), "and the keyboard stays");
    // Escape gives the keyboard back to the page and does not put the settings away.
    key(cx, "escape");
    assert!(!in_one(cx, handle, &view), "Escape leaves the text area");
    assert_eq!(*closes.borrow(), 0, "and the settings stay");
}

#[gpui_kit::test]
fn the_block_can_be_found_by_the_search_and_a_hit_goes_to_its_tab_with_no_fold_to_open(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for query in ["commit", "pull request", "wording"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                // The field keeps what was typed before: each query is typed into an empty one.
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            })
        })
        .expect("the window is open");
        drawn(cx, handle);
        let found = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(found.iter().any(|(page, title, ..)| *page == Page::Agents && *title == "Commit and pull request asks"), "{query:?}: {found:?}");
    }
    // The hit goes to the block: the tab Workers & access is shown, with the text areas drawn, and there is no fold to open for them.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.search.update(cx, |field, cx| field.clear(window, cx));
            view.type_search("wording", window, cx);
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
    let at = cx
        .update(|cx| view.read(cx).results_shown.iter().position(|(page, title, ..)| *page == Page::Agents && *title == "Commit and pull request asks"))
        .expect("the block is among the hits");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_result(at, window, cx))).expect("the window is open");
    let boxes = drawn(cx, handle);
    assert!(!cx.update(|cx| view.read(cx).expanded_advanced.contains(ADVANCED_AGENTS)) && boxes.has("ask-commit-field"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert_eq!(cx.update(|cx| view.read(cx).agent_page_selected().1), Tab::Workers, "the hit shows the tab that has the block");
}
