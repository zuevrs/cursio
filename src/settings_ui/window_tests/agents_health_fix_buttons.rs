//! The buttons of the line of facts on the page of an agent do what they say (the owner's A741: `Install extension` of OpenCode was pressed and nothing happened).
//! Each test presses the button of a row the way a hand does, in a home that the test made (`Places::under`: pi's and OpenCode's extension is written there as in a real
//! home, which it was not until this item), and reads what is left in the files and what the page says after the look that follows.

use super::agent_list::{entries_named, home_of, the_list};
use super::*;
use crate::agents_health::Where;
use crate::catalogue::State;
use crate::library::Agent as Who;
use crate::plugins::Which;
use agents_page::Places;
use std::path::{Path, PathBuf};

/// An older Cursio's extension: it says it is Cursio's on its first line and is not the text that this Cursio has.
pub(super) const OLD: &str = "// cursio-extension: 0\nold\n";

/// A folder that is not a link of Cursio's in the place of the `cursio` skill of `who`: Set up leaves such a folder alone, so the page of the agent has no step and its line of
/// hooks and skill says `Left alone` with no `Set up`, and the line of facts is the one place that offers the hooks or the extension. The folder of the skill.
pub(super) fn skill_in_the_way(home: &Path, who: Who) -> PathBuf {
    let places = Places::under(home);
    places.library.ensure_builtin_skill("cursio").expect("the built-in skill");
    let skill = places.folders.skills_dir(who).expect("the agent has a folder of skills").join("cursio");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("mine.md"), "the person's own notes\n").unwrap();
    skill
}

/// The home of an agent whose extension is an older Cursio's and whose place for the `cursio` skill holds such a folder (`skill_in_the_way`): the page has no step and the
/// agent stands `Ready`, and the line of facts is the one place that offers the extension. Where the extension is, and the folder of the skill.
fn old_extension_with_a_skill_in_the_way(home: &Path, which: Which, who: Who) -> (PathBuf, PathBuf) {
    let folder = Places::under(home).folders.folder(who).to_path_buf();
    let file = which.file_in(&folder);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, OLD).unwrap();
    (file, skill_in_the_way(home, who))
}

/// The press of the line's own fix: the button where the page draws it, and the same act made by hand where the line of hooks and skill has `Set up` in its place (the line of facts
/// leaves the hooks to that line while it has something to set up).
pub(super) fn press_fix(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, id: &str) {
    let name = format!("agents-health-fix-{id}");
    if drawn(cx, handle).has(&name) {
        super::agents_calm::press_into(cx, handle, view, &name);
    } else {
        cx.update(|cx| view.update(cx, |view, cx| view.health_fix(id, &crate::agents_health::Fix::InstallHooks, cx)));
    }
}

/// The page of one agent, looked at in `home`.
pub(super) fn the_row(cx: &mut TestAppContext, home: &Path, name: &str, state: State) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>, String) {
    let entry = entries_named(&[name]).remove(0);
    let id = entry.id.clone();
    let (guard, handle, view) = the_list(cx, &Config::default(), vec![(entry, state)], home);
    cx.update(|cx| view.update(cx, |view, cx| view.catalogue_look_in(Where::under(home), cx)));
    // The page is the one of this agent: a press on its row of the list, as a hand picks it.
    super::agents_calm::open_panel(cx, handle, &view, &id);
    (guard, handle, view, id)
}

/// `Install extension` of a row whose extension is an older Cursio's, with a folder in the place of the skill that Cursio does not touch: the extension is put in
/// all the same, for the button says no more than that, and the skill folder and what is in it stay as the person left them.
fn the_extension_goes_in_whatever_stands_in_the_place_of_the_skill(cx: &mut TestAppContext, name: &str, which: Which, who: Who, row: &str) {
    let home = home_of(name);
    let (file, skill) = old_extension_with_a_skill_in_the_way(&home, which, who);
    let (_guard, handle, view, id) = the_row(cx, &home, row, State::Ready);
    let (seen, boxes) = (said(cx, &view), drawn(cx, handle));
    assert!(seen.contains(&format!("  stand {id}: Ready [no button]\n")), "the head has no step: Set up leaves the skill's folder alone: {seen}");
    assert!(seen.contains(&format!("  health {id}: hooks -- An older Cursio's extension is installed [Install extension]\n")), "{seen}");
    assert!(boxes.has(&format!("agents-health-fix-{id}")), "the line's own button is drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());

    super::agents_calm::press_into(cx, handle, &view, &format!("agents-health-fix-{id}"));
    cx.run_until_parked();
    let seen = said(cx, &view);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), which.source(), "the extension is the current one after the press: {seen}");
    // MENDED to the new fact (the owner's A741, a press keeps its answer): the look that follows the press finds nothing wrong, and the line no longer vanishes with
    // its button: it says what the press came to, with no button, for ten minutes.
    assert!(seen.contains(&format!("  health {id}: hooks -- The extension is installed [no button]\n")), "the look that follows the press finds nothing wrong: {seen}");
    assert!(!drawn(cx, handle).has(&format!("agents-health-fix-{id}")), "the button is gone");
    assert_eq!(std::fs::read_to_string(skill.join("mine.md")).unwrap(), "the person's own notes\n", "the folder that is not Cursio's is as it was");
    assert!(!std::fs::symlink_metadata(&skill).unwrap().file_type().is_symlink(), "and no link was put over it");
}

#[gpui_kit::test]
fn install_extension_of_opencode_puts_the_current_one_in_though_a_folder_that_is_not_cursios_stands_where_its_skill_goes(cx: &mut TestAppContext) {
    the_extension_goes_in_whatever_stands_in_the_place_of_the_skill(cx, "fix-buttons-opencode", Which::OpenCode, Who::OpenCode, "OpenCode");
}

#[gpui_kit::test]
fn install_extension_of_pi_puts_the_current_one_in_though_a_folder_that_is_not_cursios_stands_where_its_skill_goes(cx: &mut TestAppContext) {
    the_extension_goes_in_whatever_stands_in_the_place_of_the_skill(cx, "fix-buttons-pi", Which::Pi, Who::Pi, "pi");
}
