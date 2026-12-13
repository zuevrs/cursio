//! The Recycle Bin of the PC that runs the tests, for real. `recycle` (the call that the bin on the row of a custom look makes) is given a file that the test made in a folder of its own;
//! the bin is then asked, from a PowerShell program, whether the file is in it (`Shell.Application`, the folder `NameSpace(10)`, which is the bin); the shell's own restore puts the file
//! back, and its bytes are read. The file is the test's and goes back to the place it came from, and the folder is taken away for good (`std::fs`, never the bin), so the bin of the person
//! who runs this is as it was. A test that fails in the middle puts back what it left in the bin (`Tidy`).
//!
//! What stays for a person is what a window shows: the look gone from the picker, and the file in the window of the Recycle Bin. A drive that has no bin (a stick, a share) is tried
//! where the PC has one, and said to be skipped where it has none.

use super::recycle;
use crate::testkit::scratch::Scratch;
use crate::testkit::slack_for;
use std::os::windows::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Windows PowerShell, which every Windows has, by its whole path.
fn powershell_exe() -> PathBuf {
    let root = std::env::var_os("SystemRoot").or_else(|| std::env::var_os("windir")).unwrap_or_else(|| "C:\\Windows".into());
    Path::new(&root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe")
}

/// Asks the bin which of its items came from the folder whose last name is `Leaf` (`System.Recycle.DeletedFrom`), one line each, and with `Verb` `restore` puts each back by the verb that
/// the window of the bin has (`undelete`). The line of an item is `ITEM|name|path in the bin|where it came from`; the last line is `END`.
const BIN_SCRIPT: &str = r"param([string]$Leaf, [string]$Verb)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$bin = (New-Object -ComObject Shell.Application).NameSpace(10)
foreach ($item in $bin.Items()) {
    $from = [string]$item.ExtendedProperty('System.Recycle.DeletedFrom')
    if ($from.TrimEnd('\').EndsWith('\' + $Leaf, [StringComparison]::OrdinalIgnoreCase)) {
        'ITEM|' + $item.Name + '|' + $item.Path + '|' + $from
        if ($Verb -eq 'restore') { $item.InvokeVerb('undelete') }
    }
}
'END'
";

/// What the program of PowerShell printed, or why it did not run.
fn run_powershell(arguments: &[&str]) -> Result<Vec<String>, String> {
    let output = crate::os_exec::command(powershell_exe())
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass"])
        .args(arguments)
        .output()
        .map_err(|error| format!("PowerShell did not start: {error}"))?;
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    if !output.status.success() {
        return Err(format!("PowerShell said {:?}: {}{}", output.status.code(), text, String::from_utf8_lossy(&output.stderr)));
    }
    Ok(text.lines().map(str::to_string).collect())
}

/// The items of the bin that came from `folder`, as `ITEM|...` lines; with `restore` the shell puts each of them back too. Why it could not be asked, where it could not.
fn try_to_ask_the_bin(folder: &Path, verb: &str) -> Result<Vec<String>, String> {
    let script = folder.join("bin.ps1");
    std::fs::write(&script, BIN_SCRIPT).map_err(|error| format!("the script was not written: {error}"))?;
    let leaf = folder.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    let said = run_powershell(&["-File", &script.to_string_lossy(), "-Leaf", &leaf, "-Verb", verb])?;
    if said.last().map(String::as_str) != Some("END") {
        return Err(format!("the script did not reach its end: {said:?}"));
    }
    Ok(said.into_iter().filter(|line| line.starts_with("ITEM|")).collect())
}

fn ask_the_bin(folder: &Path, verb: &str) -> Vec<String> {
    try_to_ask_the_bin(folder, verb).unwrap_or_else(|why| panic!("the bin could not be asked: {why}"))
}

/// Puts back what a test that failed in the middle left in the bin, so that the person's bin is as it was; the folder itself goes with its `Scratch`. It says nothing when it cannot ask:
/// it runs while a failed test unwinds, and a second panic there would end every test that runs beside it.
struct Tidy<'a>(&'a Path);

impl Drop for Tidy<'_> {
    fn drop(&mut self) {
        if self.0.exists() && try_to_ask_the_bin(self.0, "restore").is_ok_and(|left| !left.is_empty()) {
            std::thread::sleep(Duration::from_secs(2));
        }
    }
}

/// Waits for the file to be there again after the shell's restore, which is asked for and does not say when it is done.
fn is_back(file: &Path) -> bool {
    let until = Instant::now() + slack_for(Duration::from_secs(15));
    while Instant::now() < until {
        if file.exists() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

/// The bytes of a file that no other test has: a count that wraps, so that a part that came back in the wrong place is not the same bytes.
fn bytes() -> Vec<u8> {
    (0..4000u32).map(|number| (number * 7 + 3) as u8).collect()
}

#[test]
fn a_file_goes_into_the_recycle_bin_is_found_there_and_comes_back_with_its_bytes() {
    let scratch = Scratch::new("recycle-real");
    let folder = scratch.create().to_path_buf();
    let _tidy = Tidy(&folder);
    // A name with a space, an `&`, a comma and Russian letters in it, as a look that a person named may have.
    let file = folder.join("my look & \u{43f}\u{440}\u{438}\u{432}\u{435}\u{442}, 1.toml");
    let kept = bytes();
    std::fs::write(&file, &kept).unwrap();

    recycle(&file).expect("the shell takes the file into the bin");
    let found = ask_the_bin(&folder, "list");
    assert!(
        !file.exists() && found.len() == 1,
        "the file left its folder: {}; the bin has {} item(s) from the folder: {found:?} (a file that is gone and is in no bin was removed for good: is the Recycle Bin switched off here?)",
        !file.exists(),
        found.len()
    );
    let line = &found[0];
    assert!(line.contains("\\$Recycle.Bin\\") || line.contains("\\$recycle.bin\\"), "the item is in the bin of the drive: {line}");

    assert_eq!(ask_the_bin(&folder, "restore").len(), 1, "the shell puts back the one item");
    assert!(is_back(&file), "the shell's restore put the file back where it came from");
    assert_eq!(std::fs::read(&file).unwrap(), kept, "the bytes that come back are the bytes that went");
    assert!(ask_the_bin(&folder, "list").is_empty(), "nothing of ours is left in the bin");
}

#[test]
fn a_file_that_is_not_there_is_told_in_words_and_nothing_is_put_in_the_bin() {
    let scratch = Scratch::new("recycle-gone");
    let folder = scratch.create().to_path_buf();
    let _tidy = Tidy(&folder);
    let missing = folder.join("absent.toml");
    let said = recycle(&missing).expect_err("a file that is not there is not taken");
    assert!(said.contains("not there"), "what is said names the fact: {said}");
    assert!(!said.contains("code 0x"), "the shell's own number is no words for a person: {said}");
    assert!(ask_the_bin(&folder, "list").is_empty(), "nothing was put in the bin for a file that is not there");
}

#[test]
fn a_file_that_another_program_holds_open_is_not_taken_and_is_told_and_stays_as_it_was() {
    let scratch = Scratch::new("recycle-held");
    let folder = scratch.create().to_path_buf();
    let _tidy = Tidy(&folder);
    let file = folder.join("held.toml");
    let kept = bytes();
    std::fs::write(&file, &kept).unwrap();

    // Open with no sharing at all: nobody else may read, write, rename or delete it while this handle is held.
    let holder = std::fs::OpenOptions::new().read(true).share_mode(0).open(&file).expect("the file is opened for this test alone");
    let result = recycle(&file);
    drop(holder);

    let said = result.expect_err("a file that is held open is not taken into the bin");
    assert!(!said.contains("code 0x"), "the shell's own number is no words for a person: {said}");
    assert!(said.contains("open"), "what is said names the cause, that another program has it open: {said}");
    assert_eq!(std::fs::read(&file).unwrap(), kept, "the file is where it was, with its bytes");
    assert!(ask_the_bin(&folder, "list").is_empty(), "nothing was put in the bin for a file that was held");
}

/// The drives of this PC that are ready and have no Recycle Bin of their own: a removable one (a stick) and a share, as `DriveInfo` says them.
fn drives_with_no_bin() -> Vec<PathBuf> {
    let script = "[IO.DriveInfo]::GetDrives() | ForEach-Object { if ($_.IsReady -and ($_.DriveType -eq 'Removable' -or $_.DriveType -eq 'Network')) { $_.Name } }";
    run_powershell(&["-Command", script]).unwrap_or_default().into_iter().map(|line| PathBuf::from(line.trim())).filter(|drive| drive.is_absolute()).collect()
}

#[test]
fn a_drive_that_has_no_bin_does_not_lose_the_file_without_a_word_where_this_pc_has_one() {
    let drives = drives_with_no_bin();
    if drives.is_empty() {
        eprintln!("SKIPPED: this PC has no ready stick or share, so what the shell does with a file on a drive that has no Recycle Bin was not run here (owed to a PC that has one)");
        return;
    }
    for drive in drives {
        let folder = drive.join(format!("cursio-recycle-real-{}", std::process::id()));
        if std::fs::create_dir_all(&folder).is_err() {
            continue;
        }
        let file = folder.join("kept.toml");
        let kept = bytes();
        std::fs::write(&file, &kept).unwrap();
        let result = recycle(&file);
        let still_there = file.exists();
        let _ = std::fs::remove_dir_all(&folder);
        assert!(result.is_err() && still_there, "{}: the shell was to refuse a file that no bin can take and leave it, and it answered {result:?} with the file {}", drive.display(), if still_there { "still there" } else { "gone" });
    }
}
