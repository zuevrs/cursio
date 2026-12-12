//! What the search of Settings puts first, and what it finds (P3-12 and P3-13 of the third audit): a word that a row HAS comes before the
//! middle of other words ("omp" is the name of an agent and was buried under every "computer" and "prompt"), a page that is called what
//! was typed comes first, and what is behind a computer's row (a forward, a download, the update there, its key) finds the list of
//! computers and opens the row. The ranking itself is pinned in `settings_search`; these are the same rules with the real rows of the pages.

use super::*;

/// The rows a search for `typed` lists, as page and title, the best first.
fn titles(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, typed: &str) -> Vec<(Page, &'static str)> {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.search.update(cx, |field, cx| field.clear(window, cx));
            view.type_search(typed, window, cx);
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
    cx.update(|cx| view.read(cx).results_shown.iter().map(|(page, title, _)| (*page, *title)).collect())
}

fn machine(name: &str, host: &str) -> config::MachineConfig {
    config::MachineConfig { name: name.into(), host: host.into(), command: None, ssh_args: Vec::new(), watch: false }
}

#[gpui_kit::test]
fn the_name_of_an_agent_is_found_by_its_page_first_and_not_in_the_middle_of_computer_and_prompts(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let found = titles(cx, handle, &view, "omp");
    assert!(found.contains(&(Page::Agents, "Agents on this computer")), "omp is the name of an agent: {found:?}");
    // Only the rows that say the name as a word are left (the agent's own page, the tools and Customize, where the skills it is given are
    // seen), where sixteen rows had the three letters inside "computers" and "prompts". MENDED to the new fact (build172): the Library page is
    // Customize now, and its one row is found by the agents' names as words.
    assert!(
        found.iter().all(|(page, _)| matches!(page, Page::Agents | Page::Tools | Page::Customize)) && found.len() <= 6,
        "three letters are not looked for inside \"computers\" and \"prompts\": {found:?}"
    );
    assert!(!found.contains(&(Page::Customize, "Prompts")) && !found.iter().any(|(page, _)| *page == Page::Computers), "{found:?}");
    // The same letters, four of them, are still found in the middle of a word, and behind the rows that have them as a word.
    let more = titles(cx, handle, &view, "ompt");
    assert!(more.iter().any(|(page, _)| *page == Page::Customize), "four letters are found inside a word: {more:?}");
}

#[gpui_kit::test]
fn a_page_that_is_called_what_was_typed_is_the_first_of_the_results(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for (typed, page) in [("terminal", Page::Terminal), ("termin", Page::Terminal), ("notif", Page::Notifications), ("auto", Page::Schedules), ("short", Page::Shortcuts)] {
        let found = titles(cx, handle, &view, typed);
        assert_eq!(found.first().map(|(first, _)| *first), Some(page), "{typed:?} gives {found:?}");
        // The page's rows stand together, under its own name: the rows of the other pages come after all of them.
        let own = found.iter().take_while(|(first, _)| *first == page).count();
        assert!(own > 0 && found[own..].iter().all(|(other, _)| *other != page), "{typed:?}: the rows of {page:?} are in two places in {found:?}");
    }
}

#[gpui_kit::test]
fn a_word_that_many_commands_share_lists_the_settings_before_the_keyboard_unless_the_keyboard_was_meant(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for typed in ["tab", "pane"] {
        let found = titles(cx, handle, &view, typed);
        let (keyboard, others) = (found.iter().filter(|(page, _)| *page == Page::Shortcuts).count(), found.iter().filter(|(page, _)| *page != Page::Shortcuts).count());
        assert!(keyboard > 0, "{typed:?} is the word of some commands: {found:?}");
        if others > 0 {
            let first = found.iter().position(|(page, _)| *page == Page::Shortcuts).expect("a Keyboard row");
            assert!(first > 0, "{typed:?}: a row of the Keyboard page is the first result, before any setting: {found:?}");
            // Behind the other pages' rows the commands stand together, and no row of a setting is among them.
            let last = found.iter().rposition(|(page, _)| *page == Page::Shortcuts).expect("a Keyboard row");
            let between = found[first..=last].iter().filter(|(page, _)| *page != Page::Shortcuts).count();
            assert_eq!(between, 0, "{typed:?}: the Keyboard rows are in two places: {found:?}");
        }
        if typed == "tab" {
            assert!(others > 0, "the Tabs settings say the word too: {found:?}");
        }
    }
    // The page's own name, from three letters, and the name it had, put the page first, as the name of any page does.
    for typed in ["keyb", "shortcuts"] {
        let found = titles(cx, handle, &view, typed);
        assert_eq!(found.first().map(|(first, _)| *first), Some(Page::Shortcuts), "{typed:?} gives {found:?}");
    }
}

#[gpui_kit::test]
fn what_is_behind_a_computers_row_is_found_by_the_list_of_computers(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for typed in ["fetch", "fingerprint"] {
        let found = titles(cx, handle, &view, typed);
        assert_eq!(found.first(), Some(&(Page::Computers, "Your computers")), "{typed:?} found nothing of the computers: {found:?}");
    }
    // `download` was a word of the computers alone until build135_updates_download gave About the row `Download updates`: a row whose title has the word
    // typed comes before a row that only holds it, so the row of the updates was the first of the results and the computers came after it. MENDED to the new fact:
    // the row is on the Updates page now, behind its `More`, and since his b6167 it is the step `Download updates` of the row `Update automatically`, so no title has the
    // word and the row only holds it: it is found by the word, and the computers are found with it (that a title comes before a row that holds the word is pinned in `settings_search`).
    let found = titles(cx, handle, &view, "download");
    assert!(found.contains(&(Page::Updates, "Update automatically")), "the row that has the step is found by the word: {found:?}");
    assert!(found.contains(&(Page::Computers, "Your computers")), "and the computers are still found by it: {found:?}");
    // Words that other pages have as well: the computers are among the results. `forward` is one since the history of places has a command of
    // that name (build99: `Forward` is a row of the Keyboard page, and a row whose title is the word typed comes before a row that only holds it).
    for typed in ["forward", "update", "send", "files", "key", "port", "forwards", "upload"] {
        let found = titles(cx, handle, &view, typed);
        assert!(found.contains(&(Page::Computers, "Your computers")), "{typed:?} does not find the computers: {found:?}");
    }
}

#[gpui_kit::test]
fn a_result_for_what_is_behind_a_computers_row_opens_the_first_row_and_the_name_of_the_page_does_not(cx: &mut TestAppContext) {
    let config = Config { machines: vec![machine("studio", "me@studio"), machine("away", "me@away")], ..Config::default() };
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &config);
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.builds.insert("studio".to_string(), remote::Build::Same);
            view.standing.insert("studio".to_string(), Standing::Reached(None));
            view.standing.insert("away".to_string(), Standing::Failed(remote::explain("ssh: connect to host away port 22: Operation timed out", "me@away")));
            cx.notify();
        })
    })
    .expect("the window is open");

    let pick = |cx: &mut TestAppContext, typed: &str| {
        let found = titles(cx, handle, &view, typed);
        let at = found.iter().position(|hit| *hit == (Page::Computers, "Your computers")).unwrap_or_else(|| panic!("{typed:?}: {found:?}"));
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_result(at, window, cx))).expect("the window is open");
        drawn(cx, handle);
        said(cx, &view)
    };
    // The name of the page: the list as it is.
    let said_now = pick(cx, "computers");
    assert!(!said_now.contains("| open"), "a search for the page's own name opens no row: {said_now}");
    // What is behind a row: the first computer is open, and the second is not.
    let said_now = pick(cx, "fingerprint");
    let open: Vec<&str> = said_now.lines().filter(|line| line.contains("| open")).collect();
    assert!(open.len() == 1 && open[0].contains("studio"), "the first computer is open and no other: {said_now}");
    // A row that is open already stays as it is, and the one that is shut is not opened as well.
    let said_now = pick(cx, "forward");
    assert_eq!(said_now.lines().filter(|line| line.contains("| open")).count(), 1, "{said_now}");
}
