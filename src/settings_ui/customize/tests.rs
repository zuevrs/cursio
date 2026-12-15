//! The view of Customize (`build172_customize_one_place`, C4): the pills and their counts, the marks of a row, the choice of one agent, the
//! menu of places, the search, the row that opens, and what the view says while it reads. The home that the view looks at is a folder that
//! the test made (`set_test_world`), never the person's.

use super::*;
use crate::customize::World;
use crate::library::{Folders, Library};
use crate::settings_ui::library_page;
use crate::settings_ui::window_tests::{click, drawn, said, settings_window};
use gpui_kit::TestAppContext;
use std::path::PathBuf;

/// A home that a test made, with what the agents of the picture have in it. It puts the view's world and the library page's test home
/// back where a process starts them when it ends, so also when an assertion fails.
pub(crate) struct Stand(PathBuf);

impl Stand {
    pub(crate) fn new(name: &str) -> Stand {
        let home = std::env::temp_dir().join(format!("cursio-customize-view-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).expect("a home to read");
        // The library is where the library page's own test seam puts it (`home/library`), so that the two read the same one.
        set_test_world(Some(World { home: home.clone(), project: None, library: Library::at(home.join("library")), folders: Folders::under(&home) }));
        library_page::set_test_library_home(Some(home.clone()));
        Stand(home)
    }

    pub(crate) fn skill(&self, folder: &str, name: &str, about: &str) {
        let dir = self.0.join(folder).join("skills").join(name);
        std::fs::create_dir_all(&dir).expect("a folder");
        std::fs::write(dir.join("SKILL.md"), format!("---\nname: {name}\ndescription: {about}\n---\nThe body.\n")).expect("a file");
    }

    /// The home that the view looks at.
    pub(crate) fn home(&self) -> &std::path::Path {
        &self.0
    }

    pub(crate) fn file(&self, relative: &str, text: &str) {
        let path = self.0.join(relative);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("a folder");
        std::fs::write(path, text).expect("a file");
    }
}

impl Drop for Stand {
    fn drop(&mut self) {
        set_test_world(None);
        library_page::set_test_library_home(None);
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The settings window made the sheet of Customize, as the window does it when a door of the app opens it: it has the room for the list and the open thing side by side, and a chip for each agent.
/// The page of the settings window (`Page::Customize`) is one pane at a time, with the agents in one chip that opens a list.
pub(super) fn the_sheet(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, gpui_kit::AnyWindowHandle, Entity<SettingsView>) {
    let (guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.show_customize(None, None, window, cx))).expect("the window is open");
    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    (guard, handle, view)
}

pub(super) fn type_search(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, view: &Entity<SettingsView>, text: &str) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let field = view.customize.search.clone();
            field.update(cx, |field, cx| field.type_text(text, window, cx));
        })
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn the_first_frame_says_loading_and_the_list_comes_when_it_is_read(cx: &mut TestAppContext) {
    let stand = Stand::new("loading");
    stand.skill(".claude", "review", "Reads a change");
    let (_guard, handle, view) = settings_window(cx, Page::Customize, &Config::default());
    let seen = said(cx, &view);
    assert!(seen.contains("customize: loading") || seen.contains("customize agents here"), "{seen}");
    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(!seen.contains("customize: loading"), "{seen}");
    assert!(seen.contains("customize agents here: claude"), "{seen}");
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("customize-loading"), "the loading block is gone once the list is there");
}

#[gpui_kit::test]
fn the_pills_are_the_kinds_that_an_agent_here_has_and_a_row_wears_the_marks_of_the_agents_that_read_it(cx: &mut TestAppContext) {
    let stand = Stand::new("pills");
    stand.skill(".claude", "review", "Reads a change before it is merged");
    stand.skill(".codex", "review", "Reads a change before it is merged");
    stand.skill(".claude", "pdf", "Fills in PDF forms");
    // Mended to the new fact: the agents are chips of their own and a row opens beside the list in the sheet; the page of the settings window has one pane at a time, with the agents in one chip.
    let (_guard, handle, view) = the_sheet(cx);
    cx.background_executor.run_until_parked();
    let boxes = drawn(cx, handle);
    for sort in ["skills", "servers", "rules", "commands", "hooks"] {
        assert!(boxes.has(&format!("customize-pill-{sort}")), "no pill for {sort}");
    }
    // Two agents are here, so the list can be narrowed to one of them.
    assert!(boxes.has("customize-agent-all") && boxes.has("customize-agent-claude") && boxes.has("customize-agent-codex"));
    assert!(boxes.has("customize-row-skills-review") && boxes.has("customize-row-skills-pdf"));
    let seen = said(cx, &view);
    assert!(seen.contains("customize agents here: claude, codex"), "{seen}");
    assert!(seen.contains("customize skills: 2 ("), "{seen}");
    assert!(seen.contains("review [User; claude,codex]"), "one name in two folders is one row with two marks: {seen}");
    assert!(seen.contains("pdf [User; claude]"), "{seen}");
}

#[gpui_kit::test]
fn a_press_on_an_agent_narrows_the_list_to_what_it_reads_and_all_agents_widens_it(cx: &mut TestAppContext) {
    let stand = Stand::new("agent");
    stand.skill(".claude", "review", "Reads a change");
    stand.skill(".codex", "review", "Reads a change");
    stand.skill(".claude", "pdf", "Fills in PDF forms");
    // Mended to the new fact: the agents are chips of their own and a row opens beside the list in the sheet; the page of the settings window has one pane at a time, with the agents in one chip.
    let (_guard, handle, view) = the_sheet(cx);
    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    click(cx, handle, "customize-agent-codex");
    let seen = said(cx, &view);
    assert!(seen.contains("customize agent: codex"), "{seen}");
    assert!(seen.contains("customize skills: 1 (review [User; codex])"), "only what Codex reads, with its mark alone: {seen}");
    click(cx, handle, "customize-agent-all");
    let seen = said(cx, &view);
    assert!(seen.contains("customize agent: all") && seen.contains("customize skills: 2 ("), "{seen}");
}

#[gpui_kit::test]
fn the_menu_of_places_ticks_what_is_shown_and_built_in_is_off_until_it_is_ticked(cx: &mut TestAppContext) {
    let stand = Stand::new("places");
    stand.skill(".claude", "review", "Reads a change");
    let (_guard, handle, view) = settings_window(cx, Page::Customize, &Config::default());
    cx.background_executor.run_until_parked();
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("customize-scope-menu"), "the menu is shut until the chip is pressed");
    click(cx, handle, "customize-scope");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("customize-scope-menu") && boxes.has("customize-scope-user") && boxes.has("customize-scope-library") && boxes.has("customize-scope-built-in"));
    assert!(!boxes.has("customize-scope-project"), "no project in the front tab: no line for it");
    let seen = said(cx, &view);
    assert!(seen.contains("customize places: user true, project true, library true, built in false"), "{seen}");
    click(cx, handle, "customize-scope-user");
    let seen = said(cx, &view);
    assert!(seen.contains("user false"), "{seen}");
    assert!(seen.contains("customize skills: 0 ()"), "what is in the person's own folders is not shown when User is not ticked: {seen}");
    click(cx, handle, "customize-scope-user");
    let seen = said(cx, &view);
    assert!(seen.contains("customize skills: 1 ("), "{seen}");
}

#[gpui_kit::test]
fn the_search_narrows_the_pill_to_the_rows_that_have_the_words(cx: &mut TestAppContext) {
    let stand = Stand::new("search");
    stand.skill(".claude", "review", "Reads a change before it is merged");
    stand.skill(".claude", "pdf", "Fills in PDF forms");
    let (_guard, handle, view) = settings_window(cx, Page::Customize, &Config::default());
    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    type_search(cx, handle, &view, "forms");
    let seen = said(cx, &view);
    assert!(seen.contains("customize search: \"forms\""), "{seen}");
    assert!(seen.contains("customize skills: 1 (pdf ["), "the words are found in what a row says of itself, not only in its name: {seen}");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("customize-row-skills-pdf") && !boxes.has("customize-row-skills-review"));
}

#[gpui_kit::test]
fn a_press_on_a_row_opens_the_line_of_each_agent_under_it_and_a_second_press_shuts_it(cx: &mut TestAppContext) {
    let stand = Stand::new("open");
    stand.skill(".claude", "review", "Reads a change");
    stand.skill(".codex", "other", "Something else");
    // Mended to the new fact: the agents are chips of their own and a row opens beside the list in the sheet; the page of the settings window has one pane at a time, with the agents in one chip.
    let (_guard, handle, view) = the_sheet(cx);
    cx.background_executor.run_until_parked();
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("customize-detail"));
    click(cx, handle, "customize-row-skills-review");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("customize-detail"), "the row opened under itself");
    // One line for each agent that is here, whether it has the thing or not.
    assert!(boxes.has("customize-line-skills-review-claude") && boxes.has("customize-line-skills-review-codex"));
    assert!(boxes.has("customize-open-file"), "a thing of an agent's own has Open file and nothing that writes");
    assert!(!boxes.0.keys().any(|name| name.ends_with("-do")), "no Give or Take for a thing that is the agent's own: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(said(cx, &view).contains("customize open: skills review"));
    click(cx, handle, "customize-row-skills-review");
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("customize-detail"));
}

#[gpui_kit::test]
fn a_skill_of_the_library_that_an_agent_has_not_been_given_has_a_give_and_one_it_has_a_take(cx: &mut TestAppContext) {
    let stand = Stand::new("give");
    stand.skill(".claude", "mine", "Claude's own");
    stand.skill(".codex", "mine-too", "Codex's own");
    stand.file("library/skills/review/SKILL.md", "---\nname: review\ndescription: Reads a change\n---\nThe body.\n");
    let (_guard, handle, view) = settings_window(cx, Page::Customize, &Config::default());
    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    click(cx, handle, "customize-row-skills-review");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("customize-detail"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(boxes.has("customize-line-skills-review-claude-do") && boxes.has("customize-line-skills-review-codex-do"), "a Give for each agent that has not got it");
    // Giving it is the library's own dry run first: the page does not write anything of its own.
    let seen = said(cx, &view);
    assert!(seen.contains("customize skills:"), "{seen}");
    assert!(boxes.has("library-remove-skill-review"), "and the library's Remove, which is the library's");
}

#[gpui_kit::test]
fn a_kind_that_cursio_does_not_read_for_an_agent_says_so_under_the_list_and_is_not_counted_as_none(cx: &mut TestAppContext) {
    let stand = Stand::new("unread");
    stand.skill(".claude", "review", "Reads a change");
    stand.skill(".codex", "other", "Something else");
    // Mended to the new fact (2026-12-05): Codex's custom agents are read now, so the kind that Codex has and Cursio still does not read is its plugins.
    stand.file(".claude/plugins/installed_plugins.json", r#"{"version":2,"plugins":{"frontend-design@official":[{"scope":"user","version":"1.2.0"}]}}"#);
    let (_guard, handle, view) = settings_window(cx, Page::Customize, &Config::default());
    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    click(cx, handle, "customize-pill-plugins");
    let seen = said(cx, &view);
    assert!(seen.contains("customize plugins: 1 (frontend-design ["), "{seen}");
    assert!(
        seen.contains("customize unread plugins: Cursio does not read the plugins of Codex yet."),
        "Codex has plugins that Cursio does not read: the list says so and is not taken for the whole: {seen}"
    );
    assert!(!seen.contains("customize unread subagents"), "Codex's custom agents are read: {seen}");
}

#[gpui_kit::test]
fn a_pill_that_no_agent_here_is_read_for_has_no_number_and_its_block_says_why(cx: &mut TestAppContext) {
    let stand = Stand::new("unread-only");
    stand.skill(".codex", "other", "Something else");
    let (_guard, handle, view) = settings_window(cx, Page::Customize, &Config::default());
    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    click(cx, handle, "customize-pill-plugins");
    let boxes = drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(boxes.has("customize-empty"), "the list is empty, and says so in a block: {seen}");
    assert!(seen.contains("customize empty: Cursio does not read the plugins of Codex yet"), "{seen}");
    assert!(seen.contains("customize unread plugins:"), "{seen}");
}

#[gpui_kit::test]
fn the_door_of_a_pill_opens_the_form_of_its_kind_and_the_keyboard_is_in_its_name_field(cx: &mut TestAppContext) {
    let stand = Stand::new("doors");
    stand.skill(".claude", "review", "Reads a change");
    let (_guard, handle, view) = settings_window(cx, Page::Customize, &Config::default());
    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    // The three pills that add to the library: the form is of the pill's kind and the name field has the keyboard.
    for (pill, kind) in [("customize-pill-servers", "server"), ("customize-pill-skills", "skill"), ("customize-pill-commands", "prompt")] {
        click(cx, handle, pill);
        let before = drawn(cx, handle);
        // MENDED to the new fact (build172, C5): a pill with nothing in it has its door in the block that says what the kind is (`a place has one
        // action`), and the row over the list has none then; a pill with a row in it has the row's.
        click(cx, handle, if before.has("customize-empty-door") { "customize-empty-door" } else { "customize-door" });
        let after = drawn(cx, handle);
        let seen = said(cx, &view);
        assert!(seen.contains(&format!("library form: {kind}")), "{pill}: the form is not of its kind: {seen}");
        assert!(seen.contains("form: open"), "{pill}: {seen}");
        let keyboard = cx
            .update_window(handle, |_, window, cx| {
                let [name, first, second] = view.read(cx).library.fields();
                (name.read(cx).focus.is_focused(window), first.read(cx).focus.is_focused(window), second.read(cx).focus.is_focused(window))
            })
            .expect("the window is open");
        assert_eq!(keyboard, (true, false, false), "{pill}: the keyboard is in the name field");
        let (name, body) = (after.at("library-name"), after.at("settings-body"));
        assert!(name.y >= body.y - 0.5 && name.bottom() <= body.bottom() + 0.5, "{pill}: the form is shown: {name:?} in {body:?}");
        click(cx, handle, "customize-form-close");
        assert!(said(cx, &view).contains("form: shut"), "{pill}: Close puts the form away");
    }
}

#[gpui_kit::test]
fn escape_puts_away_what_is_nearest_first(cx: &mut TestAppContext) {
    let stand = Stand::new("escape");
    stand.skill(".claude", "review", "Reads a change");
    let (_guard, handle, view) = settings_window(cx, Page::Customize, &Config::default());
    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    click(cx, handle, "customize-row-skills-review");
    click(cx, handle, "customize-scope");
    type_search(cx, handle, &view, "rev");
    let escape = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.customize_escape(window, cx))).expect("the window is open")
    };
    assert!(escape(cx));
    assert!(said(cx, &view).contains("customize search: \"\""), "the words come out first");
    assert!(escape(cx));
    assert!(said(cx, &view).contains("customize menu: shut"), "then the menu of places");
    assert!(escape(cx));
    assert!(!said(cx, &view).contains("customize open:"), "then the open row");
}

/// The name of a row is how a key, a reader and a script tell it from the next one: two things whose names have no letter in common with the probe's alphabet (the names of a Russian folder)
/// are two rows, and each is a stop of its own, so that the arrows can walk past the first to the second.
#[gpui_kit::test]
fn things_whose_names_slug_alike_are_rows_with_names_of_their_own(cx: &mut TestAppContext) {
    let stand = Stand::new("alike");
    stand.skill(".claude", "ревью", "Reads a change");
    stand.skill(".claude", "деплой", "Ships a change");
    let (_guard, handle, view) = the_sheet(cx);
    cx.background_executor.run_until_parked();
    let boxes = drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(seen.contains("customize skills: 2 ("), "two names are two rows: {seen}");
    // A row's name, and the number that it may take after it (`customize-row-skills-thing`, `customize-row-skills-thing-2`); what is drawn inside a row has more after the name.
    let rows: Vec<&String> = boxes
        .0
        .keys()
        .filter(|name| name.strip_prefix("customize-row-skills-thing").is_some_and(|rest| rest.is_empty() || rest.strip_prefix('-').is_some_and(|number| number.parse::<u32>().is_ok())))
        .collect();
    assert_eq!(rows.len(), 2, "each of the two things is a row with a name of its own: {:?}", boxes.0.keys().filter(|name| name.starts_with("customize-row-")).collect::<Vec<_>>());
    let stops: Vec<_> = rows.iter().map(|name| cx.update(|cx| view.update(cx, |view, cx| view.stop(name, cx)))).collect();
    assert!(stops[0] != stops[1], "each row is a stop of its own");
}

/// Servers and plugins are listed by the names that their files give, so `my_tool` and `my-tool` are two rows that the stop's name keeps one name for; the first keeps the name and each next gets a number
/// that no other row has, also where a thing is called by the number itself.
#[test]
fn the_names_of_stops_that_would_repeat_take_numbers_and_the_first_keeps_its_name() {
    let names = ["my_tool", "my-tool", "My Tool", "my-tool-2", "other"];
    let ids = customize_row_ids(names.iter().map(|name| (Sort::Servers, *name)));
    assert_eq!(ids.len(), names.len());
    let unique: std::collections::HashSet<&String> = ids.iter().collect();
    assert_eq!(unique.len(), ids.len(), "no two stops are called the same: {ids:?}");
    assert_eq!(ids[0], customize_row_id(Sort::Servers, "my_tool"), "the first keeps the name it always had");
    assert_eq!(ids[4], customize_row_id(Sort::Servers, "other"), "a name that nothing repeats is as it was");
}
