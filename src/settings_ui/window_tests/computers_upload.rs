//! A file of this Mac that was picked for a folder of another computer (`Send a file here` in the files of a project there) arrives in the sheet that sends and fetches: the file and the folder are in
//! its two boxes, the sheet is open under that computer's line, and nothing is sent until `Send file` is pressed.

use super::*;

fn machine(name: &str, host: &str) -> config::MachineConfig {
    config::MachineConfig { name: name.into(), host: host.into(), command: None, ssh_args: Vec::new(), watch: false }
}

fn fields(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (String, String) {
    cx.update(|cx| view.read(cx).transfer_fields(cx))
}

#[gpui_kit::test]
fn a_file_picked_for_a_folder_there_is_put_in_the_sheet_and_nothing_is_sent(cx: &mut TestAppContext) {
    let config = Config { machines: vec![machine("studio", "me@studio"), machine("other", "me@other")], ..Config::default() };
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &config);
    let upload = |file: &str, folder: &str| Computing::Upload { file: file.to_string(), folder: folder.to_string() };
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.show_computer("studio", upload("/Users/me/notes.txt", "/srv/in"), window, cx))).expect("the window is open");
    // The file is where it is here, and the folder is a folder there (the slash says so): the plan that the far end makes of it is the person's to ask for.
    assert_eq!(fields(cx, &view), ("/Users/me/notes.txt".to_string(), "/srv/in/".to_string()));
    let told = said(cx, &view);
    assert!(told.contains("computer block open: studio Files"), "{told}");
    assert!(!told.contains("transfer:"), "nothing was asked of the far end, and nothing moves: {told}");
    // A folder that is said with its slash already, and the top of a disk, are one slash.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.show_computer("studio", upload("/a.txt", "/srv/in/"), window, cx))).expect("the window is open");
    assert_eq!(fields(cx, &view).1, "/srv/in/");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.show_computer("studio", upload("/a.txt", "/"), window, cx))).expect("the window is open");
    assert_eq!(fields(cx, &view).1, "/");
    // Another file for another computer takes the boxes, and the sheet is open under that one.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.show_computer("other", upload("/b.txt", "/data"), window, cx))).expect("the window is open");
    assert_eq!(fields(cx, &view), ("/b.txt".to_string(), "/data/".to_string()));
    assert!(said(cx, &view).contains("computer block open: other Files"));
}
