//! Topic Markdown is a private projection. Disk edits are untrusted proposals
//! until the person confirms the exact replacements against current decisions.
use crate::assistants::id::{AssistantId, ProjectId};
use crate::atomic_file;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

fn folder(memory: &Path) -> io::Result<PathBuf> {
    let parent = memory.parent().ok_or(io::ErrorKind::InvalidInput)?;
    if !memory.is_absolute() || !plain_directory(&fs::symlink_metadata(parent)?) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    check_components(parent)?;
    Ok(fs::canonicalize(parent)?.join("topic-documents"))
}

fn plain_directory(meta: &fs::Metadata) -> bool {
    meta.is_dir() && !redirected(meta)
}

fn redirected(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        meta.file_attributes() & 0x400 != 0 // FILE_ATTRIBUTE_REPARSE_POINT, including junctions
    }
    #[cfg(unix)]
    {
        meta.is_symlink()
    }
}

fn check_components(dir: &Path) -> io::Result<()> {
    for part in dir.ancestors().take_while(|part| part.parent().is_some()) {
        // macOS exposes the system temporary directory through these aliases.
        #[cfg(target_os = "macos")]
        if part == Path::new("/var") || part == Path::new("/tmp") {
            continue;
        }
        if !plain_directory(&fs::symlink_metadata(part)?) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
    }
    Ok(())
}

// Deny delete sharing on Windows while a path-based publication or move is
// in progress. Inspect each directory itself, without traversing a junction.
#[cfg(windows)]
fn hold_dir(dir: &Path) -> io::Result<Vec<fs::File>> {
    use std::os::windows::fs::OpenOptionsExt;
    let mut held = Vec::new();
    let components = dir.ancestors().take_while(|part| part.parent().is_some()).collect::<Vec<_>>();
    for part in components.into_iter().rev() {
        let handle = fs::OpenOptions::new().access_mode(0).share_mode(3)
            .custom_flags(0x02000000 | 0x00200000).open(part)?; // BACKUP_SEMANTICS | OPEN_REPARSE_POINT
        if !plain_directory(&handle.metadata()?) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        held.push(handle);
    }
    Ok(held)
}

fn private_dir(dir: &Path) -> io::Result<()> {
    check_components(dir)?;
    if !crate::os_fs::is_own_private_folder(&fs::symlink_metadata(dir)?) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(())
}

fn scope(owner: &AssistantId, project: &ProjectId) -> String {
    format!("{}-{}-", owner.as_str(), project.as_str())
}

pub struct Document {
    memory: PathBuf,
    filename: String,
    body: String,
    opened: std::cell::RefCell<Option<(Version, Version)>>,
}

// The workspace compares a fresh authorized projection with the opened
// document. Disk identity is a separate precondition of a local save.
impl PartialEq for Document {
    fn eq(&self, other: &Self) -> bool {
        self.memory == other.memory && self.filename == other.filename && self.body == other.body
    }
}
impl Eq for Document {}

impl Document {
    fn new(memory: &Path, owner: &AssistantId, project: &ProjectId, name: &str, body: String) -> Self {
        let key = crate::sha256::hex(name.as_bytes());
        let filename = format!("{}{key}.md", scope(owner, project));
        Self { memory: memory.into(), filename, body, opened: Default::default() }
    }

    pub fn location(&self) -> io::Result<PathBuf> {
        let dir = folder(&self.memory)?;
        #[cfg(windows)]
        let _parent = hold_dir(dir.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
        atomic_file::private_folder(&dir)?;
        private_dir(&dir)?;
        Ok(dir.join(&self.filename))
    }

    /// Recheck the whole projection even if the timestamp and length match.
    fn read(&self, opening: bool) -> io::Result<&str> {
        let path = self.location()?;
        let hash = crate::sha256::hex(self.body.as_bytes());
        let base = path.with_extension("base");
        let (receipt, first) = read_private(&base, 64)?;
        let (bytes, body) = read_private(&path, self.body.len() as u64)?;
        let pair = (body, first);
        if receipt != hash.as_bytes() || bytes != self.body.as_bytes()
            || read_private(&base, 64)?.1 != pair.1
            || !opening && self.opened.borrow().as_ref().is_some_and(|(body, base)| !body.moved(&pair.0) || !base.moved(&pair.1))
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        if opening {
            self.opened.replace(Some(pair));
        }
        Ok(&self.body)
    }

    /// The order, scope and row identities come from the authorized view.
    /// Even equal timestamps need distinct headings when an editor moves sections.
    pub fn projection(
        memory: &Path, owner: &AssistantId, project: &ProjectId, name: &str, rows: &[(usize, &Decision)],
    ) -> Option<Self> {
        if rows.iter().any(|(_, one)| &one.owner != owner || &one.project != project) {
            return None;
        }
        let mut doc = Self::new(memory, owner, project, name, topic_markdown(name, rows)?);
        let mut sections = doc.body.split("\n## ");
        let mut bound = sections.next()?.to_owned();
        for (_, one) in rows {
            let (date, block) = sections.next()?.split_once('\n')?;
            bound.push_str(&format!("\n## {date} <!-- {} -->\n{block}", binding(&doc.filename, one)));
        }
        doc.body = bound;
        Some(doc)
    }

    /// Only literal replacements are candidates. No extra rows, paths, metadata,
    /// implicit normalization or partial import of a malformed document.
    pub fn inspect(&self) -> io::Result<Snapshot> {
        let path = self.location()?;
        let receipt = receipt_at(&path)?;
        let (bytes, body) = read_private(&path, LIMIT)?;
        if receipt_at(&path)? != receipt {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let edits = editor_text(&bytes).and_then(|text| self.changes(&text));
        Ok(Snapshot { body, receipt, edits })
    }

    fn changes(&self, text: &str) -> Option<Vec<(usize, String)>> {
        let mut incoming = text.split("\n## ");
        let mut expected = self.body.split("\n## ");
        if incoming.next()? != expected.next()? {
            return None;
        }
        let mut edits = Vec::new();
        for (index, section) in expected.enumerate() {
            let (heading, old) = section.split_once("\n\n")?;
            let (label, literal) = incoming.next()?.split_once("\n\n")?;
            if label != heading {
                return None;
            }
            if literal == old {
                continue;
            }
            // Indentation can add four bytes per character. Bound the split
            // before allocating one entry per line in a hostile literal.
            if literal.len() > 5 * 8 * 1024 + 1 {
                return None;
            }
            let raw = literal.strip_suffix('\n')?.split('\n').map(|line| line.strip_prefix("    ")).collect::<Option<Vec<_>>>()?.join("\n");
            let words = super::words::clean(&raw).ok()?;
            if words != raw || !safe(&words) || !words.lines().all(safe) {
                return None;
            }
            edits.push((index, words));
        }
        (incoming.next().is_none() && !edits.is_empty()).then_some(edits)
    }

    pub fn verify(&self) -> io::Result<()> {
        self.read(false).map(|_| ())
    }

    /// Only read indented literals after matching the complete authorized
    /// projection. Headings and empty paragraphs cannot shift the chosen row.
    pub fn block(&self, index: usize) -> io::Result<String> {
        let data = self.read(false)?;
        let section = data.split("\n## ").nth(index + 1).ok_or(io::ErrorKind::InvalidData)?;
        let (_, literal) = section.split_once("\n\n").ok_or(io::ErrorKind::InvalidData)?;
        let words = literal.lines().map_while(|line| line.strip_prefix("    ")).collect::<Vec<_>>().join("\n");
        if words.is_empty() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(words)
    }

    /// The caller holds the Memory turn. Move a conflict aside before
    /// publishing so a failed creation or concurrent save cannot erase it.
    pub fn open(&self, reset: Option<&Snapshot>) -> io::Result<()> {
        let path = self.location()?;
        #[cfg(windows)]
        let _held = hold_dir(path.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
        match fs::symlink_metadata(&path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound && reset.is_none() => {
                // A book change may have detached an editor save before
                // publication stopped. Give it back its live name for review.
                if resume_pending(&path, &self.body)? {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                if let Some(old) = receipt_at(&path)? {
                    save_receipt(&path, &old)?;
                }
            }
            Ok(_) if let Some(seen) = reset => {
                seen.verify(self)?;
                return retire(&path, Some(seen), |_| {
                    self.publish(&path)?;
                    Ok(false)
                });
            }
            Ok(_) => {
                remember(&path, &self.body, true)?;
                return self.read(true).map(|_| ());
            }
            Err(error) => return Err(error),
        }
        self.publish(&path)
    }

    fn publish(&self, path: &Path) -> io::Result<()> {
        if !atomic_file::write_new(path, self.body.as_bytes(), atomic_file::PRIVATE)? {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        remember(path, &self.body, false)?;
        self.read(true).map(|_| ())
    }
}

#[derive(PartialEq, Eq)]
pub struct Snapshot {
    body: Version,
    receipt: Option<Version>,
    pub edits: Option<Vec<(usize, String)>>,
}

impl Snapshot {
    /// Called only inside Memory::change. The caller has rechecked access,
    /// membership and the exact book version. An error aborts the whole turn.
    pub fn apply(
        &self, doc: &Document, rows: &[Decision], book: &mut Book, at: &super::scope::Anchor, now: u64,
        stale: impl Fn() -> super::Fault,
    ) -> Result<(), super::Fault> {
        let edits = self.edits.as_ref().ok_or_else(&stale)?;
        if rows.iter().any(|row| &row.owner != at.assistant() || &row.project != at.project()
            || !row.is_accepted() || book.get(&row.id) != Some(row))
        {
            return Err(stale());
        }
        self.verify(doc).map_err(|_| stale())?;
        // A later duplicate, denied row or editor save must not leave the
        // caller with a partly edited book, even before the store rolls back.
        let mut staged = book.clone();
        for (index, words) in edits {
            let one = rows.get(*index).ok_or_else(&stale)?;
            staged.edit(at, &one.id, one.revision, words, now)?;
        }
        self.verify(doc).map_err(|_| stale())?;
        *book = staged;
        Ok(())
    }

    fn verify(&self, doc: &Document) -> io::Result<()> {
        if doc.inspect()? != *self {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(())
    }
}

const LIMIT: u64 = 2 * super::file::READ_AT_MOST;

fn private_bytes(path: &Path, limit: u64) -> io::Result<Vec<u8>> {
    read_private(path, limit).map(|(bytes, _)| bytes)
}

// Keep the file open through review so unlink/recreate cannot recycle its
// identity. Windows must still allow an editor to replace the name.
struct Version {
    _held: fs::File,
    identity: (u64, u64),
    modified: std::time::SystemTime,
    #[cfg(unix)]
    changed: (i64, i64),
    hash: String,
}

impl Version {
    // Moving to recovery changes ctime, but not the object or its contents.
    fn moved(&self, other: &Self) -> bool {
        self.identity == other.identity && self.modified == other.modified && self.hash == other.hash
    }
}

impl PartialEq for Version {
    fn eq(&self, other: &Self) -> bool {
        #[cfg(unix)]
        if self.changed != other.changed {
            return false;
        }
        self.moved(other)
    }
}
impl Eq for Version {}

fn read_private(path: &Path, limit: u64) -> io::Result<(Vec<u8>, Version)> {
    #[cfg(windows)]
    let _held = hold_dir(path.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
    private_dir(path.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
    let before = fs::symlink_metadata(path)?;
    if redirected(&before) || !before.is_file() || before.len() > limit {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        #[cfg(target_os = "macos")]
        options.custom_flags(crate::os_fs::O_NONBLOCK | 0x20000000); // O_NOFOLLOW_ANY
        #[cfg(not(target_os = "macos"))]
        options.custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(1).custom_flags(0x00200000); // FILE_FLAG_OPEN_REPARSE_POINT
    }
    #[cfg(windows)]
    let expected = crate::os_query::file_identity(path).ok_or(io::ErrorKind::InvalidData)?;
    let file = options.open(path)?;
    let meta = file.metadata()?;
    check_file(&file, &meta)?;
    #[cfg(unix)]
    let same = crate::os_fs::file_identity(&before) == crate::os_fs::file_identity(&meta);
    #[cfg(windows)]
    let same = crate::os_query::held_identity(&file) == Some(expected);
    if meta.len() != before.len() || !same {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut bytes = Vec::new();
    (&file).take(meta.len() + 1).read_to_end(&mut bytes)?;
    let after = file.metadata()?;
    check_file(&file, &after)?;
    private_dir(path.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
    let named = fs::symlink_metadata(path)?;
    #[cfg(unix)]
    let current = crate::os_fs::file_identity(&named) == crate::os_fs::file_identity(&meta);
    #[cfg(windows)]
    let current = crate::os_query::file_identity(path) == Some(expected);
    if !current || redirected(&named) || bytes.len() as u64 != meta.len() || after.len() != meta.len()
        || after.modified()? != meta.modified()?
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    #[cfg(unix)]
    let identity = crate::os_fs::file_identity(&meta).ok_or(io::ErrorKind::InvalidData)?;
    #[cfg(windows)]
    let identity = expected;
    #[cfg(windows)]
    let held = {
        use std::os::windows::fs::OpenOptionsExt;
        // Keep only an attribute handle after the deny-write read. Keeping
        // the reader itself would block both editor saves and detachment.
        let handle = fs::OpenOptions::new().access_mode(0).share_mode(7).custom_flags(0x00200000).open(path)?;
        if crate::os_query::held_identity(&handle) != Some(expected) || redirected(&handle.metadata()?) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        handle
    };
    #[cfg(unix)]
    let held = file;
    #[cfg(unix)]
    let changed = {
        use std::os::unix::fs::MetadataExt;
        let stamp = |m: &fs::Metadata| (m.ctime(), m.ctime_nsec());
        if stamp(&meta) != stamp(&after) || stamp(&after) != stamp(&named) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        stamp(&after)
    };
    let version = Version {
        _held: held, identity, modified: after.modified()?, hash: crate::sha256::hex(&bytes),
        #[cfg(unix)]
        changed,
    };
    Ok((bytes, version))
}

fn check_file(_file: &fs::File, meta: &fs::Metadata) -> io::Result<()> {
    if !meta.is_file() || redirected(meta) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if meta.nlink() != 1 || meta.mode() & 0o077 != 0 || meta.uid() != crate::os_fs::effective_user() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
    }
    #[cfg(windows)]
    if !crate::assistants::project_files::single_name(_file) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(())
}

// Missing and damaged receipts must never turn an edit into generated data.
fn receipt_at(path: &Path) -> io::Result<Option<Version>> {
    let receipt = path.with_extension("base");
    match fs::symlink_metadata(&receipt) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
        Ok(_) => read_private(&receipt, LIMIT).map(|(_, version)| Some(version)),
    }
}

// Both directions must refuse a new occupant, including a dangling link.
fn move_new(from: &Path, to: &Path) -> io::Result<()> {
    #[cfg(windows)]
    let _source_dir = hold_dir(from.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
    #[cfg(windows)]
    let _target_dir = hold_dir(to.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
    for path in [from, to] {
        private_dir(path.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
    }
    private_bytes(from, LIMIT)?;
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        use std::os::unix::ffi::OsStrExt;
        let source = std::ffi::CString::new(from.as_os_str().as_bytes())?;
        let target = std::ffi::CString::new(to.as_os_str().as_bytes())?;
        // SAFETY: both paths are live NUL-terminated strings for this call.
        #[cfg(target_os = "macos")]
        let result = unsafe { libc::renamex_np(source.as_ptr(), target.as_ptr(), libc::RENAME_EXCL) };
        // musl need not export the renameat2 wrapper. Use the architecture's syscall number.
        #[cfg(target_os = "linux")]
        let result = unsafe {
            libc::syscall(libc::SYS_renameat2, libc::AT_FDCWD, source.as_ptr(),
                libc::AT_FDCWD, target.as_ptr(), libc::RENAME_NOREPLACE)
        };
        if result != 0 {
            let error = io::Error::last_os_error();
            #[cfg(target_os = "linux")]
            if error.raw_os_error() == Some(libc::ENOSYS) {
                return link_new(from, to);
            }
            return Err(error);
        }
    }
    #[cfg(all(unix, not(any(target_os = "linux", target_os = "macos"))))]
    link_new(from, to)?;
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn MoveFileW(from: *const u16, to: *const u16) -> i32;
        }
        let wide = |path: &Path| path.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
        let source = wide(from);
        let target = wide(to);
        // SAFETY: both UTF-16 buffers are terminated and live through the call.
        if unsafe { MoveFileW(source.as_ptr(), target.as_ptr()) } == 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

// Creating the destination is atomic even on old kernels. If unlink fails,
// report it and leave both names intact. Rolling back could erase an editor save.
#[cfg(all(unix, any(test, not(target_os = "macos"))))]
fn link_new(from: &Path, to: &Path) -> io::Result<()> {
    fs::hard_link(from, to)?;
    fs::remove_file(from)
}

// Never prune an unknown editor save. At capacity refuse another backup
// before touching either live name. The caller serializes folder changes.
const MAX_RECOVERY: usize = 64;

fn backup_key(path: &Path) -> io::Result<String> {
    let name = path.file_name().and_then(|name| name.to_str()).ok_or(io::ErrorKind::InvalidInput)?;
    Ok(crate::sha256::hex(name.as_bytes()))
}

enum Backup {
    Archive,
    Review { before: String, after: Option<String> },
}

fn recovery(path: &Path, kind: Backup) -> io::Result<PathBuf> {
    let dir = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let key = backup_key(path)?;
    let archive = format!("recovery-{key}");
    let review = format!("pending-{key}");
    let mut count = 0;
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with(&archive) || name.starts_with(&review) {
            count += 1;
            if count >= MAX_RECOVERY {
                return Err(io::ErrorKind::StorageFull.into());
            }
        }
    }
    let stem = match kind {
        Backup::Archive => archive,
        Backup::Review { before, after } => format!("{review}-{before}-{}", after.as_deref().unwrap_or("retry")),
    };
    atomic_file::fresh_private_folder(dir, &stem)
}

// A local edit may move a decision to the top of the authorized view.
// Order can affect import, but must not hide a conflict on reopen.
fn review_key(body: &str) -> String {
    let mut sections = body.split("\n## ");
    let title = sections.next().unwrap_or_default();
    let mut rows = sections.collect::<Vec<_>>();
    rows.sort_unstable();
    crate::sha256::hex(format!("{title}\n## {}", rows.join("\n## ")).as_bytes())
}

fn resume_pending(path: &Path, body: &str) -> io::Result<bool> {
    let dir = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let name = path.file_name().ok_or(io::ErrorKind::InvalidInput)?;
    let key = backup_key(path)?;
    let prefix = format!("pending-{key}-");
    // Match only the authorized projection on either side of the interrupted
    // write. A confirmed proposal needs a retry only if the old book survived.
    let digest = review_key(body);
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let candidate = entry.file_name();
        let candidate = candidate.to_string_lossy();
        let Some((before, rest)) = candidate.strip_prefix(&prefix).and_then(|tail| tail.split_once('-')) else { continue };
        let Some((after, _)) = rest.split_once('-') else { continue };
        if before != digest && after != digest {
            continue;
        }
        let backup = entry.path();
        private_dir(&backup)?;
        let saved = backup.join(name);
        match fs::symlink_metadata(&saved) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
            Ok(_) => move_new(&saved, path)?,
        }
        // A crash between moves is just a missing receipt. Never attach a
        // sidecar to a competing save or overwrite a recreated name.
        if receipt_at(path)?.is_none() && receipt_at(&saved)?.is_some() {
            move_new(&saved.with_extension("base"), &path.with_extension("base"))?;
        }
        let _ = fs::remove_dir(backup);
        return Ok(true);
    }
    Ok(false)
}

fn save_receipt(path: &Path, expected: &Version) -> io::Result<()> {
    if receipt_at(path)?.as_ref() != Some(expected) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let backup = recovery(path, Backup::Archive)?;
    let saved = backup.join(path.file_name().ok_or(io::ErrorKind::InvalidInput)?);
    let receipt = path.with_extension("base");
    let saved_base = saved.with_extension("base");
    if let Err(error) = move_new(&receipt, &saved_base) {
        let _ = fs::remove_dir(backup);
        return Err(error);
    }
    if receipt_at(&saved)?.is_none_or(|saved| !expected.moved(&saved)) || receipt_at(path)?.is_some() {
        if move_new(&saved_base, &receipt).is_ok() {
            let _ = fs::remove_dir(backup);
        }
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(())
}

fn remember(path: &Path, body: &str, repair: bool) -> io::Result<()> {
    if private_bytes(path, LIMIT)? != body.as_bytes() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let receipt = path.with_extension("base");
    let hash = crate::sha256::hex(body.as_bytes());
    let expected = crate::sha256::hex(hash.as_bytes());
    if let Some(old) = receipt_at(path)? {
        if !repair {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        if old.hash == expected {
            return Ok(());
        }
        // Repair only an exact projection. Preserve even a partial sidecar.
        save_receipt(path, &old)?;
    }
    if !atomic_file::write_new(&receipt, hash.as_bytes(), atomic_file::PRIVATE)?
        || private_bytes(&receipt, 64)? != hash.as_bytes()
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(())
}

fn binding(filename: &str, one: &Decision) -> String {
    let identity = format!("{filename}:{}:{}:{}", one.id.as_str(), one.revision, crate::sha256::hex(one.text.as_bytes()));
    // An opaque source reference keeps private Thread names and titles off disk here.
    let source = one.source.as_ref().map(|origin| {
        let bytes = serde_json::to_vec(&(&origin.host, &origin.agent, &origin.thread, origin.message, &origin.task))
            .expect("source fields serialize");
        crate::sha256::hex(&bytes)
    });
    serde_json::json!({"assistant":one.owner, "project":one.project, "decision":one.id,
        "updated":one.changed.max(one.made), "revision":one.revision, "source":source,
        "binding":crate::sha256::hex(identity.as_bytes())}).to_string()
}

// Review and recovery must parse the same editor save. Keep the original
// bytes for identity checks, archival and the byte-exact erasure decision.
fn editor_text(bytes: &[u8]) -> Option<String> {
    let mut text = std::str::from_utf8(bytes).ok()?.replace("\r\n", "\n");
    if !text.ends_with('\n') {
        text.push('\n');
    }
    Some(text)
}

// The receipt is editable too. Even a matching pair may be destroyed only
// when the old decisions can reproduce it byte for byte. Never use disk
// headings to select rows for an import. Erasure also requires the original bytes.
fn previous_projection<'a>(
    book: &'a Book, path: &Path, owner: &'a AssistantId, project: &'a ProjectId, text: &str,
) -> Option<(Document, String, Vec<(usize, &'a Decision)>)> {
    let filename = path.file_name()?.to_str()?;
    let (title, sections) = text.strip_prefix("# ")?.split_once("\n\n## ")?;
    let mut name = String::new();
    let mut chars = title.chars();
    while let Some(c) = chars.next() {
        name.push(if c == '\\' { chars.next()? } else { c });
    }
    let mut known = book.of(owner, project).filter(|one| one.is_accepted())
        .map(|one| (binding(filename, one), one)).collect::<BTreeMap<_, _>>();
    let mut rows = Vec::new();
    for section in sections.split("\n## ") {
        let heading = section.lines().next()?;
        let (_, mark) = heading.strip_suffix(" -->")?.rsplit_once(" <!-- ")?;
        rows.push((rows.len(), known.remove(mark)?));
    }
    let doc = Document::projection(path, owner, project, &name, &rows)?;
    (doc.filename == filename).then_some((doc, name, rows))
}

// Keep a sibling editor's live name and file identity across a book turn.
// Require the complete old projection and its receipt even for a draft.
// The receipt never authorizes a write or an import.
fn unaffected(old: &Book, next: &Book, path: &Path, owner: &AssistantId, project: &ProjectId) -> bool {
    let Ok(bytes) = private_bytes(path, LIMIT) else { return false };
    let Some(text) = editor_text(&bytes) else { return false };
    let Some((doc, name, rows)) = previous_projection(old, path, owner, project, &text) else { return false };
    if let Ok(Some(index)) = next.groups(owner) {
        let members = next.of(owner, project).filter(|row| row.is_accepted()
            && index.assignments.get(row.id.as_str()) == Some(&name));
        if members.count() != rows.len() || rows.iter().any(|(_, row)| index.assignments.get(row.id.as_str()) != Some(&name)) {
            return false;
        }
    }
    if rows.iter().any(|(_, row)| next.get(&row.id) != Some(*row))
        || (text != doc.body && doc.changes(&text).is_none())
    {
        return false;
    }
    private_bytes(&path.with_extension("base"), 64)
        .is_ok_and(|receipt| receipt == crate::sha256::hex(doc.body.as_bytes()).as_bytes())
}

// Only an exact, already incorporated proposal can skip another review.
// A removal must never re-expose an old row when the topic is recreated.
fn pending_edit(old: &Book, next: &Book, path: &Path, owner: &AssistantId, project: &ProjectId, bytes: &[u8]) -> Backup {
    let Some(text) = editor_text(bytes) else { return Backup::Archive };
    let Some((doc, name, rows)) = previous_projection(old, path, owner, project, &text) else {
        return Backup::Archive;
    };
    if doc.body.as_bytes() == bytes {
        return Backup::Archive;
    }
    let mut current = Vec::new();
    for (_, row) in rows {
        let Some(now) = next.get(&row.id) else { return Backup::Archive };
        if !now.is_accepted() || &now.owner != owner || &now.project != project || now.reach != row.reach || now.required != row.required {
            return Backup::Archive;
        }
        current.push((current.len(), now));
    }
    let edits = doc.changes(&text);
    let incorporated = edits.is_some_and(|edits| edits.iter().all(|(index, text)| current[*index].1.text == *text));
    let after = if incorporated {
        None
    } else {
        Document::projection(path, owner, project, &name, &current).map(|new| review_key(&new.body))
    };
    Backup::Review { before: review_key(&doc.body), after }
}

// Both index and book invalidation run before publication under the same
// turn. Read the old authority once, lazily, only for candidate erasures.
fn previous_book(memory: &Path) -> Option<Book> {
    use super::file::{self, Found, Loaded};
    let parent = memory.parent()?;
    check_components(parent).ok()?;
    let path = fs::canonicalize(parent).ok()?.join(memory.file_name()?);
    let bytes = private_bytes(&path, file::READ_AT_MOST).ok()?;
    let doc = serde_json::from_slice::<file::Doc>(&bytes).ok()?;
    if !(1..=file::VERSION).contains(&doc.version) {
        return None;
    }
    Some(Book::from_loaded(Loaded { doc, found: Found::Read }))
}

// A reset publishes inside the rollback boundary. Invalidation can only
// request erasure after inspecting the detached bytes against the old book.
fn retire(path: &Path, expected: Option<&Snapshot>, detached: impl FnOnce(&[u8]) -> io::Result<bool>) -> io::Result<()> {
    retire_checked(path, expected, |_| Backup::Archive, detached)
}

fn retire_checked(
    path: &Path, expected: Option<&Snapshot>, pending: impl FnOnce(&[u8]) -> Backup,
    detached: impl FnOnce(&[u8]) -> io::Result<bool>,
) -> io::Result<()> {
    let receipt = path.with_extension("base");
    let base = receipt_at(path)?;
    let (original, body) = read_private(path, LIMIT)?;
    let hash = &body.hash;
    if expected.is_some_and(|seen| seen.body != body || seen.receipt != base) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let backup = recovery(path, pending(&original))?;
    drop(original);
    let saved = backup.join(path.file_name().ok_or(io::ErrorKind::InvalidInput)?);
    let saved_base = saved.with_extension("base");
    let mut moved_base = false;
    let mut moved_body = false;
    // Only classify a detached pair. Never unlink the editor's live paths.
    let result = (|| {
        if base.is_some() {
            move_new(&receipt, &saved_base)?;
            moved_base = true;
        }
        move_new(path, &saved)?;
        moved_body = true;
        let (bytes, moved) = read_private(&saved, LIMIT)?;
        let saved_receipt = receipt_at(&saved)?;
        if !body.moved(&moved) || base.is_some() != saved_receipt.is_some()
            || base.iter().zip(&saved_receipt).any(|(old, new)| !old.moved(new))
            || receipt_at(path)?.is_some() || path.try_exists()?
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        if expected.is_none() && base.as_ref().is_none_or(|one| one.hash != crate::sha256::hex(hash.as_bytes())) {
            return Ok(false);
        }
        detached(&bytes)
    })();
    let erase = match result {
        Ok(value) => value,
        Err(error) => {
            // A competing save wins its name. Leave anything we cannot safely
            // put back in the private recovery folder for the next inspection.
            let restored = !moved_body || move_new(&saved, path).is_ok();
            if restored && moved_base && read_private(path, LIMIT).is_ok_and(|(_, live)| body.moved(&live)) {
                let _ = move_new(&saved_base, &receipt);
            }
            let _ = fs::remove_dir(backup);
            return Err(error);
        }
    };
    #[cfg(windows)]
    let held = hold_dir(&backup)?;
    if erase && expected.is_none()
        && private_bytes(&saved_base, 64)? == hash.as_bytes()
        && body.moved(&read_private(&saved, LIMIT)?.1)
    {
        fs::remove_file(saved)?;
        fs::remove_file(saved_base)?;
        #[cfg(windows)]
        drop(held);
        let _ = fs::remove_dir(backup);
    }
    Ok(())
}

// Drop the projection BEFORE replacing the book or index. A failed second
// write leaves the old authority intact and a missing, rebuildable document.
pub fn discard(memory: &Path, owner: &AssistantId, project: Option<&ProjectId>) -> io::Result<()> {
    invalidate_files(memory, owner, project, None)
}

fn invalidate_files(memory: &Path, owner: &AssistantId, project: Option<&ProjectId>, next: Option<&Book>) -> io::Result<()> {
    if !memory.is_absolute() {
        return Ok(());
    }
    let dir = folder(memory)?;
    match fs::symlink_metadata(&dir) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Ok(_) => private_dir(&dir)?,
        _ => return Err(io::ErrorKind::InvalidInput.into()),
    }
    #[cfg(windows)]
    let _held = hold_dir(&dir)?;
    // Index::save passes the sibling index path for owner-wide invalidation.
    let authority = if project.is_some() {
        memory.to_owned()
    } else {
        let name = super::file::place_in(Path::new(""));
        memory.with_file_name(name.file_name().ok_or(io::ErrorKind::InvalidInput)?)
    };
    let original = std::cell::OnceCell::new();
    let prefix = project.map_or_else(|| format!("{}-", owner.as_str()), |place| scope(owner, place));
    for entry in fs::read_dir(&dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        let Some(tail) = name.strip_prefix(&prefix).and_then(|part| part.strip_suffix(".md")) else { continue };
        let (place, digest) = if let Some(place) = project {
            (place.clone(), tail)
        } else {
            let Some((place, key)) = tail.rsplit_once('-') else { continue };
            let Some(place) = ProjectId::parse(place) else { continue };
            (place, key)
        };
        if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
            continue;
        }
        let path = entry.path();
        let previous = || original.get_or_init(|| previous_book(&authority)).as_ref();
        if next.is_some_and(|next| previous().is_some_and(|old| unaffected(old, next, &path, owner, &place)))
        {
            continue;
        }
        retire_checked(&path, None, |bytes| {
            match (next, previous()) {
                (Some(next), Some(old)) => pending_edit(old, next, &path, owner, &place, bytes),
                _ => Backup::Archive,
            }
        }, |bytes| {
            Ok(std::str::from_utf8(bytes).ok().and_then(|text| previous_projection(previous()?, &path, owner, &place, text))
                .is_some_and(|(doc, _, _)| doc.body.as_bytes() == bytes))
        })?;
    }
    Ok(())
}

use crate::assistant_memory::book::Book;
use std::collections::{BTreeMap, BTreeSet};

type Scopes = BTreeSet<(AssistantId, ProjectId)>;

pub(super) fn invalidate(memory: &Path, old: &Book, book: &Book) -> io::Result<Scopes> {
    let mut changed = Scopes::new();
    let mut moved = BTreeMap::new();
    let mut versions = old.all().iter().map(|one| (&one.id, one)).collect::<BTreeMap<_, _>>();
    for row in book.all() {
        let previous = versions.remove(&row.id);
        let topics_changed = *moved.entry(&row.owner).or_insert_with(|| !old.same_groups(book, &row.owner));
        if topics_changed || previous.is_none_or(|one| one.revision != row.revision) {
            changed.insert((row.owner.clone(), row.project.clone()));
        }
    }
    changed.extend(versions.into_values().map(|row| (row.owner.clone(), row.project.clone())));
    for (owner, project) in &changed {
        invalidate_files(memory, owner, Some(project), Some(book))?;
    }
    Ok(changed)
}

pub(super) fn publish(memory: &Path, book: &Book, changed: Scopes) {
    for (owner, project) in changed {
        let Ok(Some(index)) = book.groups(&owner) else { continue };
        let mut topics = BTreeMap::<&str, Vec<&Decision>>::new();
        for row in book.of(&owner, &project).filter(|row| row.is_accepted()) {
            if let Some(name) = index.assignments.get(row.id.as_str()) {
                topics.entry(name).or_default().push(row);
            }
        }
        for (name, mut rows) in topics {
            rows.sort_by(|a, b| b.changed.cmp(&a.changed).then(a.id.cmp(&b.id)));
            let rows = rows.into_iter().enumerate().collect::<Vec<_>>();
            if let Some(doc) = Document::projection(memory, &owner, &project, name, &rows) {
                // An editor may have won the race. Only review may reset it.
                let _ = doc.open(None);
            }
        }
    }
}

#[cfg(test)]
#[path = "topic_files/editor_tests.rs"]
mod editor_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_round_trip_conflict_recovery_and_scoped_erasure() {
        let home = atomic_file::fresh_private_folder(&std::env::temp_dir(), "markdown-roundtrip").unwrap();
        let memory = home.join("book");
        let owner = AssistantId::fresh(|_| false).unwrap();
        let other = AssistantId::fresh(|id| id == &owner).unwrap();
        let here = ProjectId::of("desk", &home);
        let away = ProjectId::of("remote", &home);
        let topic = "../../CON: 🧩";
        let make = |who, place, words: &str| Document::new(&memory, who, place, topic,
            format!("# topic\n\n## date\n\n    {words}\n\n## date\n\n    ## detail\n    \n    [link](file:///path)\n"));
        let first = make(&owner, &here, "initial");
        let peer = make(&other, &here, "different");
        let remote = make(&owner, &away, "separate");
        for doc in [&first, &peer, &remote] {
            doc.open(None).unwrap();
            assert_eq!(doc.location().unwrap().parent().unwrap(), folder(&memory).unwrap());
            assert_eq!(doc.block(1).unwrap(), "## detail\n\n[link](file:///path)");
            assert!(doc.block(2).is_err());
        }
        let path = first.location().unwrap();
        let reopened = make(&owner, &here, "initial");
        assert_eq!(reopened.block(0).unwrap(), "initial");
        atomic_file::write(&path, first.body.replace("initial", "foreign").as_bytes(), atomic_file::PRIVATE).unwrap();
        assert!(first.verify().is_err());
        assert!(reopened.open(None).is_err());
        assert!(fs::read_to_string(&path).unwrap().contains("foreign"));
        reopened.open(Some(&reopened.inspect().unwrap())).unwrap();
        assert_eq!(reopened.block(0).unwrap(), "initial");
        discard(&memory, &owner, Some(&here)).unwrap();
        assert!(!path.exists());
        let next = make(&owner, &here, "revised");
        next.open(None).unwrap();
        assert!(first.verify().is_err());
        assert_eq!(next.block(0).unwrap(), "revised");
        assert_eq!(remote.block(0).unwrap(), "separate");
        discard(&memory, &owner, None).unwrap();
        assert!(!path.exists());
        assert!(!remote.location().unwrap().exists());
        assert_eq!(peer.block(0).unwrap(), "different");
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn only_complete_literal_replacements_survive_review_and_stale_retries() {
        let home = atomic_file::fresh_private_folder(&std::env::temp_dir(), "topic-review").unwrap();
        let memory = home.join("book");
        let owner = AssistantId::fresh(|_| false).unwrap();
        let place = ProjectId::of("desk", &home);
        let body = "# details\n\n## stamp alpha\n\n    floor\n\n## stamp beta\n\n    roof\n";
        let doc = Document::new(&memory, &owner, &place, "layout", body.into());
        doc.open(None).unwrap();
        let path = doc.location().unwrap();
        let write = |text: &str| atomic_file::write(&path, text.as_bytes(), atomic_file::PRIVATE).unwrap();
        let first = body.replace("floor", "deck").replace("roof", "vault");
        write(&first);
        let seen = doc.inspect().unwrap();
        assert_eq!(seen.edits.as_deref(), Some(&[(0, "deck".into()), (1, "vault".into())][..]));
        let later = first.replace("deck", "pier");
        write(&later);
        assert!(seen.verify(&doc).is_err());
        assert!(doc.open(Some(&seen)).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), later);
        for bad in [
            first.replace("alpha", "beta"), first.replace("    vault", "## unrelated"),
            first.replace("deck", "wrong\u{202e}"), first.replace("deck", &"x".repeat(9000)),
            first.replace("    vault", ""), format!("{first}\n## another\n\n    word\n"),
        ] {
            write(&bad);
            assert!(doc.inspect().unwrap().edits.is_none());
        }
        write(&later);
        let retry = doc.inspect().unwrap();
        doc.open(Some(&retry)).unwrap();
        doc.verify().unwrap();
        assert!(doc.open(Some(&retry)).is_err());
        let dir = folder(&memory).unwrap();
        let recovered = fs::read_dir(&dir).unwrap().filter_map(Result::ok).filter(|entry| entry.path().is_dir())
            .any(|entry| fs::read_to_string(entry.path().join(&doc.filename)).ok().as_ref() == Some(&later));
        assert!(recovered);
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn linked_body_or_receipt_blocks_reads_reset_and_cleanup_until_detached() {
        let home = atomic_file::fresh_private_folder(&std::env::temp_dir(), "topic-alias").unwrap();
        let memory = home.join("book");
        let owner = AssistantId::fresh(|_| false).unwrap();
        let project = ProjectId::of("desk", &home);
        let doc = Document::new(&memory, &owner, &project, "notes", "generated".into());
        doc.open(None).unwrap();
        let path = doc.location().unwrap();
        let receipt = path.with_extension("base");
        for file in [&path, &receipt] {
            let seen = doc.inspect().unwrap();
            let original = fs::read(file).unwrap();
            let alias = home.join("alias");
            fs::hard_link(file, &alias).unwrap();
            assert!(doc.inspect().is_err());
            assert!(doc.open(Some(&seen)).is_err());
            assert!(doc.open(None).is_err());
            assert!(discard(&memory, &owner, None).is_err());
            assert_eq!(fs::read(&alias).unwrap(), original);
            assert!(path.exists() && receipt.exists());
            fs::remove_file(alias).unwrap();
            doc.open(None).unwrap();
        }
        discard(&memory, &owner, None).unwrap();
        assert!(!path.exists() && !receipt.exists());
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn interrupted_receipts_and_untracked_edits_survive_repeated_publication() {
        let home = atomic_file::fresh_private_folder(&std::env::temp_dir(), "topic-partial").unwrap();
        let memory = home.join("book");
        let owner = AssistantId::fresh(|_| false).unwrap();
        let project = ProjectId::of("desk", &home);
        let doc = Document::new(&memory, &owner, &project, "notes", "generated".into());
        doc.open(None).unwrap();
        let path = doc.location().unwrap();
        let base = path.with_extension("base");
        let dir = path.parent().unwrap();
        let recovered = |file: &Path, bytes: &[u8]| fs::read_dir(dir).unwrap().filter_map(Result::ok)
            .filter(|entry| entry.path().is_dir())
            .any(|entry| fs::read(entry.path().join(file.file_name().unwrap())).is_ok_and(|data| data == bytes));
        let write = |file: &Path, bytes: &[u8]| atomic_file::write(file, bytes, atomic_file::PRIVATE).unwrap();
        write(&base, b"partial");
        doc.open(None).unwrap();
        assert!(recovered(&base, b"partial"));
        fs::remove_file(&path).unwrap();
        write(&base, b"orphan");
        doc.open(None).unwrap();
        assert!(recovered(&base, b"orphan"));
        for (receipt, edit) in [(None, "outside"), (Some("short"), "updated"), (Some(""), "revised")] {
            if let Some(text) = receipt {
                write(&base, text.as_bytes());
            } else {
                fs::remove_file(&base).unwrap();
            }
            write(&path, edit.as_bytes());
            assert!(doc.open(None).is_err());
            discard(&memory, &owner, Some(&project)).unwrap();
            assert!(recovered(&path, edit.as_bytes()));
            assert!(!path.exists() && !base.exists());
            doc.open(None).unwrap();
            doc.open(None).unwrap();
        }
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn editor_publication_between_detachment_and_cleanup_wins_both_names() {
        let home = atomic_file::fresh_private_folder(&std::env::temp_dir(), "topic-race").unwrap();
        let owner = AssistantId::fresh(|_| false).unwrap();
        let project = ProjectId::of("office", &home);
        let doc = Document::new(&home.join("book"), &owner, &project, "draft", "published".into());
        doc.open(None).unwrap();
        let path = doc.location().unwrap();
        let base = path.with_extension("base");
        let seen = doc.inspect().unwrap();
        let failure = retire(&path, Some(&seen), |_| Err(io::ErrorKind::WriteZero.into())).unwrap_err();
        assert_eq!(failure.kind(), io::ErrorKind::WriteZero);
        doc.verify().unwrap();
        retire(&path, None, |old| {
            assert_eq!(old, b"published");
            assert!(atomic_file::write_new(&path, b"editor", atomic_file::PRIVATE).unwrap());
            assert!(atomic_file::write_new(&base, b"pending", atomic_file::PRIVATE).unwrap());
            Ok(true)
        }).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"editor");
        assert_eq!(fs::read(&base).unwrap(), b"pending");
        assert!(doc.open(None).is_err());
        assert_eq!(fs::read(&base).unwrap(), b"pending");
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn full_private_recovery_refuses_reset_before_either_move_and_is_scoped_to_the_topic() {
        let home = atomic_file::fresh_private_folder(&std::env::temp_dir(), "topic-capacity").unwrap();
        let owner = AssistantId::fresh(|_| false).unwrap();
        let place = ProjectId::of("desk", &home);
        let make = |name| Document::new(&home.join("book"), &owner, &place, name, "original".into());
        let doc = make("Drafts");
        doc.open(None).unwrap();
        let path = doc.location().unwrap();
        let base = path.with_extension("base");
        let before = fs::read(&base).unwrap();
        let mut saved = Vec::new();
        for _ in 0..MAX_RECOVERY {
            let folder = recovery(&path, Backup::Archive).unwrap();
            private_dir(&folder).unwrap();
            saved.push(folder);
        }
        atomic_file::write(&path, b"external", atomic_file::PRIVATE).unwrap();
        let seen = doc.inspect().unwrap();
        assert_eq!(doc.open(Some(&seen)).unwrap_err().kind(), io::ErrorKind::StorageFull);
        assert_eq!(fs::read(&path).unwrap(), b"external");
        assert_eq!(fs::read(&base).unwrap(), before);
        let separate = make("Drawings");
        separate.open(None).unwrap();
        discard(&home.join("book"), &owner, Some(&place)).unwrap_err();
        assert_eq!(fs::read(&path).unwrap(), b"external");
        fs::remove_dir(saved.pop().unwrap()).unwrap();
        doc.open(Some(&seen)).unwrap();
        doc.verify().unwrap();
        assert!(fs::read_dir(path.parent().unwrap()).unwrap().filter_map(Result::ok)
            .any(|entry| private_bytes(&entry.path().join(&doc.filename), LIMIT).is_ok_and(|bytes| bytes == b"external")));
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn pending_recovery_preserves_a_recreated_name_and_resumes_after_an_interrupted_move() {
        let home = atomic_file::fresh_private_folder(&std::env::temp_dir(), "topic-resume").unwrap();
        let owner = AssistantId::fresh(|_| false).unwrap();
        let place = ProjectId::of("studio", &home);
        let doc = Document::new(&home.join("book"), &owner, &place, "Ink", "original".into());
        doc.open(None).unwrap();
        let path = doc.location().unwrap();
        let backup = recovery(&path, Backup::Review { before: review_key(&doc.body), after: None }).unwrap();
        let saved = backup.join(&doc.filename);
        atomic_file::write(&path, b"draft", atomic_file::PRIVATE).unwrap();
        move_new(&path, &saved).unwrap();
        assert!(atomic_file::write_new(&path, b"replacement", atomic_file::PRIVATE).unwrap());
        assert!(doc.open(None).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"replacement");
        assert_eq!(fs::read(&saved).unwrap(), b"draft");
        fs::remove_file(&path).unwrap();
        assert!(doc.open(None).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"draft");
        assert!(!saved.exists());
        doc.open(Some(&doc.inspect().unwrap())).unwrap();
        doc.verify().unwrap();
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn recovery_never_replaces_a_concurrent_save_or_restores_an_alias() {
        let home = atomic_file::fresh_private_folder(&std::env::temp_dir(), "topic-collision").unwrap();
        let home = fs::canonicalize(home).unwrap();
        let saved = home.join("saved");
        let live = home.join("live");
        atomic_file::write(&saved, b"earlier", atomic_file::PRIVATE).unwrap();
        atomic_file::write(&live, b"later", atomic_file::PRIVATE).unwrap();
        assert!(move_new(&saved, &live).is_err());
        assert_eq!(fs::read(&live).unwrap(), b"later");
        fs::remove_file(&live).unwrap();
        fs::hard_link(&saved, &live).unwrap();
        let alias = home.join("alias");
        fs::rename(&live, &alias).unwrap();
        assert!(move_new(&saved, &live).is_err());
        assert!(!live.exists());
        fs::remove_file(alias).unwrap();
        move_new(&saved, &live).unwrap();
        assert_eq!(private_bytes(&live, LIMIT).unwrap(), b"earlier");
        fs::remove_dir_all(home).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn link_fallback_refuses_files_and_dangling_links_before_unlinking() {
        let home = atomic_file::fresh_private_folder(&std::env::temp_dir(), "topic-link").unwrap();
        let (saved, live) = (home.join("saved"), home.join("live"));
        atomic_file::write(&saved, b"earlier", atomic_file::PRIVATE).unwrap();
        atomic_file::write(&live, b"later", atomic_file::PRIVATE).unwrap();
        assert_eq!(link_new(&saved, &live).unwrap_err().kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(&live).unwrap(), b"later");
        fs::remove_file(&live).unwrap();
        std::os::unix::fs::symlink("missing", &live).unwrap();
        assert_eq!(link_new(&saved, &live).unwrap_err().kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read_link(&live).unwrap(), Path::new("missing"));
        fs::remove_file(&live).unwrap();
        link_new(&saved, &live).unwrap();
        assert!(!saved.exists());
        assert_eq!(fs::read(&live).unwrap(), b"earlier");
        fs::remove_dir_all(home).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn directory_reparse_points_are_refused_even_above_the_memory_parent() {
        let home = atomic_file::fresh_private_folder(&std::env::temp_dir(), "topic-junction").unwrap();
        let outside = atomic_file::fresh_private_folder(&home, "other").unwrap();
        let nested = atomic_file::fresh_private_folder(&outside, "nested").unwrap();
        let alias = home.join("alias");
        crate::os_fs::link_folder(&outside, &alias).unwrap();
        let memory = alias.join(nested.file_name().unwrap()).join("book");
        let owner = AssistantId::fresh(|_| false).unwrap();
        let place = ProjectId::of("desk", &home);
        let doc = Document::new(&memory, &owner, &place, "notes", "private".into());
        assert!(doc.open(None).is_err());
        assert!(discard(&memory, &owner, None).is_err());
        assert!(!nested.join("topic-documents").exists());
        fs::remove_dir(&alias).unwrap();
        fs::remove_dir_all(home).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn linked_file_and_directory_cannot_redirect_a_reset() {
        use std::os::unix::fs::symlink;
        let home = atomic_file::fresh_private_folder(&std::env::temp_dir(), "markdown-link").unwrap();
        let memory = home.join("book");
        let owner = AssistantId::fresh(|_| false).unwrap();
        let project = ProjectId::of("local", &home);
        let file = Document::new(&memory, &owner, &project, "item", "private".into());
        let path = file.location().unwrap();
        assert!(file.open(None).is_ok());
        fs::remove_file(&path).unwrap();
        atomic_file::write(&memory, b"private", atomic_file::PRIVATE).unwrap();
        symlink(&memory, &path).unwrap();
        assert!(file.inspect().is_err());
        assert!(file.open(None).is_err());
        fs::remove_file(path.with_extension("base")).unwrap();
        fs::remove_file(path).unwrap();
        let dir = folder(&memory).unwrap();
        fs::remove_dir(&dir).unwrap();
        symlink(&home, &dir).unwrap();
        assert!(file.open(None).is_err());
        assert!(discard(&memory, &owner, None).is_err());
        assert_eq!(fs::read(&memory).unwrap(), b"private");
        fs::remove_dir_all(home).unwrap();
    }
}

use super::record::Decision;
fn safe(text: &str) -> bool {
    crate::report::redact(text) == text && !crate::typeahead::looks_secret(text) && !crate::elicit::says_secret(text)
}

// Use literal blocks so a stored link, image or heading remains plain text.
// Source navigation stays inside the authorized Thread controls.
pub fn topic_markdown(name: &str, rows: &[(usize, &Decision)]) -> Option<String> {
    if rows.is_empty() || !safe(name) || rows.iter().any(|(_, one)| !one.is_accepted() || !one.text.lines().all(safe) || !safe(&one.text)) {
        return None;
    }
    let mut result = format!("# {}\n", name.replace('\\', "\\\\").replace('[', "\\[").replace('<', "\\<"));
    for (_, one) in rows {
        result.push_str(&format!("\n## {} UTC\n\n", crate::manager_notes::stamp(one.changed.max(one.made), 0)));
        for line in one.text.split('\n') {
            result.push_str("    ");
            result.push_str(line);
            result.push('\n');
        }
    }
    Some(result)
}
