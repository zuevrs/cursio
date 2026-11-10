//! Codex's page of the settings sheet writes: a press on a choice or on the switch puts the key into Codex's own file at once, in the file's own
//! way (comments, order, the keys and the provider that the page does not know), the line under the control says where it applies, and `Undo` puts
//! the last value back. Every other agent's page only reads (`agent_sheet_never`). The files are a throwaway home's and no Codex runs; the token
//! that is in the file is a fake.

use super::agent_sheet::{boxed, is_open, names, open, resize, said, thread_of};
use super::omp_sheet_kit::click;
use super::*;
use crate::agent_sheet::test_home::TestHome;

const FILE: &str = ".codex/config.toml";

/// A Codex file as a person keeps one: comments above keys and at the end of a line, a blank line, a provider with a token (a fake) and a server.
const KEPT: &str = "# my Codex\nmodel = \"gpt-5\" # the model\n\n# asks first\napproval_policy = \"on-request\"\nsandbox_mode = \"workspace-write\"\n\n[sandbox_workspace_write]\nnetwork_access = false\n\n[model_providers.acme]\nname = \"Acme\"\nexperimental_bearer_token = \"FAKE-SECRET-VALUE-0042\"\n\n[mcp_servers.cursio]\ncommand = \"/opt/cursio\"\nargs = [\"mcp\"]\n";

fn text_of(home: &TestHome) -> String {
    std::fs::read_to_string(home.path(FILE)).unwrap()
}

fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> bool {
    names(cx, handle).iter().any(|drawn| drawn == name)
}

#[gpui_kit::test]
fn a_press_on_a_choice_writes_the_key_keeps_everything_else_and_says_where_it_applies_and_undo_puts_it_back(cx: &mut TestAppContext) {
    let home = TestHome::new("codex-press");
    home.write(FILE, KEPT);
    let (_guard, handle, _terminal, view) = thread_of(cx, "Codex", &home);
    forget_told();
    resize(cx, handle, 990.0, 900.0);
    open(cx, handle, &view);
    let before = said(cx, handle, &view);
    for says in ["approval=On request", "sandbox=Project", "network=Off", "effort=Not set", "model=gpt-5"] {
        assert!(before.contains(says), "{says}:\n{before}");
    }
    assert!(!before.contains("says ["), "nothing has been done yet, so no row has a line under its control:\n{before}");
    // The controls: a track for each key that has words, with Default first, and a switch for the one that is on or off.
    for name in [
        "agent-sheet-codex-approval",
        "agent-sheet-codex-approval-default",
        "agent-sheet-codex-approval-on-request",
        "agent-sheet-codex-approval-never",
        "agent-sheet-codex-sandbox-default",
        "agent-sheet-codex-sandbox-read-only",
        "agent-sheet-codex-sandbox-workspace-write",
        "agent-sheet-codex-sandbox-danger-full-access",
        "agent-sheet-codex-network",
        "agent-sheet-codex-effort-default",
        "agent-sheet-codex-effort-minimal",
        "agent-sheet-codex-effort-xhigh",
    ] {
        assert!(drawn(cx, handle, name), "{name} is drawn: {:?}", names(cx, handle));
    }
    // The words that the card names and does not offer are not choices.
    for name in ["agent-sheet-codex-approval-untrusted", "agent-sheet-codex-approval-on-failure"] {
        assert!(!drawn(cx, handle, name), "{name} is shown when a file has it, and never offered");
    }
    assert!(!drawn(cx, handle, "agent-sheet-codex-approval-undo"), "nothing to put back yet");

    // A press writes at once: one line of the file differs, and everything else is as it was, token and comments and all.
    click(cx, handle, "agent-sheet-codex-approval-never");
    let wrote = KEPT.replacen("approval_policy = \"on-request\"", "approval_policy = \"never\"", 1);
    assert_eq!(text_of(&home), wrote);
    let after = said(cx, handle, &view);
    assert!(after.contains("approval=Never") && after.contains("says [approval: Applies to the next Thread]"), "{after}");
    assert!(drawn(cx, handle, "agent-sheet-codex-approval-undo"), "and the change can be put back");
    let undo = boxed(cx, handle, "agent-sheet-codex-approval-undo");
    assert!(undo.2 >= crate::controls::HIT - 0.5 && undo.3 >= crate::controls::HIT - 0.5, "Undo is a control that a hand finds: {undo:?}");
    assert!(is_open(cx, handle, &view), "the sheet stays");

    // Undo gives the value back as it was, and the line says so.
    click(cx, handle, "agent-sheet-codex-approval-undo");
    assert_eq!(text_of(&home), KEPT);
    let undone = said(cx, handle, &view);
    assert!(undone.contains("approval=On request") && undone.contains("says [approval: Put back. Applies to the next Thread]"), "{undone}");
    assert!(!drawn(cx, handle, "agent-sheet-codex-approval-undo"), "one step back, and it is taken");

    // Default takes the key out of the file; its comment stays, beside the key that follows. Undo puts the key back, at the end of its keys.
    click(cx, handle, "agent-sheet-codex-approval-default");
    assert_eq!(text_of(&home), KEPT.replacen("approval_policy = \"on-request\"\n", "", 1));
    assert!(said(cx, handle, &view).contains("approval=Not set"));
    click(cx, handle, "agent-sheet-codex-approval-undo");
    let moved = KEPT.replacen("approval_policy = \"on-request\"\n", "", 1).replacen("sandbox_mode = \"workspace-write\"\n", "sandbox_mode = \"workspace-write\"\napproval_policy = \"on-request\"\n", 1);
    assert_eq!(text_of(&home), moved);
    assert!(said(cx, handle, &view).contains("approval=On request"));

    // A key the file does not have is put in after the keys that are there, and the switch writes into its own table.
    click(cx, handle, "agent-sheet-codex-effort-high");
    assert_eq!(text_of(&home), moved.replacen("approval_policy = \"on-request\"\n", "approval_policy = \"on-request\"\nmodel_reasoning_effort = \"high\"\n", 1));
    click(cx, handle, "agent-sheet-codex-network");
    assert!(text_of(&home).contains("[sandbox_workspace_write]\nnetwork_access = true\n"), "{}", text_of(&home));
    assert!(said(cx, handle, &view).contains("effort=High") && said(cx, handle, &view).contains("network=On"));
    assert!(text_of(&home).contains("FAKE-SECRET-VALUE-0042") && text_of(&home).contains("# asks first") && text_of(&home).contains("# my Codex"));

    // Not a word of it was said to the agent, and the token is on no line of the sheet.
    assert!(said_so().is_empty(), "the page writes the file and tells nobody: {:?}", said_so());
    let report = said(cx, handle, &view);
    assert!(!report.contains("FAKE-SECRET") && !names(cx, handle).join("\n").contains("FAKE-SECRET"));
}

#[gpui_kit::test]
fn a_press_on_the_choice_that_is_lit_changes_nothing(cx: &mut TestAppContext) {
    let home = TestHome::new("codex-lit");
    home.write(FILE, KEPT);
    let (_guard, handle, _terminal, view) = thread_of(cx, "Codex", &home);
    resize(cx, handle, 990.0, 900.0);
    open(cx, handle, &view);
    click(cx, handle, "agent-sheet-codex-approval-on-request");
    click(cx, handle, "agent-sheet-codex-effort-default");
    assert_eq!(text_of(&home), KEPT);
    assert!(!said(cx, handle, &view).contains("says ["), "nothing was done, so nothing is said:\n{}", said(cx, handle, &view));
    assert!(!drawn(cx, handle, "agent-sheet-codex-approval-undo"));
}

#[gpui_kit::test]
fn a_key_that_the_file_does_not_set_is_a_row_with_default_lit_and_a_file_that_is_not_there_is_made_by_the_first_press(cx: &mut TestAppContext) {
    let home = TestHome::new("codex-missing");
    std::fs::create_dir_all(home.path(".codex")).unwrap();
    let (_guard, handle, _terminal, view) = thread_of(cx, "Codex", &home);
    resize(cx, handle, 990.0, 900.0);
    open(cx, handle, &view);
    let report = said(cx, handle, &view);
    assert!(report.contains("file ~/.codex/config.toml missing") && report.contains("approval=Not set") && report.contains("effort=Not set"), "{report}");
    for name in ["agent-row-approval", "agent-row-sandbox", "agent-row-network", "agent-row-effort", "agent-sheet-codex-approval-default", "agent-sheet-codex-network"] {
        assert!(drawn(cx, handle, name), "{name}: a key that is not set is offered, on its default");
    }
    assert!(!home.path(FILE).exists(), "opening the sheet made no file");
    click(cx, handle, "agent-sheet-codex-sandbox-read-only");
    assert_eq!(text_of(&home), "sandbox_mode = \"read-only\"\n");
    assert!(said(cx, handle, &view).contains("sandbox=Read only") && said(cx, handle, &view).contains("says [sandbox: Applies to the next Thread]"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        assert_eq!(std::fs::metadata(home.path(FILE)).unwrap().permissions().mode() & 0o777, 0o600, "a new file is for the person alone");
    }
    // Undo takes the key out again, and the file that was made stays, empty.
    click(cx, handle, "agent-sheet-codex-sandbox-undo");
    assert_eq!(text_of(&home), "");
}

#[gpui_kit::test]
fn no_folder_of_codex_and_a_file_that_is_not_valid_have_no_controls_and_nothing_is_written(cx: &mut TestAppContext) {
    // No folder: Codex has not been here, and the page makes none.
    {
        let home = TestHome::new("codex-no-folder");
        let before = home.snapshot();
        let (_guard, handle, _terminal, view) = thread_of(cx, "Codex", &home);
        resize(cx, handle, 990.0, 900.0);
        open(cx, handle, &view);
        assert!(names(cx, handle).iter().all(|name| !name.starts_with("agent-sheet-codex-")), "{:?}", names(cx, handle));
        assert!(said(cx, handle, &view).ends_with("foot: Read from the files. Cursio changes nothing here: edit a file, and the next Thread has it."));
        assert_eq!(home.snapshot(), before);
    }
    // A file that is not valid says its line and offers nothing to press.
    let home = TestHome::new("codex-invalid");
    home.write(FILE, "approval_policy = = \"never\"\n");
    let before = home.snapshot();
    let (_guard, handle, _terminal, view) = thread_of(cx, "Codex", &home);
    resize(cx, handle, 990.0, 900.0);
    open(cx, handle, &view);
    assert!(names(cx, handle).iter().all(|name| !name.starts_with("agent-sheet-codex-")), "{:?}", names(cx, handle));
    assert!(drawn(cx, handle, "agent-unreadable"));
    assert_eq!(home.snapshot(), before);
}

#[gpui_kit::test]
fn a_word_that_the_card_names_and_does_not_offer_is_shown_and_replaced_by_a_press_and_undo_gives_it_back(cx: &mut TestAppContext) {
    let home = TestHome::new("codex-named");
    let file = "approval_policy = 'untrusted'  # careful\n";
    home.write(FILE, file);
    let (_guard, handle, _terminal, view) = thread_of(cx, "Codex", &home);
    resize(cx, handle, 990.0, 900.0);
    open(cx, handle, &view);
    let report = said(cx, handle, &view);
    assert!(report.contains("approval=Untrusted") && report.contains("says [approval: The file says Untrusted; a choice here replaces it.]"), "{report}");
    click(cx, handle, "agent-sheet-codex-approval-never");
    assert_eq!(text_of(&home), "approval_policy = \"never\"  # careful\n");
    click(cx, handle, "agent-sheet-codex-approval-undo");
    assert_eq!(text_of(&home), file, "the word comes back as the file spelled it, with its quotes and its comment");
    assert!(said(cx, handle, &view).contains("approval=Untrusted"));
}

#[gpui_kit::test]
fn a_write_that_is_refused_says_why_under_the_row_and_leaves_the_file_as_it_was(cx: &mut TestAppContext) {
    // Two kinds of line end in one file: no edit keeps both.
    {
        let home = TestHome::new("codex-mixed");
        let mixed = "model = \"x\"\r\napproval_policy = \"on-request\"\n";
        home.write(FILE, mixed);
        let (_guard, handle, _terminal, view) = thread_of(cx, "Codex", &home);
        resize(cx, handle, 990.0, 900.0);
        open(cx, handle, &view);
        click(cx, handle, "agent-sheet-codex-approval-never");
        assert_eq!(text_of(&home), mixed);
        let report = said(cx, handle, &view);
        assert!(report.contains("says [approval: The file ends its lines in two ways, so Cursio left it as it is.]"), "{report}");
        assert!(report.contains("approval=On request"), "the page still says what the file holds:\n{report}");
        assert!(!drawn(cx, handle, "agent-sheet-codex-approval-undo"), "nothing was done, so nothing to put back");
    }
    // A file that may not be written says why in the system's own words, through `io_words`.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let home = TestHome::new("codex-readonly");
        let path = home.write(FILE, KEPT);
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o444)).unwrap();
        let (_guard, handle, _terminal, view) = thread_of(cx, "Codex", &home);
        resize(cx, handle, 990.0, 900.0);
        open(cx, handle, &view);
        click(cx, handle, "agent-sheet-codex-sandbox-read-only");
        assert_eq!(text_of(&home), KEPT);
        let report = said(cx, handle, &view);
        assert!(report.contains("says [sandbox: The file was not saved: permission was denied.]"), "{report}");
        assert!(!report.contains("os error"), "{report}");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    }
}

#[gpui_kit::test]
fn the_track_stays_inside_the_card_and_goes_onto_a_second_line_where_its_choices_do_not_fit(cx: &mut TestAppContext) {
    let home = TestHome::new("codex-narrow");
    home.write(FILE, KEPT);
    let (_guard, handle, _terminal, view) = thread_of(cx, "Codex", &home);
    let mut heights = Vec::new();
    for width in [990.0_f32, 520.0, 400.0, 330.0] {
        resize(cx, handle, width, 900.0);
        if is_open(cx, handle, &view) {
            cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.close_settings(window, cx))).unwrap();
        }
        open(cx, handle, &view);
        let (card_x, _, card_w, _) = boxed(cx, handle, "agent-foot");
        for name in ["agent-sheet-codex-approval", "agent-sheet-codex-sandbox", "agent-sheet-codex-effort", "agent-sheet-codex-network"] {
            let (x, _, w, _) = boxed(cx, handle, name);
            assert!(x >= card_x - 0.5 && x + w <= card_x + card_w + 0.5, "{width}: {name} is inside the card: {x} {w} in {card_x} {card_w}");
        }
        let (_, _, _, effort_h) = boxed(cx, handle, "agent-sheet-codex-effort");
        heights.push(effort_h);
        for name in ["agent-sheet-codex-effort-default", "agent-sheet-codex-effort-xhigh", "agent-sheet-codex-approval-never"] {
            let (x, _, w, h) = boxed(cx, handle, name);
            assert!(x >= card_x - 0.5 && x + w <= card_x + card_w + 0.5 && h >= crate::controls::HIT - 0.05 && w >= crate::controls::HIT, "{width}: {name} is a control inside the card: {x} {w} {h}");
        }
    }
    assert!(heights[0] < 32.0, "in a wide card the six choices are one line of one track: {heights:?}");
    assert!(heights[3] > heights[0] + 20.0, "in a narrow one they go onto more lines: {heights:?}");
}

#[gpui_kit::test]
fn opening_looking_at_and_closing_the_page_write_nothing(cx: &mut TestAppContext) {
    let home = TestHome::new("codex-no-write");
    home.write(FILE, KEPT);
    let before = home.snapshot();
    let (_guard, handle, _terminal, view) = thread_of(cx, "Codex", &home);
    forget_told();
    for width in [990.0_f32, 520.0] {
        resize(cx, handle, width, 700.0);
        open(cx, handle, &view);
        click(cx, handle, "agent-open-folder");
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.close_settings(window, cx))).unwrap();
    }
    assert_eq!(home.snapshot(), before, "a file or a folder of the home was written");
    assert!(said_so().is_empty());
}
