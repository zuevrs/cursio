//! The keys of Codex's page that no control writes: the model, the reasoning summary and the verbosity. Their words are not known in the code, so the page
//! shows what the file says of them and offers nothing to change; one line under the rows names the ones the file does not have, and its button opens the
//! file, where they are set. The files are a throwaway home's and no Codex runs.

use super::agent_sheet::{asked_of_the_mac, boxed, is_open, names, open, resize, said, thread_of};
use super::omp_sheet_kit::click;
use super::*;
use crate::agent_sheet::test_home::TestHome;

const FILE: &str = ".codex/config.toml";

fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> bool {
    names(cx, handle).iter().any(|drawn| drawn == name)
}

/// The wheel turned over the page, as a hand does (negative goes down). The line that names the keys stands under the rows of the keys, and the card is
/// 660 points at most, so in a window of any height that line is below the fold until the page is scrolled; a press of a control that is clipped lands on
/// what is on top of it.
fn scroll_to_the_line(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let (x, y) = crate::probe::centre("agent-page").expect("the page is drawn");
        let wheel = gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
            position: gpui_kit::point(px(x), px(y)),
            delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.0), px(-300.0))),
            modifiers: gpui_kit::Modifiers::none(),
            touch_phase: gpui_kit::TouchPhase::Moved,
            source: gpui_kit::ScrollSource::Pointer,
        });
        window.dispatch_event(wheel, cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
    let (page, door) = (boxed(cx, handle, "agent-page"), boxed(cx, handle, "agent-sheet-codex-file"));
    assert!(door.1 >= page.1 && door.1 + door.3 <= page.1 + page.3, "the button is in view of the page: {door:?} in {page:?}");
}

#[gpui_kit::test]
fn the_keys_that_have_no_words_in_the_code_are_read_from_the_file_and_have_no_control(cx: &mut TestAppContext) {
    let home = TestHome::new("codex-text-keys");
    home.write(FILE, "model = \"gpt-5\"\nmodel_reasoning_summary = \"detailed\"\nmodel_verbosity = \"low\"\napproval_policy = \"never\"\n");
    let before = home.snapshot();
    let (_guard, handle, _terminal, view) = thread_of(cx, "Codex", &home);
    resize(cx, handle, 990.0, 900.0);
    open(cx, handle, &view);
    let report = said(cx, handle, &view);
    for says in ["model=gpt-5", "summary=detailed", "verbosity=low", "approval=Never"] {
        assert!(report.contains(says), "{says}:\n{report}");
    }
    // What the file says of them is a row to read, as the model's always was, and nothing in the page writes it.
    for name in ["agent-row-model", "agent-row-summary", "agent-row-verbosity", "agent-value-summary", "agent-value-verbosity"] {
        assert!(drawn(cx, handle, name), "{name}: {:?}", names(cx, handle));
    }
    let all = names(cx, handle);
    for key in ["model", "summary", "verbosity"] {
        assert!(!all.iter().any(|name| name.starts_with(&format!("agent-sheet-codex-{key}"))), "{key} has no control: {all:?}");
    }
    // All three are in the file, so the line says that the rest is the file's, and its button is there.
    assert!(report.contains("keys line: Other keys are set in the file. | foot:"), "{report}");
    assert!(drawn(cx, handle, "agent-unset") && drawn(cx, handle, "agent-sheet-codex-file"), "{all:?}");
    assert_eq!(home.snapshot(), before, "reading the page writes nothing");
}

#[gpui_kit::test]
fn the_keys_that_the_file_does_not_have_are_named_in_one_line_and_its_button_opens_the_file(cx: &mut TestAppContext) {
    let home = TestHome::new("codex-text-line");
    home.write(FILE, "model = \"gpt-5\"\napproval_policy = \"never\"\n");
    let (_guard, handle, _terminal, view) = thread_of(cx, "Codex", &home);
    resize(cx, handle, 990.0, 900.0);
    open(cx, handle, &view);
    let report = said(cx, handle, &view);
    assert!(report.contains("keys line: Not in the file: Reasoning summary, Verbosity. Codex uses its own default for each. | foot:"), "{report}");
    // The model is in the file: a row to read, and not in the line. The two that are not are no rows.
    assert!(drawn(cx, handle, "agent-row-model"));
    assert!(!drawn(cx, handle, "agent-row-summary") && !drawn(cx, handle, "agent-row-verbosity"));
    assert!(drawn(cx, handle, "agent-unset") && drawn(cx, handle, "agent-sheet-codex-file"));

    // The button does what the foot's `Open file` does: the file opens in the editor for text, and the sheet goes.
    scroll_to_the_line(cx, handle);
    click(cx, handle, "agent-sheet-codex-file");
    assert_eq!(asked_of_the_mac(&home), [format!("-t {}", home.path(FILE).display())], "the file, in the editor for text");
    assert!(!is_open(cx, handle, &view), "and the sheet goes, to be read again when it is opened again");
}

#[gpui_kit::test]
fn a_file_with_no_key_names_all_three_and_a_file_that_is_not_there_has_its_button_put_by(cx: &mut TestAppContext) {
    // A file that holds a comment and nothing else.
    {
        let home = TestHome::new("codex-text-empty");
        home.write(FILE, "# nothing yet\n");
        let (_guard, handle, _terminal, view) = thread_of(cx, "Codex", &home);
        resize(cx, handle, 990.0, 900.0);
        open(cx, handle, &view);
        let report = said(cx, handle, &view);
        assert!(report.contains("keys line: Not in the file: Model, Reasoning summary, Verbosity. Codex uses its own default for each. | foot:"), "{report}");
        for name in ["agent-row-model", "agent-row-summary", "agent-row-verbosity"] {
            assert!(!drawn(cx, handle, name), "{name} is a row of what the file says, and it says nothing");
        }
        // The keys that have controls are there, on their defaults.
        assert!(report.contains("approval=Not set") && drawn(cx, handle, "agent-sheet-codex-approval-default"), "{report}");
    }
    // No file, in a folder that is there: the same line, and the button has no file to open.
    {
        let home = TestHome::new("codex-text-missing");
        std::fs::create_dir_all(home.path(".codex")).unwrap();
        let (_guard, handle, _terminal, view) = thread_of(cx, "Codex", &home);
        resize(cx, handle, 990.0, 900.0);
        open(cx, handle, &view);
        let report = said(cx, handle, &view);
        assert!(report.contains("keys line: Not in the file: Model, Reasoning summary, Verbosity."), "{report}");
        assert!(drawn(cx, handle, "agent-sheet-codex-file"), "the button is there, put by");
        scroll_to_the_line(cx, handle);
        click(cx, handle, "agent-sheet-codex-file");
        assert!(asked_of_the_mac(&home).is_empty(), "there is no file to open: {:?}", asked_of_the_mac(&home));
        assert!(is_open(cx, handle, &view), "and the sheet stays");
    }
}

#[gpui_kit::test]
fn the_line_to_the_file_is_one_line_of_the_page_and_stays_inside_the_card_at_a_narrow_width(cx: &mut TestAppContext) {
    let home = TestHome::new("codex-text-narrow");
    home.write(FILE, "approval_policy = \"never\"\n");
    let (_guard, handle, _terminal, view) = thread_of(cx, "Codex", &home);
    resize(cx, handle, 520.0, 900.0);
    open(cx, handle, &view);
    let page = boxed(cx, handle, "agent-page");
    let line = boxed(cx, handle, "agent-unset");
    let door = boxed(cx, handle, "agent-sheet-codex-file");
    assert!(line.0 >= page.0 - 0.5 && line.0 + line.2 <= page.0 + page.2 + 0.5, "the line is inside the page: {line:?} in {page:?}");
    assert!(door.0 + door.2 <= page.0 + page.2 + 0.5, "the button is inside the page: {door:?} in {page:?}");
    assert!(door.2 >= crate::controls::HIT - 0.5 && door.3 >= crate::controls::HIT - 0.5, "the button is a control that a hand finds: {door:?}");
}
