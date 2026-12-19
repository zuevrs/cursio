//! The sheet that sends and fetches (`Send file` and `Fetch file` under a Computer's line) belongs to the Computer that was asked, as it was when it was asked. What the far end said of itself and of the
//! place (the question `Replace it?`, the folder, the file's own marks) is true of that computer and of nothing that takes its name later: a host that the settings file now says is another, a Computer
//! that was taken off the list and the name given again, a host that answers from another machine. These tests put two computers behind one stand-in for ssh (it runs what it is told in the home of
//! the one that the host names and writes down every call) and press the controls of the window as a person does, so that what is pinned is what reached which computer.

use super::*;
use crate::testkit::remote::program_in_test;
use crate::testkit::scratch::Scratch;
use crate::testkit::stage;
use std::path::PathBuf;

const OLD: &str = "what was there before\n";
const NEW: &str = "what is sent\n";

fn file_of(machines: &[(&str, &str)]) -> Config {
    let machines = machines
        .iter()
        .map(|(name, host)| config::MachineConfig { name: (*name).into(), host: (*host).into(), command: None, ssh_args: Vec::new(), watch: false })
        .collect();
    Config { machines, ..Config::default() }
}

/// Two computers, `studio` and `other`, behind one stand-in for ssh, and this Mac's own folder with the file that is sent. `studio` has `inbox/notes.txt` already, `other` an empty `inbox`.
/// A host reaches the computer of its own name (`me@studio` reaches `studio`) unless `reaches` says another, which is how a host is made to answer from somewhere else.
struct Ends {
    dir: Scratch,
    ssh: String,
}

impl Ends {
    fn new(name: &str) -> Ends {
        let dir = Scratch::new(name);
        dir.create();
        for end in ["studio", "other"] {
            std::fs::create_dir_all(dir.join("ends").join(end).join("inbox")).unwrap();
        }
        std::fs::create_dir_all(dir.join("here")).unwrap();
        std::fs::write(dir.join("here/notes.txt"), NEW).unwrap();
        std::fs::write(dir.join("ends/studio/inbox/notes.txt"), OLD).unwrap();
        // The last two words are what ssh is given: the host, and the line that is run there. A line that reads its input is a file put there, one that prints a file is a file brought here.
        let script = r##"[ "$#" -gt 0 ] || exit 0
for a; do host=$last; last=$a; done
end=$(cat 'ROOT/behind-'"$host" 2>/dev/null) || end=${host#*@}
case "$last" in
  *'cat > "$tmp"'*) kind=put;;
  *'exec cat --'*) kind=get;;
  *) kind=run;;
esac
echo "$host $kind $end" >> 'ROOT/calls'
[ -d 'ROOT/ends/'"$end" ] || { echo "ssh: Could not resolve hostname $end: Name or service not known" >&2; exit 255; }
HOME='ROOT/ends/'"$end" exec sh -c "$last"
"##
        .replace("ROOT", &dir.display().to_string());
        let ssh = stage::executable(&dir.join("ssh"), format!("#!/bin/sh\n{script}"));
        stage::first_run(&ssh);
        Ends { ssh: ssh.to_string_lossy().into_owned(), dir }
    }

    /// The home of a far computer.
    fn home(&self, end: &str) -> PathBuf {
        self.dir.join("ends").join(end)
    }

    /// What a file there holds, if it is there.
    fn at(&self, end: &str, file: &str) -> Option<String> {
        std::fs::read_to_string(self.home(end).join(file)).ok()
    }

    /// The file of this Mac that is sent.
    fn from_here(&self) -> String {
        self.dir.join("here/notes.txt").to_string_lossy().into_owned()
    }

    /// Every call that ssh was given, `host kind computer`: the host that was asked for, what was asked (`run`, `put` a file there, `get` a file from there) and the computer that answered.
    fn calls(&self) -> Vec<String> {
        std::fs::read_to_string(self.dir.join("calls")).unwrap_or_default().lines().map(str::to_string).collect()
    }

    /// The files that were put anywhere, in order.
    fn puts(&self) -> Vec<String> {
        self.calls().into_iter().filter(|call| call.split(' ').nth(1) == Some("put")).collect()
    }

    /// Every file under a far computer's `inbox`, half-written ones too, as `name`.
    fn left_in(&self, end: &str, folder: &str) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(self.home(end).join(folder)).map(|dir| dir.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
        names.sort();
        names
    }

    /// The host now answers from another computer (one that is not there is a host that does not answer).
    fn reaches(&self, host: &str, end: &str) {
        std::fs::write(self.dir.join(format!("behind-{host}")), end).unwrap();
    }

    /// The host answers from its own computer again.
    fn reaches_its_own(&self, host: &str) {
        let _ = std::fs::remove_file(self.dir.join(format!("behind-{host}")));
    }
}

/// The settings window on the Computers page, and what a person does in it.
struct Sheet {
    handle: AnyWindowHandle,
    view: Entity<SettingsView>,
}

impl Sheet {
    fn open(cx: &mut TestAppContext, machines: &[(&str, &str)]) -> (WindowGuard, Sheet) {
        let (guard, handle, view) = settings_window(cx, Page::Computers, &file_of(machines));
        // What a Computer says of its load is asked again every five seconds: the test does not wait for it. The listing of the folder that is typed is asked of a far end that nobody
        // answers for, so that the window dials no ssh of its own; the questions of the sheet go to the stand-in that the test puts in the place of ssh.
        let first = machines.first().map(|(name, _)| (*name).to_string());
        cx.update_window(handle, |_, _, cx| {
            view.update(cx, |view, _| {
                view.computers.meters_polling = None;
                if let Some(name) = &first {
                    view.computers.no_far_end(name);
                }
            })
        })
        .expect("the window is open");
        (guard, Sheet { handle, view })
    }

    /// What the window says of itself, as a script reads it.
    fn says(&self, cx: &mut TestAppContext) -> String {
        said(cx, &self.view)
    }

    /// How the sheet stands, if it stands at all: what follows `transfer: ` in what the window says.
    fn stands(&self, cx: &mut TestAppContext) -> Option<String> {
        self.says(cx).lines().find_map(|line| line.trim().strip_prefix("transfer: ").map(str::to_string))
    }

    fn drawn(&self, cx: &mut TestAppContext) -> Drawn {
        drawn(cx, self.handle)
    }

    /// The settings file says this now (the shell tells the window when the file changes under it).
    fn file_says(&self, cx: &mut TestAppContext, machines: &[(&str, &str)]) {
        cx.update_window(self.handle, |_, _, cx| self.view.update(cx, |view, cx| view.show(&file_of(machines), ThemeChoice::Auto, cx))).expect("the window is open");
        cx.run_until_parked();
    }

    /// The Computer is taken off the list, as `Remove` on its line does.
    fn takes_off(&self, cx: &mut TestAppContext, name: &str) {
        cx.update_window(self.handle, |_, _, cx| self.view.update(cx, |view, cx| view.forget_machine(name.to_string(), cx))).expect("the window is open");
        cx.run_until_parked();
    }

    /// The sheet is open under the Computer's line.
    fn opens_files(&self, cx: &mut TestAppContext, name: &str, what: Computing) {
        cx.update_window(self.handle, |_, window, cx| self.view.update(cx, |view, cx| view.show_computer(name, what, window, cx))).expect("the window is open");
        cx.run_until_parked();
    }

    /// The two boxes of the sheet: the path here, and the path on the other computer.
    fn fills(&self, cx: &mut TestAppContext, here: &str, there: &str) {
        cx.update_window(self.handle, |_, window, cx| {
            self.view.update(cx, |view, cx| {
                view.type_field("path-here", here, window, cx);
                view.type_field("path-there", there, window, cx);
            })
        })
        .expect("the window is open");
        cx.run_until_parked();
    }

    fn presses(&self, cx: &mut TestAppContext, control: &str) {
        click(cx, self.handle, control);
        cx.run_until_parked();
    }

    /// `notes.txt` of this Mac sent to `inbox/notes.txt` of the Computer: the sheet opened, the boxes filled and `Send file` pressed. The file is there already at `studio`, so the sheet
    /// stops at the question and waits for a yes.
    fn asks_to_send(&self, cx: &mut TestAppContext, ends: &Ends, name: &str) {
        self.opens_files(cx, name, Computing::Send);
        self.fills(cx, &ends.from_here(), "~/inbox/notes.txt");
        self.presses(cx, "send-file-0");
        let stands = self.stands(cx).unwrap_or_default();
        assert!(stands.starts_with(&format!("waits for a yes on {name}")), "the sheet should be waiting for a yes: {stands:?}");
    }
}

#[gpui_kit::test]
fn a_yes_to_the_question_of_one_computer_is_no_yes_for_another_that_took_its_name(cx: &mut TestAppContext) {
    let ends = Ends::new("move-same-name");
    let (_guard, sheet) = Sheet::open(cx, &[("studio", "me@studio")]);
    let _ssh = program_in_test(&ends.ssh);
    sheet.asks_to_send(cx, &ends, "studio");
    // The file is edited while the question stands: the name `studio` reaches the other computer now.
    sheet.file_says(cx, &[("studio", "me@other")]);
    // Whatever the sheet still offers, a press of it moves nothing.
    if sheet.drawn(cx).has("transfer-go-0") {
        sheet.presses(cx, "transfer-go-0");
    }
    let stands = sheet.stands(cx).unwrap_or_default();
    assert!(stands.starts_with("failed with studio"), "the sheet says that it was refused: {stands:?}");
    assert!(ends.puts().is_empty(), "nothing was sent to anyone: {:?}", ends.calls());
    assert_eq!(ends.at("studio", "inbox/notes.txt").as_deref(), Some(OLD));
    assert_eq!(ends.at("other", "inbox/notes.txt"), None);
}

#[gpui_kit::test]
fn the_question_that_was_asked_of_one_computer_does_not_stay_on_the_screen_when_it_is_pointed_elsewhere(cx: &mut TestAppContext) {
    let ends = Ends::new("move-left-on-screen");
    let (_guard, sheet) = Sheet::open(cx, &[("studio", "me@studio")]);
    let _ssh = program_in_test(&ends.ssh);
    sheet.asks_to_send(cx, &ends, "studio");
    sheet.file_says(cx, &[("studio", "me@other")]);
    let stands = sheet.stands(cx).unwrap_or_default();
    assert!(!stands.starts_with("waits for a yes"), "`Replace it?` is about a file of the old computer, and is not asked of the one that took its name: {stands:?}");
    let boxes = sheet.drawn(cx);
    assert!(!boxes.has("transfer-go-0"), "there is no `Go on` to press for what was asked of another computer");
    assert!(boxes.has("send-file-0"), "and `Send file` is there to ask the computer as it is now");
}

#[gpui_kit::test]
fn a_computer_that_was_taken_off_the_list_takes_its_question_with_it(cx: &mut TestAppContext) {
    let ends = Ends::new("move-forgotten");
    let (_guard, sheet) = Sheet::open(cx, &[("studio", "me@studio")]);
    let _ssh = program_in_test(&ends.ssh);
    sheet.asks_to_send(cx, &ends, "studio");
    // `Remove` on its line; the file loses it; then the same name is given to the other computer.
    sheet.takes_off(cx, "studio");
    sheet.file_says(cx, &[]);
    sheet.file_says(cx, &[("studio", "me@other")]);
    sheet.opens_files(cx, "studio", Computing::Send);
    let stands = sheet.stands(cx);
    assert_eq!(stands, None, "the new `studio` has none of the sheet of the old one: {stands:?}");
    assert!(!sheet.drawn(cx).has("transfer-go-0"));
    // What it is asked now is asked of the other computer, and of nothing else.
    sheet.fills(cx, &ends.from_here(), "~/inbox/notes.txt");
    sheet.presses(cx, "send-file-0");
    let stands = sheet.stands(cx).unwrap_or_default();
    assert!(stands.starts_with("done with studio"), "{stands:?}");
    assert_eq!(ends.puts(), ["me@other put other"]);
    assert_eq!(ends.at("other", "inbox/notes.txt").as_deref(), Some(NEW));
    assert_eq!(ends.at("studio", "inbox/notes.txt").as_deref(), Some(OLD));
}

#[gpui_kit::test]
fn what_is_typed_into_the_boxes_after_the_question_changes_nothing_of_what_was_asked(cx: &mut TestAppContext) {
    let ends = Ends::new("move-boxes");
    std::fs::write(ends.home("studio").join("inbox/keep.txt"), "not asked about\n").unwrap();
    let (_guard, sheet) = Sheet::open(cx, &[("studio", "me@studio")]);
    let _ssh = program_in_test(&ends.ssh);
    sheet.asks_to_send(cx, &ends, "studio");
    // The box of the place there is changed to a file that is there too, and that nobody said yes to.
    sheet.fills(cx, &ends.from_here(), "~/inbox/keep.txt");
    sheet.presses(cx, "transfer-go-0");
    let stands = sheet.stands(cx).unwrap_or_default();
    assert!(stands.starts_with("done with studio"), "{stands:?}");
    assert_eq!(ends.at("studio", "inbox/notes.txt").as_deref(), Some(NEW), "the file that was said yes to is the one that was replaced");
    assert_eq!(ends.at("studio", "inbox/keep.txt").as_deref(), Some("not asked about\n"), "and the file that was typed afterwards is not touched");
    assert_eq!(ends.puts(), ["me@studio put studio"]);
}

#[gpui_kit::test]
fn the_folder_typed_after_the_question_of_a_fetch_is_not_written_to(cx: &mut TestAppContext) {
    let ends = Ends::new("move-fetch-boxes");
    std::fs::create_dir_all(ends.dir.join("elsewhere")).unwrap();
    let (_guard, sheet) = Sheet::open(cx, &[("studio", "me@studio")]);
    let _ssh = program_in_test(&ends.ssh);
    // The file of the far computer comes into the folder here, where a file of that name is already: that is asked.
    sheet.opens_files(cx, "studio", Computing::Fetch);
    sheet.fills(cx, &ends.dir.join("here").to_string_lossy(), "~/inbox/notes.txt");
    sheet.presses(cx, "fetch-file-0");
    let stands = sheet.stands(cx).unwrap_or_default();
    assert!(stands.starts_with("waits for a yes on studio"), "{stands:?}");
    // The folder here is changed to another while the question stands.
    sheet.fills(cx, &ends.dir.join("elsewhere").to_string_lossy(), "~/inbox/notes.txt");
    sheet.presses(cx, "transfer-go-0");
    let stands = sheet.stands(cx).unwrap_or_default();
    assert!(stands.starts_with("done with studio"), "{stands:?}");
    assert_eq!(std::fs::read_to_string(ends.dir.join("here/notes.txt")).unwrap(), OLD, "the file that was said yes to was replaced by the far one");
    assert!(!ends.dir.join("elsewhere/notes.txt").exists(), "and the folder that was typed afterwards got nothing");
}

#[gpui_kit::test]
fn a_file_that_was_changed_there_while_the_question_stood_is_not_replaced(cx: &mut TestAppContext) {
    let ends = Ends::new("move-changed-there");
    let (_guard, sheet) = Sheet::open(cx, &[("studio", "me@studio")]);
    let _ssh = program_in_test(&ends.ssh);
    sheet.asks_to_send(cx, &ends, "studio");
    std::fs::write(ends.home("studio").join("inbox/notes.txt"), "another hand's edit\n").unwrap();
    sheet.presses(cx, "transfer-go-0");
    let stands = sheet.stands(cx).unwrap_or_default();
    assert!(stands.starts_with("failed with studio"), "{stands:?}");
    assert_eq!(ends.at("studio", "inbox/notes.txt").as_deref(), Some("another hand's edit\n"), "what a person wrote there in the meantime is kept");
    assert_eq!(ends.left_in("studio", "inbox"), ["notes.txt"], "and no half-written file is left beside it");
}

#[gpui_kit::test]
fn a_folder_that_was_swapped_for_another_while_the_question_stood_is_not_written_to(cx: &mut TestAppContext) {
    let ends = Ends::new("move-folder-swapped");
    let (_guard, sheet) = Sheet::open(cx, &[("studio", "me@studio")]);
    let _ssh = program_in_test(&ends.ssh);
    sheet.asks_to_send(cx, &ends, "studio");
    // `inbox` is a link to another folder now, and there is a file of the same name in it.
    let home = ends.home("studio");
    std::fs::rename(home.join("inbox"), home.join("inbox-before")).unwrap();
    std::fs::create_dir(home.join("elsewhere")).unwrap();
    std::fs::write(home.join("elsewhere/notes.txt"), "the other folder's file\n").unwrap();
    std::os::unix::fs::symlink(home.join("elsewhere"), home.join("inbox")).unwrap();
    sheet.presses(cx, "transfer-go-0");
    let stands = sheet.stands(cx).unwrap_or_default();
    assert!(stands.starts_with("failed with studio"), "{stands:?}");
    assert_eq!(ends.at("studio", "elsewhere/notes.txt").as_deref(), Some("the other folder's file\n"), "the folder that stands in its place is not written to");
    assert_eq!(ends.at("studio", "inbox-before/notes.txt").as_deref(), Some(OLD), "and neither is the one that was looked at");
    assert_eq!(ends.left_in("studio", "elsewhere"), ["notes.txt"]);
    assert_eq!(ends.left_in("studio", "inbox-before"), ["notes.txt"]);
}

#[gpui_kit::test]
fn a_host_that_now_answers_as_another_computer_is_turned_away_before_a_byte_is_written(cx: &mut TestAppContext) {
    let ends = Ends::new("move-answers-as-other");
    let (_guard, sheet) = Sheet::open(cx, &[("studio", "me@studio")]);
    let _ssh = program_in_test(&ends.ssh);
    sheet.asks_to_send(cx, &ends, "studio");
    // The same host, the same name in the file, and another machine behind it.
    ends.reaches("me@studio", "other");
    sheet.presses(cx, "transfer-go-0");
    let stands = sheet.stands(cx).unwrap_or_default();
    assert!(stands.starts_with("failed with studio"), "{stands:?}");
    assert_eq!(ends.puts(), ["me@studio put other"], "the attempt reached the wrong machine and was turned away there");
    assert_eq!(ends.left_in("other", "inbox"), Vec::<String>::new(), "which wrote nothing, not even a part of the file");
    assert_eq!(ends.at("studio", "inbox/notes.txt").as_deref(), Some(OLD));
}

#[gpui_kit::test]
fn a_connection_that_is_lost_at_the_yes_leaves_the_far_end_as_it_was_and_a_new_press_asks_again(cx: &mut TestAppContext) {
    let ends = Ends::new("move-lost-then-again");
    let (_guard, sheet) = Sheet::open(cx, &[("studio", "me@studio")]);
    let _ssh = program_in_test(&ends.ssh);
    sheet.asks_to_send(cx, &ends, "studio");
    ends.reaches("me@studio", "nowhere");
    sheet.presses(cx, "transfer-go-0");
    let stands = sheet.stands(cx).unwrap_or_default();
    assert!(stands.starts_with("failed with studio"), "{stands:?}");
    assert_eq!(ends.at("studio", "inbox/notes.txt").as_deref(), Some(OLD));
    assert!(!sheet.drawn(cx).has("transfer-go-0"), "a refused sheet has no `Go on`: the old question is not asked again");
    // The host answers from its own computer again: nothing is sent until the person asks, and what is sent is asked about afresh.
    ends.reaches_its_own("me@studio");
    let asked_before = ends.calls().len();
    assert_eq!(ends.puts().len(), 1, "no second attempt was made on its own");
    sheet.presses(cx, "send-file-0");
    let stands = sheet.stands(cx).unwrap_or_default();
    assert!(stands.starts_with("waits for a yes on studio"), "{stands:?}");
    assert!(ends.calls().len() > asked_before, "the far end was asked again before the question was put");
    sheet.presses(cx, "transfer-go-0");
    let stands = sheet.stands(cx).unwrap_or_default();
    assert!(stands.starts_with("done with studio"), "{stands:?}");
    assert_eq!(ends.at("studio", "inbox/notes.txt").as_deref(), Some(NEW));
    assert_eq!(ends.puts(), ["me@studio put nowhere", "me@studio put studio"]);
}

#[gpui_kit::test]
fn a_send_that_failed_and_is_pressed_again_after_the_computer_was_pointed_elsewhere_goes_only_to_the_new_one(cx: &mut TestAppContext) {
    let ends = Ends::new("move-retry-elsewhere");
    let (_guard, sheet) = Sheet::open(cx, &[("studio", "me@studio")]);
    let _ssh = program_in_test(&ends.ssh);
    sheet.asks_to_send(cx, &ends, "studio");
    ends.reaches("me@studio", "nowhere");
    sheet.presses(cx, "transfer-go-0");
    let stands = sheet.stands(cx).unwrap_or_default();
    assert!(stands.starts_with("failed with studio"), "{stands:?}");
    // The person points the name at the other computer and sends again.
    sheet.file_says(cx, &[("studio", "me@other")]);
    sheet.presses(cx, "send-file-0");
    let stands = sheet.stands(cx).unwrap_or_default();
    assert!(stands.starts_with("done with studio"), "the other computer has no such file, so nothing is asked: {stands:?}");
    assert_eq!(ends.puts(), ["me@studio put nowhere", "me@other put other"], "nothing went to the old target again");
    assert_eq!(ends.at("other", "inbox/notes.txt").as_deref(), Some(NEW));
    assert_eq!(ends.at("studio", "inbox/notes.txt").as_deref(), Some(OLD));
}

#[gpui_kit::test]
fn the_original_computer_put_back_is_asked_again_and_the_old_question_does_not_come_back(cx: &mut TestAppContext) {
    let ends = Ends::new("move-put-back");
    let (_guard, sheet) = Sheet::open(cx, &[("studio", "me@studio")]);
    let _ssh = program_in_test(&ends.ssh);
    sheet.asks_to_send(cx, &ends, "studio");
    sheet.file_says(cx, &[("studio", "me@other")]);
    if sheet.drawn(cx).has("transfer-go-0") {
        sheet.presses(cx, "transfer-go-0");
    }
    assert!(ends.puts().is_empty());
    // The file says the first host again: the old question is not asked again by that, and nothing moves by itself.
    sheet.file_says(cx, &[("studio", "me@studio")]);
    assert!(!sheet.drawn(cx).has("transfer-go-0"), "a question that was refused is not brought back by putting the Computer back");
    assert!(ends.puts().is_empty());
    // A press of `Send file` asks the far end again, and only then is there a yes to give.
    let asked_before = ends.calls().len();
    sheet.presses(cx, "send-file-0");
    let stands = sheet.stands(cx).unwrap_or_default();
    assert!(stands.starts_with("waits for a yes on studio"), "{stands:?}");
    assert!(ends.calls().len() > asked_before, "the far end was asked afresh");
    sheet.presses(cx, "transfer-go-0");
    let stands = sheet.stands(cx).unwrap_or_default();
    assert!(stands.starts_with("done with studio"), "{stands:?}");
    assert_eq!(ends.puts(), ["me@studio put studio"], "one file, to the computer that was asked");
    assert_eq!(ends.at("studio", "inbox/notes.txt").as_deref(), Some(NEW));
    assert_eq!(ends.at("other", "inbox/notes.txt"), None);
}

#[gpui_kit::test]
fn a_file_that_was_fetched_stays_where_it_is_when_its_computer_is_pointed_elsewhere(cx: &mut TestAppContext) {
    let ends = Ends::new("move-fetched-stays");
    std::fs::create_dir_all(ends.dir.join("got")).unwrap();
    let (_guard, sheet) = Sheet::open(cx, &[("studio", "me@studio")]);
    let _ssh = program_in_test(&ends.ssh);
    // The far file comes into a folder here that has none of that name: nothing is asked, and it comes at once.
    sheet.opens_files(cx, "studio", Computing::Fetch);
    sheet.fills(cx, &ends.dir.join("got").to_string_lossy(), "~/inbox/notes.txt");
    sheet.presses(cx, "fetch-file-0");
    let stands = sheet.stands(cx).unwrap_or_default();
    assert!(stands.starts_with("done with studio"), "{stands:?}");
    assert_eq!(std::fs::read_to_string(ends.dir.join("got/notes.txt")).unwrap(), OLD);
    // The name is pointed at the other computer: what was told of the file of the old one is not told under it, and the file, which is whole, is not touched.
    sheet.file_says(cx, &[("studio", "me@other")]);
    assert_eq!(sheet.stands(cx), None, "the words of what was done to the old computer are not said of the one that took its name");
    assert_eq!(std::fs::read_to_string(ends.dir.join("got/notes.txt")).unwrap(), OLD, "the file that came is as it came");
    let mut here: Vec<String> = std::fs::read_dir(ends.dir.join("got")).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    here.sort();
    assert_eq!(here, ["notes.txt"], "and nothing half-written is left beside it");
    let gets = ends.calls().into_iter().filter(|call| call.split(' ').nth(1) == Some("get")).count();
    assert_eq!(gets, 1, "the file was brought once: {:?}", ends.calls());
}
