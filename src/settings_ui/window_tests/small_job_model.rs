//! The choice `Model for small jobs` on the page of an agent in Settings, Agents (`build138_thread_send_models` t2): where it is, what its words are, what a
//! press picks, what it says when the model that is set is not listed, and that an agent that is not one of the cards has no page and so none. Nothing is written
//! to the real config: a press is only heard from the window, and what is written is written to a folder of the test's own. The choice is in the fold of the page of the agent (More), which each of
//! these windows opens. It is a track of its words or, where they are more than a track holds or it would be wide (`controls::choice_shape`), a select: the helpers below say a word whichever it is.

use super::agent_list::{entries_named, home_of, open_again, put_in, the_list};
use super::agent_page::open_agent_more;
use super::agents_calm::{open_panel, press_into};
use super::keyboard_page::touch;
use super::*;
use crate::catalogue::State;
use crate::config_edit::Pick;

fn agents(names: &[&str]) -> Vec<(crate::catalogue::Entry, State)> {
    entries_named(names).into_iter().map(|entry| (entry, State::Ready)).collect()
}

fn starred() -> Config {
    Config::parse("[model_stars]\nclaude = [\"sonnet\", \"haiku\"]\n").unwrap()
}

/// The names of the words of the choice as the window draws them: those of its track, or, where it is a select, the rows of its list, which is opened for the look. A word is `settings-small-job-claude-WORD`
/// in a track (`same`, or the model as the agent gave it) and, in a list, named by the words it says (`same-as-the-thread`, the name that the agent gave the model).
fn choice_words(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Vec<String> {
    if drawn(cx, handle).has("select-settings-small-job-claude") {
        touch(cx, handle, view, "select-settings-small-job-claude");
    }
    drawn(cx, handle).0.keys().filter(|name| name.starts_with("settings-small-job-claude-") && !name.ends_with("-lead")).cloned().collect()
}

/// Whether a word of the choice stands in `words` (`choice_words`): `same` is `Same as the Thread`, and a model is the one whose name begins with it, which the agent may have given another name.
fn says(words: &[String], word: &str) -> bool {
    words.iter().any(|name| name.strip_prefix("settings-small-job-claude-").is_some_and(|rest| rest == word || rest.starts_with(&format!("{word}-"))))
}

/// A press on a word of the choice: in its track, the word itself; in a select, the chip first (unless its list is open) and then the row.
fn press_word(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, word: &str) {
    let boxes = drawn(cx, handle);
    if !boxes.has("select-settings-small-job-claude") {
        press_into(cx, handle, view, &format!("settings-small-job-claude-{word}"));
        return;
    }
    if !boxes.has("select-settings-small-job-claude-list") {
        touch(cx, handle, view, "select-settings-small-job-claude");
    }
    let row = drawn(cx, handle).0.keys().find(|name| name.strip_prefix("settings-small-job-claude-").is_some_and(|rest| rest == word || rest.starts_with(&format!("{word}-")))).cloned();
    click(cx, handle, &row.unwrap_or_else(|| panic!("no row of the list says {word}")));
}

#[gpui_kit::test]
fn the_choice_is_a_row_of_the_fold_of_the_page_of_a_thread_agent_and_not_in_its_head(cx: &mut TestAppContext) {
    let home = home_of("small-job-where");
    let (_guard, handle, view) = the_list(cx, &Config::default(), agents(&["Claude Code"]), &home);
    open_panel(cx, handle, &view, "claude-code");
    let boxes = open_agent_more(cx, handle, &view);
    let (head, chip) = (boxes.at("agent-page-head"), boxes.at("settings-small-job-claude"));
    assert!(chip.y >= head.bottom() - 0.5, "it is in the page and not in the head: {head:?} {chip:?}");
    assert!(boxes.has("settings-small-job-claude"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(boxes.has("settings-small-job-claude-same"), "Same as the Thread is always a chip");
    // With nothing starred the row says how to star one, and has no other chip.
    assert!(boxes.has("settings-small-job-note"));
    assert!(!boxes.0.keys().any(|name| name.starts_with("settings-small-job-claude-") && name != "settings-small-job-claude-same"));
    let _ = std::fs::remove_dir_all(&home);
}

#[gpui_kit::test]
fn the_chips_are_the_starred_models_and_a_press_picks_one_for_the_agent(cx: &mut TestAppContext) {
    let home = home_of("small-job-press");
    let (_guard, handle, view) = the_list(cx, &starred(), agents(&["Claude Code"]), &home);
    // What agents listed is kept by the process, so a test that ran before this one in it may have left a list of Claude Code without Haiku, and the row then says `(not used now)`.
    crate::testkit::small_jobs::forget("claude");
    let (picked, _listening) = listen(cx, &view);
    open_panel(cx, handle, &view, "claude-code");
    let boxes = open_agent_more(cx, handle, &view);
    let words = choice_words(cx, handle, &view);
    for word in ["same", "sonnet", "haiku"] {
        assert!(says(&words, word), "{word}: {words:?}");
    }
    assert!(!boxes.has("settings-small-job-note"), "with a star to choose from the row has no hint");
    // The model for small jobs is chosen with a press, and the file then says it under the agent's own key.
    press_word(cx, handle, &view, "haiku");
    assert_eq!(*picked.borrow(), [Pick::SmallJobModel("claude", Some("haiku".to_string()))]);
    let written = Config::parse(&crate::config_edit::apply("", &picked.borrow()[0].changes()).unwrap()).unwrap();
    assert_eq!(written.small_job_model_of("claude"), Some("haiku"));
    // Same as the Thread takes the key out again: the file is as it was before a model was chosen.
    open_again(cx, handle, &view, &written);
    put_in(cx, handle, &view, agents(&["Claude Code"]), &home);
    open_panel(cx, handle, &view, "claude-code");
    open_agent_more(cx, handle, &view);
    assert!(said(cx, &view).contains("    small jobs: haiku\n"), "the model that is set is what the page says: {}", said(cx, &view));
    press_word(cx, handle, &view, "same");
    assert_eq!(picked.borrow().last(), Some(&Pick::SmallJobModel("claude", None)));
    let cleared = crate::config_edit::apply("[small_job_model]\nclaude = \"haiku\"\n", &picked.borrow().last().unwrap().changes()).unwrap();
    assert_eq!(Config::parse(&cleared).unwrap().small_job_model_of("claude"), None);
    let _ = std::fs::remove_dir_all(&home);
}

#[gpui_kit::test]
fn a_model_that_is_set_and_not_starred_keeps_its_chip_until_it_is_changed(cx: &mut TestAppContext) {
    let home = home_of("small-job-unstarred");
    let config = Config::parse("[model_stars]\nclaude = [\"sonnet\"]\n[small_job_model]\nclaude = \"opus\"\n").unwrap();
    let (_guard, handle, view) = the_list(cx, &config, agents(&["Claude Code"]), &home);
    open_panel(cx, handle, &view, "claude-code");
    open_agent_more(cx, handle, &view);
    let words = choice_words(cx, handle, &view);
    assert!(says(&words, "opus"), "the file's word is shown while it is there: {words:?}");
    assert!(says(&words, "sonnet") && says(&words, "same"), "{words:?}");
    let _ = std::fs::remove_dir_all(&home);
}

#[gpui_kit::test]
fn a_model_that_the_agent_no_longer_lists_is_said_so_in_the_row_and_one_that_it_lists_is_not(cx: &mut TestAppContext) {
    let home = home_of("small-job-unlisted");
    let config = Config::parse("[model_stars]\nclaude = [\"sonnet\", \"haiku\"]\n[small_job_model]\nclaude = \"haiku\"\n").unwrap();
    // The page is opened again below (`open_again`), and it then reads the agents from the computer in place of the list that the test gave it: a card of
    // Claude Code is here where its own program is, so the computer is given one that does nothing, and the row is there whether or not it has the agent. MENDED TO THE NEW FACT: the
    // stand-in was `npx`, which made the card appear for the adapter that it runs; an agent is here only where its own program is.
    let _here = crate::testkit::programs_first::with(&["claude"]);
    let (_guard, handle, view) = the_list(cx, &config, agents(&["Claude Code"]), &home);
    // No Thread of the agent has said what it lists: nothing is claimed.
    crate::testkit::small_jobs::forget("claude");
    open_panel(cx, handle, &view, "claude-code");
    let boxes = open_agent_more(cx, handle, &view);
    let told_before = boxes.has("settings-small-job-note");
    // A Thread says that the agent lists Sonnet only, so Haiku is not used.
    crate::small_jobs::seen("claude", vec![("sonnet".to_string(), "Sonnet 4.5".to_string())]);
    open_again(cx, handle, &view, &config);
    let boxes = open_agent_more(cx, handle, &view);
    assert!(boxes.has("settings-small-job-note"), "the row says that Haiku is not listed");
    assert!(said(cx, &view).contains("    small jobs: haiku (not used now)\n"), "{}", said(cx, &view));
    // The word of a model says the name that the agent gave it.
    assert!(says(&choice_words(cx, handle, &view), "sonnet"));
    // The agent lists it again: the note goes.
    crate::small_jobs::seen("claude", vec![("sonnet".to_string(), "Sonnet 4.5".to_string()), ("haiku".to_string(), "Haiku 4.5".to_string())]);
    open_again(cx, handle, &view, &config);
    let boxes = open_agent_more(cx, handle, &view);
    assert!(!boxes.has("settings-small-job-note"), "listed models are not told against");
    assert!(said(cx, &view).contains("    small jobs: haiku\n"), "{}", said(cx, &view));
    assert!(!told_before, "a list that was not seen is no reason to say it is not listed");
    crate::testkit::small_jobs::forget("claude");
    let _ = std::fs::remove_dir_all(&home);
}

#[gpui_kit::test]
fn an_agent_that_is_not_one_of_the_cards_has_no_choice(cx: &mut TestAppContext) {
    let home = home_of("small-job-none");
    let (_guard, handle, _view) = the_list(cx, &starred(), agents(&["Goose"]), &home);
    // Goose is not one of the agents that have a page, so there is no page of it to hold the choice.
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("agent-page-head") && !boxes.0.keys().any(|name| name.starts_with("settings-small-job-")), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    let _ = std::fs::remove_dir_all(&home);
}
