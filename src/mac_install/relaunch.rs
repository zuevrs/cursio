//! The last step of an update on a Mac: the new app is started once this window has ended, and if it does not come up the old one is put back.
//!
//! WHY after the end. A second Cursio that is started while this one runs would meet its door (`railstatus::serve_at` serves nothing when a window of this person already answers at `window.sock`) and
//! its place in the server, and the open-door handover that Windows has (`open_door::leaving`) does not exist on a Mac. So the new app is started by a small detached `sh` that waits for this process to
//! end (`kill -0`), and the window ends as `Quit` ends it, which leaves the session server and its panes where they are.
//!
//! The script is the whole of the helper: it is given every place as a parameter (`$1` and on), never spliced into its text, so a path with a space or a quote in it is what it is. It runs with the
//! system's own folders for its PATH. It waits at most two minutes for this process to end (and then does nothing: the new app is in place, and the next start of Cursio is it), runs `open -n APP`, and waits for
//! the new build to take away the marker `pending` that `start` made (`came_up`, which the new build calls at its start). A start that fails, or a marker that stays, means the new build did not come up: the
//! new app goes back to its stage, the old one back to its place, a note with a sentence is left (`take_note`, which the old build reads at its next start and tells on the card), and the old app is opened.
//! Where the place no longer holds the new app by then (it was moved, or another app was put there), nothing is moved and no note is left: what stands there is the person's.

use super::{Programs, Replaced, bring_back, let_go, note_file, pending_file, staged};
use crate::atomic_file::{self, Mode};
use crate::io_words;
use std::path::Path;
use std::process::Stdio;

/// How long the new build has to say that it came up: it takes a marker away when it starts, which is within seconds.
const UP_WITHIN_SECONDS: u64 = 60;

/// The helper. Parameters: this window's process, the program that opens an app, the app, the marker, the old app that was kept, the note, the version, where the new app goes back to, how many seconds the
/// new build has, the sentence of the note and the expected marker. The old app is kept at the very place where the new one goes back to when the exchange could not move it into `previous` (`swap::replace`): `mv` of one folder
/// onto another that is there puts it INSIDE, so then the two change places through a name that is free.
///
/// What it finds when it comes to put the old app back is not always what it left. It writes down which folder the new app is (`placed`: the number of its folder, taken as the helper begins, while the app in
/// the place is the one that `replace` put there), and a place that holds another folder at the end is not the new build's any more (the person moved the app, or put another copy in its place, newer or not):
/// that is theirs, and the helper moves nothing and tells nothing of it. The folder that the new app is to go back to (`aside`) is made again where an update that began another try has swept the stage.
const SCRIPT: &str = r#"pid=$1; open=$2; app=$3; pending=$4; backup=$5; note=$6; version=$7; aside=$8; up=$9; why=${10}; marker=${11}
folder() {
  [ -d "$1" ] && [ ! -L "$1" ] && ls -di "$1" 2>/dev/null | awk '{print $1}'
}
placed=$(folder "$app")
kept=$(folder "$backup")
[ -n "$placed" ] && [ -n "$kept" ] || exit 1
n=0
while kill -0 "$pid" 2>/dev/null; do
  n=$((n + 1))
  if [ "$n" -gt 600 ]; then exit 0; fi
  sleep 0.2
done
[ "$(cat "$pending")" = "$marker" ] || exit 0
if "$open" -n "$app" >/dev/null 2>&1; then
  n=0
  while [ -e "$pending" ]; do
    [ "$(cat "$pending")" = "$marker" ] || exit 0
    n=$((n + 1))
    if [ "$n" -gt "$up" ]; then break; fi
    sleep 1
  done
  if [ ! -e "$pending" ]; then exit 0; fi
fi
[ "$(cat "$pending")" = "$marker" ] || exit 0
rm -f "$pending" || exit 1
[ "$(folder "$app")" = "$placed" ] || exit 0
[ "$(folder "$backup")" = "$kept" ] || exit 0
mkdir -p "${aside%/*}" || exit 1
if [ "$backup" = "$aside" ]; then
  moving="$aside.moving"
  [ ! -e "$moving" ] && [ ! -L "$moving" ] || exit 1
  mv "$app" "$moving" || exit 1
  if ! mv "$backup" "$app"; then mv "$moving" "$app"; exit 1; fi
  mv "$moving" "$aside"
else
  [ ! -e "$aside" ] && [ ! -L "$aside" ] || exit 1
  mv "$app" "$aside" || exit 1
  if ! mv "$backup" "$app"; then mv "$aside" "$app"; exit 1; fi
fi
printf '%s\n%s\n' "$version" "$why" > "$note"
"$open" -n "$app" >/dev/null 2>&1
exit 0
"#;

/// Starts the helper for the new app at `app`, which `replace` has put in place (`replaced` says where the old one is kept), for this process to end first. The marker that says a start is under way is
/// made first, and a note of a start that failed before is taken away. Words where the helper could not be started: the new app is then in place and the caller puts it back (`undo`).
pub fn start(programs: &Programs, root: &Path, app: &Path, version: &str, replaced: &Replaced) -> Result<(), String> {
    spawn(programs, std::process::id(), root, app, version, replaced, UP_WITHIN_SECONDS)
}

/// `start` for another process than this one to wait for, and another time for the new build to say it came up.
pub(super) fn spawn(programs: &Programs, pid: u32, root: &Path, app: &Path, version: &str, replaced: &Replaced, up_within: u64) -> Result<(), String> {
    let (pending, note) = (pending_file(root), note_file(root));
    let aside = staged(root, app, version).ok_or_else(|| tr!("the version of the new Cursio is not one that can be put in a folder").to_string())?;
    if let Some(folder) = aside.parent() {
        std::fs::create_dir_all(folder).map_err(|error| io_words::why(&error))?;
    }
    let marker = marker_for(app, version).map_err(|error| io_words::why(&error))?;
    let _ = std::fs::remove_file(&note);
    atomic_file::write(&pending, marker.as_bytes(), Mode::Usual).map_err(|error| io_words::why(&error))?;
    let mut command = crate::os_exec::command(&programs.sh);
    command
        .arg("-c")
        .arg(SCRIPT)
        .arg("cursio-restart")
        .arg(pid.to_string())
        .arg(&programs.open)
        .arg(app)
        .arg(&pending)
        .arg(&replaced.previous)
        .arg(&note)
        .arg(version)
        .arg(&aside)
        .arg(up_within.to_string())
        .arg(tr!("the new build did not start, so the old one was put back"))
        .arg(marker.trim_end())
        .env("PATH", "/usr/bin:/bin")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    {
        // A group of its own, so that what ends this process (a signal to its group) does not end the helper with it.
        use std::os::unix::process::CommandExt as _;
        command.process_group(0);
    }
    command.spawn().map(drop).map_err(|error| {
        let _ = std::fs::remove_file(&pending);
        io_words::not_started("sh", &error)
    })
}

/// The helper of `open_again` and `bring_forward`: the same wait for this window's process to end as the helper of an update makes (at most two minutes, and then it does nothing), and then `open -n APP`, or
/// plain `open APP` where a fourth parameter says `forward`. Parameters: this window's process, the program that opens an app, the app, and `forward` where the app runs already.
const REOPEN_SCRIPT: &str = r#"pid=$1; open=$2; app=$3; how=$4
n=0
while kill -0 "$pid" 2>/dev/null; do
  n=$((n + 1))
  if [ "$n" -gt 600 ]; then exit 0; fi
  sleep 0.2
done
if [ "$how" = forward ]; then
  "$open" "$app" >/dev/null 2>&1
else
  "$open" -n "$app" >/dev/null 2>&1
fi
exit 0
"#;

/// Opens the app at `app` again once this window has ended, for the person who asked to end all panes and restart: a small detached `sh` waits for this process to end and runs `open -n APP`, the way the
/// helper of an update does it (the reason is the same: a second Cursio that started while this one runs would meet its door). Nothing is moved or kept: the app is the one that runs. Words where the
/// helper could not be started, and then nothing was opened.
pub fn open_again(programs: &Programs, app: &Path) -> Result<(), String> {
    reopen(programs, std::process::id(), app)
}

/// `open_again` for an app that runs now, which is not this window's: once this window has ended, the helper runs plain `open APP`, which brings the one that runs to the front and starts no second copy of
/// it (`open -n` would, and that copy would meet the door and the place in the server of the first, as the head of this file says). It waits for this window to end first all the same: LaunchServices may
/// still list the app that ends as a Cursio, and an `open` that it answers with the dying one brings nothing forward. Words where the helper could not be started, and then nothing was opened.
pub fn bring_forward(programs: &Programs, app: &Path) -> Result<(), String> {
    reopen_running(programs, std::process::id(), app)
}

/// `open_again` for another process than this one to wait for.
pub(super) fn reopen(programs: &Programs, pid: u32, app: &Path) -> Result<(), String> {
    start_reopen(programs, pid, app, false)
}

/// `bring_forward` for another process than this one to wait for.
pub(super) fn reopen_running(programs: &Programs, pid: u32, app: &Path) -> Result<(), String> {
    start_reopen(programs, pid, app, true)
}

/// The helper of the two, started detached. `forward` is said to it as its fourth parameter and left out where it is not, so that what a helper that opens a new copy is given is what it always was.
fn start_reopen(programs: &Programs, pid: u32, app: &Path, forward: bool) -> Result<(), String> {
    let mut command = crate::os_exec::command(&programs.sh);
    command.arg("-c").arg(REOPEN_SCRIPT).arg("cursio-reopen").arg(pid.to_string()).arg(&programs.open).arg(app);
    if forward {
        command.arg("forward");
    }
    command
        .env("PATH", "/usr/bin:/bin")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    {
        // A group of its own, so that what ends this process (a signal to its group) does not end the helper with it.
        use std::os::unix::process::CommandExt as _;
        command.process_group(0);
    }
    command.spawn().map(drop).map_err(|error| io_words::not_started("sh", &error))
}

/// A second copy of the same release can share the data folder. Only the bundle we placed may acknowledge this restart.
pub(super) fn marker_for(app: &Path, version: &str) -> std::io::Result<String> {
    let meta = std::fs::symlink_metadata(app)?;
    if !meta.is_dir() {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt as _;
        Ok(format!("{version}\n{}:{}\n", meta.dev(), meta.ino()))
    }
    #[cfg(windows)]
    Err(std::io::ErrorKind::Unsupported.into())
}

pub fn came_up(root: &Path, own: &str) -> bool {
    acknowledge(root, own, || super::running::bundle_of(&std::env::current_exe().ok()?))
}

pub(super) fn acknowledge(root: &Path, own: &str, running: impl FnOnce() -> Option<std::path::PathBuf>) -> bool {
    let pending = pending_file(root);
    let Some(text) = crate::os_fs::read_text_up_to(&pending, 256) else { return false };
    let mut lines = text.lines();
    if own.is_empty() || lines.next().map(str::trim) != Some(own) {
        return false;
    }
    // Older helpers wrote only the version. A partial or malformed identity must never match.
    if lines.next().is_some() && running().and_then(|app| marker_for(&app, own).ok()).as_ref() != Some(&text) {
        return false;
    }
    let said = std::fs::remove_file(&pending).is_ok();
    if said {
        let_go(root, own);
    }
    said
}

/// The note that a start which did not come up left, taken away as it is read: the version that was tried and the sentence that tells it. None where there is none, or where it is not a note. The helper
/// that left it put the old build back, so the way back that the update had put aside (`replace_keeping`) goes back with it.
pub fn take_note(root: &Path) -> Option<(String, String)> {
    let path = note_file(root);
    let text = crate::os_fs::read_text_up_to(&path, 2048)?;
    let _ = std::fs::remove_file(&path);
    let mut lines = text.lines();
    let version = lines.next()?.trim();
    let words = lines.next()?.trim();
    let note = (super::valid_version(version) && !words.is_empty()).then(|| (version.to_string(), crate::graphemes::head(words, 300).to_string()))?;
    bring_back(root, &note.0);
    Some(note)
}
