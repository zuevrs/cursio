//! An update of Windows against a STAND-IN release, case by case: a feed and a zip on this computer's own address, the REAL `curl` and `tar` of the system, and stand-in programs that the compiler of the
//! tests builds and that say which version and which language they are (`--version`, `--wire`), asked by the program's own `says::ask`. Each odd case is told in what the card says (the words that go after
//! `The update stopped:`) and in what is left on the disk, which is the part of an update that a person meets and that no step shows alone: a sum that is wrong, a zip that is cut, names that leave their
//! folder, a file that a program holds, a folder that cannot be written, a second copy of a build that runs. A disk that is full cannot be made here: what it says is read in `unzip` and `download`.

#![cfg(windows)]

use super::beside::{Checked, check, install_around, put_beside, start, switch};
use super::read_only_tests::Denied;
use super::says::{self, Language};
use super::zip_tests::{release, write_zip};
use super::{CURRENT, EXE, Install, PREVIOUS, STAGE, STUB};
use crate::i18n::{Lang, forced::speak};
use crate::testkit::release_server::{ReleaseServer, Served, system_curl};
use crate::testkit::scratch::fresh;
use crate::testkit::stage_windows::{built, system_program};
use crate::update_check::download::{Failure, Outcome, Tools, asset_name, fetch, file_url, stopped_shown, updates_dir};
use std::os::windows::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// Whether the words have a letter of the Russian alphabet in them.
fn in_russian(words: &str) -> bool {
    words.chars().any(|letter| matches!(letter, '\u{410}'..='\u{44f}' | '\u{401}' | '\u{451}'))
}

const REPO: &str = "cursio-dev/cursio";
const RUNNING: &str = "9.0.1";
const NEW: &str = "9.0.2";
const TAG: &str = "v9.0.2";
/// The two programs for Linux computers that `release/windows/package.ps1` puts in the folder `remote` of every build.
const LINUX_PROGRAMS: [&str; 2] = ["cursio-linux-x86_64", "cursio-linux-aarch64"];

/// The text of a program that says which version it is, as `cursio` does, which language it speaks, and that sleeps ten minutes when it is told `--sleep` (a copy of a build that runs).
fn source(version: &str, wire: u32) -> String {
    format!(
        "fn main() {{\n    match std::env::args().nth(1).as_deref() {{\n        Some(\"--version\") => println!(\"cursio {version}\"),\n        Some(\"--wire\") => println!(\"{wire}\"),\n        Some(\"--sleep\") => std::thread::sleep(std::time::Duration::from_secs(600)),\n        _ => {{}}\n    }}\n}}\n"
    )
}

/// The stand-in build `version` that speaks `wire`, as `cursio.exe` in `folder`. The compiler takes the name of the program for the name of its crate, which holds no dot.
fn stand_in(folder: &Path, version: &str, wire: u32) -> PathBuf {
    built(folder, EXE, &format!("stand-in-cursio-{}-{wire}", version.replace('.', "_")), &source(version, wire)).expect("a compiler to build the stand-in with")
}

/// A copy of a build that runs: ended when it goes out of scope.
struct Runs(Child);

impl Runs {
    fn of(exe: &Path) -> Runs {
        Runs(Command::new(exe).arg("--sleep").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().expect("the stand-in starts"))
    }
}

impl Drop for Runs {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A computer with a build that runs and is current, the small program beside the folders, and the folder of Cursio's own where downloads go.
struct Computer {
    world: PathBuf,
    root: PathBuf,
    data: PathBuf,
    install: Install,
}

impl Computer {
    fn new(name: &str) -> Computer {
        Computer::in_profile(name, "")
    }

    /// The same, with the builds and Cursio's own folder under a folder of the person's profile that has this name (none: straight under the folder of the test).
    fn in_profile(name: &str, profile: &str) -> Computer {
        let world = fresh(name);
        let base = if profile.is_empty() { world.clone() } else { world.join(profile) };
        let root = base.join("Programs").join("Cursio");
        stand_in(&root.join(RUNNING), RUNNING, crate::wire::VERSION);
        std::fs::write(root.join(CURRENT), format!("{RUNNING}\r\n")).unwrap();
        std::fs::copy(system_program("whoami.exe"), root.join(STUB)).expect("a small program to stand beside the builds");
        let install = install_around(&root.join(RUNNING).join(EXE)).expect("a program in <root>\\<build>\\cursio.exe has an install");
        Computer { data: base.join("data"), world, root, install }
    }

    fn running(&self) -> PathBuf {
        self.root.join(RUNNING).join(EXE)
    }

    /// Every file and folder under `dir`, by its path from `dir` with a slash, a folder with one more at its end, in order.
    fn tree(&self, dir: &Path) -> Vec<String> {
        fn walk(dir: &Path, from: &Path, found: &mut Vec<String>) {
            let Ok(entries) = std::fs::read_dir(dir) else { return };
            for entry in entries.flatten() {
                let path = entry.path();
                let name = path.strip_prefix(from).unwrap().to_string_lossy().replace('\\', "/");
                if path.is_dir() {
                    found.push(format!("{name}/"));
                    walk(&path, from, found);
                } else {
                    found.push(name);
                }
            }
        }
        let mut found = Vec::new();
        walk(dir, dir, &mut found);
        found.sort();
        found
    }
}

/// The release of `NEW`: its zip, as the bytes served, and its sum, as `sum_of` says them (the bytes of the zip, or others).
fn serve(zip: &[u8], sum_of: &[u8]) -> ReleaseServer {
    let name = asset_name(NEW);
    let line = format!("{}  {name}\n", crate::sha256::hex(sum_of)).into_bytes();
    ReleaseServer::serving(vec![(file_url("", REPO, TAG, &name), vec![Served::Whole(zip.to_vec())]), (file_url("", REPO, TAG, &format!("{name}.sha256")), vec![Served::Whole(line)])])
}

/// The zip of a release whose program is the stand-in of `NEW` that speaks `wire`, plus whatever `more` adds.
fn zip_of_release(world: &Path, wire: u32, more: &[(&str, &[u8])]) -> Vec<u8> {
    let program = std::fs::read(stand_in(&world.join("made"), NEW, wire)).unwrap();
    let mut entries = release(NEW, &program);
    entries.extend(more.iter().map(|(name, data)| (name.to_string(), data.to_vec())));
    std::fs::read(write_zip(world, "made.zip", &entries)).unwrap()
}

/// What a press of `Update` came to: where it stopped, in the words that follow `The update stopped:`, or what the new build said when it was asked.
#[derive(Debug, PartialEq)]
enum Pressed {
    Stopped(String),
    Ready(Checked),
}

/// A press of `Update` by the calls that the window makes, in its order: the file from the feed, the zip opened beside the build that runs, the new build asked who it is.
fn press(computer: &Computer, server: &ReleaseServer) -> Pressed {
    let curl = system_curl();
    let file = match fetch(&Tools::stand_in(curl.as_os_str(), &server.origin()), REPO, NEW, &computer.data) {
        Outcome::Whole(file) | Outcome::Had(file) => file,
        Outcome::Failed(failure) => return Pressed::Stopped(stopped_shown(&failure.words())),
        Outcome::Busy => return Pressed::Stopped("another window is fetching it".to_string()),
    };
    if let Err(words) = put_beside(&computer.install, NEW, &file) {
        return Pressed::Stopped(words);
    }
    match check(&computer.install, NEW, crate::wire::VERSION, says::ask) {
        Ok(checked) => Pressed::Ready(checked),
        Err(words) => Pressed::Stopped(words),
    }
}

/// What the card says of a press, and what is left on the disk, for the table that the hunt reads (`cargo test ... -- --nocapture`).
fn tell(case: &str, computer: &Computer, pressed: &Pressed) {
    println!("MATRIX|{case}|card: {pressed:?}|root: {:?}|data: {:?}", computer.tree(&computer.root), computer.tree(&computer.data));
}

fn expected_ready() -> Pressed {
    Pressed::Ready(Checked { version: NEW.to_string(), language: Language::Same })
}

/// The root of a computer where nothing came in: the build that runs with its program, the pointer, and the small program.
fn untouched() -> Vec<String> {
    vec![format!("{RUNNING}/"), format!("{RUNNING}/{EXE}"), CURRENT.to_string(), STUB.to_string()]
}

#[test]
fn a_good_release_comes_from_the_feed_to_a_new_build_that_is_asked_and_made_current_and_started_while_the_old_build_stays() {
    let computer = Computer::new("stand-in-good");
    let zip = zip_of_release(&computer.world, crate::wire::VERSION, &[]);
    let server = serve(&zip, &zip);
    let pressed = press(&computer, &server);
    tell("good", &computer, &pressed);
    assert_eq!(pressed, expected_ready());
    assert_eq!(computer.install.current().as_deref(), Some(RUNNING), "nothing is current until the person presses Restart");
    let old = std::fs::read(computer.running()).unwrap();

    switch(&computer.install, NEW).unwrap();
    start(&computer.install).unwrap();
    assert_eq!((computer.install.current().as_deref(), computer.install.previous().as_deref()), (Some(NEW), Some(RUNNING)));
    assert_eq!(std::fs::read(computer.running()).unwrap(), old, "the folder of the build that ran is as it was");
    let mut root = computer.tree(&computer.root);
    root.retain(|name| !name.starts_with(&format!("{RUNNING}/")) || name == &format!("{RUNNING}/"));
    let mut want: Vec<String> = [".kept", "LICENSE", "NOTICES.md", "THIRD-PARTY-LICENSES.txt", EXE].iter().map(|name| format!("{NEW}/{name}")).collect();
    want.extend([format!("{NEW}/"), format!("{RUNNING}/"), CURRENT.to_string(), PREVIOUS.to_string(), STUB.to_string()]);
    want.sort();
    assert_eq!(root, want, "the new build, its pointers and nothing else");
    assert!(computer.tree(&computer.world).iter().all(|name| !name.contains(STAGE)), "no folder of a try is left");
}

#[test]
fn a_sum_that_is_not_the_zips_stops_the_press_at_the_download_and_leaves_nothing_on_the_disk() {
    let computer = Computer::new("stand-in-bad-sum");
    let zip = zip_of_release(&computer.world, crate::wire::VERSION, &[]);
    let server = serve(&zip, b"the bytes of another file");
    let pressed = press(&computer, &server);
    tell("bad hash", &computer, &pressed);
    assert_eq!(pressed, Pressed::Stopped(Failure::Sum.shown()));
    assert_eq!(computer.tree(&computer.root), untouched());
    assert!(computer.tree(&updates_dir(&computer.data).join(TAG)).is_empty(), "the file that did not match is removed");
}

#[test]
fn a_zip_that_is_cut_once_on_the_road_is_gone_on_with_from_its_part_and_the_press_comes_to_a_build_that_is_ready() {
    let computer = Computer::new("stand-in-cut-once");
    let zip = zip_of_release(&computer.world, crate::wire::VERSION, &[]);
    let name = asset_name(NEW);
    let line = format!("{}  {name}\n", crate::sha256::hex(&zip)).into_bytes();
    let server = ReleaseServer::serving(vec![
        (file_url("", REPO, TAG, &name), vec![Served::Drops { body: zip.clone(), after: zip.len() / 3 }, Served::Whole(zip.clone())]),
        (file_url("", REPO, TAG, &format!("{name}.sha256")), vec![Served::Whole(line)]),
    ]);
    let pressed = press(&computer, &server);
    tell("cut once on the road", &computer, &pressed);
    assert_eq!(pressed, expected_ready());
    let ranges = server.ranges();
    assert!(ranges.len() == 1 && ranges[0].1 > 0, "the second request went on from where the first part ended: {ranges:?}");
    assert_eq!(computer.tree(&updates_dir(&computer.data).join(TAG)), [name.clone(), format!("{name}.sha256")], "the zip and its sum, and no `.part`");
}

#[test]
fn a_zip_that_is_cut_on_the_road_ends_the_press_after_its_tries_and_leaves_nothing_on_the_disk() {
    let computer = Computer::new("stand-in-cut-road");
    let zip = zip_of_release(&computer.world, crate::wire::VERSION, &[]);
    let name = asset_name(NEW);
    let line = format!("{}  {name}\n", crate::sha256::hex(&zip)).into_bytes();
    // Every request brings a tenth of the zip and ends, so the first request and the three that go on from the part are not enough: with a third each, the third resume would bring the rest.
    let server = ReleaseServer::serving(vec![
        (file_url("", REPO, TAG, &name), vec![Served::Drops { body: zip.clone(), after: zip.len() / 10 }]),
        (file_url("", REPO, TAG, &format!("{name}.sha256")), vec![Served::Whole(line)]),
    ]);
    let pressed = press(&computer, &server);
    tell("cut on the road", &computer, &pressed);
    assert!(matches!(&pressed, Pressed::Stopped(words) if !words.is_empty()), "{pressed:?}");
    assert_eq!(computer.tree(&computer.root), untouched());
    assert!(computer.tree(&updates_dir(&computer.data).join(TAG)).is_empty(), "no half file stays");
}

#[test]
fn a_zip_that_was_published_cut_with_the_sum_of_the_cut_stops_the_press_at_the_opening_and_leaves_no_build() {
    let computer = Computer::new("stand-in-cut-published");
    let zip = zip_of_release(&computer.world, crate::wire::VERSION, &[]);
    let cut = &zip[..zip.len() / 2];
    let server = serve(cut, cut);
    let pressed = press(&computer, &server);
    tell("cut and hashed", &computer, &pressed);
    let Pressed::Stopped(words) = &pressed else { panic!("a cut zip was opened: {pressed:?}") };
    assert!(words.contains("zip"), "{words}");
    assert_eq!(computer.tree(&computer.root), untouched(), "no folder of a build and no folder of the try");
    let kept = computer.tree(&updates_dir(&computer.data).join(TAG));
    assert_eq!(kept, [asset_name(NEW), format!("{}.sha256", asset_name(NEW))], "the file is whole by its sum, and stays: a press again meets the same words");
}

#[test]
fn a_zip_whose_names_leave_their_folder_is_refused_whole_and_writes_nothing_anywhere() {
    for (at, hostile) in ["../evil.txt", "9.0.2/../../evil.txt", "C:/evil.txt", "/evil.txt", "9.0.2/cursio.exe:stream", "9.0.2\\..\\..\\evil.txt"].into_iter().enumerate() {
        let computer = Computer::new(&format!("stand-in-slip-{at}"));
        let zip = zip_of_release(&computer.world, crate::wire::VERSION, &[(hostile, b"hostile")]);
        let server = serve(&zip, &zip);
        let before = computer.tree(&computer.world);
        let pressed = press(&computer, &server);
        tell(&format!("zip-slip {hostile}"), &computer, &pressed);
        let Pressed::Stopped(words) = &pressed else { panic!("{hostile}: {pressed:?}") };
        assert!(words.starts_with("the zip has"), "{hostile}: {words}");
        assert_eq!(computer.tree(&computer.root), untouched(), "{hostile}: nothing came into the folders of the builds");
        let after = computer.tree(&computer.world);
        assert!(after.iter().all(|name| !name.ends_with("evil.txt")), "{hostile}: {after:?}");
        let new: Vec<_> = after.iter().filter(|name| !before.contains(name)).collect();
        assert!(new.iter().all(|name| name.starts_with("data/")), "{hostile}: only the download came in: {new:?}");
    }
}

#[test]
fn a_pointer_that_a_program_holds_open_is_not_replaced_and_the_press_says_so_and_leaves_the_old_build_current() {
    let computer = Computer::new("stand-in-held-pointer");
    let zip = zip_of_release(&computer.world, crate::wire::VERSION, &[]);
    let server = serve(&zip, &zip);
    assert_eq!(press(&computer, &server), expected_ready());
    // A program that reads the file and lets nobody remove or replace it.
    let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(computer.root.join(CURRENT)).unwrap();
    let began = Instant::now();
    let said = switch(&computer.install, NEW);
    println!("MATRIX|held pointer|card: {said:?}|after {:?}|root: {:?}", began.elapsed(), computer.tree(&computer.root));
    let words = said.expect_err("a pointer that is held is not replaced");
    assert_eq!(words, "another program holds it, or it is read-only, and it did not let go for a second");
    assert_eq!(computer.install.current().as_deref(), Some(RUNNING), "the next start is the build that ran");
    {
        let _speaking = speak(Lang::Ru);
        let russian = switch(&computer.install, NEW).expect_err("the pointer is held still");
        assert!(in_russian(&russian), "the card of a pointer that is held is English in a Russian window: {russian}");
    }
    drop(held);
    switch(&computer.install, NEW).expect("once the program lets go, the same press goes through");
    assert_eq!(computer.install.current().as_deref(), Some(NEW));
}

/// A pointer that carries the read-only mark (a person's tool, or a copy of the folder from a disc) is refused at once, as no wait mends it.
#[test]
fn a_pointer_marked_read_only_is_not_replaced_and_the_press_says_so_without_waiting_and_in_the_language_of_the_window() {
    let computer = Computer::new("stand-in-read-only-pointer");
    let zip = zip_of_release(&computer.world, crate::wire::VERSION, &[]);
    let server = serve(&zip, &zip);
    assert_eq!(press(&computer, &server), expected_ready());
    let pointer = computer.root.join(CURRENT);
    let mark = |on: bool| {
        let mut permissions = std::fs::metadata(&pointer).unwrap().permissions();
        permissions.set_readonly(on);
        std::fs::set_permissions(&pointer, permissions).unwrap();
    };
    mark(true);
    let began = Instant::now();
    let said = switch(&computer.install, NEW);
    let waited = began.elapsed();
    println!("MATRIX|read-only pointer|card: {said:?}|after {waited:?}");
    let english = said.expect_err("a pointer that is read-only is not replaced");
    assert_eq!(english, "it is marked read-only");
    assert!(waited < crate::testkit::slack_for(Duration::from_millis(900)), "nothing is waited for: {waited:?}");
    let russian = {
        let _speaking = speak(Lang::Ru);
        switch(&computer.install, NEW).expect_err("the pointer is read-only still")
    };
    mark(false);
    assert!(in_russian(&russian), "the card of a read-only pointer is English in a Russian window: {russian}");
    assert_eq!(computer.install.current().as_deref(), Some(RUNNING), "the next start is the build that ran");
    switch(&computer.install, NEW).expect("once the mark is off, the same press goes through");
}

/// A zip made as `release/windows/package.ps1` makes it, by the same calls of .NET: deflated, one entry for each file with its name written with `/`, and none for a folder. The zips of the other
/// tests are written by hand and are stored, and the `tar` of the system has to read what the producer of a release writes, and write out what it deflated.
fn zip_by_the_script(world: &Path, entries: &[(String, Vec<u8>)]) -> Vec<u8> {
    let files = world.join("script-files");
    std::fs::create_dir_all(&files).unwrap();
    let mut index = String::new();
    for (at, (name, data)) in entries.iter().enumerate() {
        let file = files.join(format!("file{at}"));
        std::fs::write(&file, data).unwrap();
        index.push_str(&format!("{name}\t{}\n", file.display()));
    }
    let (index_file, zip) = (world.join("script-index.txt"), world.join("by-the-script.zip"));
    std::fs::write(&index_file, index).unwrap();
    // The places go in the environment of the helper and never in its text, as the repository's other PowerShell helper has them.
    let script = "$ErrorActionPreference = 'Stop'; Add-Type -AssemblyName System.IO.Compression; \
         $stream = [IO.File]::Open($env:CURSIO_TEST_ZIP, [IO.FileMode]::Create); \
         $archive = New-Object IO.Compression.ZipArchive -ArgumentList $stream, ([IO.Compression.ZipArchiveMode]::Create); \
         foreach ($line in [IO.File]::ReadAllLines($env:CURSIO_TEST_INDEX)) { \
         $name, $file = $line -split [char]9, 2; \
         $made = $archive.CreateEntry($name, [IO.Compression.CompressionLevel]::Optimal); \
         $bytes = [IO.File]::ReadAllBytes($file); \
         $out = $made.Open(); $out.Write($bytes, 0, $bytes.Length); $out.Dispose() }; \
         $archive.Dispose(); $stream.Dispose()";
    let done = crate::os_exec::command(system_program(r"WindowsPowerShell\v1.0\powershell.exe"))
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env("CURSIO_TEST_ZIP", &zip)
        .env("CURSIO_TEST_INDEX", &index_file)
        .stdin(Stdio::null())
        .output()
        .expect("the PowerShell of the system starts");
    assert!(done.status.success(), "the zip was not made: {}", String::from_utf8_lossy(&done.stderr));
    std::fs::read(zip).unwrap()
}

#[test]
fn a_zip_made_the_way_the_package_script_makes_it_is_read_and_written_out_by_the_real_tar_and_the_build_is_asked_like_any_other() {
    let computer = Computer::new("stand-in-script-zip");
    let program = {
        // The stand-in with a long tail that deflates to almost nothing: the bytes that come out must be the bytes that went in.
        let mut program = std::fs::read(stand_in(&computer.world.join("made"), NEW, crate::wire::VERSION)).unwrap();
        program.extend(std::iter::repeat_n(b'x', 3 << 20));
        program
    };
    let mut entries = release(NEW, &program);
    // What package.ps1 puts in the folder of every build besides the program and the licences: the two programs for Linux computers, in a folder one level down, which the update takes with the rest.
    for name in LINUX_PROGRAMS {
        entries.push((format!("{NEW}/remote/{name}"), format!("elf {name}").into_bytes()));
    }
    let zip = zip_by_the_script(&computer.world, &entries);
    assert!(zip.len() < program.len() / 4, "the zip is deflated: {} bytes of {}", zip.len(), program.len());
    let listed = super::unzip::names_of(&computer.world.join("by-the-script.zip")).unwrap();
    let mut named: Vec<String> = entries.iter().map(|(name, _)| name.clone()).collect();
    named.sort();
    let mut listed_sorted = listed.clone();
    listed_sorted.sort();
    assert_eq!(listed_sorted, named, "tar lists what the script wrote, with no folder and no backslash");
    let server = serve(&zip, &zip);
    let pressed = press(&computer, &server);
    tell("zip made by the script", &computer, &pressed);
    assert_eq!(pressed, expected_ready());
    assert_eq!(std::fs::read(computer.install.exe(NEW).unwrap()).unwrap(), program, "what was deflated is written out as it was");
    let folder = computer.install.exe(NEW).unwrap().parent().unwrap().to_path_buf();
    for name in LINUX_PROGRAMS {
        assert_eq!(std::fs::read(folder.join("remote").join(name)).unwrap(), format!("elf {name}").into_bytes(), "the folder one level down comes with the build");
    }
    assert!(computer.tree(&computer.world).iter().all(|name| !name.contains(STAGE)), "no folder of a try is left");
}

#[test]
fn a_folder_of_the_builds_that_nobody_may_write_to_is_no_install_that_updates_itself_and_a_press_that_met_it_says_so() {
    let computer = Computer::new("stand-in-read-only");
    let zip = zip_of_release(&computer.world, crate::wire::VERSION, &[]);
    let server = serve(&zip, &zip);
    let _denied = Denied::add_in(&computer.root);
    let pressed = press(&computer, &server);
    tell("read-only folder", &computer, &pressed);
    let Pressed::Stopped(words) = &pressed else { panic!("a folder that cannot be written to took a build: {pressed:?}") };
    assert_eq!(words, &crate::io_words::why(&std::io::Error::from(std::io::ErrorKind::PermissionDenied)));
    assert_eq!(computer.tree(&computer.root), untouched());
    // A window that starts there is told no install, so its card opens the page and offers no press that fails after the download.
    assert!(!computer.install.takes_a_build(), "an install that cannot take a folder beside its builds does not update itself");
}

#[test]
fn a_second_copy_of_the_new_build_that_runs_is_not_written_over_and_a_second_copy_of_the_old_one_does_not_stop_the_switch() {
    let computer = Computer::new("stand-in-second-copy");
    let zip = zip_of_release(&computer.world, crate::wire::VERSION, &[]);
    let server = serve(&zip, &zip);
    assert_eq!(press(&computer, &server), expected_ready());
    let (old, new) = (Runs::of(&computer.running()), Runs::of(&computer.install.exe(NEW).unwrap()));
    // The press again, with the new build running from its folder: it is the folder that is there, and it answers.
    let pressed = press(&computer, &server);
    tell("a copy of the new build runs", &computer, &pressed);
    assert_eq!(pressed, expected_ready());
    let applied = switch(&computer.install, NEW).unwrap();
    assert!(applied.removed.is_empty() && applied.kept_in_use.is_empty(), "{applied:?}");
    assert_eq!((computer.install.current().as_deref(), computer.install.previous().as_deref()), (Some(NEW), Some(RUNNING)));
    drop((old, new));
}

#[test]
fn a_profile_with_a_russian_name_takes_an_update_as_any_other_does_and_says_what_tar_said_of_its_folders_in_their_letters() {
    let name = "\u{418}\u{432}\u{430}\u{43d}";
    let computer = Computer::in_profile("stand-in-russian-profile", name);
    assert!(computer.root.to_string_lossy().contains(name), "the builds are in the folder of that profile");
    let zip = zip_of_release(&computer.world, crate::wire::VERSION, &[]);
    let server = serve(&zip, &zip);
    let pressed = press(&computer, &server);
    tell("russian profile, good", &computer, &pressed);
    assert_eq!(pressed, expected_ready());
    switch(&computer.install, NEW).unwrap();
    start(&computer.install).unwrap();
    assert_eq!((computer.install.current().as_deref(), computer.install.previous().as_deref()), (Some(NEW), Some(RUNNING)));
    // A zip that is not there, in the folder of that profile: what `tar` says of it names the folder, in the page of this computer, and the card has its letters.
    let missing = updates_dir(&computer.data).join(TAG).join("gone.zip");
    let said = put_beside(&computer.install, "9.0.3", &missing).unwrap_err();
    println!("MATRIX|russian profile, zip not there|card: {said:?}");
    assert!(said.starts_with("tar could not read the zip: "), "{said}");
    assert!(!said.contains('\u{fffd}'), "no letter of the name of the folder is lost: {said}");
}