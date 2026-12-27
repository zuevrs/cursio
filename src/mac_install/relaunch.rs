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
/// The window supplies both directory identities before it quits. Check them
/// again after waiting and before rolling back, even for another copy of the same version.
const SCRIPT: &str = r#"pid=$1; open=$2; app=$3; pending=$4; backup=$5; note=$6; version=$7; aside=$8; up=$9; why=${10}; marker=${11}
tab=$(printf '\t')
IFS="$tab" read -r parent slot placed binary program <<EOF
${marker#*'
'}
EOF
IFS="$tab" read -r kept old_binary old_program <<EOF
${12}
EOF
attempt=${13}
identity() {
  case "$(uname -s)" in
    Darwin) stat -f '%d:%i' "$1" ;;
    *) stat -c '%d:%i' "$1" ;;
  esac
}
folder() {
  [ -d "$1" ] && [ ! -L "$1" ] && identity "$1"
}
file_id() {
  case "$(uname -s)" in
    Darwin) stat -f '%d:%i:%z:%m:%c' "$1" ;;
    *) stat -c '%d:%i:%s:%Y:%Z' "$1" ;;
  esac
}
program_id() {
  contents="$1/Contents"
  info="$contents/Info.plist"
  seal="$contents/_CodeSignature"
  [ -f "$info" ] && [ ! -L "$info" ] && [ ! -L "$seal" ] || return 1
  resources=none
  if [ -e "$seal" ]; then
    [ -d "$seal" ] && [ ! -L "$seal/CodeResources" ] || return 1
    if [ -e "$seal/CodeResources" ]; then
      [ -f "$seal/CodeResources" ] || return 1
      resources=$(file_id "$seal/CodeResources") || return 1
    fi
  fi
  printf '%s,%s,%s' "$(file_id "$contents/MacOS/$2")" "$(file_id "$info")" "$resources"
}
same_build() {
  [ "$(folder "$1")" = "$2" ] && [ ! -L "$1/Contents" ] && [ ! -L "$1/Contents/MacOS" ] &&
    [ -f "$1/Contents/MacOS/$3" ] && [ ! -L "$1/Contents/MacOS/$3" ] &&
    [ "$(program_id "$1" "$3")" = "$4" ]
}
in_place() {
  [ "$(folder "${app%/*}")" = "$parent" ] && same_build "$app" "$placed" "$program" "$binary"
}
ours() {
  [ -f "$pending" ] && [ ! -L "$pending" ] && [ "$(identity "$pending")" = "$attempt" ] && [ "$(cat "$pending")" = "$marker" ]
}
release() {
  if ours; then rm -f "$pending"; fi
}
n=0
while kill -0 "$pid" 2>/dev/null; do
  n=$((n + 1))
  if [ "$n" -gt 600 ]; then release; exit 0; fi
  sleep 0.2
done
ours || exit 0
in_place || { release; exit 0; }
if "$open" -n "$app" >/dev/null 2>&1; then
  n=0
  while [ -e "$pending" ]; do
    ours || exit 0
    n=$((n + 1))
    if [ "$n" -gt "$up" ]; then break; fi
    sleep 1
  done
  if [ ! -e "$pending" ]; then exit 0; fi
fi
ours || exit 0
# Keep the stage reserved through the last move. Claim the failed start
# only if the new build has not already acknowledged it.
lock="${pending%/*}/.lock"
n=0
until ( set -C; echo "$$" > "$lock" ) 2>/dev/null; do
  ours || exit 0
  n=$((n + 1))
  [ "$n" -lt 25 ] || exit 1
  sleep 0.2
done
owner=$(identity "$lock") || exit 1
unlock() {
  [ ! -L "$lock" ] && [ "$(identity "$lock")" = "$owner" ] && rm -f "$lock"
}
trap 'release; unlock' EXIT
ours || exit 0
in_place || exit 0
same_build "$backup" "$kept" "$old_program" "$old_binary" || exit 0
stage=${aside%/*}
[ ! -L "$stage" ] && [ ! -L "${stage%/*}" ] && [ ! -L "${backup%/*}" ] || exit 1
mkdir -p "$stage" || exit 1
[ "$(folder "${app%/*}")" = "$parent" ] || exit 1
move_free() {
  [ ! -e "$2" ] && [ ! -L "$2" ] && [ "$(folder "$1")" = "$3" ] &&
    mv -n "$1" "$2" && [ "$(folder "$2")" = "$3" ]
}
destination=$aside
if [ "$backup" = "$aside" ]; then
  destination="$aside.moving"
elif [ -e "$aside" ] || [ -L "$aside" ]; then
  # A separate backup can return directly. A completed rollback must
  # not leave a .moving entry that blocks recovery of the older backup.
  destination="$aside.failed"
fi
ours && in_place || exit 0
move_free "$app" "$destination" "$placed" || exit 1
if ! same_build "$backup" "$kept" "$old_program" "$old_binary" || ! move_free "$backup" "$app" "$kept"; then
  move_free "$destination" "$app" "$placed"
  exit 1
fi
if [ "$backup" = "$aside" ]; then move_free "$destination" "$aside" "$placed"; fi
same_build "$app" "$kept" "$old_program" "$old_binary" || exit 1
set -C
[ ! -L "$note" ] && [ ! -e "$note" ] && printf '%s\n%s\n%s\n' "$version" "$why" "${12}" > "$note"
release
unlock || exit 1
trap - EXIT
same_build "$app" "$kept" "$old_program" "$old_binary" || exit 1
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
    if super::install_dir(root).is_symlink() || super::stage_dir(root).is_symlink() || aside.parent().is_some_and(Path::is_symlink) {
        return Err(io_words::why(&std::io::ErrorKind::InvalidInput.into()));
    }
    if let Some(folder) = aside.parent() {
        std::fs::create_dir_all(folder).map_err(|error| io_words::why(&error))?;
    }
    if replaced.previous.parent().is_some_and(Path::is_symlink) {
        return Err(io_words::why(&std::io::ErrorKind::InvalidInput.into()));
    }
    let marker = receipt(app, version).map_err(|error| io_words::why(&error))?;
    if marker.len() >= MAX_RECEIPT as usize {
        return Err(io_words::why(&std::io::ErrorKind::InvalidData.into()));
    }
    let kept = build_id(&replaced.previous).map_err(|error| io_words::why(&error))?;
    super::available(root)?;
    if note.symlink_metadata().is_ok_and(|meta| meta.is_file()) {
        let _ = std::fs::remove_file(&note);
    }
    if !atomic_file::write_new(&pending, marker.as_bytes(), Mode::Usual).map_err(|error| io_words::why(&error))? {
        return Err(io_words::why(&std::io::ErrorKind::AlreadyExists.into()));
    }
    let attempt = super::standing::identity_of(&pending).ok_or_else(|| io_words::why(&std::io::ErrorKind::NotFound.into()))?;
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
        .arg(kept)
        .arg(format!("{}:{}", attempt.0, attempt.1))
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
        if super::standing::identity_of(&pending) == Some(attempt) {
            let _ = std::fs::remove_file(&pending);
        }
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
[ -d "$app" ] && [ ! -L "$app" ] || exit 0
case "$(uname -s)" in
  Darwin) current=$(stat -f '%d:%i' "$app") ;;
  *) current=$(stat -c '%d:%i' "$app") ;;
esac
[ "$current" = "$5" ] || exit 0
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

/// Pin the selected copy while waiting for this window to end.
fn start_reopen(programs: &Programs, pid: u32, app: &Path, forward: bool) -> Result<(), String> {
    let identity = folder_id(app).map_err(|error| io_words::why(&error))?;
    let mut command = crate::os_exec::command(&programs.sh);
    command.arg("-c").arg(REOPEN_SCRIPT).arg("cursio-reopen").arg(pid.to_string()).arg(&programs.open).arg(app);
    command.arg(if forward { "forward" } else { "again" }).arg(identity);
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
    Ok(format!("{version}\n{}\n", folder_id(app)?))
}

pub(super) fn folder_id(app: &Path) -> std::io::Result<String> {
    if !super::real_folder(app) {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    let (device, inode) = super::standing::identity_of(app).ok_or(std::io::ErrorKind::Unsupported)?;
    Ok(format!("{device}:{inode}"))
}

/// A bundle can be moved without changing its inode, or updated in place while the helper waits.
/// Keep the original slot and executable with the receipt. The helper treats names only as data.
pub(super) fn build_id(app: &Path) -> std::io::Result<String> {
    build_stamp(app, false)
}

// The helper of the release that starts this update already has its script
// in memory. It still expects the original executable-only fingerprint.
fn build_stamp(app: &Path, legacy: bool) -> std::io::Result<String> {
    let invalid = || std::io::Error::from(std::io::ErrorKind::InvalidData);
    let contents = app.join("Contents");
    let info = contents.join("Info.plist");
    let macos = contents.join("MacOS");
    if !super::real_folder(&contents) || !super::real_folder(&macos) || !info.symlink_metadata()?.is_file() {
        return Err(invalid());
    }
    let text = crate::os_fs::read_text_up_to(&info, 1 << 20).ok_or_else(invalid)?;
    let name = super::executable_name(&text).map_err(|_| invalid())?;
    if name.chars().any(char::is_control) {
        return Err(invalid());
    }
    let program = macos.join(&name);
    let binary = file_id(&program)?;
    if legacy {
        let (original, _) = binary.rsplit_once(':').ok_or_else(invalid)?;
        return Ok(format!("{}\t{original}\t{name}", folder_id(app)?));
    }
    let seal = contents.join("_CodeSignature");
    let resources = match seal.symlink_metadata() {
        Ok(meta) if meta.is_dir() => match file_id(&seal.join("CodeResources")) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => "none".into(),
            result => result?,
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => "none".into(),
        _ => return Err(invalid()),
    };
    Ok(format!("{}\t{binary},{},{resources}\t{name}", folder_id(app)?, file_id(&info)?))
}

fn file_id(program: &Path) -> std::io::Result<String> {
    let invalid = || std::io::Error::from(std::io::ErrorKind::InvalidData);
    let metadata = program.symlink_metadata()?;
    if !metadata.is_file() {
        return Err(invalid());
    }
    #[cfg(windows)]
    let (device, inode) = super::standing::identity_of(&program).ok_or_else(invalid)?;
    #[cfg(unix)]
    let (device, inode) = crate::os_fs::file_identity(&metadata).ok_or_else(invalid)?;
    let modified = metadata.modified()?.duration_since(std::time::UNIX_EPOCH).map_err(|_| invalid())?.as_secs();
    #[cfg(unix)]
    let changed = std::os::unix::fs::MetadataExt::ctime(&metadata);
    #[cfg(windows)]
    let changed = modified;
    Ok(format!("{device}:{inode}:{}:{modified}:{changed}", metadata.len()))
}

pub(super) fn receipt(app: &Path, version: &str) -> std::io::Result<String> {
    receipt_for(app, version, false)
}

fn receipt_for(app: &Path, version: &str, legacy: bool) -> std::io::Result<String> {
    let parent = app.parent().ok_or(std::io::ErrorKind::InvalidInput)?;
    let name = app.file_name().ok_or(std::io::ErrorKind::InvalidInput)?;
    let slot: String = name.as_encoded_bytes().iter().map(|byte| format!("{byte:02x}")).collect();
    Ok(format!("{version}\n{}\t{slot}\t{}\n", folder_id(parent)?, build_stamp(app, legacy)?))
}

const MAX_RECEIPT: u64 = 2048;

pub fn came_up(root: &Path, own: &str) -> bool {
    acknowledge(root, own, || super::running::launch_bundle(&std::env::current_exe().ok()?))
}

pub(super) fn acknowledge(root: &Path, own: &str, running: impl FnOnce() -> Option<std::path::PathBuf>) -> bool {
    let pending = pending_file(root);
    if !pending.symlink_metadata().is_ok_and(|meta| meta.is_file() && meta.len() < MAX_RECEIPT) {
        return false;
    }
    let Ok(_turn) = super::restart::turn(root) else { return false };
    let Some(attempt) = super::standing::identity_of(&pending) else { return false };
    let Some(text) = crate::os_fs::read_text_up_to(&pending, MAX_RECEIPT) else { return false };
    let mut lines = text.lines();
    if !super::valid_version(own) || lines.next().map(str::trim) != Some(own) {
        return false;
    }
    // Accept the two older protocols (version alone or version and folder).
    // Compare the entire receipt so partial identities and extra fields never match.
    if let Some(identity) = lines.next() {
        let Some(app) = running() else { return false };
        let expected = match identity.split('\t').nth(3) {
            Some(binary) => receipt_for(&app, own, !binary.contains(',')),
            None => marker_for(&app, own),
        };
        if expected.as_ref().ok() != Some(&text) {
            return false;
        }
    }
    if super::standing::identity_of(&pending) != Some(attempt) || crate::os_fs::read_text_up_to(&pending, MAX_RECEIPT).as_ref() != Some(&text) {
        return false;
    }
    // A stranded backup must be safe before we retire the one before it.
    // The app did start even if the backup disk is temporarily unavailable.
    let recovered = super::restore_backup(root, own).is_ok();
    let said = std::fs::remove_file(&pending).is_ok();
    if said && recovered {
        let_go(root, own);
    }
    said
}

/// The note that a start which did not come up left, taken away as it is read: the version that was tried and the sentence that tells it. None where there is none, or where it is not a note. The helper
/// that left it put the old build back, so the way back that the update had put aside (`replace_keeping`) goes back with it.
pub fn take_note(root: &Path) -> Option<(String, String)> {
    note_for(root, || super::running::launch_bundle(&std::env::current_exe().ok()?))
}

pub(super) fn note_for(root: &Path, running: impl FnOnce() -> Option<std::path::PathBuf>) -> Option<(String, String)> {
    let path = note_file(root);
    if !path.symlink_metadata().is_ok_and(|meta| meta.is_file()) {
        return None;
    }
    let _turn = super::restart::turn(root).ok()?;
    super::available(root).ok()?;
    let text = crate::os_fs::read_text_up_to(&path, 2048)?;
    // Older notes have only two lines. Leave an addressed note for the restored copy.
    if let Some(owner) = text.lines().nth(2)
        && build_stamp(&running()?, owner.split('\t').nth(1).is_some_and(|id| !id.contains(','))).ok()?.as_str() != owner
    {
        return None;
    }
    std::fs::remove_file(&path).ok()?;
    let mut lines = text.lines();
    let version = lines.next()?.trim();
    let words = lines.next()?.trim();
    let note = (super::valid_version(version) && !words.is_empty()).then(|| (version.to_string(), crate::graphemes::head(words, 300).to_string()))?;
    bring_back(root, &note.0);
    Some(note)
}
