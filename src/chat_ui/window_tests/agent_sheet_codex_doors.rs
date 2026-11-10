//! The doors of Codex's page stay what they were once the page writes (`Open file`, the folder's door, the close button), and a write that fails says why in
//! the system's own reason, put in the words of `io_words`, under the row that was pressed and nowhere else. The files are a throwaway home's and no Codex
//! runs.

use super::agent_sheet::{asked_of_the_mac, is_open, names, open, resize, said, thread_of};
use super::omp_sheet_kit::click;
use super::*;
use crate::agent_sheet::test_home::TestHome;

const FILE: &str = ".codex/config.toml";
const KEPT: &str = "# my Codex\napproval_policy = \"on-request\"\nsandbox_mode = \"workspace-write\"\n";

fn text_of(home: &TestHome) -> String {
    std::fs::read_to_string(home.path(FILE)).unwrap()
}

fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> bool {
    names(cx, handle).iter().any(|drawn| drawn == name)
}

#[cfg(unix)]
fn mode_of(path: &std::path::Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_file_that_turns_read_only_while_the_sheet_is_open_refuses_the_press_and_says_why_under_that_row_only(cx: &mut TestAppContext) {
    let home = TestHome::new("codex-doors-readonly");
    home.write(FILE, KEPT);
    let (_guard, handle, _terminal, view) = thread_of(cx, "Codex", &home);
    forget_told();
    resize(cx, handle, 990.0, 900.0);
    open(cx, handle, &view);
    // A first press goes through. Then the person (or the agent) makes the file read-only, and the next press is refused.
    click(cx, handle, "agent-sheet-codex-approval-never");
    let written = text_of(&home);
    mode_of(&home.path(FILE), 0o444);
    click(cx, handle, "agent-sheet-codex-sandbox-read-only");
    assert_eq!(text_of(&home), written, "a refused press leaves the file as it was");
    let report = said(cx, handle, &view);
    assert!(report.contains("sandbox: The file was not saved: permission was denied."), "the reason, in the words of the page:\n{report}");
    assert!(report.contains("approval: Applies to the next Thread"), "the row that went through keeps its own line:\n{report}");
    assert!(!report.contains("approval: The file was not saved"), "{report}");
    assert!(report.contains("sandbox=Project"), "and the row still shows what the file says:\n{report}");
    // No word of the system, no path, no number of an error in the sentence.
    for word in ["os error", "Os {", "kind:", home.home().to_str().unwrap()] {
        assert!(!report.contains(word), "{word:?} is not said:\n{report}");
    }
    assert!(said_so().is_empty(), "{:?}", said_so());
    assert!(is_open(cx, handle, &view), "the sheet stays: the person reads it and mends the file");
    mode_of(&home.path(FILE), 0o644);
    // The same press, with the file written again, goes through and replaces the sentence.
    click(cx, handle, "agent-sheet-codex-sandbox-read-only");
    assert!(text_of(&home).contains("sandbox_mode = \"read-only\""), "{}", text_of(&home));
    assert!(said(cx, handle, &view).contains("sandbox: Applies to the next Thread"), "{}", said(cx, handle, &view));
}

#[gpui_kit::test]
fn the_doors_work_as_they_did_before_and_after_a_press_and_a_refused_one(cx: &mut TestAppContext) {
    let home = TestHome::new("codex-doors-after");
    home.write(FILE, KEPT);
    let file = home.path(FILE);
    let folder = home.path(".codex").to_string_lossy().into_owned();
    let (_guard, handle, _terminal, view) = thread_of(cx, "Codex", &home);
    resize(cx, handle, 990.0, 900.0);
    open(cx, handle, &view);
    click(cx, handle, "agent-sheet-codex-approval-never");
    // The folder is shown in the Finder, and the sheet stays; the page that wrote has the same doors in the same place.
    click(cx, handle, "agent-open-folder");
    assert_eq!(asked_of_the_mac(&home), std::slice::from_ref(&folder));
    assert!(is_open(cx, handle, &view));
    // The file opens in the editor for text, and the sheet goes. It is opened again after the edit and reads the file as it then is.
    click(cx, handle, "agent-open-file");
    assert_eq!(asked_of_the_mac(&home), [folder, format!("-t {}", file.display())]);
    assert!(!is_open(cx, handle, &view));
    std::fs::write(&file, format!("{}model = \"edited\"\n", text_of(&home))).unwrap();
    open(cx, handle, &view);
    let report = said(cx, handle, &view);
    assert!(report.contains("model=edited") && report.contains("approval=Never"), "the new sheet reads what the editor left:\n{report}");
    assert!(!report.contains("says ["), "and a new sheet has no memory of the last one's presses:\n{report}");
    assert!(!drawn(cx, handle, "agent-sheet-codex-approval-undo"), "nothing of the old sheet can be put back");
    // Close puts it away, and nothing was told to anybody.
    click(cx, handle, "agent-close");
    assert!(!is_open(cx, handle, &view));
}
