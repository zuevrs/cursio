//! What the file system answers differently on Windows, asked in one place: the mode a file is made with, a link, the exec bit, who
//! holds a folder, whether two names are one file, the bytes of a name.
//!
//! On a Unix this module hands out the system's own traits and calls the system's own functions, so a place that asks it does exactly
//! what it did when it asked the system. On Windows there are no modes, no owners, no exec bit and no device and inode numbers: the
//! traits below have twins that keep the same method names and say what a Windows can say (a file made with a mode is made with the
//! rights of the folder it is in, which for every folder Cursio writes in is the person's own: `%APPDATA%`, `%LOCALAPPDATA%` and
//! `%TEMP%` are shut to the other accounts by their rights), and the places that need more than that call a function of this file that
//! says what it does there in its own comment. Nothing here guesses a mode: where Windows has no answer, the answer is the plainest true
//! one, and a function that cannot work at all says so in words.

use std::io;
use std::path::{Path, PathBuf};

#[cfg(unix)]
pub use std::os::unix::ffi::OsStrExt;
#[cfg(unix)]
pub use std::os::unix::fs::{DirBuilderExt, FileExt, FileTypeExt, MetadataExt, OpenOptionsExt, PermissionsExt};
#[cfg(windows)]
pub use self::twins::{DirBuilderExt, FileExt, FileTypeExt, MetadataExt, OpenOptionsExt, OsStrExt, PermissionsExt};

/// The flag that opens a file or a pipe without waiting for the other end (a named pipe that no one writes to would hold a plain open
/// for ever). A Windows has no such flag for a file, and what a person points Cursio at there is a file, so it asks for nothing.
#[cfg(unix)]
pub const O_NONBLOCK: i32 = libc::O_NONBLOCK;
#[cfg(windows)]
pub const O_NONBLOCK: i32 = 0;

/// What is made private: a file is for its person alone (0600), a folder too (0700).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Private {
    File,
    #[cfg(any(not(windows), any(test, test_support)))]
    Folder,
}

impl Private {
    /// The bits of the Unix mode that say it.
    #[cfg(unix)]
    fn bits(self) -> u32 {
        match self {
            Private::File => 0o600,
            Private::Folder => 0o700,
        }
    }
}

/// Shuts `path` to everyone but the person: 0600 for a file, 0700 for a folder. On Windows the file stays where it is, in a folder of the
/// person's own whose rights keep the other accounts out, and this succeeds with no change: the rights of a Windows file are an access
/// list that Cursio does not write (a later milestone's, with the rest of what makes a Windows install safe).
pub fn set_private(path: &Path, kind: Private) -> io::Result<()> {
    #[cfg(unix)]
    {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(kind.bits()))
    }
    #[cfg(windows)]
    {
        let _ = (path, kind);
        Ok(())
    }
}

/// Gives `path` these bits of a Unix mode (`chmod`). On Windows only the read-only attribute follows (it is on when no one may write),
/// as `Permissions::set_mode` of the twin below does.
pub fn set_mode(path: &Path, mode: u32) -> io::Result<()> {
    #[cfg(unix)]
    {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))
    }
    #[cfg(windows)]
    {
        let mut rights = std::fs::metadata(path)?.permissions();
        rights.set_mode(mode);
        std::fs::set_permissions(path, rights)
    }
}

/// The same for a file that is open (`fchmod`): the mode of a file that was made a moment ago is set before anything is written to it.
pub fn set_file_mode(file: &std::fs::File, mode: u32) -> io::Result<()> {
    #[cfg(unix)]
    {
        file.set_permissions(std::fs::Permissions::from_mode(mode))
    }
    #[cfg(windows)]
    {
        let mut rights = file.metadata()?.permissions();
        rights.set_mode(mode);
        file.set_permissions(rights)
    }
}

/// The words of a link that Windows refused for want of the right to make one: a link is made there by an account that is an
/// administrator or by one that has turned Developer Mode on, and an ordinary account on an ordinary install has neither.
const NEEDS_PRIVILEGE: &str = "needs Developer Mode or an administrator on Windows";

/// What Windows calls `ERROR_PRIVILEGE_NOT_HELD`: the number of the refusal that `symlink_file` and `symlink_dir` give.
#[cfg(any(windows, any(test, test_support)))]
const ERROR_PRIVILEGE_NOT_HELD: i32 = 1314;

/// `error` as a person is told of a link that could not be made: the words above where the system said that the right is not held,
/// and the system's own failure where it said anything else. A message that a program wrote for itself is kept by `io_words::why`, so
/// the line that shows it takes no number.
#[cfg(any(windows, any(test, test_support)))]
fn link_refused(error: io::Error) -> io::Error {
    if error.raw_os_error() == Some(ERROR_PRIVILEGE_NOT_HELD) {
        return io::Error::new(io::ErrorKind::PermissionDenied, NEEDS_PRIVILEGE);
    }
    error
}

/// Makes `link` a symbolic link that leads to `original`. A relative `original` is read from the folder of the link, on both systems.
/// On Windows the kind of link follows what `original` is (a folder or a file), and a refusal for want of the right is told in the
/// words of `NEEDS_PRIVILEGE`.
pub fn symlink<P: AsRef<Path>, Q: AsRef<Path>>(original: P, link: Q) -> io::Result<()> {
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(original, link)
    }
    #[cfg(windows)]
    {
        let (original, link) = (original.as_ref(), link.as_ref());
        let there = if original.is_absolute() { original.to_path_buf() } else { link.parent().unwrap_or(Path::new("")).join(original) };
        let made =
            if there.is_dir() { std::os::windows::fs::symlink_dir(original, link) } else { std::os::windows::fs::symlink_file(original, link) };
        made.map_err(link_refused)
    }
}

/// The line that has `cmd` make a junction at `link` to the folder `original`: `mklink /J "LINK" "ORIGINAL"`. A junction leads to a folder
/// of a local disk and asks for no right at all, where a symbolic link asks for Developer Mode or an administrator. Each place is given in
/// double quotes, inside which `cmd` reads every letter as it stands except `%` (and `!` where the person has asked it for delayed expansion),
/// which it replaces with the value of a variable, so a place with one of them in it is refused here and not made wrong; and a place that
/// has a double quote, a line break or any other control character in it is no place that a link can be made at. The line starts with
/// `mklink`, and not with a quote, so that `cmd /C` leaves the quotes in it.
#[cfg(any(windows, any(test, test_support)))]
fn mklink_junction_line(original: &str, link: &str) -> Option<String> {
    let fit = |place: &str| !place.is_empty() && !place.chars().any(|letter| matches!(letter, '%' | '!' | '"') || letter.is_control());
    (fit(original) && fit(link)).then(|| format!("mklink /J \"{link}\" \"{original}\""))
}

/// Makes a junction at `link` to the folder `original` by asking `cmd`, which is the program that makes one (there is no call for it in
/// the standard library, and the crates that make one are not among ours). A junction must be given the plain spelling of a place on a
/// disk of this computer, so the long spelling (`\\?\C:\a`) is put in the plain one, and a place that has none (a share on the network) is
/// a refusal. `cmd` says it made the junction by its end code; a link that is not there afterwards is a refusal too. A junction leads to a folder, and `cmd` would make one that
/// leads to a file or to nothing, so a place that is no folder is refused here.
#[cfg(windows)]
fn junction(original: &Path, link: &Path) -> io::Result<()> {
    if !original.is_dir() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "a junction leads to a folder"));
    }
    let plain = |place: &Path| place.to_str().map(|text| plain_spelling(text).unwrap_or_else(|| text.to_string()));
    let line = plain(original)
        .zip(plain(link))
        .filter(|(original, _)| !original.starts_with(r"\\"))
        .and_then(|(original, link)| mklink_junction_line(&original, &link))
        .ok_or_else(|| io::Error::other("a junction is made only between places of a local disk that cmd reads as they are written"))?;
    let cmd = crate::os_shell::cmd_program();
    let mut command = crate::os_exec::command(&cmd);
    command.args(crate::os_shell::command_args(&cmd)).stdin(std::process::Stdio::null());
    crate::os_shell::push_line(&mut command, &cmd, &line);
    let output = command.output()?;
    let made = output.status.success() && std::fs::symlink_metadata(link).is_ok_and(|meta| meta.file_type().is_symlink());
    if made {
        return Ok(());
    }
    let said = [&output.stderr, &output.stdout].into_iter().map(|bytes| String::from_utf8_lossy(bytes).trim().to_string()).find(|text| !text.is_empty());
    Err(io::Error::other(said.unwrap_or_else(|| "cmd made no junction".to_string())))
}

/// Makes `link` lead to the folder `original` as this account may: a symbolic link, which is what a Unix gives, and where Windows refuses
/// that for want of the right to make one (an ordinary account without Developer Mode) a junction, which needs no right. It is the first
/// refusal that is told when the junction cannot be made either, because it says what the person can do about it. An `original` that is
/// no folder gets a symbolic link or nothing, as `symlink` says; a junction is not made for a file.
pub fn link_folder(original: &Path, link: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        symlink(original, link)
    }
    #[cfg(windows)]
    {
        match symlink(original, link) {
            Err(refused) if refused.kind() == io::ErrorKind::PermissionDenied && original.is_dir() => junction(original, link).map_err(|_| refused),
            done => done,
        }
    }
}

/// What a junction is on a system that has none: nothing is made. `stand_in_with` asks for one only after a refusal that only Windows gives.
#[cfg(not(windows))]
fn junction(_original: &Path, _link: &Path) -> io::Result<()> {
    Err(io::Error::new(io::ErrorKind::Unsupported, "a junction is made on Windows only"))
}

/// How the link that was asked for stands where it was made (`link_or_stand_in`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Linked {
    /// The symbolic link that was asked for.
    Symbolic,
    /// A junction to the folder that the link led to: Windows made no symbolic link for want of a right that the account has not, and a junction asks for none.
    Junction,
    /// A copy of the file that the link led to, which is what can stand there where no link to a file can be made: the file as it was when the copy was made, and no link to it.
    Copy,
}

impl Linked {
    /// What stands there, as a line that is not translated says it (the command line's): `symbolic link`, `junction`, `copy`.
    pub fn word(self) -> &'static str {
        match self {
            Linked::Symbolic => "symbolic link",
            Linked::Junction => "junction",
            Linked::Copy => "copy",
        }
    }
}

/// Makes `link` lead to `original` as far as the account may: the symbolic link that was asked for, and where Windows refuses it for want of the right to make one (`NEEDS_PRIVILEGE`: an
/// account with no Developer Mode that is no administrator, which is an ordinary account on an ordinary install) what can be made with no right: a junction to the folder that `original`
/// is, and a copy of the file that it is. A relative `original` is read from the folder `read_from`: the folder of the link for a link that is put back where it was, and for a link that
/// is copied the folder of the link that it is copied from, where what it leads to is. `copy_within` keeps the files that are copied to those of one folder, for a caller that puts a link back
/// into a project and must not make a file of the project out of what lies outside it. A link that leads nowhere, or to a place that is not of the disks of this computer (`is_far`: it is not asked of the disk),
/// or to what is neither a folder nor a file, is not stood in for, and neither is a refusal for any other cause: each is told as it was. A stand-in that cannot be made leaves nothing behind
/// and is told with the refusal that came first, which says what the person can do about it.
pub fn link_or_stand_in(original: &Path, link: &Path, read_from: &Path, copy_within: Option<&Path>) -> io::Result<Linked> {
    stand_in_with(original, link, read_from, copy_within, &|original, link| symlink(original, link), &junction)
}

/// `link_or_stand_in` with the makers of the link and of the junction given, so that a test may refuse the one and look at what is asked of the other.
fn stand_in_with(
    original: &Path,
    link: &Path,
    read_from: &Path,
    copy_within: Option<&Path>,
    link_with: &dyn Fn(&Path, &Path) -> io::Result<()>,
    junction_with: &dyn Fn(&Path, &Path) -> io::Result<()>,
) -> io::Result<Linked> {
    let refused = match link_with(original, link) {
        Ok(()) => return Ok(Linked::Symbolic),
        Err(refused) => refused,
    };
    // Only a refusal for want of the right is mended: any other (a name that is taken, a folder that may not be written in) is met again by what would stand in.
    if refused.kind() != io::ErrorKind::PermissionDenied || refused.to_string() != NEEDS_PRIVILEGE {
        return Err(refused);
    }
    let there = if original.is_absolute() { original.to_path_buf() } else { read_from.join(original) };
    if is_far(&there) {
        return Err(refused);
    }
    let Ok(meta) = std::fs::metadata(&there) else { return Err(refused) };
    let told = |what: &str, why: io::Error| {
        io::Error::new(io::ErrorKind::PermissionDenied, format!("{refused}, and {what} could not be made either: {}", crate::io_words::why(&why)))
    };
    if meta.is_dir() {
        // A junction is given the whole place of the folder, where a symbolic link may be relative.
        let whole = canonical(&there).unwrap_or(there);
        return junction_with(&whole, link).map(|()| Linked::Junction).map_err(|why| told("a junction", why));
    }
    if meta.is_file() {
        if let Some(root) = copy_within
            && !canonical(&there).is_ok_and(|real| canonical(root).is_ok_and(|root| is_within(&real, &root)))
        {
            return Err(refused);
        }
        return copy_new(&there, link).map(|()| Linked::Copy).map_err(|why| told("a copy", why));
    }
    Err(refused)
}

/// The bytes and the mode of the file `from` as the file `to`, which is not there yet: the name is taken with `create_new`, so that a file, or a link, that has come to `to` since it was looked at is
/// never written over and never written through (`std::fs::copy` opens its target to create or empty it, and follows a link that is there). A copy that fails half way is taken away again.
pub fn copy_new(from: &Path, to: &Path) -> io::Result<()> {
    let mut source = std::fs::File::open(from)?;
    let mut target = std::fs::OpenOptions::new().write(true).create_new(true).open(to)?;
    let done = io::copy(&mut source, &mut target).and_then(|_| source.metadata()).and_then(|meta| target.set_permissions(meta.permissions()));
    if done.is_err() {
        drop(target);
        let _ = std::fs::remove_file(to);
    }
    done
}

/// Takes away a link that `symlink` or `link_folder` made, and nothing that it leads to. A Unix takes away the name. On Windows a link to a
/// folder, which a junction is too, is taken away as a folder is (`remove_dir`, which takes the link and not what is inside the folder it
/// leads to), and a link to a file as a file.
pub fn remove_link(link: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        std::fs::remove_file(link)
    }
    #[cfg(windows)]
    {
        match std::fs::remove_file(link) {
            Err(refused) if std::fs::symlink_metadata(link).is_ok_and(|meta| meta.file_type().is_symlink()) => {
                std::fs::remove_dir(link).map_err(|_| refused)
            }
            done => done,
        }
    }
}

/// The extensions that make a file a program on Windows, in the order a program is looked for by its bare name: what `PATHEXT` says
/// (lower case, each with its dot) where it says anything, else the ones a Windows install has and a person's tools add.
#[cfg(any(windows, any(test, test_support)))]
pub fn program_extensions(pathext: Option<&str>) -> Vec<String> {
    let given: Vec<String> = pathext
        .unwrap_or("")
        .split(';')
        .map(|word| word.trim().to_ascii_lowercase())
        .filter(|word| word.len() > 1 && word.starts_with('.'))
        .collect();
    if given.is_empty() {
        return [".exe", ".cmd", ".bat", ".com", ".ps1"].iter().map(|word| (*word).to_string()).collect();
    }
    given
}

/// Whether the name of `path` ends in one of `extensions` (each lower case with its dot), whatever the case of its letters.
#[cfg(any(windows, any(test, test_support)))]
pub fn has_program_extension(path: &Path, extensions: &[String]) -> bool {
    let Some(ext) = path.extension().and_then(|ext| ext.to_str()) else { return false };
    let ext = format!(".{}", ext.to_ascii_lowercase());
    extensions.contains(&ext)
}

/// Whether `path` is a program that can be run: a file (a link is followed) that a Unix gives an exec bit to, and that a Windows
/// names with one of the extensions of `PATHEXT` (`program_extensions`). A folder, a file that is not there and a file that cannot be
/// looked at are not.
pub fn is_executable(path: &Path) -> bool {
    #[cfg(unix)]
    {
        std::fs::metadata(path).map(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0).unwrap_or(false)
    }
    #[cfg(windows)]
    {
        std::fs::metadata(path).is_ok_and(|meta| meta.is_file())
            && has_program_extension(path, &program_extensions(std::env::var("PATHEXT").ok().as_deref()))
    }
}

/// Whether this person can make files in `dir` and take them away again: on a Unix the system's own answer (`access`, which weighs the
/// person's rights and not the mode bits of the folder alone), and with the right to go into the folder too where `enter` is said; on
/// Windows that the folder is a folder and is not marked read-only, which is all the standard library can read of it (a rule in its
/// access list shows only when a file is made there). A name that is not a folder, or has a NUL in it, is no place to write.
pub fn can_write_into(dir: &Path, enter: bool) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt as _;
        let Ok(path) = std::ffi::CString::new(dir.as_os_str().as_bytes()) else {
            return false;
        };
        let wanted = if enter { libc::W_OK | libc::X_OK } else { libc::W_OK };
        // SAFETY: `path` is a NUL-terminated string that lives for the call; `access` only reads it.
        dir.is_dir() && unsafe { libc::access(path.as_ptr(), wanted) == 0 }
    }
    #[cfg(windows)]
    {
        let _ = enter;
        std::fs::metadata(dir).is_ok_and(|meta| meta.is_dir() && !meta.permissions().readonly())
    }
}

/// Whether the two names are one file: on a Unix the same device and the same inode, so that a hard link to a file is that file, and on
/// Windows the same place once the links on the way are followed (a hard link there is not told from another file: the system's
/// own number for one is not in the standard library yet). A name that is not there is no file.
pub fn same_file(a: &Path, b: &Path) -> bool {
    #[cfg(unix)]
    {
        match (std::fs::metadata(a), std::fs::metadata(b)) {
            (Ok(a), Ok(b)) => a.dev() == b.dev() && a.ino() == b.ino(),
            _ => false,
        }
    }
    #[cfg(windows)]
    {
        matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
    }
}

/// What a file or a folder is on the disk whatever it is called: the device and the inode of a Unix, which are the same through a
/// link, a `..` and a trailing slash. None on Windows, where the standard library has no such number: a place that asks is to go on
/// with the words of the path alone, as `config::project` does.
#[cfg(any(not(windows), any(test, test_support)))]
#[cfg(unix)]
pub fn file_identity(meta: &std::fs::Metadata) -> Option<(u64, u64)> {
    #[cfg(unix)]
    {
        Some((meta.dev(), meta.ino()))
    }
    #[cfg(windows)]
    {
        let _ = meta;
        None
    }
}

/// Whether a folder that was looked at is for the person alone: a folder of theirs that the group and the others cannot enter. On a Unix
/// that is its owner and its mode; a Windows has neither, and every folder that Cursio keeps something in there lies under the
/// person's own `%APPDATA%`, `%LOCALAPPDATA%` or `%TEMP%`, so a folder is taken for theirs when it is a folder and not a link.
pub fn is_private_folder(meta: &std::fs::Metadata) -> bool {
    #[cfg(unix)]
    {
        // SAFETY: getuid cannot fail.
        let me = unsafe { libc::getuid() };
        meta.is_dir() && meta.uid() == me && meta.mode() & 0o077 == 0
    }
    #[cfg(windows)]
    {
        meta.is_dir() && !meta.file_type().is_symlink()
    }
}

/// `is_private_folder` for the program's effective user, which is the one that makes new files (`geteuid`): the same on a Unix unless
/// the program runs with the rights of another account than the one that started it, which Cursio never does, and the same
/// on Windows.
pub fn is_own_private_folder(meta: &std::fs::Metadata) -> bool {
    #[cfg(unix)]
    {
        // SAFETY: geteuid takes nothing and cannot fail.
        let me = unsafe { libc::geteuid() };
        meta.is_dir() && meta.uid() == me && meta.mode() & 0o077 == 0
    }
    #[cfg(windows)]
    {
        is_private_folder(meta)
    }
}

/// The number of the account that the program acts as (`geteuid`), which is the one that makes new files, and which a place that makes a
/// folder for itself keeps to say whose the folder must be (`is_private_folder_of`). A Windows account has no such number, so it is 0 there
/// and there is nobody to tell it from.
pub fn effective_user() -> u32 {
    #[cfg(unix)]
    {
        // SAFETY: geteuid takes nothing and cannot fail.
        unsafe { libc::geteuid() }
    }
    #[cfg(windows)]
    {
        0
    }
}

/// `is_own_private_folder` for the account `owner`, which a place that named its folder after it asked `effective_user` for: a folder
/// that is that account's and that the group and the others cannot enter. On Windows it is what `is_private_folder` says, and `owner`
/// is not asked.
pub fn is_private_folder_of(meta: &std::fs::Metadata, owner: u32) -> bool {
    #[cfg(unix)]
    {
        meta.is_dir() && meta.uid() == owner && meta.mode() & 0o077 == 0
    }
    #[cfg(windows)]
    {
        let _ = owner;
        is_private_folder(meta)
    }
}

/// Whether a file or a folder that was looked at belongs to the account that the program acts as (`uid` against `geteuid`). The standard
/// library does not read the owner of a Windows file, and everything that Cursio keeps there lies under the person's own profile, so there
/// it is taken to be theirs.
pub fn is_owned_by_me(meta: &std::fs::Metadata) -> bool {
    #[cfg(unix)]
    {
        meta.uid() == effective_user()
    }
    #[cfg(windows)]
    {
        let _ = meta;
        true
    }
}

/// The bytes of a name that git (or any program that prints a path) gave, as a name: where a system's names are bytes the bytes are the
/// name; where they are text (Windows) the bytes are read as UTF-8, which is what git prints there, and a byte that is not UTF-8 is a
/// replacement character.
pub fn os_str_from_bytes(bytes: &[u8]) -> std::borrow::Cow<'_, std::ffi::OsStr> {
    #[cfg(unix)]
    {
        std::borrow::Cow::Borrowed(<std::ffi::OsStr as OsStrExt>::from_bytes(bytes))
    }
    #[cfg(windows)]
    {
        std::borrow::Cow::Owned(std::ffi::OsString::from(String::from_utf8_lossy(bytes).into_owned()))
    }
}

/// A path as git printed it, as a path of this machine: on a Unix exactly what was printed. Git on Windows writes `/` between the folders of a
/// path (`C:/Users/me/repo`) where the machine writes `\`, so what it printed is turned into the machine's own spelling.
pub fn git_path(printed: &str) -> PathBuf {
    #[cfg(unix)]
    {
        PathBuf::from(printed)
    }
    #[cfg(windows)]
    {
        PathBuf::from(printed.replace('/', "\\"))
    }
}

/// Whether two paths are one place by their words: on a Unix exactly when they are equal, as every caller wrote it; on Windows the spelling is
/// not told apart (`C:/a` and `c:\A` are one place, and the `\\?\` that `canonicalize` puts in front of a path is no part of it).
pub fn same_place(a: &Path, b: &Path) -> bool {
    #[cfg(unix)]
    {
        a == b
    }
    #[cfg(windows)]
    {
        place_key(&a.to_string_lossy()) == place_key(&b.to_string_lossy())
    }
}

/// A place as text that is the same for every spelling that `same_place` takes for one place: on a Unix the path as it is written, on Windows its `place_key` (`\` between the folders, no
/// `\\?\` in front, no difference of case). A kept answer that is filed under a place asks for this, so that what was kept under one spelling of a file is found, and let go of, under the others.
pub fn place_text(path: &Path) -> String {
    #[cfg(unix)]
    {
        path.to_string_lossy().into_owned()
    }
    #[cfg(windows)]
    {
        place_key(&path.to_string_lossy())
    }
}

/// Whether `path` is `root` or lies under it, by their words: `Path::starts_with` on a Unix, and on Windows after the spelling is made the same
/// (see `same_place`).
pub fn is_within(path: &Path, root: &Path) -> bool {
    #[cfg(unix)]
    {
        path.starts_with(root)
    }
    #[cfg(windows)]
    {
        keys_within(&place_key(&path.to_string_lossy()), &place_key(&root.to_string_lossy()))
    }
}

/// Whether a path of Windows leaves the disks of this computer: a share (`\\host\share\a`, `//host/share/a`, `\\?\UNC\host\share\a`) or a device (`\\.\pipe\a`, `\\?\GLOBALROOT\a`, a volume by its
/// number). To ask the disk about one is to go to the network, with the name of the person and a hash of the password, or to an object of the system that may never answer. A path with a drive, in the
/// short spelling or the long one, is of this computer, and a Unix has no such path: every one is as it was.
pub fn is_far(path: &Path) -> bool {
    use std::path::{Component, Prefix};
    matches!(path.components().next(), Some(Component::Prefix(prefix)) if !matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)))
}

/// Whether `path`, which an agent or a program wrote, is far (`is_far`) from the folder `base` that a Thread works in: it is a share or a device that is not below `base`, which may be on a share itself. The disk is not
/// asked about such a path. Where there is no folder, or an empty one (below which everything is, by the words), every share and device is far.
pub fn is_far_from(path: &Path, base: Option<&Path>) -> bool {
    is_far(path) && !base.filter(|base| !base.as_os_str().is_empty()).is_some_and(|base| is_within(path, base))
}

/// The first of `folders` that holds `path` by their words (`is_within`), or none: which folder of a Thread a file that its words name is in, however Windows spells the folder and the path (a share in capitals, a drive in
/// small letters, `/` for `\`, the long form `\\?\`). A folder that is empty holds nothing: everything is below it by the words, and it is no place that anything works in (`is_far_from` says the same of a base that is
/// empty). A path that no folder holds is no file of the Thread, on whatever disk it is, and the disk is not asked about it.
pub fn first_holding<'a>(path: &Path, folders: impl IntoIterator<Item = &'a Path>) -> Option<&'a Path> {
    folders.into_iter().find(|folder| !folder.as_os_str().is_empty() && is_within(path, folder))
}

#[cfg(any(test, test_support))]
thread_local! {
    /// How many keys of places (`place_key`) this thread has made: a test holds the work that a question about places does to a count of them, as a clock says little of a slow disk or a busy computer.
    static KEYS_MADE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many keys of places (`place_key`) this thread has made so far.
#[cfg(any(test, test_support))]
pub fn keys_made() -> usize {
    KEYS_MADE.with(std::cell::Cell::get)
}

/// The spelling of a path that Windows does not tell apart: `\` between the folders, lower case, no `\\?\` in front of a path that was made whole,
/// and no `\` at its end unless the path is a drive's root.
///
/// How close this is to what NTFS does, which is the truth here: NTFS tells two names apart by putting each UTF-16 letter of them through the
/// `$UpCase` table that its volume was made with (one letter to one letter, the capital of the letter, for the first plane of Unicode only), and
/// `to_lowercase` gives Unicode's small letter, with a rule of its own for the Greek sigma at the end of a word. They answer the same for the Latin,
/// Greek and Cyrillic letters that names are made of (`Работа` and `РАБОТА` are one folder on the disk and here). They differ for a few letters that
/// no folder is named with: the Kelvin, Angstrom and Ohm signs and the capital sharp s (here one name with `k`, `å`, `ω` and `ß`; NTFS folds no
/// capital down and keeps them apart), the small final sigma `ς` (here apart from `σ`; NTFS makes both a capital `Σ`), and the letters outside the
/// first plane (Deseret and the like), which NTFS does not fold and `to_lowercase` does. A folder that was made case-sensitive for WSL is the other
/// exception. The key decides by the words whether two places are one; nothing here asks the disk.
#[cfg(any(windows, any(test, test_support)))]
pub fn place_key(path: &str) -> String {
    #[cfg(any(test, test_support))]
    KEYS_MADE.with(|made| made.set(made.get() + 1));
    let path = path.replace('/', "\\");
    let whole = match path.strip_prefix("\\\\?\\UNC\\") {
        Some(rest) => format!("\\\\{rest}"),
        None => path.strip_prefix("\\\\?\\").map(str::to_string).unwrap_or(path),
    };
    let trimmed = whole.trim_end_matches('\\');
    let kept = if trimmed.len() <= 2 && trimmed.ends_with(':') { whole.as_str() } else { trimmed };
    kept.to_lowercase()
}

/// Whether `path` is `root` or lies under it, of two keys from `place_key`: a folder is not inside another that only begins as its name does.
#[cfg(any(windows, any(test, test_support)))]
fn keys_within(path: &str, root: &str) -> bool {
    let root = root.trim_end_matches('\\');
    path.trim_end_matches('\\') == root || path.strip_prefix(root).is_some_and(|rest| rest.starts_with('\\'))
}

/// What a set of `Places` says of one path.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    /// Some place holds the path: it begins with the place as `Path::starts_with` reads it, or is in it by the words of the system (`is_within`).
    pub anywhere: bool,
    /// The place that holds the path by the words and has the most parts, the first given of those that have as many: its number in the order the places were given.
    pub deepest: Option<usize>,
}

/// Places that are asked about one path after another (the folders that the Threads of a search were in, against the folders of the projects of a window). Asking each place in turn (`is_within`) is two keys
/// (`place_key`, a copy of the text in lower case) for each place on Windows, so a search over three thousand Threads against a hundred and twenty places made hundreds of thousands of them for each letter that was
/// typed. Here the places are written out once, and a path is asked of them by its own key and the keys of the folders above it, which is the same answer for every path that is spelled plainly. A path that is not
/// (a `.` part, a name that is empty between two `\`, a drive with no `\` after it, which `Path` reads out and the words of the system do not) is asked of each place in turn, as it was, and so is every path when
/// a place is spelled so. A Unix has one spelling for a place and asks each in turn: `Path::starts_with` is a few comparisons.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Places {
    /// Each place as it was given, and how many parts it has.
    each: Vec<(PathBuf, usize)>,
    /// Windows: the key of each place without the `\` that closes it, with the most parts that a place of that key has, and the first place that has so many.
    #[cfg(windows)]
    keys: std::collections::HashMap<String, (usize, usize)>,
    /// Windows: whether the key of every place says all that the place does, so that a path may be asked by its key.
    #[cfg(windows)]
    plain: bool,
}

/// Whether a key (`place_key`) says all that the path does: it is no empty key, has no `.` part, no empty name between two `\` (the two that begin the name of a share are the key's own), and is no drive with
/// something that is not a `\` after it (`c:a` is a folder of the drive's current folder).
#[cfg(windows)]
fn is_plain_key(key: &str) -> bool {
    let bytes = key.as_bytes();
    let drive_relative = bytes.get(1) == Some(&b':') && bytes.get(2).is_some_and(|after| *after != b'\\');
    let body = key.strip_prefix("\\\\").unwrap_or(key);
    !key.is_empty() && !drive_relative && !body.contains("\\\\") && key != "." && !key.starts_with(".\\") && !key.contains("\\.\\") && !key.ends_with("\\.")
}

impl Places {
    /// The places, in the order that `Held::deepest` numbers them.
    pub fn new<'a>(places: impl IntoIterator<Item = &'a Path>) -> Places {
        let each: Vec<(PathBuf, usize)> = places.into_iter().map(|place| (place.to_path_buf(), place.components().count())).collect();
        #[cfg(windows)]
        {
            let mut keys: std::collections::HashMap<String, (usize, usize)> = std::collections::HashMap::new();
            let mut plain = true;
            for (at, (place, parts)) in each.iter().enumerate() {
                let key = place_key(&place.to_string_lossy());
                plain &= is_plain_key(&key);
                let closed = key.trim_end_matches('\\');
                match keys.get_mut(closed) {
                    Some(held) if *parts > held.0 => *held = (*parts, at),
                    Some(_) => {}
                    None => {
                        keys.insert(closed.to_string(), (*parts, at));
                    }
                }
            }
            Places { each, keys, plain }
        }
        #[cfg(not(windows))]
        {
            Places { each }
        }
    }

    /// What the places say of `path`: the same as asking each in turn whether it begins with the place (`Path::starts_with`) or is in it by the words (`is_within`), and which of those that hold it has the most parts.
    pub fn ask(&self, path: &Path) -> Held {
        #[cfg(windows)]
        if let Some(held) = self.ask_by_keys(path) {
            return held;
        }
        self.ask_in_turn(path)
    }

    /// Each place in turn.
    fn ask_in_turn(&self, path: &Path) -> Held {
        let mut anywhere = false;
        let mut deepest: Option<(usize, usize)> = None;
        for (at, (place, parts)) in self.each.iter().enumerate() {
            let by_words = is_within(path, place);
            // On a Unix the words are the names, and a place is asked once.
            let by_names = if cfg!(windows) { path.starts_with(place) } else { by_words };
            anywhere |= by_words || by_names;
            if by_words && deepest.is_none_or(|(most, _)| *parts > most) {
                deepest = Some((*parts, at));
            }
        }
        Held { anywhere, deepest: deepest.map(|(_, at)| at) }
    }

    /// The key of the path and of each folder above it, asked of the keys of the places: None where the path or a place is not spelled plainly.
    #[cfg(windows)]
    fn ask_by_keys(&self, path: &Path) -> Option<Held> {
        if !self.plain {
            return None;
        }
        let key = place_key(&path.to_string_lossy());
        if !is_plain_key(&key) {
            return None;
        }
        let mut deepest: Option<(usize, usize)> = None;
        let mut consider = |above: &str| {
            if let Some(&(parts, at)) = self.keys.get(above)
                && deepest.is_none_or(|(most, first)| parts > most || (parts == most && at < first))
            {
                deepest = Some((parts, at));
            }
        };
        for (cut, _) in key.match_indices('\\') {
            consider(&key[..cut]);
        }
        consider(key.trim_end_matches('\\'));
        Some(Held { anywhere: deepest.is_some(), deepest: deepest.map(|(_, at)| at) })
    }
}

/// What follows `folder` in `path`, where both are text: the part of `path` after the folder and the one separator that ends it (`src\a.rs` for
/// `C:\Work\App\src\a.rs` in `c:/work/app`), as it was written. None where `path` is not inside the folder, or is the folder itself. The folder is
/// found by `place_key`, the rule that says whether two places are one, so that this and `same_place` cannot differ: `/` and `\` alike, no
/// difference of case, the drive letter's too, a `\\?\` in front of either, and any number of separators at the end of the folder. The key of a
/// path says nothing of where its folder ends in the text (a capital letter may take more bytes than its small one), so it is the text that is
/// cut, at each separator in turn, and the key of the front is held against the key of the folder: the first front that is equal ends it. A
/// separator ends a word for `to_lowercase` too, so the key of a front is the front of the key.
///
/// The cut is made no further than the folder can reach: the key of a front is made of what is written in it and is no shorter than a third of that
/// (the Kelvin sign is three bytes and its small letter one); what stands at the end of a front is a run of separators that the key drops (at the root of
/// a drive it keeps them, one for one), and the most that is dropped in front is the eight bytes of `\\?\UNC\`. So the front that is the folder ends at a
/// separator that is no further than three times the folder's key and ten bytes (`reach` is four times and sixteen, to be on the safe side), and a
/// separator that is further is not looked at. Without that a text that an agent wrote (a path of a hundred thousand separators) was cut at each of
/// them in turn, and each cut was as long as the front: 17 s for 100 KB.
///
/// Nor is the key of a front made for every separator that is reached: that was the same cut for a folder of a hundred kilobytes (it is the folder's length that gives the reach), and a
/// report of a hook may give a folder and a path of half a megabyte each. The key of a front is told by its length as the text is walked once: the letters of it in their small forms (a
/// `/` is a `\`), and the same to the last letter that is no separator (where the key of a front ends, as it drops the separators at its end), less the four bytes that a `\\?\` in front
/// loses and the six that a `\\?\UNC\` does. A front is made into its key where that length is the folder's, and the first separator of a run is the one that asks (the key of the rest is the
/// same); the front of a drive's root, which keeps its separators, is asked at each separator that gives its length.
#[cfg(any(windows, any(test, test_support)))]
pub fn inside_text<'a>(path: &'a str, folder: &str) -> Option<&'a str> {
    let folder = place_key(folder);
    let reach = folder.len() * 4 + 16;
    // The key of what comes before the char: all of it (`whole`), and as far as the last letter that is no separator (`letters`).
    let (mut whole, mut letters, mut after_separator) = (0usize, 0usize, false);
    for (at, c) in path.char_indices() {
        if at > reach {
            break;
        }
        let separator = matches!(c, '\\' | '/');
        if separator {
            let lost = [0usize, 4, 6];
            let by_letters = !after_separator && lost.iter().any(|&lost| letters.checked_sub(lost) == Some(folder.len()));
            let by_whole = lost.iter().any(|&lost| {
                letters.checked_sub(lost).is_some_and(|kept| kept <= 2) && [whole, whole + 1].iter().any(|&length| length.checked_sub(lost) == Some(folder.len()))
            });
            // With its separator the front of `C:\a` is `C:\`, the root of the drive; without it, `C:`, which is the drive's own current folder.
            if (by_letters || by_whole) && (place_key(&path[..=at]) == folder || place_key(&path[..at]) == folder) {
                return Some(&path[at + 1..]);
            }
        }
        whole += if separator { 1 } else { c.to_lowercase().map(char::len_utf8).sum::<usize>() };
        if !separator {
            letters = whole;
        }
        after_separator = separator;
    }
    None
}

/// The real path of a place, as `fs::canonicalize` says it: the links followed, the `.` and `..` gone. Windows says it in the long spelling
/// (`\\?\C:\Users\me`), which git does not take as the place of a folder, which a program cannot be started in, and which nobody reads; the
/// spelling that people and programs write (`C:\Users\me`) is given instead, and the long one stays only where the short one cannot name the
/// place (see `plain_spelling`). A file that another writer has just put a new one over is no answer here, as it is none for `canonicalize`,
/// which this asks. A Unix says what it always said.
pub fn canonical(path: impl AsRef<Path>) -> io::Result<PathBuf> {
    canonicalize(path.as_ref()).map(|real| plain(&real))
}

/// What `read` says of what lies at `path`, asked of the disk on the thread that draws the window: it is asked on a thread of its own and waited for a blink (`stuck_disk::looked_in`, a look of `kind`), so that a path on a
/// mount that does not answer holds no frame and no key. None when the disk did not answer.
pub fn asked_in_time<T: Send + 'static>(kind: &str, path: &Path, read: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    crate::stuck_disk::looked_in(kind, path, read)
}

/// A path with the long spelling of Windows (`\\?\C:\a`, `\\?\UNC\host\share\a`) put in the short one that git, a program and a person take
/// (`C:\a`, `\\host\share\a`), where the short one names the same place (see `plain_spelling`); every other path is as it is. It is the one place
/// that says where a path leaves the program: to git as a folder to make or to run in, to a program as its folder or its argument, to a person in a
/// line. `canonical` has it for a path that is read from the disk; a path that was made up of parts (a folder that does not exist yet) is given
/// here. A Unix has no such spelling, and every path is as it is.
pub fn plain(path: &Path) -> PathBuf {
    #[cfg(unix)]
    {
        path.to_path_buf()
    }
    #[cfg(windows)]
    {
        path.to_str().and_then(plain_spelling).map_or_else(|| path.to_path_buf(), PathBuf::from)
    }
}

/// The words of a real path of Windows without the `\\?\` that `canonicalize` puts in front of them: `\\?\C:\a` is `C:\a`, and
/// `\\?\UNC\host\share\a` is `\\host\share\a`. None where the short spelling would not name the same place: a path that is of no drive and no
/// share (a device, a volume by its number), one that has 248 letters or more, which a file cannot be made in by the short spelling, and
/// one with a part that the short spelling reads otherwise (it ends in a dot or a space, or is a name that Windows keeps for a device). The
/// letters are counted as Windows counts them, in UTF-16 units: a letter outside the first plane of Unicode (an emoji, the rarer Chinese
/// characters) is two, so a path of 130 of them is 260 long and not 130.
#[cfg(any(windows, any(test, test_support)))]
fn plain_spelling(real: &str) -> Option<String> {
    /// From this many UTF-16 units a folder cannot be made by its short spelling (`CreateDirectory`), and a file needs room in it besides: the path stays in the long one.
    const LONG_FROM: usize = 248;
    let plain = match real.strip_prefix(r"\\?\UNC\") {
        Some(rest) => format!(r"\\{rest}"),
        None => {
            let rest = real.strip_prefix(r"\\?\")?;
            let drive = rest.as_bytes();
            if !(drive.len() >= 2 && drive[0].is_ascii_alphabetic() && drive[1] == b':' && (drive.len() == 2 || drive[2] == b'\\')) {
                return None;
            }
            rest.to_string()
        }
    };
    // The first part is the drive (or nothing, before the name of a host), and is no name to be looked at.
    let says_the_same = plain.encode_utf16().count() < LONG_FROM && plain.split('\\').skip(1).all(is_a_name_the_short_spelling_keeps);
    says_the_same.then_some(plain)
}

/// Whether the short spelling of a path reads one part of it as it was made: not a name that Windows keeps for a device (`con`, `nul`, `com1`,
/// also with an extension), and not one that it takes the last dot or space off.
#[cfg(any(windows, any(test, test_support)))]
fn is_a_name_the_short_spelling_keeps(part: &str) -> bool {
    let stem = part.split('.').next().unwrap_or_default().to_ascii_lowercase();
    let numbered = stem.len() == 4 && (stem.starts_with("com") || stem.starts_with("lpt")) && matches!(stem.as_bytes()[3], b'1'..=b'9');
    !(numbered || matches!(stem.as_str(), "con" | "prn" | "aux" | "nul") || part.ends_with('.') || part.ends_with(' '))
}

/// The device that Windows keeps `name` for, in capitals: `CON`, `PRN`, `AUX`, `NUL`, the console's own two (`CONIN$`, `CONOUT$`), `COM0` to `COM9` and `LPT0` to `LPT9`, and `COM` and `LPT` with a
/// superscript one, two or three (`COM\u{b9}`, which the system reads as a port as it reads `COM1`), in any case, with any ending after a dot (`nul.txt` is the device too, on the builds that still read it
/// so) and with blanks between the name and that dot (`nul .txt`). None for any other name: `COM10`, `CONIN` and `CONOUT` are names. This is the table that the places which make a name from a word ask: the
/// Files panel says it in words, a fetch turns the name away by it and an id that would be one is changed, so that they do not say different things of one name. A caller that makes a name says whether
/// the system is Windows.
pub fn device_named(name: &str) -> Option<String> {
    let stem = name.split('.').next().unwrap_or(name).trim_end().to_ascii_uppercase();
    let numbered = |digits: Option<&str>| {
        digits.is_some_and(|digits| {
            let mut letters = digits.chars();
            matches!((letters.next(), letters.next()), (Some('0'..='9' | '\u{b9}' | '\u{b2}' | '\u{b3}'), None))
        })
    };
    let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$") || numbered(stem.strip_prefix("COM")) || numbered(stem.strip_prefix("LPT"));
    device.then_some(stem)
}

/// Whether `name` is one that Windows keeps for a device (`device_named`): it is no file and no folder there. A caller that makes a name says whether the system is Windows.
pub fn names_a_device(name: &str) -> bool {
    device_named(name).is_some()
}

/// A place as it is said to a person, or put on the clipboard for them: the words that `Path::display` gives, and on Windows without the `\\?\` that
/// `canonicalize` puts in front of a path (`\\?\C:\work\app` is `C:\work\app`), where the short spelling names the same place (see `plain_spelling`).
/// A Unix says what `display` says.
pub fn said(path: &Path) -> String {
    let text = path.display().to_string();
    #[cfg(windows)]
    {
        plain_spelling(&text).unwrap_or(text)
    }
    #[cfg(not(windows))]
    {
        text
    }
}

/// A relative path as git spells a name: `/` between the folders on every system, where Windows writes `\`. It is the spelling of what git
/// prints (`ls-files`, `status`) and of what a project's own files name, so a name that is looked for in them is told this way. A Unix says
/// the words of the path.
pub fn git_name(path: &Path) -> String {
    #[cfg(unix)]
    {
        path.to_string_lossy().into_owned()
    }
    #[cfg(windows)]
    {
        path.to_string_lossy().replace('\\', "/")
    }
}

/// Fills `bytes` with the random numbers that the system gives to programs, or says that it has none to give: a key that is made of less
/// is a key that can be guessed, so the one who asked makes no key. A Unix reads them from `/dev/urandom`, as the places that make a key
/// always did, and Windows is asked for its own generator (`BCryptGenRandom`). A buffer with nothing in it is filled at once.
pub fn random_bytes(bytes: &mut [u8]) -> Option<()> {
    #[cfg(unix)]
    {
        use std::io::Read as _;
        std::fs::File::open("/dev/urandom").ok()?.read_exact(bytes).ok()
    }
    #[cfg(windows)]
    {
        system_random::fill(bytes)
    }
}

/// The generator of random numbers of Windows, called by hand as the other calls of the system that no crate of the tree has.
#[cfg(windows)]
mod system_random {
    #[link(name = "bcrypt")]
    unsafe extern "system" {
        fn BCryptGenRandom(algorithm: *mut std::ffi::c_void, buffer: *mut u8, count: u32, flags: u32) -> i32;
    }

    /// `BCRYPT_USE_SYSTEM_PREFERRED_RNG`: the generator that the system itself prefers, which needs no handle to be asked.
    const SYSTEM_PREFERRED: u32 = 0x0000_0002;

    /// Fills the buffer, a part at a time for a buffer that is longer than a call can say. The status is not below zero when it worked.
    pub fn fill(bytes: &mut [u8]) -> Option<()> {
        for part in bytes.chunks_mut(u32::MAX as usize) {
            // SAFETY: `part` can be written for the length that is given, and with the flag above no handle is asked for.
            let status = unsafe { BCryptGenRandom(std::ptr::null_mut(), part.as_mut_ptr(), part.len() as u32, SYSTEM_PREFERRED) };
            if status < 0 {
                return None;
            }
        }
        Some(())
    }
}

/// Sets the time at which a file or a folder was last written. A Unix does it through a handle that was opened to read, as the code always
/// did; Windows needs the right to write the attributes (which a file that is read-only gives all the same), and a folder is opened with
/// the flag that lets a folder be opened at all.
pub fn set_modified(path: &Path, when: std::time::SystemTime) -> io::Result<()> {
    #[cfg(unix)]
    {
        std::fs::File::open(path)?.set_modified(when)
    }
    #[cfg(windows)]
    {
        const FILE_WRITE_ATTRIBUTES: u32 = 0x0000_0100;
        const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
        // The traits of the system are named whole: the twin of `OpenOptionsExt` above has a `custom_flags` of its own.
        let mut options = std::fs::OpenOptions::new();
        std::os::windows::fs::OpenOptionsExt::access_mode(&mut options, FILE_WRITE_ATTRIBUTES);
        std::os::windows::fs::OpenOptionsExt::custom_flags(&mut options, FILE_FLAG_BACKUP_SEMANTICS);
        options.open(path)?.set_modified(when)
    }
}

/// Puts the file at `from` in the place of the file at `to` in one step (`std::fs::rename`), so that a reader sees the old file or the whole
/// new one and never half. A Windows refuses it for a moment when another writer is putting a file over the same one, or a program that
/// reads the file (a virus scanner, a search index) holds it without letting it be replaced: the answer is `access denied` or `in use`, and
/// the same rename a moment later goes through. So there it is tried again, for a second at most, before the refusal is told, and told in
/// words that say what is likely (`windows_rename::HELD`); a file that is marked read-only is told at once, for no wait mends that
/// (`windows_rename::READ_ONLY`). A Unix says what its rename says. Every place of Cursio that puts one of its own
/// files or folders over another asks this and not `std::fs::rename` (`win_rules` counts the ones that do not).
pub fn rename_over(from: impl AsRef<Path>, to: impl AsRef<Path>) -> io::Result<()> {
    #[cfg(unix)]
    {
        std::fs::rename(from, to)
    }
    #[cfg(windows)]
    {
        windows_rename::over(from.as_ref(), to.as_ref(), false)
    }
}

/// `rename_over` for a write that is asked on the window's own thread and is made again by whatever comes next (`atomic_file::write_quick`): a
/// refusal that a moment mends is tried again for a few milliseconds and no more, where `rename_over` waits a second and the window would stand
/// still for as long, at every write, for a file that a program holds for good. A Unix says what its rename says, at once, in both.
pub fn rename_over_quick(from: impl AsRef<Path>, to: impl AsRef<Path>) -> io::Result<()> {
    #[cfg(unix)]
    {
        std::fs::rename(from, to)
    }
    #[cfg(windows)]
    {
        windows_rename::over(from.as_ref(), to.as_ref(), true)
    }
}

/// The text of a file that a program or a person saved, read as Cursio reads text. A Windows editor, and PowerShell 5.1 where it is told
/// `-Encoding UTF8`, puts three bytes (a byte-order mark) in front of the text. A JSON or a TOML parser takes them for a first character
/// that no document has, and a settings file that was whole was told as `not valid JSON, line 1 column 1`: the mark is taken off here.
/// What PowerShell 5.1 saves with `>` and `Out-File` is UTF-16, which is not text to Cursio at all: it is refused in words that say how the
/// file is saved, where the system's own (`stream did not contain valid UTF-8`) say only that something is wrong. A Unix reads what
/// `std::fs::read_to_string` reads and says what it says.
pub fn read_text(path: &Path) -> io::Result<String> {
    #[cfg(unix)]
    {
        std::fs::read_to_string(path)
    }
    #[cfg(windows)]
    {
        let bytes = std::fs::read(path)?;
        if let Some(words) = crate::import::wide_words(&bytes) {
            return Err(io::Error::new(io::ErrorKind::InvalidData, words));
        }
        // The words that `io_words::why` gives the system's own refusal of bytes that are not text.
        let mut text = String::from_utf8(bytes).map_err(|_| io::Error::new(io::ErrorKind::InvalidData, crate::io_words::NOT_TEXT_WORDS))?;
        drop_text_mark(&mut text);
        Ok(text)
    }
}

/// `read_text` for a file of another program that Cursio looks at or changes (an agent's settings, the list of its servers, a shell's startup file, an extension in a project's folder). A pipe, a
/// socket or a device at its place is turned away in words before anything is read: opened for reading, a pipe waits for ever for a program to write to it, and a link to `/dev/zero`, which a
/// folder of an archive or of a stranger may hold under the name of a settings file, has no end, so that its text fills the memory of the computer (`read_note` and `read_plain` are the same for
/// what has a size to be told). A folder, a file that is not there and a file that is not text are left to the read, which says each in its own words.
pub fn read_their_text(path: &Path) -> io::Result<String> {
    refuse_a_pipe_or_device(path)?;
    read_text(path)
}

/// The bytes of a file of another program, as `read_their_text` reads its text: for the file that may be no text at all (a shell's startup file with a letter in Latin-1 in a comment).
pub fn read_their_bytes(path: &Path) -> io::Result<Vec<u8>> {
    refuse_a_pipe_or_device(path)?;
    std::fs::read(path)
}

/// An error in words when what is at `path` (a link is followed) is neither a file nor a folder; nothing when it is one, or is not there, or cannot be looked at (the read says why).
pub fn refuse_a_pipe_or_device(path: &Path) -> io::Result<()> {
    match std::fs::metadata(path) {
        Ok(meta) if !meta.is_file() && !meta.is_dir() => Err(io::Error::other(tr!("it is not a file or a folder"))),
        _ => Ok(()),
    }
}

/// What a person or a program saved as text, as far as `most` bytes of it, read as Cursio reads text (`read_text`): nothing when it cannot
/// be read or is not text. For files that someone else made and that may be of any size, as the files of `~/.ssh` are, where a Windows
/// editor puts a mark in front of the first word and the ssh of Windows reads past it.
pub fn read_text_up_to(path: &Path, most: u64) -> Option<String> {
    use std::io::Read as _;
    let mut text = String::new();
    std::fs::File::open(path).ok()?.take(most).read_to_string(&mut text).ok()?;
    drop_text_mark(&mut text);
    Some(text)
}

/// The most of a note that is read (`read_note`): the path of a git folder is the longest thing that one holds.
const MOST_NOTE: u64 = 16 << 10;

/// A short note that a program keeps in a folder where someone else may have put anything (the `.git` file of a Worktree, `commondir`): its text, when it is a plain file of the size of a
/// note, and nothing for a link to a device that has no end, a pipe that never answers or a file of gigabytes, which the folder of an archive or of a stranger may hold in its place and
/// which a plain read waits for ever on or fills the memory with.
pub fn read_note(path: &Path) -> Option<String> {
    read_plain(path, MOST_NOTE)
}

/// The same for a file that is longer than a note but that has an end (the mark that a task keeps in git's folder lists the files that were copied to
/// it): its text, when it is a plain file of at most `most` bytes, and nothing for a pipe, a link to a device or a larger file.
pub fn read_plain(path: &Path, most: u64) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > most {
        return None;
    }
    std::fs::read_to_string(path).ok()
}

/// The same for text that is read already: the mark is the first character of it. A Unix leaves the text as it is.
pub fn drop_text_mark(text: &mut String) {
    #[cfg(windows)]
    if text.starts_with('\u{feff}') {
        text.drain(..'\u{feff}'.len_utf8());
    }
    #[cfg(unix)]
    let _ = text;
}

/// What is piped into a verb as text, read to its end. Windows PowerShell 5.1 puts the mark of UTF-8 in front of what it pipes to a program when its output encoding is UTF-8
/// (`Get-Content notes.txt | cursio send`), and a message, a text to type or a list that begins with it is not the one that was meant; the mark is taken off (`drop_text_mark`). A Unix
/// leaves the text as it is. What is not text is the failure that `read_to_string` gives.
pub fn read_piped(input: &mut (impl io::Read + ?Sized)) -> io::Result<String> {
    let mut text = String::new();
    input.read_to_string(&mut text)?;
    drop_text_mark(&mut text);
    Ok(text)
}

/// One line of what is piped in, as `read_line` reads it (the line end is kept), with the mark taken off the front of it: the answer of a person who is asked `[y/N]` by a pipe
/// (`'y' | cursio completions install zsh`) begins with it in Windows PowerShell 5.1, and `\u{feff}y` is no yes.
pub fn read_piped_line(input: &mut (impl io::BufRead + ?Sized)) -> io::Result<String> {
    let mut line = String::new();
    input.read_line(&mut line)?;
    drop_text_mark(&mut line);
    Ok(line)
}

/// Takes the byte-order mark off the front of a line that was read from a file that a Windows program saved. The first line of a file of
/// JSON lines is the one that has it, and a line that begins with it is not JSON, so what the line said (the folder of a session, its first
/// words) was lost. A Unix leaves the line as it is.
pub fn drop_mark(line: &mut Vec<u8>) {
    #[cfg(windows)]
    if line.starts_with(&[0xEF, 0xBB, 0xBF]) {
        line.drain(..3);
    }
    #[cfg(unix)]
    let _ = line;
}

/// `drop_mark` for a line that is a part of a buffer that is not to be changed: what is after the mark.
pub fn without_mark(line: &[u8]) -> &[u8] {
    #[cfg(windows)]
    if let Some(rest) = line.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return rest;
    }
    line
}

/// `std::fs::canonicalize`, with one answer taken for no answer on Windows: the name of a file that was deleted while a program still held
/// it open. A file that another writer has just put a new one over is in that state for as long as a reader holds it, and a path asked for
/// in that moment can come back as `\\?\C:\$Extend\$Deleted\...`, a place that no one may make a file in, so the second writer of a state
/// file was told `access denied` for a folder that was never its own. The caller that cannot find the real path goes by the path it has.
/// A Unix says what it always said.
pub fn canonicalize(path: &Path) -> io::Result<PathBuf> {
    // A test that counts what is asked of the disk (`testkit::disk_watch`) is told here, and a share it watches is not asked.
    #[cfg(any(test, test_support))]
    if let Some(answer) = crate::testkit::disk_watch::meet(path) {
        return answer;
    }
    let real = std::fs::canonicalize(path)?;
    #[cfg(windows)]
    if is_a_deleted_name(&real) {
        return Err(io::Error::new(io::ErrorKind::NotFound, "the file was replaced while it was being looked up"));
    }
    Ok(real)
}

/// Whether a path is where NTFS keeps a file that was deleted while a program still held it open: `\$Extend\$Deleted\` on a drive.
#[cfg(windows)]
fn is_a_deleted_name(path: &Path) -> bool {
    use std::path::Component;
    let mut parts = path.components().filter_map(|part| if let Component::Normal(name) = part { Some(name) } else { None });
    parts.next().is_some_and(|name| name.eq_ignore_ascii_case("$Extend")) && parts.next().is_some_and(|name| name.eq_ignore_ascii_case("$Deleted"))
}

/// The rename that is tried again where Windows refuses it for a moment.
#[cfg(windows)]
mod windows_rename {
    use std::io;
    use std::path::Path;
    use std::time::{Duration, Instant};

    /// How long a refusal is tried again: far longer than a writer or a scanner holds a file, and short enough for a refusal that does not go
    /// away (a program that holds the file for good) to be told while the person still waits.
    const PATIENCE: Duration = Duration::from_secs(1);
    /// How long it is tried again for a write that is asked on the window's own thread (`rename_over_quick`): long enough for a second writer
    /// that is putting its file over the same one (a rename takes well under a millisecond), too short for the window to be seen standing still.
    const QUICK: Duration = Duration::from_millis(30);
    /// `ERROR_SHARING_VIOLATION` and `ERROR_LOCK_VIOLATION`: the file is in use by another program.
    const IN_USE: [i32; 2] = [32, 33];

    /// What a refusal that did not go away is told as, in words that go after a colon. The system's own text (`Access is denied`, or a
    /// sentence in the language of the person's Windows) does not say that a program is holding the file, which is what it nearly always is.
    /// These three are said in the language of the window at the moment that they are made (`tr!`): a card that tells a person that the file of the pointer could not be
    /// put over says it as it is shown, and what an error carries is shown as it is.
    const HELD: &str = tr_const!("another program holds it, or it is read-only, and it did not let go for a second");
    /// The same where the wait was for a few milliseconds (`QUICK`).
    const HELD_QUICK: &str = tr_const!("another program holds it, or it is read-only, and it did not let go at once");
    /// What a file that is marked read-only is told as. Nothing that is waited for mends it, so it is told at once and not after the wait: a
    /// Unix puts a file over one whose mode is 0444 (a rename asks the folder and not the file), a Windows will not.
    const READ_ONLY: &str = tr_const!("it is marked read-only");

    /// Whether the refusal is one that a moment mends: access denied (which is also what a file that is read-only says), or in use.
    fn for_the_moment(error: &io::Error) -> bool {
        error.kind() == io::ErrorKind::PermissionDenied || error.raw_os_error().is_some_and(|code| IN_USE.contains(&code))
    }

    /// Whether the file at `place` carries the read-only mark, which is the one cause of `access denied` that can be read before the wait.
    fn is_read_only(place: &Path) -> bool {
        std::fs::metadata(place).is_ok_and(|meta| meta.is_file() && meta.permissions().readonly())
    }

    /// One try of the rename: the system's, and in a test first the refusal that the test lined up for its own thread (`refusals`).
    fn try_once(from: &Path, to: &Path) -> io::Result<()> {
        #[cfg(any(test, test_support))]
        if let Some(code) = refusals::next() {
            return Err(io::Error::from_raw_os_error(code));
        }
        std::fs::rename(from, to)
    }

    /// What a test gives the tries of its own thread before the system is asked: a program that holds a file for the first few tries and lets go, or
    /// that never does, or a refusal that is not of the kind that a moment mends, without a program to hold a file for exactly that long.
    #[cfg(test)]
    pub mod refusals {
        use std::cell::{Cell, RefCell};
        use std::collections::VecDeque;

        #[derive(Default)]
        struct Plan {
            /// The first tries of the thread are refused with these codes, one each.
            first: VecDeque<i32>,
            /// Every try after them is refused with this code, or goes to the system where there is none.
            after: Option<i32>,
        }

        thread_local! {
            static PLAN: RefCell<Plan> = RefCell::new(Plan::default());
            static TRIES: Cell<usize> = const { Cell::new(0) };
        }

        /// Gives the plan back when it is dropped, so that a test that fails in the middle leaves nothing for the next test of its thread.
        pub struct Lined;

        impl Drop for Lined {
            fn drop(&mut self) {
                PLAN.with(|plan| *plan.borrow_mut() = Plan::default());
            }
        }

        /// Refuses the first tries of this thread with `first`, one code each, and every try after them with `after` (the system's own answer where there is none),
        /// and counts the tries from here.
        pub fn line_up(first: &[i32], after: Option<i32>) -> Lined {
            PLAN.with(|plan| *plan.borrow_mut() = Plan { first: first.iter().copied().collect(), after });
            TRIES.with(|tries| tries.set(0));
            Lined
        }

        /// How many tries this thread has made since `line_up`, the refused ones and the system's.
        pub fn tries() -> usize {
            TRIES.with(Cell::get)
        }

        pub(super) fn next() -> Option<i32> {
            TRIES.with(|tries| tries.set(tries.get() + 1));
            PLAN.with(|plan| {
                let mut plan = plan.borrow_mut();
                plan.first.pop_front().or(plan.after)
            })
        }
    }

    /// `quick` is the rename of a write that is asked on the window's own thread: it waits `QUICK` and not `PATIENCE`, and asks more often in
    /// that time (a second writer that has the file for a moment is let go of in a millisecond, and the few tries of a short wait are all it has).
    pub fn over(from: &Path, to: &Path, quick: bool) -> io::Result<()> {
        let (patience, pause, held) = if quick { (QUICK, Duration::from_millis(1), HELD_QUICK) } else { (PATIENCE, Duration::from_millis(5), HELD) };
        let began = Instant::now();
        loop {
            match try_once(from, to) {
                // A folder where the file should go is no program that holds it, and no moment mends it: a Unix says `it is a folder` at once.
                Err(error) if error.kind() == io::ErrorKind::PermissionDenied && to.is_dir() => return Err(io::Error::from(io::ErrorKind::IsADirectory)),
                // A file that is read-only is refused for as long as the mark is on it, so no wait is spent on it (a second at every write is a window
                // that stands still when the file is one that a writer on its thread asks for again and again).
                Err(error) if error.kind() == io::ErrorKind::PermissionDenied && is_read_only(to) => return Err(io::Error::new(error.kind(), tr!(READ_ONLY))),
                Err(error) if for_the_moment(&error) && began.elapsed() < patience => std::thread::sleep(pause),
                // The kind stays what it was, for a caller that goes by it.
                Err(error) if for_the_moment(&error) => return Err(io::Error::new(error.kind(), tr!(held))),
                done => return done,
            }
        }
    }
}

/// The refusals that a test lines up for the rename of its own thread (`windows_rename::refusals`).
#[cfg(all(any(test, test_support), windows))]
pub use windows_rename::refusals as rename_refusals;

/// The twins of the traits that a Unix has and a Windows has not, with the same method names. What each says is in its own comment.
#[cfg(windows)]
mod twins {
    use std::fs::{DirBuilder, File, FileType, Metadata, OpenOptions, Permissions};
    use std::io;

    /// What `OpenOptionsExt` of a Unix adds: the mode a file is made with (the rights of its folder on Windows) and the flags of `open`
    /// (the flags of a Windows `CreateFile` mean other things and are not given here).
    pub trait OpenOptionsExt {
        fn mode(&mut self, mode: u32) -> &mut Self;
        fn custom_flags(&mut self, flags: i32) -> &mut Self;
    }

    impl OpenOptionsExt for OpenOptions {
        fn mode(&mut self, _mode: u32) -> &mut Self {
            self
        }
        fn custom_flags(&mut self, _flags: i32) -> &mut Self {
            self
        }
    }

    /// The mode a folder is made with: the rights of the folder above it on Windows.
    pub trait DirBuilderExt {
        fn mode(&mut self, mode: u32) -> &mut Self;
    }

    impl DirBuilderExt for DirBuilder {
        fn mode(&mut self, _mode: u32) -> &mut Self {
            self
        }
    }

    /// The mode of a file as bits: all a Windows file has is the read-only attribute, which is no write bit for anyone (0444), and
    /// otherwise a write bit for the owner and a read bit for all (0666). There is no exec bit: a program is told by its extension
    /// (`is_executable`).
    pub trait PermissionsExt {
        fn mode(&self) -> u32;
        fn set_mode(&mut self, mode: u32);
    }

    impl PermissionsExt for Permissions {
        fn mode(&self) -> u32 {
            if self.readonly() { 0o444 } else { 0o666 }
        }
        fn set_mode(&mut self, mode: u32) {
            self.set_readonly(mode & 0o222 == 0);
        }
    }

    /// The kind of a file as the bits of a Unix mode say it (`S_IFDIR`, `S_IFLNK`, `S_IFREG`) with the permission bits of
    /// `PermissionsExt`: what a program that tells a file from a folder by `mode() & 0o170000` reads. The size and the times are the ones
    /// of the file (there is no time of the last change of the file's own record on Windows: it is the time of the last write), and
    /// the device and the inode are 0, for the standard library does not give the numbers that Windows has in their place, so a place
    /// that needs to know whether two names are one file asks `file_identity` or `same_file` and is told none where it cannot know. A place that keeps what it read of a file
    /// by the file's numbers and times (`plugin_host::run_files`) takes an inode of 0 for a stamp that names no file, and does not trust the time of change here, which is the time of writing and
    /// can be put back (b4314).
    /// For the same reason a file has one name (`nlink` is 1: the count of hard links is no more in the standard library than the
    /// number of the file is), so a place that counts a file with two names once counts it twice there; and what a file takes on the
    /// disk (`blocks`, in units of 512 bytes as a Unix counts them) is its length rounded up to a whole unit, for the space that Windows
    /// has really given it (a file that is compressed or sparse takes less) is not read by the standard library either.
    pub trait MetadataExt {
        fn mode(&self) -> u32;
        fn size(&self) -> u64;
        fn mtime(&self) -> i64;
        fn mtime_nsec(&self) -> i64;
        fn ctime(&self) -> i64;
        fn ctime_nsec(&self) -> i64;
        fn dev(&self) -> u64;
        fn ino(&self) -> u64;
        fn nlink(&self) -> u64;
        fn blocks(&self) -> u64;
    }

    /// The time as seconds and nanoseconds from the epoch, as a Unix says it: before the epoch the seconds are negative and the
    /// nanoseconds are what is left over.
    fn epoch_parts(time: io::Result<std::time::SystemTime>) -> (i64, i64) {
        match time {
            Ok(time) => match time.duration_since(std::time::UNIX_EPOCH) {
                Ok(after) => (after.as_secs() as i64, i64::from(after.subsec_nanos())),
                Err(before) => {
                    let before = before.duration();
                    let nanos = i64::from(before.subsec_nanos());
                    if nanos == 0 { (-(before.as_secs() as i64), 0) } else { (-(before.as_secs() as i64) - 1, 1_000_000_000 - nanos) }
                }
            },
            Err(_) => (0, 0),
        }
    }

    impl MetadataExt for Metadata {
        fn mode(&self) -> u32 {
            let kind = if self.file_type().is_symlink() {
                0o120000
            } else if self.is_dir() {
                0o040000
            } else {
                0o100000
            };
            kind | self.permissions().mode()
        }
        fn size(&self) -> u64 {
            self.len()
        }
        fn mtime(&self) -> i64 {
            epoch_parts(self.modified()).0
        }
        fn mtime_nsec(&self) -> i64 {
            epoch_parts(self.modified()).1
        }
        fn ctime(&self) -> i64 {
            epoch_parts(self.modified()).0
        }
        fn ctime_nsec(&self) -> i64 {
            epoch_parts(self.modified()).1
        }
        fn dev(&self) -> u64 {
            0
        }
        fn ino(&self) -> u64 {
            0
        }
        fn nlink(&self) -> u64 {
            1
        }
        fn blocks(&self) -> u64 {
            self.len().div_ceil(512)
        }
    }

    /// The kinds of file that only a Unix has. A Windows file is a file, a folder or a link, so none of these is ever true. Only the
    /// tests ask for the three that no program of Windows does.
    pub trait FileTypeExt {
        fn is_socket(&self) -> bool;
        #[cfg(any(test, test_support))]
        #[cfg(unix)]
        fn is_fifo(&self) -> bool;
        #[cfg(any(test, test_support))]
        #[cfg(unix)]
        fn is_block_device(&self) -> bool;
        #[cfg(any(test, test_support))]
        #[cfg(unix)]
        fn is_char_device(&self) -> bool;
    }

    impl FileTypeExt for FileType {
        fn is_socket(&self) -> bool {
            false
        }
        #[cfg(any(test, test_support))]
        #[cfg(unix)]
        fn is_fifo(&self) -> bool {
            false
        }
        #[cfg(any(test, test_support))]
        #[cfg(unix)]
        fn is_block_device(&self) -> bool {
            false
        }
        #[cfg(any(test, test_support))]
        #[cfg(unix)]
        fn is_char_device(&self) -> bool {
            false
        }
    }

    /// A read or a write at a place in the file. On Windows the call moves the file's own position as well (`seek_read` and
    /// `seek_write` do), which the places that ask it do not mind: they read the end of a file that they then append to. No
    /// program of Windows writes at a place yet, so only the tests ask for that.
    pub trait FileExt {
        fn read_at(&self, buf: &mut [u8], offset: u64) -> io::Result<usize>;
        #[cfg(any(test, test_support))]
        #[cfg(unix)]
        fn write_at(&self, buf: &[u8], offset: u64) -> io::Result<usize>;
    }

    impl FileExt for File {
        fn read_at(&self, buf: &mut [u8], offset: u64) -> io::Result<usize> {
            std::os::windows::fs::FileExt::seek_read(self, buf, offset)
        }
        #[cfg(any(test, test_support))]
        #[cfg(unix)]
        fn write_at(&self, buf: &[u8], offset: u64) -> io::Result<usize> {
            std::os::windows::fs::FileExt::seek_write(self, buf, offset)
        }
    }

    /// A name as bytes. On Windows the bytes are the ones the standard library keeps (UTF-8 for a name that is text), which is
    /// what a program that hashes a name or counts its bytes needs; they are not a name that can be turned back into one by any
    /// bytes, so there is no `from_bytes` here (`os_str_from_bytes` is the way back).
    pub trait OsStrExt {
        fn as_bytes(&self) -> &[u8];
    }

    impl OsStrExt for std::ffi::OsStr {
        fn as_bytes(&self) -> &[u8] {
            self.as_encoded_bytes()
        }
    }
}

#[cfg(test)]
mod link_tests;

#[cfg(test)]
mod stand_in_tests;

#[cfg(test)]
mod hostile_tests;

#[cfg(test)]
mod piped_tests;

#[cfg(test)]
mod note_tests;

#[cfg(test)]
mod their_file_tests;

// The names that Windows keeps for a device, as strings (`names_a_device`).
#[cfg(test)]
mod device_tests;

// Where the long spelling of a path is kept and where it is taken off, counted as Windows counts (`plain_spelling`).
#[cfg(test)]
mod long_names_tests;

// Drives, shares and names told by their words alone (`place_key`, `inside_text`).
#[cfg(test)]
mod spelling_tests;

// Which folder of a Thread holds a path that its words name (`first_holding`).
#[cfg(test)]
mod holding_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::scratch::Scratch;

    fn words(list: &[&str]) -> Vec<String> {
        list.iter().map(|word| (*word).to_string()).collect()
    }

    #[test]
    fn a_path_that_git_printed_is_the_path_that_it_printed_on_a_unix_and_two_places_are_one_when_they_are_equal() {
        #[cfg(unix)]
        {
            assert_eq!(git_path("/home/me/repo with space"), PathBuf::from("/home/me/repo with space"));
            assert_eq!(git_path(""), PathBuf::new());
            assert!(same_place(Path::new("/a/b"), Path::new("/a/b")));
            assert!(!same_place(Path::new("/a/b"), Path::new("/a/B")), "a Unix tells the case apart");
            assert!(same_place(Path::new("/a/b"), Path::new("/a/b/")), "as `==` has it: a slash at the end is no part of the path");
            assert!(is_within(Path::new("/a/b/c"), Path::new("/a/b")));
            assert!(!is_within(Path::new("/a/bc"), Path::new("/a/b")), "a folder that only begins as the other's name is not inside it");
        }
    }

    #[test]
    fn a_windows_spelling_of_a_path_is_made_one_whichever_way_it_was_written() {
        for same in [
            (r"C:/Users/Me/Repo", r"c:\users\me\repo"),
            (r"\\?\C:\Users\Me\Repo", r"C:/Users/Me/Repo/"),
            (r"\\?\UNC\server\share\x", r"//server/share/x"),
            (r"C:\", r"c:/"),
        ] {
            assert_eq!(place_key(same.0), place_key(same.1), "{same:?}");
        }
        assert_ne!(place_key(r"C:\a"), place_key(r"D:\a"));
        assert_eq!(place_key(r"C:\"), r"c:\", "a drive's root keeps its slash, so that it is not the drive's current folder");
        assert_eq!(place_key(r"C:\Users\"), r"c:\users");
    }

    #[test]
    fn a_folder_is_inside_another_only_by_whole_names_on_windows() {
        let (inside, root) = (place_key(r"C:/Users/Me/repo/src"), place_key(r"c:\users\me\REPO"));
        assert!(keys_within(&inside, &root));
        assert!(keys_within(&root, &root), "a folder is within itself");
        assert!(!keys_within(&place_key(r"C:\Users\Me\repo-worktrees\x"), &root), "a name that only begins as the root's is not inside it");
        assert!(keys_within(&place_key(r"C:\Users\Me"), &place_key(r"C:\")));
        assert!(!keys_within(&place_key(r"D:\x"), &place_key(r"C:\")));
    }

    #[test]
    fn what_follows_a_folder_in_a_path_is_found_by_the_key_of_the_place_and_told_as_it_was_written() {
        // The row of the audit (a folder opened as `c:\work\App`, a shell in `C:\Work\app`), with the separators of either kind and the letters of either.
        assert_eq!(inside_text(r"C:\Work\app\src\a.rs", r"c:\work\App"), Some(r"src\a.rs"));
        assert_eq!(inside_text("C:/Work/app/src/a.rs", r"C:\work\app"), Some("src/a.rs"));
        assert_eq!(inside_text(r"c:\work/app\src/a.rs", "C:/WORK\\app\\\\"), Some("src/a.rs"));
        // The root of a drive keeps its separator; the folder alone is not inside itself, and with a separator after it nothing is.
        assert_eq!(inside_text(r"c:\a.rs", r"C:\"), Some("a.rs"));
        assert_eq!(inside_text(r"C:\", r"c:\"), Some(""));
        assert_eq!(inside_text(r"C:\work\app\", r"c:\WORK\app"), Some(""));
        assert_eq!(inside_text(r"C:\WORK\app", r"c:\work\app"), None);
        assert_eq!(inside_text("C:", r"C:\"), None);
        // A share and a path made whole, in front of either; a name that only begins as the folder's; another drive.
        assert_eq!(inside_text(r"\\Server\Share\dir\a.rs", r"\\server\share\DIR"), Some("a.rs"));
        assert_eq!(inside_text(r"\\?\UNC\server\share\dir\a.rs", r"//SERVER/share/dir"), Some("a.rs"));
        assert_eq!(inside_text(r"\\?\C:\work\app\a.rs", r"c:\work\app"), Some("a.rs"));
        assert_eq!(inside_text(r"C:\work\app\a.rs", r"\\?\c:\WORK\app\"), Some("a.rs"));
        assert_eq!(inside_text(r"\\server\share2\a.rs", r"\\server\share"), None);
        assert_eq!(inside_text(r"C:\WORK\Apple\a.rs", r"c:\work\app"), None);
        assert_eq!(inside_text(r"D:\work\app\a.rs", r"C:\work\app"), None);
        // The first folder that fits ends it, and what is left is as it was written.
        assert_eq!(inside_text(r"C:\work\work\\a.rs", r"c:\WORK"), Some(r"work\\a.rs"));
        // Russian names: the capital and the small letter are one name, as on the disk.
        assert_eq!(inside_text(r"C:\Работа\Проект\Файл.txt", r"c:\РАБОТА\проект"), Some("Файл.txt"));
        assert_eq!(inside_text(r"C:\Работа\Проектор\Файл.txt", r"c:\РАБОТА\проект"), None);
        // It says what `keys_within` says of the two keys, for the folders that have a name after them.
        for (path, folder) in [
            (r"C:\Users\Me\repo\src", r"c:\users\me\REPO"),
            (r"C:/Users/Me/repo-worktrees/x", r"c:\users\me\REPO"),
            (r"C:\Users\Me", r"C:\"),
            (r"D:\x", r"C:\"),
            (r"\\?\UNC\h\s\a", r"\\H\S"),
        ] {
            let (path_key, folder_key) = (place_key(path), place_key(folder));
            let longer = keys_within(&path_key, &folder_key) && path_key != folder_key;
            assert_eq!(inside_text(path, folder).is_some(), longer, "{path} in {folder}");
        }
    }

    /// Where `place_key` and NTFS part (see the note on `place_key`), said as the key has them, so that a change of the rule shows here.
    #[test]
    fn the_few_letters_that_the_key_folds_otherwise_than_ntfs_are_folded_as_the_key_has_them() {
        // The Kelvin sign is three bytes and the letter `k` one; the text is cut where the folder ends, not where the key does. On NTFS they are two names.
        assert_eq!(inside_text("C:\\\u{212a}\\\u{212a}\\a.rs", r"c:\k\k"), Some("a.rs"));
        // The sigma at the end of a name is the small final one in the key, and not the one that is in the middle of a word: on NTFS they are one name.
        assert_eq!(inside_text(r"C:\ΟΔΟΣ\a.rs", r"c:\οδος"), Some("a.rs"));
        assert_eq!(inside_text(r"C:\ΟΔΟΣ\a.rs", r"c:\οδοσ"), None);
    }

    #[test]
    fn what_makes_a_file_a_program_on_windows_is_what_pathext_says_and_else_the_usual_five() {
        let usual = words(&[".exe", ".cmd", ".bat", ".com", ".ps1"]);
        assert_eq!(program_extensions(None), usual);
        assert_eq!(program_extensions(Some("")), usual, "an empty PATHEXT says nothing");
        assert_eq!(program_extensions(Some(";;")), usual, "and so does one with no word in it");
        assert_eq!(program_extensions(Some(".COM;.EXE;.BAT;.CMD")), words(&[".com", ".exe", ".bat", ".cmd"]), "the order is the person's");
        assert_eq!(program_extensions(Some(" .Exe ; .CMD;")), words(&[".exe", ".cmd"]), "the case and the spaces do not matter");
        assert_eq!(program_extensions(Some("EXE;.cmd")), words(&[".cmd"]), "a word with no dot is no extension");
        assert_eq!(program_extensions(Some(".")), usual, "a lone dot is no extension");
    }

    #[test]
    fn a_name_is_a_program_by_its_extension_whatever_the_case_of_its_letters() {
        let exts = program_extensions(None);
        for yes in ["claude.exe", "C:\\bin\\Claude.EXE", "x.Cmd", "run.bat", "a.b.ps1", "/usr/bin/tool.com"] {
            assert!(has_program_extension(Path::new(yes), &exts), "{yes}");
        }
        for no in ["claude", "claude.txt", "exe", ".exe.txt", "claude.exe.bak", "dir/"] {
            assert!(!has_program_extension(Path::new(no), &exts), "{no}");
        }
        assert!(!has_program_extension(Path::new("a.exe"), &[]), "no extension is known");
    }

    #[test]
    fn a_refused_link_is_told_in_the_words_of_the_developer_mode_and_any_other_failure_as_it_was() {
        let refused = link_refused(io::Error::from_raw_os_error(ERROR_PRIVILEGE_NOT_HELD));
        assert_eq!(refused.kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(crate::io_words::why(&refused), "needs Developer Mode or an administrator on Windows");
        let other = link_refused(io::Error::new(io::ErrorKind::NotFound, "gone"));
        assert_eq!(other.kind(), io::ErrorKind::NotFound);
        assert_eq!(other.to_string(), "gone");
    }

    #[cfg(unix)]
    #[test]
    fn a_file_is_made_private_by_the_one_call_with_the_modes_it_always_had() {
        let root = Scratch::new("os-fs-private");
        let (file, folder) = (root.join("file"), root.join("folder"));
        root.create();
        std::fs::write(&file, "x").unwrap();
        std::fs::create_dir(&folder).unwrap();
        for path in [&file, &folder] {
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o777)).unwrap();
        }
        set_private(&file, Private::File).unwrap();
        set_private(&folder, Private::Folder).unwrap();
        let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o7777;
        assert_eq!((mode(&file), mode(&folder)), (0o600, 0o700));
        set_mode(&file, 0o640).unwrap();
        assert_eq!(mode(&file), 0o640);
        let open = std::fs::File::open(&file).unwrap();
        set_file_mode(&open, 0o444).unwrap();
        assert_eq!(mode(&file), 0o444);
        assert!(set_private(&root.join("missing"), Private::File).is_err(), "a name that is not there is an error and not a success");
    }

    #[cfg(unix)]
    #[test]
    fn a_program_is_a_file_with_an_exec_bit_and_a_folder_or_a_missing_name_is_not() {
        let root = Scratch::new("os-fs-exec");
        root.create();
        let (run, text, folder) = (root.join("run"), root.join("text"), root.join("folder"));
        std::fs::write(&run, "#!/bin/sh\n").unwrap();
        std::fs::write(&text, "x").unwrap();
        std::fs::create_dir(&folder).unwrap();
        std::fs::set_permissions(&run, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::set_permissions(&text, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert!(is_executable(&run));
        assert!(!is_executable(&text));
        assert!(!is_executable(&folder), "a folder has an exec bit and is no program");
        assert!(!is_executable(&root.join("missing")));
        let only_group = root.join("group");
        std::fs::write(&only_group, "x").unwrap();
        std::fs::set_permissions(&only_group, std::fs::Permissions::from_mode(0o610)).unwrap();
        assert!(is_executable(&only_group), "any exec bit counts, as it always did");
        let link = root.join("link");
        symlink(&run, &link).unwrap();
        assert!(is_executable(&link), "a link is followed");
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_can_be_written_into_when_the_person_may_make_files_in_it_and_a_file_or_a_missing_name_cannot() {
        let root = Scratch::new("os-fs-can-write");
        root.create();
        let (open, shut, file) = (root.join("open"), root.join("shut"), root.join("file"));
        std::fs::create_dir(&open).unwrap();
        std::fs::create_dir(&shut).unwrap();
        std::fs::write(&file, "x").unwrap();
        assert!(can_write_into(&open, true) && can_write_into(&open, false));
        assert!(!can_write_into(&file, false), "a file is no folder");
        assert!(!can_write_into(&root.join("missing"), true));
        assert!(!can_write_into(Path::new("a\0b"), false), "a name with a NUL in it is no place");
        // A folder that may be entered and read but not written to; the system's own word is `access`, which lets the super-user in.
        std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o555)).unwrap();
        // SAFETY: `geteuid` takes nothing and cannot fail.
        if unsafe { libc::geteuid() } != 0 {
            assert!(!can_write_into(&shut, false) && !can_write_into(&shut, true));
        }
        std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o300)).unwrap();
        // SAFETY: as above.
        if unsafe { libc::geteuid() } != 0 {
            assert!(can_write_into(&shut, true), "write and search are both there");
            std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o200)).unwrap();
            assert!(can_write_into(&shut, false), "write alone is enough when the folder need not be entered");
            assert!(!can_write_into(&shut, true), "and is not when it must be");
        }
        std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o700)).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_link_is_made_to_what_it_is_given_and_two_names_of_one_file_are_one_file() {
        let root = Scratch::new("os-fs-link");
        root.create();
        let (file, other, hard, soft) = (root.join("file"), root.join("other"), root.join("hard"), root.join("soft"));
        std::fs::write(&file, "x").unwrap();
        std::fs::write(&other, "x").unwrap();
        std::fs::hard_link(&file, &hard).unwrap();
        symlink("file", &soft).unwrap();
        assert_eq!(std::fs::read_link(&soft).unwrap(), Path::new("file"), "a relative original stays as it was given");
        assert!(soft.exists(), "and is read from the folder of the link");
        assert!(same_file(&file, &hard) && same_file(&file, &soft));
        assert!(!same_file(&file, &other), "a file with the same text is another file");
        assert!(!same_file(&file, &root.join("missing")) && !same_file(&root.join("missing"), &root.join("missing")));
        assert_eq!(symlink("file", &soft).unwrap_err().kind(), io::ErrorKind::AlreadyExists);
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_is_the_persons_alone_when_it_is_theirs_and_shut_to_the_group_and_the_others() {
        let root = Scratch::new("os-fs-alone");
        root.create();
        let folder = root.join("folder");
        std::fs::create_dir(&folder).unwrap();
        for (mode, alone) in [(0o700, true), (0o500, true), (0o750, false), (0o705, false), (0o777, false)] {
            std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(mode)).unwrap();
            let meta = std::fs::symlink_metadata(&folder).unwrap();
            assert_eq!(is_private_folder(&meta), alone, "{mode:o}");
            assert_eq!(is_own_private_folder(&meta), alone, "{mode:o}: the effective user is the real one here");
        }
        std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o700)).unwrap();
        let file = root.join("file");
        std::fs::write(&file, "x").unwrap();
        assert!(!is_private_folder(&std::fs::metadata(&file).unwrap()), "a file is no folder");
        let link = root.join("link");
        symlink(&folder, &link).unwrap();
        assert!(!is_private_folder(&std::fs::symlink_metadata(&link).unwrap()), "a link to a good folder is a link, not the folder");
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_is_private_to_the_account_that_is_asked_for_and_to_no_other() {
        let root = Scratch::new("os-fs-owner");
        root.create();
        let folder = root.join("folder");
        std::fs::create_dir(&folder).unwrap();
        std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o700)).unwrap();
        let me = effective_user();
        // SAFETY: geteuid takes nothing and cannot fail.
        assert_eq!(me, unsafe { libc::geteuid() });
        let meta = std::fs::symlink_metadata(&folder).unwrap();
        assert!(is_private_folder_of(&meta, me));
        assert!(!is_private_folder_of(&meta, me.wrapping_add(1)), "a folder is another account's when it is asked for that one, shut or not");
        assert!(is_owned_by_me(&meta) && is_owned_by_me(&std::fs::metadata(root.join("folder")).unwrap()));
        std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o750)).unwrap();
        let open = std::fs::symlink_metadata(&folder).unwrap();
        assert!(!is_private_folder_of(&open, me), "open to the group it is no one's alone");
        assert!(is_owned_by_me(&open), "and it is still the account's own");
    }

    #[cfg(unix)]
    #[test]
    fn a_file_is_known_by_its_device_and_inode_through_every_name_it_has() {
        let root = Scratch::new("os-fs-identity");
        root.create();
        let (file, hard, other) = (root.join("file"), root.join("hard"), root.join("other"));
        std::fs::write(&file, "x").unwrap();
        std::fs::write(&other, "x").unwrap();
        std::fs::hard_link(&file, &hard).unwrap();
        let id = |path: &Path| file_identity(&std::fs::metadata(path).unwrap());
        assert!(id(&file).is_some());
        assert_eq!(id(&file), id(&hard));
        assert_ne!(id(&file), id(&other));
        assert_eq!(id(&root.join(".").join("file")), id(&file), "a dot in the way is the same file");
    }

    #[cfg(unix)]
    #[test]
    fn the_bytes_of_a_name_are_the_name_where_names_are_bytes() {
        let odd: &[u8] = b"caf\xe9/\xff.rs";
        let name = os_str_from_bytes(odd);
        assert!(matches!(name, std::borrow::Cow::Borrowed(_)), "nothing is copied");
        assert_eq!(<std::ffi::OsStr as OsStrExt>::as_bytes(&name), odd, "and nothing is lost");
        assert_eq!(&*os_str_from_bytes(b"a/b"), std::ffi::OsStr::new("a/b"));
    }

    /// What the twins say on Windows. They are compiled on Windows only, so this runs on the real PC and not on the Mac that wrote it.
    #[cfg(windows)]
    #[test]
    fn on_windows_a_file_made_private_stays_where_it_is_and_the_call_succeeds_with_no_change() {
        let root = Scratch::new("os-fs-windows");
        root.create();
        let file = root.join("file");
        std::fs::write(&file, "x").unwrap();
        let before = std::fs::metadata(&file).unwrap().permissions().readonly();
        set_private(&file, Private::File).unwrap();
        set_private(root.path(), Private::Folder).unwrap();
        assert_eq!(std::fs::metadata(&file).unwrap().permissions().readonly(), before, "no change");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "x");
        set_mode(&file, 0o444).unwrap();
        assert!(std::fs::metadata(&file).unwrap().permissions().readonly(), "only the read-only attribute follows a mode");
        set_mode(&file, 0o644).unwrap();
        assert!(!std::fs::metadata(&file).unwrap().permissions().readonly());
        assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode(), 0o666);
        assert!(is_private_folder(&std::fs::symlink_metadata(root.path()).unwrap()));
        assert!(!is_executable(&file), "a file with no program extension is no program");
        let program = root.join("tool.exe");
        std::fs::write(&program, "x").unwrap();
        assert!(is_executable(&program));
        assert!(same_file(&file, &root.join(".").join("file")));
    }

    #[cfg(windows)]
    #[test]
    fn on_windows_there_is_no_account_number_to_tell_a_folder_by_and_what_is_in_the_profile_is_the_persons() {
        let root = Scratch::new("os-fs-windows-owner");
        root.create();
        let file = root.join("file");
        std::fs::write(&file, "x").unwrap();
        assert_eq!(effective_user(), 0);
        let folder = std::fs::symlink_metadata(root.path()).unwrap();
        assert!(is_private_folder_of(&folder, effective_user()) && is_private_folder_of(&folder, 7), "the number is not asked");
        assert!(is_owned_by_me(&folder) && is_owned_by_me(&std::fs::metadata(&file).unwrap()));
        assert!(!is_private_folder_of(&std::fs::metadata(&file).unwrap(), 0), "a file is no folder");
    }

    /// A folder of more than 300 letters. Windows takes such a place only with `\\?\` in front of it where its limit of 259 letters is on, as it is on a
    /// computer that has not turned `LongPathsEnabled` on, whatever the manifest of the program says. No call of this module hands a path to the system by
    /// itself: they go through the standard library, which writes the `\\?\` for a long path, so none of them has to, and this says that they work there.
    #[cfg(windows)]
    #[test]
    fn the_calls_of_this_module_work_in_a_folder_of_three_hundred_letters_with_no_long_mark_of_their_own() {
        let root = Scratch::new("os-fs-long");
        root.create();
        let mut deep = root.path().to_path_buf();
        for part in 0..6 {
            deep.push(format!("{part:0>49}x"));
        }
        assert!(deep.as_os_str().len() > 300, "the folder has {} letters", deep.as_os_str().len());
        std::fs::create_dir_all(&deep).unwrap();
        let file = deep.join("a.txt");
        std::fs::write(&file, "hello").unwrap();
        assert_eq!(read_text(&file).unwrap(), "hello");
        assert!(can_write_into(&deep, true));
        let moved = deep.join("b.txt");
        rename_over(&file, &moved).unwrap();
        assert!(!file.exists() && moved.is_file());
        let long_ago = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
        set_modified(&moved, long_ago).unwrap();
        assert_eq!(std::fs::metadata(&moved).unwrap().modified().unwrap(), long_ago);
        // The real path of a place of 248 letters or more stays in the long spelling, which no shorter one can name, and it is the same place for the calls
        // that compare words.
        let real = canonical(&deep).unwrap();
        assert!(real.to_string_lossy().starts_with(r"\\?\"), "{}", real.display());
        assert!(same_place(&real, &deep) && is_within(&moved, &real) && same_file(&moved, &real.join("b.txt")));
    }

    #[cfg(windows)]
    #[test]
    fn on_windows_the_bytes_of_a_name_are_read_as_text_and_a_byte_that_is_not_is_a_replacement() {
        let text = "C:\\a b\\caf\u{e9}.rs";
        let name = os_str_from_bytes(text.as_bytes());
        assert_eq!(&*name, std::ffi::OsStr::new(text));
        assert_eq!(<std::ffi::OsStr as OsStrExt>::as_bytes(&name), text.as_bytes(), "the bytes that a name gave come back as it");
        assert_eq!(&*os_str_from_bytes(b"caf\xe9"), std::ffi::OsStr::new("caf\u{fffd}"));
    }

    #[test]
    fn the_system_gives_random_bytes_that_are_not_the_same_twice_and_a_buffer_with_nothing_in_it_is_filled_at_once() {
        let (mut first, mut second) = ([0_u8; 32], [0_u8; 32]);
        assert_eq!(random_bytes(&mut first), Some(()));
        assert_eq!(random_bytes(&mut second), Some(()));
        assert_ne!(first, [0_u8; 32], "a key of 256 bits that is all zeros was not drawn");
        assert_ne!(first, second, "two draws of 256 bits were the same");
        assert_eq!(random_bytes(&mut []), Some(()));
    }

    #[test]
    fn a_file_and_a_folder_can_be_made_old_by_the_time_that_is_given() {
        let root = Scratch::new("os-fs-set-modified");
        root.create();
        let file = root.join("file");
        std::fs::write(&file, "x").unwrap();
        let folder = root.join("folder");
        std::fs::create_dir(&folder).unwrap();
        let long_ago = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
        for path in [&file, &folder] {
            set_modified(path, long_ago).unwrap();
            assert_eq!(std::fs::metadata(path).unwrap().modified().unwrap(), long_ago, "{path:?}");
        }
        assert!(set_modified(&root.join("not-there"), long_ago).is_err(), "a place that is not there has no time to set");
    }

    #[test]
    fn the_long_spelling_of_a_real_path_is_the_short_one_where_the_short_one_names_the_same_place() {
        for (long, short) in [
            (r"\\?\C:\Users\me\repo", Some(r"C:\Users\me\repo")),
            (r"\\?\c:\", Some(r"c:\")),
            (r"\\?\c:", Some("c:")),
            (r"\\?\UNC\server\share\x", Some(r"\\server\share\x")),
            (r"\\?\C:\.git\hooks", Some(r"C:\.git\hooks")),
            (r"\\?\C:\a\com0\x", Some(r"C:\a\com0\x")),
            (r"\\?\C:\a\console\x", Some(r"C:\a\console\x")),
            (r"C:\Users\me", None),
            (r"\\?\Volume{0a1b2c3d}\x", None),
            (r"\\?\GLOBALROOT\Device\x", None),
            (r"\\?\C:\a\con", None),
            (r"\\?\C:\a\NUL.txt\x", None),
            (r"\\?\C:\a\lpt1", None),
            (r"\\?\C:\a\folder.\x", None),
            (r"\\?\C:\a\folder \x", None),
        ] {
            assert_eq!(plain_spelling(long).as_deref(), short, "{long}");
        }
        let far = format!(r"\\?\C:\{}", ["a-folder-of-twenty-letters"; 10].join(r"\"));
        assert!(far.chars().count() >= 248, "{far}");
        assert_eq!(plain_spelling(&far), None, "a path that the short spelling cannot make a file in stays in the long one");
    }

    #[test]
    fn a_place_is_said_to_a_person_as_display_says_it_and_on_windows_without_the_long_spelling() {
        assert_eq!(said(Path::new("/work/app")), Path::new("/work/app").display().to_string(), "a place that is no long spelling is said as it is");
        #[cfg(windows)]
        for (long, said_to_a_person) in [
            (r"\\?\C:\work\app", r"C:\work\app"),
            (r"\\?\UNC\server\share\app", r"\\server\share\app"),
            (r"C:\work\app", r"C:\work\app"),
            // Where the short spelling would name another place the long one is all there is.
            (r"\\?\C:\a\nul", r"\\?\C:\a\nul"),
        ] {
            assert_eq!(said(Path::new(long)), said_to_a_person, "{long}");
        }
    }

    #[test]
    fn a_real_path_is_the_place_that_was_asked_for_and_a_windows_one_is_spelled_as_a_person_writes_it() {
        let root = Scratch::new("os-fs-canonical");
        root.create();
        let folder = root.join("a folder").join("inside");
        std::fs::create_dir_all(&folder).unwrap();
        let real = canonical(folder.join("..").join("inside")).unwrap();
        assert!(real.is_dir() && real.ends_with("inside"), "{real:?}");
        assert!(same_place(&real, &std::fs::canonicalize(&folder).unwrap()), "{real:?} is not the place {folder:?}");
        #[cfg(unix)]
        assert_eq!(real, std::fs::canonicalize(&folder).unwrap(), "a Unix says what it always said");
        #[cfg(windows)]
        assert!(!real.to_string_lossy().starts_with(r"\\?\"), "git, and a program that is started in it, cannot take {real:?}");
        assert!(canonical(root.join("not-there")).is_err(), "a place that is not there has no real path");
    }

    #[test]
    fn a_path_that_is_made_of_parts_leaves_in_the_short_spelling_where_there_is_one() {
        // A path that is as it is on every system: no long spelling is in it, or none can be put in the short one.
        for same in [r"C:\Users\me\plain", r"\\server\share\plain", r"\\?\GLOBALROOT\Device\x", r"\\?\C:\a\con", "relative", ""] {
            assert_eq!(plain(Path::new(same)), Path::new(same), "{same}");
        }
        // A path of a drive, and one of a share, in the long spelling that the disk gives them: the folder that is not made yet is told as a person writes it.
        #[cfg(windows)]
        for (long, short) in [(r"\\?\C:\Users\me\not-yet\task", r"C:\Users\me\not-yet\task"), (r"\\?\UNC\server\share\not-yet", r"\\server\share\not-yet")] {
            assert_eq!(plain(Path::new(long)), Path::new(short), "{long}");
        }
        #[cfg(unix)]
        assert_eq!(plain(Path::new(r"\\?\C:\a")), Path::new(r"\\?\C:\a"), "that is a name like another on a Unix");
    }

    #[test]
    fn a_relative_path_is_named_as_git_names_it() {
        assert_eq!(git_name(Path::new(".env")), ".env");
        let inside: PathBuf = [".claude", "settings.local.json"].iter().collect();
        assert_eq!(git_name(&inside), ".claude/settings.local.json", "`/` between the folders, whatever the system writes there");
        assert_eq!(git_name(Path::new("")), "");
    }

    #[test]
    fn files_that_threads_put_over_one_file_at_the_same_moment_are_each_put_and_none_is_refused() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let root = Scratch::new("os-fs-rename-over");
        root.create();
        let target = root.join("shared.json");
        std::fs::write(&target, b"first").unwrap();
        let done = AtomicBool::new(false);
        let refused: Vec<String> = std::thread::scope(|scope| {
            let writers: Vec<_> = (0..3u8)
                .map(|number| {
                    let (root, target) = (&root, &target);
                    scope.spawn(move || {
                        let mut refused = Vec::new();
                        for round in 0..100 {
                            let staging = root.join(format!("staging-{number}-{round}"));
                            std::fs::write(&staging, vec![b'a' + number; 4096]).unwrap();
                            if let Err(error) = rename_over(&staging, target) {
                                refused.push(format!("writer {number}, round {round}: {error}"));
                            }
                        }
                        refused
                    })
                })
                .collect();
            // A reader that opens the file all the time: it is what makes a Windows refuse a rename.
            let reader = scope.spawn(|| {
                while !done.load(Ordering::Relaxed) {
                    let _ = std::fs::read(&target);
                }
            });
            let ended: Vec<_> = writers.into_iter().map(|writer| writer.join()).collect();
            done.store(true, Ordering::Relaxed);
            reader.join().unwrap();
            ended.into_iter().flat_map(|refused| refused.unwrap()).collect()
        });
        assert!(refused.is_empty(), "a rename was refused although a moment later it goes through: {refused:?}");
        let left = std::fs::read(&target).unwrap();
        assert!(left.len() == 4096 && left.iter().all(|byte| *byte == left[0]), "the file is one whole write: {} bytes", left.len());
    }

    #[cfg(windows)]
    #[test]
    fn a_name_in_the_place_of_deleted_files_is_told_from_one_that_is_not() {
        for (name, deleted) in [
            (r"\\?\C:\$Extend\$Deleted\0000000000a3", true),
            (r"\\?\c:\$EXTEND\$deleted\x", true),
            (r"C:\$Extend\$Deleted", true),
            (r"\\?\C:\Users\me\$Extend\$Deleted\x", false),
            (r"\\?\C:\$Extend\$ObjId", false),
            (r"\\?\C:\Users\me\state.json", false),
            (r"\\?\C:\", false),
        ] {
            assert_eq!(is_a_deleted_name(Path::new(name)), deleted, "{name}");
        }
    }

    /// What Windows says of a file that was put over while a reader held it, asked of the reader's own handle: the name that `canonicalize`
    /// gives a writer that looks the file up in that moment, and that the test above tells from a real one.
    #[cfg(windows)]
    #[test]
    fn windows_names_a_file_that_was_put_over_while_it_was_held_in_the_place_of_deleted_files() {
        use std::os::windows::io::AsRawHandle;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetFinalPathNameByHandleW(file: *mut std::ffi::c_void, path: *mut u16, length: u32, flags: u32) -> u32;
        }
        let root = Scratch::new("os-fs-deleted-name");
        root.create();
        let file = root.join("state.json");
        std::fs::write(&file, b"old").unwrap();
        let held = std::fs::File::open(&file).unwrap();
        let staging = root.join("state.json.part");
        std::fs::write(&staging, b"new").unwrap();
        rename_over(&staging, &file).unwrap();
        let mut name = [0u16; 1024];
        // SAFETY: the handle is open for as long as `held` is, and the buffer is as long as the call is told.
        let length = unsafe { GetFinalPathNameByHandleW(held.as_raw_handle(), name.as_mut_ptr(), name.len() as u32, 0) } as usize;
        assert!(length > 0 && length < name.len(), "the system gave no name: {length}");
        let named = String::from_utf16_lossy(&name[..length]);
        assert!(is_a_deleted_name(Path::new(&named)), "a file that was put over while it was held is named {named}");
        assert_eq!(std::fs::read(&file).unwrap(), b"new", "the name of the file is the new one's");
        assert!(canonicalize(&file).is_ok_and(|real| !is_a_deleted_name(&real)), "the file as it is now is in a real place");
    }

    /// `install::rewrite_with` was told `access denied` for a folder of `\$Extend\$Deleted` when two installs ran at the same moment: it had asked
    /// `canonical` for the place of the file that the other install was putting a new one over, and the system answered with the name of the old
    /// one, which was deleted while the asking held it open. Every writer asks `canonical`, so none is given that name.
    #[cfg(windows)]
    #[test]
    fn the_place_of_a_file_that_is_put_over_while_it_is_asked_for_is_never_the_place_of_deleted_files() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let root = Scratch::new("os-fs-canonical-put-over");
        root.create();
        let target = root.join("shared.json");
        std::fs::write(&target, b"first").unwrap();
        let done = AtomicBool::new(false);
        let told: Vec<PathBuf> = std::thread::scope(|scope| {
            let writers: Vec<_> = (0..3u8)
                .map(|number| {
                    let (root, target) = (&root, &target);
                    scope.spawn(move || {
                        for round in 0..300 {
                            let staging = root.join(format!("staging-{number}-{round}"));
                            std::fs::write(&staging, b"next").unwrap();
                            // A rename that a reader refuses for good is the matter of the test above, not of this one.
                            let _ = rename_over(&staging, target);
                        }
                    })
                })
                .collect();
            let reader = scope.spawn(|| {
                let mut told = Vec::new();
                while !done.load(Ordering::Relaxed) {
                    if let Ok(real) = canonical(&target)
                        && is_a_deleted_name(&real)
                    {
                        told.push(real);
                    }
                }
                told
            });
            for writer in writers {
                writer.join().unwrap();
            }
            done.store(true, Ordering::Relaxed);
            reader.join().unwrap()
        });
        assert!(told.is_empty(), "the place of a file that was put over was told as the place of deleted files {} times: {:?}", told.len(), told.first());
    }

    #[test]
    fn a_config_that_windows_saved_is_read_past_its_mark_and_no_further_than_it_is_told() {
        let scratch = Scratch::new("os-fs-read-up-to");
        let file = scratch.create().join("config");
        // What Notepad and Windows PowerShell 5.1 make of `Host viabom`: a mark in front, a CR before the line end. The ssh of Windows reads it
        // (`ssh -G -F` over such a file named the host of its first line), so the computers of a file like it are read too.
        std::fs::write(&file, "\u{feff}Host viabom\r\n  HostName bom.example.test\r\n").unwrap();
        let text = read_text_up_to(&file, 1 << 20).unwrap();
        let first = text.lines().next().unwrap();
        assert_eq!(first, if cfg!(windows) { "Host viabom" } else { "\u{feff}Host viabom" }, "a Unix leaves the text as it is");
        // A file is read as far as it is told to, and a file that is not there, or is not text, is nothing.
        std::fs::write(&file, "x".repeat(100)).unwrap();
        assert_eq!(read_text_up_to(&file, 10).unwrap(), "xxxxxxxxxx");
        assert_eq!(read_text_up_to(&scratch.path().join("none"), 10), None);
        std::fs::write(&file, [0xff, 0xfe, 0x00]).unwrap();
        assert_eq!(read_text_up_to(&file, 10), None);
    }
}
