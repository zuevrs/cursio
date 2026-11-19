//! A press of a button of the page of an agent keeps its answer (the owner's A741: `Install extension` of OpenCode seemed to do nothing, for the page let go of what the press said as
//! soon as the page was left). While the extension is written the line of facts says `Installing the extension` and has no button to press twice, the answer (`The extension is
//! installed`, or the real error on the page) is still there when the person comes back from another page, and it is let go ten minutes after it came (a test says that the
//! time has passed, `setup_age`). A second press of a control that is at work joins the first one and starts no second job. The files are in a home that the test made.

use super::agent_list::{entries_named, home_of, put_in, the_list};
use super::agents_health_fix_buttons::{OLD, skill_in_the_way};
use super::*;
use crate::agents_health::{Fix, Where};
use crate::catalogue::{Entry, State};
use crate::library::Agent as Who;
use crate::plugins::Which;
use crate::welcome::Agent;
use agents_page::Places;
use std::path::PathBuf;
use std::time::Duration;

/// What a file that somebody else wrote says: nothing of Cursio's on its first lines.
const SOMEBODY_ELSES: &str = "// a plugin that somebody else wrote\nexport default {};\n";

/// The list of the page: OpenCode, as Check left it: signed out, so that the head says that and the line of facts is the one place for the extension. The page lists what this
/// computer has when it is opened again, so a test puts its own list back when it comes back to the page (`Row::back`).
fn list() -> Vec<(Entry, State)> {
    vec![(entries_named(&["OpenCode"]).remove(0), State::NeedsSignIn)]
}

/// The row of OpenCode in a home of the test's own, with this text in the place of its extension.
struct Row {
    _guard: WindowGuard,
    handle: AnyWindowHandle,
    view: Entity<SettingsView>,
    id: String,
    home: PathBuf,
    file: PathBuf,
}

impl Row {
    fn opened(cx: &mut TestAppContext, name: &str, extension: &str) -> Row {
        let home = home_of(name);
        let file = Which::OpenCode.file_in(Places::under(&home).folders.folder(Who::OpenCode));
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, extension).unwrap();
        // A folder of the person's own stands where the skill goes, so Set up has nothing to offer and the line of facts keeps the extension.
        skill_in_the_way(&home, Who::OpenCode);
        let (guard, handle, view) = the_list(cx, &Config::default(), list(), &home);
        cx.update(|cx| view.update(cx, |view, cx| view.catalogue_look_in(Where::under(&home), cx)));
        let id = entries_named(&["OpenCode"]).remove(0).id;
        // The page is the one of OpenCode: a press on its row of the list, as a hand picks it.
        super::agents_calm::open_panel(cx, handle, &view, &id);
        Row { _guard: guard, handle, view, id, home, file }
    }

    /// Somebody else's file is where the extension goes, after the page has read what is there.
    fn make_foreign(&self) {
        std::fs::write(&self.file, SOMEBODY_ELSES).unwrap();
    }

    fn go(&self, cx: &mut TestAppContext, page: Page) {
        cx.update_window(self.handle, |_, window, cx| self.view.update(cx, |view, cx| view.go(page, window, cx))).expect("the window is open");
    }

    /// The person goes to another page.
    fn leave(&self, cx: &mut TestAppContext, page: Page) {
        self.go(cx, page);
    }

    /// The person comes back: the page is opened again as it is opened by a hand, and lists what this computer has, which the test says once more.
    fn back(&self, cx: &mut TestAppContext) {
        self.go(cx, Page::Agents);
        put_in(cx, self.handle, &self.view, list(), &self.home);
        // The look at the computer that follows the opening of the page finds what the files say now (`put_in` told the page that all is in place, which a hand's visit never does).
        cx.update(|cx| self.view.update(cx, |view, cx| view.catalogue_look_in(Where::under(&self.home), cx)));
        super::agents_calm::open_panel(cx, self.handle, &self.view, &self.id);
    }

    /// The press of the line's own button.
    fn press(&self, cx: &mut TestAppContext) {
        super::agents_calm::press_into(cx, self.handle, &self.view, &format!("agents-health-fix-{}", self.id));
    }

    fn seen(&self, cx: &mut TestAppContext) -> String {
        said(cx, &self.view)
    }

    /// Ten minutes of the page's clock: what a press came to is let go when it is older than that.
    fn age(&self, cx: &mut TestAppContext, minutes: u64) {
        cx.update(|cx| self.view.update(cx, |view, _| view.setup_age(Duration::from_secs(minutes * 60))));
    }

    /// How many presses started a job.
    fn started(&self, cx: &mut TestAppContext) -> usize {
        cx.update(|cx| self.view.read(cx).setup_started())
    }

    /// The line that the page says of the last failed try, as the dump for the scripts has it: None where nothing failed.
    fn failed(&self, cx: &mut TestAppContext) -> Option<String> {
        let (seen, stem) = (self.seen(cx), format!("health {} failed: ", self.id));
        seen.lines().find_map(|line| line.trim_start().strip_prefix(&stem)).map(str::to_string)
    }
}

fn words(id: &str, line: &str) -> String {
    format!("  health {id}: hooks -- {line} [no button]\n")
}

#[gpui_kit::test]
fn install_extension_says_installing_and_goes_on_saying_it_across_a_visit_to_another_page_and_ends_as_installed(cx: &mut TestAppContext) {
    let row = Row::opened(cx, "press-keeps-installs", OLD);
    let id = row.id.clone();
    let seen = row.seen(cx);
    assert!(seen.contains(&format!("  health {id}: hooks -- An older Cursio's extension is installed [Install extension]\n")), "{seen}");

    // The extension is being written, out of the way of the window: the line says so and has no button to press twice.
    row.press(cx);
    let (seen, boxes) = (row.seen(cx), drawn(cx, row.handle));
    assert!(seen.contains(&words(&id, "Installing the extension")), "{seen}");
    assert!(boxes.has("agent-page-health") && !boxes.has(&format!("agents-health-fix-{id}")), "{:?}", boxes.0.keys().collect::<Vec<_>>());

    // A visit to another page, and back, while it goes on: the page says the same.
    row.leave(cx, Page::General);
    row.back(cx);
    let (seen, boxes) = (row.seen(cx), drawn(cx, row.handle));
    assert!(seen.contains(&words(&id, "Installing the extension")), "{seen}");
    assert!(!boxes.has(&format!("agents-health-fix-{id}")), "still no button to press twice");

    // It ends while the person is on another page: what it came to is there when they come back, and again after another visit.
    row.leave(cx, Page::About);
    cx.run_until_parked();
    row.back(cx);
    let (seen, boxes) = (row.seen(cx), drawn(cx, row.handle));
    assert!(seen.contains(&words(&id, "The extension is installed")), "{seen}");
    assert!(boxes.has("agent-page-health") && !boxes.has(&format!("agents-health-fix-{id}")), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert_eq!(std::fs::read_to_string(&row.file).unwrap(), Which::OpenCode.source(), "the current extension is in");
    assert_eq!(row.failed(cx), None, "nothing failed");
    row.leave(cx, Page::General);
    row.back(cx);
    assert!(row.seen(cx).contains(&words(&id, "The extension is installed")));
}

#[gpui_kit::test]
fn an_install_extension_that_fails_while_the_person_is_on_another_page_leaves_its_real_error_on_the_page(cx: &mut TestAppContext) {
    let row = Row::opened(cx, "press-keeps-fails", OLD);
    // The file is somebody else's by the time of the press: Cursio puts nothing over it (the page read the facts before, and the line still offers the button).
    row.make_foreign();
    row.press(cx);
    row.leave(cx, Page::About);
    cx.run_until_parked();
    row.back(cx);
    let boxes = drawn(cx, row.handle);
    let failed = row.failed(cx).unwrap_or_else(|| panic!("the page says what failed: {}", row.seen(cx)));
    assert!(failed.contains(row.file.to_string_lossy().as_ref()), "the line names the file: {failed}");
    assert!(failed.starts_with("OpenCode: ") && !failed.ends_with('.') && !failed.contains('\n'), "one plain line that says whose it is: {failed}");
    assert!(boxes.has("agent-page-health"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert_eq!(std::fs::read_to_string(&row.file).unwrap(), SOMEBODY_ELSES, "a file that is not Cursio's is left as it is");
    // The line is still there after another visit, and nothing of it is said as a success.
    row.leave(cx, Page::General);
    row.back(cx);
    assert_eq!(row.failed(cx), Some(failed), "the same words");
    assert!(!row.seen(cx).contains("The extension is installed"), "{}", row.seen(cx));
}

#[gpui_kit::test]
fn what_a_press_came_to_is_let_go_ten_minutes_after_it_ended(cx: &mut TestAppContext) {
    let done = Row::opened(cx, "press-keeps-ten-done", OLD);
    let id = done.id.clone();
    done.press(cx);
    cx.run_until_parked();
    assert!(done.seen(cx).contains(&words(&id, "The extension is installed")), "{}", done.seen(cx));
    // Nine minutes on, a visit finds it; two minutes more, it is let go, and the row has nothing to say, as one that nobody pressed.
    done.age(cx, 9);
    done.leave(cx, Page::General);
    done.back(cx);
    assert!(done.seen(cx).contains(&words(&id, "The extension is installed")), "{}", done.seen(cx));
    done.age(cx, 2);
    done.leave(cx, Page::General);
    done.back(cx);
    let (seen, boxes) = (done.seen(cx), drawn(cx, done.handle));
    assert!(seen.contains(&format!("  health {id}: nothing to say\n")), "{seen}");
    assert!(!boxes.has("agent-page-health"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn what_failed_is_let_go_ten_minutes_after_it_ended_too(cx: &mut TestAppContext) {
    let row = Row::opened(cx, "press-keeps-ten-fails", OLD);
    row.make_foreign();
    row.press(cx);
    cx.run_until_parked();
    assert!(row.failed(cx).is_some(), "{}", row.seen(cx));
    row.age(cx, 9);
    row.leave(cx, Page::General);
    row.back(cx);
    assert!(row.failed(cx).is_some(), "nine minutes on, it is still said: {}", row.seen(cx));
    row.age(cx, 2);
    row.leave(cx, Page::General);
    row.back(cx);
    assert_eq!(row.failed(cx), None, "{}", row.seen(cx));
}

#[gpui_kit::test]
fn a_second_press_of_a_control_that_is_at_work_joins_the_first_and_starts_no_second_job(cx: &mut TestAppContext) {
    let row = Row::opened(cx, "press-keeps-joins", OLD);
    let id = row.id.clone();
    assert_eq!(row.started(cx), 0);
    row.press(cx);
    assert_eq!(row.started(cx), 1, "the press started one job");
    // The same control pressed again (a key, a script), the head's Set up of the same agent, and a Set up of ANOTHER agent whose files cannot be changed at the same time:
    // none of them starts a job.
    cx.update(|cx| {
        row.view.update(cx, |view, cx| {
            view.health_fix(&id, &Fix::InstallHooks, cx);
            view.setup_hooks(Agent::OpenCode, cx);
            view.setup_change(Agent::OpenCode, true, cx);
            view.setup_change(Agent::Claude, true, cx);
        })
    });
    assert_eq!(row.started(cx), 1, "they joined the first press, or waited for it");
    assert!(row.seen(cx).contains(&words(&id, "Installing the extension")), "{}", row.seen(cx));
    cx.run_until_parked();
    assert!(row.seen(cx).contains(&words(&id, "The extension is installed")), "one try, one answer: {}", row.seen(cx));
    assert_eq!(row.started(cx), 1);
    // A press after the end is a new try, and it says its own answer.
    cx.update(|cx| row.view.update(cx, |view, cx| view.health_fix(&id, &Fix::InstallHooks, cx)));
    assert_eq!(row.started(cx), 2);
    assert!(row.seen(cx).contains(&words(&id, "Installing the extension")), "{}", row.seen(cx));
    cx.run_until_parked();
}
