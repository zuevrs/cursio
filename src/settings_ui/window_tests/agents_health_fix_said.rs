//! A button of the page of an agent that cannot do what it says tells the person so on the page (the owner's A741: a press of `Install extension` that
//! failed said nothing, for what failed was kept for the panel of the row, which is shut). The line is ONE plain sentence in the colour of a fault: the first
//! cause that the try left (`agents_page::failed_lines`, after its title), whose own words name the file where a file is the cause; the page says it in the line of hooks
//! and skill. It stays until the next try, and the try that works takes it away.

use super::agent_list::home_of;
// `open_panel` and `Agent` are named only by the last test, which shuts a folder with a mode bit and so is built on Unix only.
#[cfg(unix)]
use super::agents_calm::open_panel;
use super::agents_health_fix_buttons::{OLD, press_fix, skill_in_the_way, the_row};
use super::*;
use crate::agents_health::Where;
use crate::catalogue::State;
use crate::library::Agent as Who;
use crate::plugins::Which;
#[cfg(unix)]
use crate::welcome::Agent;
use agents_page::Places;
use std::path::{Path, PathBuf};

/// What a file that somebody else wrote says: nothing of Cursio's on its first lines.
const SOMEBODY_ELSES: &str = "// a plugin that somebody else wrote\nexport default {};\n";

/// The line that the page says of the last failed try of this row, as the dump for the scripts has it: None where nothing failed.
fn failed_under(seen: &str, id: &str) -> Option<String> {
    let stem = format!("health {id} failed: ");
    seen.lines().find_map(|line| line.trim_start().strip_prefix(&stem)).map(str::to_string)
}

/// Where OpenCode's extension is in the test's own home.
fn opencode_file(home: &Path) -> PathBuf {
    Which::OpenCode.file_in(Places::under(home).folders.folder(Who::OpenCode))
}

#[gpui_kit::test]
fn an_install_extension_that_meets_a_file_that_is_not_cursios_says_so_under_the_row_naming_the_file_and_the_try_that_works_takes_the_line_away(cx: &mut TestAppContext) {
    let home = home_of("fix-said-foreign");
    let file = opencode_file(&home);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, OLD).unwrap();
    // How Check left it: signed out, so the head says that. A folder of the person's own stands where the skill goes, so Set up has nothing to offer and the line of facts is
    // the one place for the extension.
    skill_in_the_way(&home, Who::OpenCode);
    let (_guard, handle, view, id) = the_row(cx, &home, "OpenCode", State::NeedsSignIn);
    let seen = said(cx, &view);
    assert!(seen.contains(&format!("  health {id}: hooks -- An older Cursio's extension is installed [Install extension]\n")), "{seen}");
    assert_eq!(failed_under(&seen, &id), None, "nothing has failed yet: {seen}");

    // The file is somebody else's by the time of the press: Cursio puts nothing over it.
    std::fs::write(&file, SOMEBODY_ELSES).unwrap();
    super::agents_calm::press_into(cx, handle, &view, &format!("agents-health-fix-{id}"));
    cx.run_until_parked();
    let (seen, boxes) = (said(cx, &view), drawn(cx, handle));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), SOMEBODY_ELSES, "a file that is not Cursio's is left as it is");
    let failed = failed_under(&seen, &id).unwrap_or_else(|| panic!("the page says what failed: {seen}"));
    assert!(failed.contains(file.to_string_lossy().as_ref()), "the line names the file: {failed}");
    assert!(failed.starts_with("OpenCode: ") && !failed.ends_with('.') && !failed.contains('\n'), "one plain line that says whose it is: {failed}");
    let line = "agent-page-health";
    assert!(boxes.has(line) && boxes.0.keys().any(|name| name.starts_with("agent-page-hooks-says")), "the line of facts and the words of what failed in the line of hooks: {:?}", boxes.0.keys().collect::<Vec<_>>());

    // The person moves the file away: what the last try said stays until the next one, which works, and then the line is gone.
    std::fs::remove_file(&file).unwrap();
    cx.update(|cx| view.update(cx, |view, cx| view.catalogue_look_in(Where::under(&home), cx)));
    let seen = said(cx, &view);
    assert!(seen.contains(&format!("  health {id}: hooks -- The extension is not installed [Install extension]\n")), "{seen}");
    assert!(failed_under(&seen, &id).is_some(), "the line stays until the next try: {seen}");
    press_fix(cx, handle, &view, &id);
    cx.run_until_parked();
    let (seen, boxes) = (said(cx, &view), drawn(cx, handle));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), Which::OpenCode.source(), "the extension is in");
    assert_eq!(failed_under(&seen, &id), None, "the try that works leaves nothing to say of what failed: {seen}");
    // MENDED to the new fact (the owner's A741, a press keeps its answer): what failed is gone, and the line says what the press came to, with no button.
    assert!(seen.contains(&format!("  health {id}: hooks -- The extension is installed [no button]\n")), "{seen}");
    assert!(boxes.has(line), "the line: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has(&format!("agents-health-fix-{id}")), "no button");
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_set_up_of_the_head_that_fails_says_what_failed_under_the_row_too(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() { return; }
    let home = home_of("fix-said-set-up");
    let places = Places::under(&home);
    places.library.ensure_builtin_skill("cursio").expect("the built-in skill");
    let file = opencode_file(&home);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, OLD).unwrap();
    // The extension is an older Cursio's and the skill is not in: one step is left, and the line of hooks and skill has it.
    let (_guard, handle, view, id) = the_row(cx, &home, "OpenCode", State::Ready);
    let seen = said(cx, &view);
    assert!(seen.contains(&format!("  stand {id}: Needs one step [Set up]\n")), "{seen}");
    // MENDED to the new fact (`agent_page_retire`): the page reads the files at each frame, so a file that turns somebody else's after the page was drawn is no longer a step that fails (the
    // line says `Left alone` and has no button). A step that fails is one that the folder refuses: its way is shut, and the press cannot put the extension in.
    let _shut = Shut::the(file.parent().unwrap());
    super::agents_calm::press_into(cx, handle, &view, "agent-page-hooks-set-up");
    cx.run_until_parked();
    let (seen, boxes) = (said(cx, &view), drawn(cx, handle));
    let failed = failed_under(&seen, &id).unwrap_or_else(|| panic!("the page says what failed: {seen}"));
    assert!(failed.contains(file.to_string_lossy().as_ref()) && failed.contains("permission was denied"), "the file, and why: {failed}");
    assert!(boxes.0.keys().any(|name| name.starts_with("agent-page-hooks-says")), "the words of what failed stand in the line of hooks: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), OLD, "the extension is as it was");
}

/// Gives a folder its way in again when the test is over, whether or not it passed: a folder that cannot be written cannot be cleaned away.
#[cfg(unix)]
struct Shut(PathBuf);

#[cfg(unix)]
impl Shut {
    fn the(folder: &Path) -> Shut {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o555)).unwrap();
        Shut(folder.to_path_buf())
    }
}

#[cfg(unix)]
impl Drop for Shut {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt as _;
        let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o755));
    }
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_take_out_that_cannot_remove_the_file_says_why_under_a_row_that_has_nothing_else_to_say(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() { return; }
    let home = home_of("fix-said-take-out");
    let places = Places::under(&home);
    places.library.ensure_builtin_skill("cursio").expect("the built-in skill");
    std::fs::create_dir_all(places.folders.folder(Who::OpenCode)).unwrap();
    assert!(agents_page::change(&places, Agent::OpenCode, false).is_empty(), "Cursio is set up in OpenCode, in the test's own home");
    let file = opencode_file(&home);
    let (_guard, handle, view, id) = the_row(cx, &home, "OpenCode", State::Ready);
    let seen = said(cx, &view);
    assert!(seen.contains(&format!("  health {id}: nothing to say\n")), "nothing is wrong with the agent: {seen}");
    open_panel(cx, handle, &view, &id);

    // The folder of the extension is shut, so the file cannot be taken away.
    let _shut = Shut::the(file.parent().unwrap());
    super::agents_calm::press_into(cx, handle, &view, "agent-page-hooks-take-out");
    cx.run_until_parked();
    // Mended to the new fact: the first press only looks (and the look can be read in a shut folder), the press after it takes out.
    drawn(cx, handle);
    assert!(file.exists(), "a look takes nothing away");
    super::agents_calm::press_into(cx, handle, &view, "agent-page-hooks-take-out-sure");
    cx.run_until_parked();
    let (seen, boxes) = (said(cx, &view), drawn(cx, handle));
    assert!(file.exists(), "the file is where it was");
    let failed = failed_under(&seen, &id).unwrap_or_else(|| panic!("the page says what failed: {seen}"));
    assert!(failed.contains(file.to_string_lossy().as_ref()) && failed.contains("permission was denied"), "the file, and why: {failed}");
    assert!(boxes.0.keys().any(|name| name.starts_with("agent-page-hooks-says")), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has("agent-page-health"), "no line of facts: there is nothing to say of them");
}
