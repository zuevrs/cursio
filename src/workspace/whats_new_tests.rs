//! The card that says Cursio was updated (`whats_new.rs`): it comes in the place of the update card for the first start of a newer version and
//! once, `What's new` opens the page of that version's tag and `Close` opens nothing, a first start, the same version, a downgrade and a field
//! that is no version show nothing and tell the file, a sheet or a question keeps it back, and `Release Notes` opens the page of the version that
//! runs. The windows are GPUI's test platform; the file is the test's own, in a folder that is gone when the test ends.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{click, spots};
use super::*;
use crate::design;
use crate::update_check::Record;
use crate::wire::{AgentState, PaneStatus};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::collections::BTreeMap;
use std::time::Duration;

const REPO: &str = "cursio-dev/cursio";
const RUNNING: &str = "0.1.0-alpha.2";
const BEFORE: &str = "0.1.0-alpha.1";
const NOTES: &str = "https://github.com/cursio-dev/cursio/releases/tag/v0.1.0-alpha.2";

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, PathBuf);

/// What `update.json` holds at the start: nothing at all, a record that says which version ran last, or text that is no record.
enum File {
    None,
    Ran(&'static str),
    Text(&'static str),
}

/// What is in the way of the card from the first frame.
#[derive(Clone, Copy, Default)]
struct Way {
    /// A sheet of the shell is over the window.
    covered: bool,
    /// The pane of the tab has stopped at a question.
    asking: bool,
}

/// A window `width` points wide that has read the file as it starts: the rule is asked and the card is made, as the check does it.
fn open(cx: &mut TestAppContext, width: f32, name: &str, file: File, way: Way) -> Scene {
    let guard = crate::probe::lock_window();
    let dir = crate::testkit::scratch::fresh(&format!("whats-new-{name}"));
    let path = dir.join("update.json");
    match file {
        File::None => {}
        File::Ran(version) => Record { last_run_version: version.to_string(), ..Record::default() }.save(&path),
        File::Text(text) => std::fs::write(&path, text).unwrap(),
    }
    let options = gpui_kit::WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
            gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
            gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)),
        ))),
        ..Default::default()
    };
    let at = path.clone();
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                tab_of(&mut ws, &[1], "agent", window, cx);
                if way.asking {
                    ws.panes[&1].terminal.update(cx, |term, _| term.status = Some(asks()));
                }
                ws.update.installed = RUNNING.to_string();
                ws.update.repo = Some(REPO.to_string());
                ws.update.covered = way.covered;
                ws.update.path = at.clone();
                ws.update.learn(Record::load(&at));
                ws.whats_new_learn(cx);
                ws
            })
        })
        .expect("a window")
    });
    let scene = (guard, handle, view, path);
    settle(cx);
    scene
}

/// Time passes for what eases in, and what was deferred from the frame is done.
fn settle(cx: &mut TestAppContext) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
}

fn boxes(cx: &mut TestAppContext, handle: AnyWindowHandle) -> BTreeMap<String, [f32; 4]> {
    settle(cx);
    spots(cx, handle, "")
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.5
}

fn asks() -> PaneStatus {
    PaneStatus {
        state: AgentState::Waiting,
        message: Some("May I run the tests?".to_string()),
        serial: 1,
        task: Some("Fix the build".to_string()),
        activity: None,
        agent: Some("claude".to_string()),
        subagents: Vec::new(),
        session: None,
        doing: None,
    }
}

#[gpui_kit::test]
fn the_first_start_of_a_newer_version_draws_the_card_where_the_update_card_is_and_tells_the_file_once_it_is_drawn(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, path) = open(cx, 1440.0, "card", File::Ran(BEFORE), Way::default());
    let all = boxes(cx, handle);
    let (card, close, open) = (all["whats-new-card"], all["whats-new-close"], all["whats-new-open"]);
    // The place and the frame of the update card: under the bar, one step of room from it, at the right, one margin from the edge, 320 wide.
    // MENDED to the new fact (`pack_strip_rex_numbers_1121`, rule 8): the bar that holds the strip is the strip's own row (`strip_row()`, 46 in the comfortable look), not the 44 of every place.
    assert!(near(card[1], strip_row() + design::SM), "under the bar: {card:?}");
    assert!(near(card[0] + card[2], 1440.0 - INSET), "at the right: {card:?}");
    assert!(near(card[2], 320.0), "the width of the update card: {card:?}");
    // Its two buttons stand in one row at its bottom right, the main one last, and inside it.
    assert!(near(close[1], open[1]) && close[0] + close[2] < open[0], "Close, then What's new: {close:?} {open:?}");
    assert!(open[0] + open[2] <= card[0] + card[2] && open[1] + open[3] <= card[1] + card[3], "inside the card: {open:?} {card:?}");
    assert_eq!(Record::load(&path).last_run_version, RUNNING, "the first frame that drew it told the file, so a restart does not bring it again");
    assert!(boxes(cx, handle).contains_key("whats-new-card"), "and a later frame is the same card");
    let told = cx.update(|cx| workspace.read(cx).describe_whats_new(cx));
    assert_eq!(told.as_deref(), Some("whats new: Cursio updated to 0.1.0-alpha.2 (card up)\n"), "a script waits for this line");
}

#[gpui_kit::test]
fn whats_new_opens_the_page_of_the_tag_of_the_version_that_runs_and_puts_the_card_away(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, path) = open(cx, 1440.0, "open", File::Ran(BEFORE), Way::default());
    assert!(boxes(cx, handle).contains_key("whats-new-card"));
    assert_eq!(cx.opened_url(), None, "nothing is opened by the card coming");
    click(cx, handle, "", "whats-new-open");
    assert_eq!(cx.opened_url().as_deref(), Some(NOTES), "the page of this version's tag, and nothing else");
    let all = boxes(cx, handle);
    assert!(!all.contains_key("whats-new-card") && !all.contains_key("whats-new-open") && !all.contains_key("whats-new-close"), "{:?}", all.keys().collect::<Vec<_>>());
    assert!(cx.update(|cx| workspace.read(cx).update.whats_new.is_none()));
    assert_eq!(Record::load(&path).last_run_version, RUNNING);
}

#[gpui_kit::test]
fn close_puts_the_card_away_opens_nothing_and_it_does_not_come_back_at_the_next_start(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, path) = open(cx, 1440.0, "close", File::Ran(BEFORE), Way::default());
    assert!(boxes(cx, handle).contains_key("whats-new-card"));
    click(cx, handle, "", "whats-new-close");
    assert_eq!(cx.opened_url(), None, "Close opens nothing");
    assert!(!boxes(cx, handle).contains_key("whats-new-card"));
    // The next start reads the file as the window left it: the same version ran last, so nothing is made.
    cx.update_window(handle, |_, _, cx| {
        workspace.update(cx, |ws, cx| {
            ws.update.whats_new = None;
            ws.update.learn(Record::load(&path));
            ws.whats_new_learn(cx);
            assert!(ws.update.whats_new.is_none(), "once for a version");
        })
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_card_that_was_drawn_and_not_answered_does_not_come_back_either(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, path) = open(cx, 1440.0, "unanswered", File::Ran(BEFORE), Way::default());
    assert!(boxes(cx, handle).contains_key("whats-new-card"));
    // The app ends with the card still up: the file was told when it was drawn.
    cx.update_window(handle, |_, _, cx| {
        workspace.update(cx, |ws, cx| {
            ws.update.whats_new = None;
            ws.update.learn(Record::load(&path));
            ws.whats_new_learn(cx);
            assert!(ws.update.whats_new.is_none());
        })
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_first_start_ever_has_no_card_and_tells_the_file(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, path) = open(cx, 1440.0, "first", File::None, Way::default());
    assert!(!boxes(cx, handle).contains_key("whats-new-card"), "a person who has just installed Cursio is not told it was updated");
    assert!(cx.update(|cx| workspace.read(cx).update.whats_new.is_none()));
    assert_eq!(Record::load(&path).last_run_version, RUNNING, "and the next version will have something to compare with");
}

#[gpui_kit::test]
fn the_same_version_again_has_no_card_and_writes_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace, path) = open(cx, 1440.0, "same", File::Ran(RUNNING), Way::default());
    assert!(!boxes(cx, handle).contains_key("whats-new-card"));
    assert_eq!(Record::load(&path).last_run_version, RUNNING);
}

#[gpui_kit::test]
fn an_older_version_after_a_downgrade_has_no_card_and_the_file_says_what_runs_now(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace, path) = open(cx, 1440.0, "downgrade", File::Ran("0.1.0-alpha.3"), Way::default());
    assert!(!boxes(cx, handle).contains_key("whats-new-card"));
    assert_eq!(Record::load(&path).last_run_version, RUNNING);
}

#[gpui_kit::test]
fn a_field_that_is_no_version_has_no_card_and_no_crash_and_is_mended(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace, path) = open(cx, 1440.0, "damaged-field", File::Ran("not a version at all"), Way::default());
    assert!(!boxes(cx, handle).contains_key("whats-new-card"));
    assert_eq!(Record::load(&path).last_run_version, RUNNING, "the field is mended");
}

#[gpui_kit::test]
fn a_file_that_cannot_be_read_has_no_card_and_no_crash_and_is_written_again(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace, path) = open(cx, 1440.0, "damaged-file", File::Text("{ this is not json"), Way::default());
    assert!(!boxes(cx, handle).contains_key("whats-new-card"), "a record of nothing is a first start");
    assert_eq!(Record::load(&path).last_run_version, RUNNING);
    let beside = path.with_file_name("update.json.bad");
    assert!(beside.exists(), "what could not be read is kept beside, as for every file of Cursio's own");
}

#[gpui_kit::test]
fn a_sheet_of_the_shell_keeps_the_card_back_and_it_comes_when_the_sheet_is_gone(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, path) = open(cx, 1440.0, "sheet", File::Ran(BEFORE), Way { covered: true, ..Way::default() });
    assert!(!boxes(cx, handle).contains_key("whats-new-card"), "under a sheet it is not drawn");
    assert_eq!(Record::load(&path).last_run_version, BEFORE, "and what was not drawn is not told to the file");
    let told = cx.update(|cx| workspace.read(cx).describe_whats_new(cx));
    assert_eq!(told.as_deref(), Some("whats new: Cursio updated to 0.1.0-alpha.2 (card waits)\n"), "a script is told that it waits");
    workspace.update(cx, |ws, cx| ws.set_update_covered(false, cx));
    assert!(boxes(cx, handle).contains_key("whats-new-card"), "the sheet is gone: the card comes");
    assert_eq!(Record::load(&path).last_run_version, RUNNING);
}

#[gpui_kit::test]
fn a_pane_that_asks_the_person_something_keeps_the_card_back(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, path) = open(cx, 1440.0, "question", File::Ran(BEFORE), Way { asking: true, ..Way::default() });
    assert!(!boxes(cx, handle).contains_key("whats-new-card"), "the question comes first");
    assert_eq!(Record::load(&path).last_run_version, BEFORE);
    workspace.update(cx, |ws, cx| {
        ws.panes[&1].terminal.update(cx, |term, _| term.status = None);
        cx.notify();
    });
    assert!(boxes(cx, handle).contains_key("whats-new-card"), "answered: the card is drawn");
}

#[gpui_kit::test]
fn in_a_window_of_410_points_the_card_is_the_width_the_window_leaves_it(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace, _path) = open(cx, 410.0, "narrow", File::Ran(BEFORE), Way::default());
    let card = boxes(cx, handle)["whats-new-card"];
    assert!(near(card[2], 320.0), "410 leaves room for the whole 320: {card:?}");
    assert!(card[0] >= INSET - 0.5 && near(card[0] + card[2], 410.0 - INSET), "inside the window, one margin from its right edge: {card:?}");
}

#[gpui_kit::test]
fn release_notes_opens_the_page_of_the_version_that_runs_with_no_card_and_no_file(cx: &mut TestAppContext) {
    let (_guard, _handle, workspace, path) = open(cx, 1440.0, "notes", File::Ran(RUNNING), Way::default());
    assert!(!path.with_file_name("update.json.bad").exists());
    workspace.update(cx, |ws, cx| ws.open_release_notes(cx));
    assert_eq!(cx.opened_url().as_deref(), Some(NOTES), "the page of the tag of the version that runs");
    assert_eq!(Record::load(&path).last_run_version, RUNNING, "the file is as it was");
}

#[test]
fn release_notes_is_a_command_of_the_palette_and_the_help_menu_and_not_of_the_card() {
    assert!(Command::ALL.contains(&Command::ReleaseNotes));
    assert_eq!(Command::ReleaseNotes.title(), "Release notes", "the palette reads in sentence case; the Help menu has the Title Case of the menu bar");
    assert!(Command::ReleaseNotes.keywords().contains("changelog"));
    assert_eq!(Command::ReleaseNotes.shortcut(), None);
}

/// What the card lists of what changed (b1584), as the changelog of this tree says it for the one version between BEFORE and RUNNING.
fn listed() -> Vec<String> {
    super::whats_new_notes::since(super::whats_new_notes::CHANGELOG, BEFORE, RUNNING, cfg!(windows))
}

#[gpui_kit::test]
fn the_card_lists_what_changed_between_its_head_and_its_buttons_one_row_for_each_note(cx: &mut TestAppContext) {
    let want = listed();
    assert_eq!(want.len(), 3, "the changelog has three short lines for alpha 2: {want:?}");
    assert_eq!(want[0], "A new tab opens a Thread with the agent you used last in the project");
    let (_guard, handle, workspace, _path) = open(cx, 1440.0, "notes", File::Ran(BEFORE), Way::default());
    let all = boxes(cx, handle);
    let (card, close) = (all["whats-new-card"], all["whats-new-close"]);
    assert!(!all.contains_key("whats-new-note-4"), "a row for each note and no more");
    let notes: Vec<[f32; 4]> = (1..=3).map(|at| all[&format!("whats-new-note-{at}")]).collect();
    for note in &notes {
        assert!(note[0] >= card[0] && note[0] + note[2] <= card[0] + card[2] && note[1] >= card[1] && note[1] + note[3] <= card[1] + card[3], "inside the card: {note:?} {card:?}");
    }
    assert!(notes.windows(2).all(|pair| pair[1][1] >= pair[0][1] + pair[0][3] - 0.5), "one under the other, none over the next: {notes:?}");
    assert!(notes[2][1] + notes[2][3] <= close[1] + 0.5, "the notes are above the buttons: {notes:?} {close:?}");
    let told = cx.update(|cx| workspace.read(cx).describe_whats_new_notes());
    let expected: String = want.iter().enumerate().map(|(at, note)| format!("whats new note {}: {note}\n", at + 1)).collect();
    assert_eq!(told, expected, "a script reads the lines that the card draws");
    let said = cx.update(|cx| workspace.read(cx).describe_whats_new(cx));
    assert_eq!(said.as_deref(), Some("whats new: Cursio updated to 0.1.0-alpha.2 (card up)\n"), "the line that a script waits for is what it was");
}

#[gpui_kit::test]
fn a_card_for_versions_that_the_changelog_says_nothing_of_is_the_card_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _path) = open(cx, 1440.0, "no-notes", File::Ran(BEFORE), Way::default());
    let with = boxes(cx, handle)["whats-new-card"];
    workspace.update(cx, |ws, cx| {
        ws.update.whats_new.as_mut().expect("the card is up").notes.clear();
        cx.notify();
    });
    let all = boxes(cx, handle);
    assert!(!all.contains_key("whats-new-note-1"), "no row where there is no note");
    assert!(all["whats-new-card"][3] < with[3] - 20.0, "the card is shorter by what the notes took: {:?} and {with:?}", all["whats-new-card"]);
    assert_eq!(cx.update(|cx| workspace.read(cx).describe_whats_new_notes()), "", "and a script is told no note");
}

#[gpui_kit::test]
fn long_notes_wrap_inside_the_card_and_push_its_buttons_down_and_not_out(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _path) = open(cx, 1440.0, "long-notes", File::Ran(BEFORE), Way::default());
    let long = "An agent's own screen starts with the model, the effort and the mode that the Thread had, where it";
    workspace.update(cx, |ws, cx| {
        ws.update.whats_new.as_mut().expect("the card is up").notes = vec![long.to_string(); 3];
        cx.notify();
    });
    let all = boxes(cx, handle);
    let (card, close) = (all["whats-new-card"], all["whats-new-close"]);
    for at in 1..=3 {
        let note = all[&format!("whats-new-note-{at}")];
        assert!(note[3] > 16.0 * 1.5, "a note of {} letters takes more than one line: {note:?}", long.len());
        assert!(note[0] + note[2] <= card[0] + card[2] && note[1] + note[3] <= card[1] + card[3], "inside the card: {note:?} {card:?}");
    }
    let last = all["whats-new-note-3"];
    assert!(last[1] + last[3] <= close[1] + 0.5, "the buttons are under the notes: {last:?} {close:?}");
    assert!(near(card[2], 320.0), "and the card is as wide as it was: {card:?}");
}
