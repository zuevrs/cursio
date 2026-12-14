//! Reveal and Open, RUN on a Windows: what the door does there (`open_on_windows`, the body of `open_told`) is done for real, with the one program that must not be run for real
//! stood in for. Explorer is started and its window is closed again; the program that shows a file as text (Notepad, one window for every file it is given) is a stand-in that
//! writes down what it was given; and what Windows would run when it opens it is a file that writes a marker when it runs, which is never written. What a person sees in a window
//! (the file selected in its row, the program that opens a `.txt`) is not here (`docs/WINDOWS.md`).

use super::*;
use crate::testkit::recorder::{RECORDER, given};
use crate::testkit::scratch::Scratch;
use crate::testkit::slack_for;
use std::time::{Duration, Instant};

/// A window of Explorer as the desktop lists it.
#[derive(Clone, Debug)]
struct Window {
    handle: isize,
    title: String,
    process: u32,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn EnumWindows(callback: unsafe extern "system" fn(isize, isize) -> i32, lparam: isize) -> i32;
    fn GetClassNameW(window: isize, text: *mut u16, most: i32) -> i32;
    fn GetWindowTextW(window: isize, text: *mut u16, most: i32) -> i32;
    fn GetWindowThreadProcessId(window: isize, process: *mut u32) -> u32;
    fn IsWindow(window: isize) -> i32;
    fn PostMessageW(hwnd: isize, message: u32, wparam: usize, lparam: isize) -> i32;
}

/// What `EnumWindows` asks for each window of the desktop: the ones of Explorer (class `CabinetWClass`) are put in the list that `into` is the address of.
unsafe extern "system" fn collect(window: isize, into: isize) -> i32 {
    let mut class = [0u16; 64];
    let mut title = [0u16; 512];
    let mut process = 0u32;
    // SAFETY: `into` is the address of the `Vec` that `explorer_windows` gave `EnumWindows`, which is alive until that call returns; the buffers are of the sizes that are said.
    let (list, class_len, title_len) = unsafe {
        let list = &mut *(into as *mut Vec<Window>);
        let class_len = GetClassNameW(window, class.as_mut_ptr(), class.len() as i32);
        let title_len = GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32);
        GetWindowThreadProcessId(window, &mut process);
        (list, class_len, title_len)
    };
    if String::from_utf16_lossy(&class[..class_len.max(0) as usize]) == "CabinetWClass" {
        list.push(Window { handle: window, title: String::from_utf16_lossy(&title[..title_len.max(0) as usize]), process });
    }
    1
}

/// The windows of Explorer that this desktop has now, whoever opened them.
fn explorer_windows() -> Vec<Window> {
    let mut list: Vec<Window> = Vec::new();
    // SAFETY: the callback reads the windows and pushes into `list`, which is alive for the whole call.
    unsafe { EnumWindows(collect, (&raw mut list) as isize) };
    list
}

/// The programs of Explorer that run now: the shell of a person's desktop is one, and so is what a desktop with no shell starts to hold a window.
fn explorer_programs() -> Vec<u32> {
    crate::procinfo::program_list().into_iter().filter(|(_, _, name)| name == "explorer").map(|(number, _, _)| number).collect()
}

/// Asks a window to close (`WM_CLOSE`) and waits until it is gone: false when it is not by the time that is allowed.
fn close(window: &Window) -> bool {
    // SAFETY: a message to a window of this desktop, which does nothing for one that is gone.
    unsafe { PostMessageW(window.handle, 0x0010, 0, 0) };
    let until = Instant::now() + slack_for(Duration::from_secs(15));
    while Instant::now() < until {
        // SAFETY: asks and nothing more.
        if unsafe { IsWindow(window.handle) } == 0 {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

/// What a run of Explorer leaves, and what takes it away. The windows that came after this was made are closed, and the program that held them is ended unless it was there before: a desktop
/// that has no shell of its own (the one that a test runs on in the background) has Explorer start a program to hold a window, and that program stays when the window is closed. The shell of a
/// person's own desktop was there before and is not touched.
struct Tidy {
    windows: Vec<isize>,
    programs: Vec<u32>,
    held_by: Vec<u32>,
}

impl Tidy {
    fn new() -> Tidy {
        Tidy { windows: explorer_windows().iter().map(|window| window.handle).collect(), programs: explorer_programs(), held_by: Vec::new() }
    }

    /// The windows of Explorer that have come since this was made, and the programs that hold them are noted.
    fn new_windows(&mut self) -> Vec<Window> {
        let came: Vec<Window> = explorer_windows().into_iter().filter(|window| !self.windows.contains(&window.handle)).collect();
        for window in &came {
            if !self.programs.contains(&window.process) && !self.held_by.contains(&window.process) {
                self.held_by.push(window.process);
            }
        }
        came
    }

    /// Closes what has come, and gives the windows that would not go.
    fn close_new(&mut self) -> Vec<Window> {
        self.new_windows().into_iter().filter(|window| !close(window)).collect()
    }
}

impl Drop for Tidy {
    fn drop(&mut self) {
        self.close_new();
        for program in &self.held_by {
            let _ = crate::os_process::kill_hard(*program as i32);
        }
    }
}

/// Starts what the door does for `path` and waits for the window of Explorer that has `leaf` in its title: that title, or the words that say what came instead (a window of the Desktop or of
/// Documents is what Explorer opens for a path that it does not read).
fn shown(tidy: &mut Tidy, path: &Path, how: Open, leaf: &str) -> Result<String, String> {
    // The windows of the cases before this one stay open until the end: they are not what this one asked for.
    let there: Vec<isize> = tidy.new_windows().iter().map(|window| window.handle).collect();
    open_on_windows(path, how)?;
    let until = Instant::now() + slack_for(Duration::from_secs(30));
    let mut first_seen: Option<Instant> = None;
    loop {
        let came: Vec<Window> = tidy.new_windows().into_iter().filter(|window| !there.contains(&window.handle)).collect();
        if let Some(window) = came.iter().find(|window| window.title.contains(leaf)) {
            return Ok(window.title.clone());
        }
        if !came.is_empty() {
            let since = *first_seen.get_or_insert_with(Instant::now);
            if since.elapsed() > slack_for(Duration::from_secs(8)) {
                let titles: Vec<&str> = came.iter().map(|window| window.title.as_str()).collect();
                return Err(format!("a window of Explorer came, and it is not the place of {leaf:?}: {titles:?}"));
            }
        }
        if Instant::now() > until {
            return Err(format!("no window of Explorer with {leaf:?} in its title came"));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// The units of UTF-16 that a path is, which is what Explorer counts of it.
fn units(path: &Path) -> usize {
    path.as_os_str().to_string_lossy().encode_utf16().count()
}

/// A folder of more than 259 units in a folder of the test's own, made with `\\?\` in front (the disk takes that), and the file in it: the path that a door is given is the plain one.
fn long_file(root: &Path) -> PathBuf {
    let mut folder = root.join("long");
    let mut count = 0;
    while units(&folder.join("f.txt")) < 275 {
        folder.push(format!("level-{count:02}-{}", "x".repeat(20)));
        count += 1;
    }
    let made = PathBuf::from(format!(r"\\?\{}", folder.display()));
    std::fs::create_dir_all(&made).expect("a folder of more than 259 units is made with the `\\\\?\\` form");
    std::fs::write(made.join("f.txt"), "x\n").unwrap();
    folder.join("f.txt")
}

#[test]
fn reveal_and_open_start_explorer_for_real_and_it_shows_the_place_that_was_asked() {
    let scratch = Scratch::new("explorer-real");
    let root = scratch.create();
    let mut tidy = Tidy::new();
    let marker = root.join("ran.txt");
    // A file of a kind that Windows runs, that writes a marker when it runs: Explorer is asked to show it selected, which must not run it.
    let script = format!("@echo off\r\necho ran> \"{}\"\r\n", marker.display());
    let mut said: Vec<String> = Vec::new();
    let mut ask = |tidy: &mut Tidy, label: &str, path: &Path, how: Open, leaf: &str| match shown(tidy, path, how, leaf) {
        Ok(title) => eprintln!("{label}: Explorer opened {title:?}"),
        Err(why) => said.push(format!("{label}: {why}")),
    };
    // 1: names with a space, an ampersand and a Russian letter in them (the folder is the one that is named in the window).
    let folder = root.join("shown \u{43f} & b");
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("go & run.cmd");
    std::fs::write(&file, script).unwrap();
    ask(&mut tidy, "a file of a kind that runs, in a folder with a space, an ampersand and a Russian letter", &file, Open::Show, "shown \u{43f} & b");
    // 2: a comma and no space: Explorer reads a comma as it reads a space unless the path is in quotes.
    let folder = root.join("comma,only");
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("x.txt");
    std::fs::write(&file, "x\n").unwrap();
    ask(&mut tidy, "a file in a folder with a comma and no space", &file, Open::Show, "comma,only");
    ask(&mut tidy, "that folder, opened", &folder, Open::Default, "comma,only");
    // 3: a folder with parentheses, a bracket and an umlaut, opened by Open.
    let folder = root.join("opened \u{fc} (1) [x]");
    std::fs::create_dir_all(&folder).unwrap();
    ask(&mut tidy, "a folder with parentheses, a bracket and an umlaut, opened", &folder, Open::Default, "opened \u{fc} (1) [x]");
    // 4: a path of more than 259 units, which Explorer does not read: the last folder above it that it reads is what is shown.
    let long = long_file(root);
    assert!(units(&long) > 259, "{}", units(&long));
    let reads = long.ancestors().skip(1).find(|above| units(above) <= 259).expect("the root of the disk is short");
    let leaf = reads.file_name().expect("a folder with a name").to_string_lossy().into_owned();
    ask(&mut tidy, "a file at more than 259 units", &long, Open::Show, &leaf);
    let stuck = tidy.close_new();
    assert!(stuck.is_empty(), "windows of Explorer that would not close: {stuck:?}");
    assert!(!marker.exists(), "showing a file selected ran it");
    assert!(said.is_empty(), "{}", said.join("\n"));
}

#[test]
fn what_windows_would_run_is_given_to_the_program_for_text_and_never_run() {
    let scratch = Scratch::new("open-text");
    let root = scratch.create();
    let stand_in = root.join("text editor");
    std::fs::create_dir_all(&stand_in).unwrap();
    std::fs::write(stand_in.join("notepad.cmd"), RECORDER).unwrap();
    let files = root.join("files & \u{43f}");
    std::fs::create_dir_all(&files).unwrap();
    let marker = files.join("ran.txt");
    let batch = format!("@echo off\r\necho ran> \"{}\"\r\n", marker.display());
    let shell = format!("Set-Content -Path '{}' -Value ran\r\n", marker.display());
    for (name, body) in [
        ("go.cmd", batch.as_str()),
        ("setup.bat", batch.as_str()),
        ("run.ps1", shell.as_str()),
        ("tool.lnk", "not a shortcut\r\n"),
        ("tool.exe", "not a program\r\n"),
        ("a b & \u{44f}.vbs", "not a script\r\n"),
        ("SETUP.EXE", "not a program\r\n"),
    ] {
        std::fs::write(files.join(name), body).unwrap();
    }
    crate::testkit::os_exec::with_text_editor(stand_in.join("notepad.cmd"), || {
        for name in ["go.cmd", "setup.bat", "run.ps1", "tool.lnk", "tool.exe", "a b & \u{44f}.vbs", "SETUP.EXE"] {
            let path = files.join(name);
            for how in [Open::Default, Open::Text] {
                open_on_windows(&path, how).unwrap_or_else(|why| panic!("{name} {how:?}: {why}"));
                let came = given(&stand_in).unwrap_or_else(|| panic!("{name} {how:?}: the program for text was not started"));
                assert_eq!(came, vec![path.display().to_string()], "{name} {how:?}: given to the program for text, whole, and as it is");
            }
        }
    });
    std::thread::sleep(Duration::from_millis(500));
    assert!(!marker.exists(), "a file that Windows runs was run when it was opened");
}

#[test]
fn a_text_file_is_left_to_the_program_that_windows_has_for_it_and_explorer_is_asked_by_its_own_path() {
    let scratch = Scratch::new("open-default");
    let root = scratch.create();
    let note = root.join("my notes & \u{43f}.txt");
    std::fs::write(&note, "x\n").unwrap();
    let (program, arguments) = windows_door(&note, Open::Default);
    assert_eq!(program, WindowsProgram::Explorer, "Explorer opens it by the program that Windows has for its kind");
    assert_eq!(arguments, vec![std::ffi::OsString::from(note.display().to_string())]);
    let explorer = windows_program(WindowsProgram::Explorer).expect("Explorer is found");
    assert!(explorer.is_absolute() && explorer.is_file(), "the program that is started is Explorer of this Windows, by its whole path: {}", explorer.display());
}
