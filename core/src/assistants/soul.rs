//! The persona of an assistant that lies in its own private home (`SOUL.md`): the hardened checks that the editor and every standing
//! note share.
//!
//! A persona is read only from the folder Cursio made for that assistant on this Computer, with the allowance granted for it, and never
//! from a Project, the current pane or a guessed path. The file has to be a plain file of one link, opened without following a link, of at
//! most `LIMIT` bytes and valid UTF-8; a link, a swap or a refused home reads as no persona. The window's editor (`assistant_persona`) writes
//! the file and its history through the same home and read; a standing note reads the text with `read_for`, and its frame cache looks only at
//! the file's metadata with `stamp_for`.

use crate::assistants::record::Assistant;
use crate::assistants::remote::RemotePlan;
use crate::assistants::store::{Store, owner_of_home};
use std::{fs, io, path::{Path, PathBuf}, time::SystemTime};

/// The most bytes of `SOUL.md` (and of one history revision) that Cursio reads and keeps.
pub const LIMIT: usize = 64 * 1024;
/// The earlier texts of `SOUL.md`, kept beside it in the assistant's home.
pub const HISTORY: &str = ".cursio-soul-history.json";
/// The name of the persona file in the assistant's private home.
pub const FILE: &str = "SOUL.md";
/// The most earlier revisions kept in the history.
pub const KEEP: usize = 20;

/// A preview supplied explicitly by the owner of the remote persona. Never infer it from a Project file.
/// Keep the plan private so a preview cannot be redirected by editing the destination after inspection.
#[derive(Clone, PartialEq, Eq)]
pub struct RemoteSoulSnapshot {
    binding: RemotePlan,
    revision: u64,
    digest: String,
    content: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncFault { TooLarge, Disconnected, ChangedBinding, Conflict }

impl RemoteSoulSnapshot {
    pub fn new(binding: &RemotePlan, revision: u64, content: String) -> Result<Self, SyncFault> {
        if content.len() > LIMIT { return Err(SyncFault::TooLarge) }
        Ok(Self { binding: binding.clone(), revision, digest: crate::sha256::hex(content.as_bytes()), content })
    }

    pub fn host(&self) -> &str { &self.binding.host }
    pub fn bot_id(&self) -> &super::id::AssistantId { &self.binding.assistant_id }
    pub fn revision(&self) -> u64 { self.revision }
    pub fn digest(&self) -> &str { &self.digest }
    pub fn content(&self) -> &str { &self.content }
}

/// One explicit comparison. The draft stays in this editor across a disconnect. Neither a reconnect
/// nor a fresh preview publishes it. A transport must run the final comparison under the owner's lock.
pub struct RemoteSoulSync {
    base: RemoteSoulSnapshot,
    draft: Option<String>,
    connected: bool,
}

impl RemoteSoulSync {
    pub fn inspect(base: RemoteSoulSnapshot) -> Self {
        Self { base, draft: None, connected: true }
    }

    pub fn preview(&self) -> (&RemoteSoulSnapshot, Option<&str>) {
        (&self.base, self.draft.as_deref())
    }

    pub fn edit(&mut self, text: String) -> Result<(), SyncFault> {
        if text.len() > LIMIT { return Err(SyncFault::TooLarge) }
        self.draft = (text != self.base.content).then_some(text);
        Ok(())
    }

    pub fn disconnect(&mut self) { self.connected = false; }

    /// A clean editor can follow a newer version. A dirty editor needs its exact base or an
    /// acknowledgement of the same text (a successful write whose reply was lost).
    pub fn compare(&mut self, live: &RemoteSoulSnapshot) -> Result<(), SyncFault> {
        self.connected = false;
        if live.binding != self.base.binding { return Err(SyncFault::ChangedBinding) }
        if live.revision < self.base.revision || (live.revision == self.base.revision && live.digest != self.base.digest) {
            return Err(SyncFault::Conflict);
        }
        if live.revision > self.base.revision {
            if self.draft.as_ref().is_some_and(|text| text != &live.content) { return Err(SyncFault::Conflict) }
            self.base = live.clone();
            self.draft = None;
        }
        self.connected = true;
        Ok(())
    }

    /// Compare and replace the held version together. No filesystem access or automatic transfer.
    pub fn merge(&mut self, live: &mut RemoteSoulSnapshot) -> Result<(), SyncFault> {
        if !self.connected { return Err(SyncFault::Disconnected) }
        self.compare(live)?;
        if let Some(text) = &self.draft {
            let next = live.revision.checked_add(1).ok_or(SyncFault::Conflict)?;
            *live = RemoteSoulSnapshot::new(&live.binding, next, text.clone())?;
            self.base = live.clone();
            self.draft = None;
        }
        Ok(())
    }
}

/// What a read of `SOUL.md` saw: when it was modified and the digest of its bytes, enough to tell one saved text from another.
#[derive(Clone, PartialEq, Eq)]
pub struct Version {
    modified: SystemTime,
    digest: String,
}

/// What `SOUL.md` looked like at a glance: the private home it lies in, its length and when it was last changed. Two equal stamps mean a
/// frame cache can serve the text it kept without reading the file again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stamp {
    pub root: PathBuf,
    pub len: u64,
    pub modified: SystemTime,
}

/// The private home of `one`, where `SOUL.md` lies: one recorded allowance of this Computer whose folder is the folder Cursio made for
/// that assistant, and nothing else.
pub fn home(store: &Store, one: &Assistant) -> io::Result<PathBuf> {
    let deny = io::ErrorKind::PermissionDenied;
    if !one.host.is_empty() || !one.is_active() { return Err(deny.into()) }
    let base = store.home_of(&one.id, &one.name);
    let mut places = one.allowed.iter().filter(|a| owner_of_home(&a.root).as_ref() == Some(&one.id));
    let place = places.next().ok_or(deny)?;
    let root = Path::new(&place.root);
    let owner = base.parent().ok_or(deny)?;
    let plain_dir = |p: &Path| fs::symlink_metadata(p).is_ok_and(|meta| {
        #[cfg(windows)] {
            use std::os::windows::fs::MetadataExt;
            if meta.file_attributes() & 0x400 != 0 { return false }
        }
        meta.is_dir()
    });
    if places.next().is_some() || !root.is_absolute() || !owner.is_absolute()
        || !plain_dir(owner.parent().ok_or(deny)?) || !plain_dir(owner)
        || root.parent() != Some(crate::os_fs::canonical(owner)?.as_path()) || !plain_dir(root)
    { return Err(deny.into()) }
    let checked = one.check_use("", root).map_err(|_| deny)?;
    if checked.project != place.project || checked.root != root || checked.folder != root { return Err(deny.into()) }
    Ok(checked.root)
}

/// The bytes of `path` and their version, read with the checks that keep a link or a swap from passing: the name is a plain file of at most
/// `limit` bytes with one link, opened without following a link, and the open file is still the one the name pointed at. A missing file is an
/// empty read with no version.
pub fn read(path: &Path, limit: usize) -> io::Result<(Vec<u8>, Option<Version>)> {
    use std::io::Read;
    let invalid = io::ErrorKind::InvalidData;
    let before = match fs::symlink_metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok((Vec::new(), None)),
        other => other?,
    };
    if !before.is_file() || before.len() > limit as u64 { return Err(invalid.into()) }
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)] {
        use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
        if before.nlink() != 1 { return Err(invalid.into()) }
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    #[cfg(windows)] {
        use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
        if before.file_attributes() & 0x400 != 0 { return Err(invalid.into()) }
        options.custom_flags(0x00200000);
    }
    #[cfg(windows)]
    let expected = crate::os_query::file_identity(path).ok_or(invalid)?;
    let file = options.open(path)?;
    #[cfg(windows)]
    if crate::os_query::held_identity(&file) != Some(expected) { return Err(invalid.into()) }
    let meta = file.metadata()?;
    if !meta.is_file() || meta.len() != before.len() || meta.modified()? != before.modified()? { return Err(invalid.into()) }
    #[cfg(unix)]
    if crate::os_fs::file_identity(&before) != crate::os_fs::file_identity(&meta) { return Err(invalid.into()) }
    let mut bytes = Vec::new();
    (&file).take(limit as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 != meta.len() || file.metadata()?.modified()? != meta.modified()? { return Err(invalid.into()) }
    let version = Version { modified: meta.modified()?, digest: crate::sha256::hex(&bytes) };
    Ok((bytes, Some(version)))
}

/// The persona of `one` from `SOUL.md`: the text when it lies in the assistant's private home on this Computer and is a plain file of
/// valid, non-blank UTF-8 within `LIMIT`. None for any absent, blank or refused file, so a standing note never guesses a path or falls back
/// to a Project folder.
pub fn read_for(store: &Store, one: &Assistant) -> Option<String> {
    let root = home(store, one).ok()?;
    let (body, _) = read(&root.join(FILE), LIMIT).ok()?;
    let text = String::from_utf8(body).ok()?;
    (!text.trim().is_empty()).then_some(text)
}

/// A light look at `SOUL.md` for a frame cache: its private home, length and modified time, with no bytes read. None when the home is not
/// usable, the file is absent, or the name is not a plain file with one link.
pub fn stamp_for(store: &Store, one: &Assistant) -> Option<Stamp> {
    let root = home(store, one).ok()?;
    let meta = fs::symlink_metadata(root.join(FILE)).ok()?;
    if !meta.is_file() { return None }
    #[cfg(unix)] {
        use std::os::unix::fs::MetadataExt;
        if meta.nlink() != 1 { return None }
    }
    #[cfg(windows)] {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 { return None }
    }
    Some(Stamp { root, len: meta.len(), modified: meta.modified().ok()? })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistants::fixtures::{personal, place, store_at};

    fn remote_plan() -> RemotePlan {
        use crate::assistants::{fixtures::empty, id::ProjectId, record::Allowed, remote::plan_remote};
        let mut people = empty();
        let mut draft = personal("Swift");
        draft.host = "Lab".into();
        draft.allowed.push(Allowed { project: ProjectId::of("Lab", Path::new("/work")),
            root: "/work".into(), folder: None, since: 1 });
        let id = people.create(draft, 1).unwrap();
        let machine = crate::config::MachineConfig {
            name: "Lab".into(), host: "dev@lab".into(), command: None, ssh_args: vec![], watch: false,
        };
        plan_remote(&people, &id, &[machine], true).unwrap()
    }

    #[test]
    fn remote_edits_survive_disconnect_and_require_a_fresh_matching_preview() {
        let plan = remote_plan();
        let mut live = RemoteSoulSnapshot::new(&plan, 7, "before".into()).unwrap();
        assert_eq!(live.host(), plan.host);
        assert_eq!(live.bot_id(), &plan.assistant_id);
        let mut editing = RemoteSoulSync::inspect(live.clone());
        editing.edit("draft".into()).unwrap();
        editing.disconnect();
        assert_eq!(editing.merge(&mut live), Err(SyncFault::Disconnected));
        assert_eq!(live.content(), "before");
        assert_eq!(editing.preview().1, Some("draft"));
        editing.compare(&live).unwrap();
        assert_eq!(live.content(), "before");
        editing.merge(&mut live).unwrap();
        assert_eq!((live.revision(), live.content()), (8, "draft"));
        assert_eq!(live.digest(), crate::sha256::hex(b"draft"));
        assert_eq!(editing.preview().1, None);
    }

    #[test]
    fn remote_compare_rejects_replaced_content_stale_versions_and_different_owners() {
        let plan = remote_plan();
        let base = RemoteSoulSnapshot::new(&plan, 4, "before".into()).unwrap();
        let mut editing = RemoteSoulSync::inspect(base.clone());
        editing.edit("draft".into()).unwrap();
        for (version, text) in [(4, "replaced"), (5, "before"), (3, "old")] {
            let mut live = RemoteSoulSnapshot::new(&plan, version, text.into()).unwrap();
            editing.compare(&base).unwrap();
            assert_eq!(editing.merge(&mut live), Err(SyncFault::Conflict));
            assert_eq!(live.content(), text);
            assert_eq!(editing.preview().1, Some("draft"));
        }
        let mut moved = plan.clone();
        moved.host = "other".into();
        for other in [moved, remote_plan()] {
            let live = RemoteSoulSnapshot::new(&other, 4, "before".into()).unwrap();
            assert_eq!(editing.compare(&live), Err(SyncFault::ChangedBinding));
        }
        assert!(RemoteSoulSnapshot::new(&plan, 5, "x".repeat(LIMIT + 1)).is_err());
        assert_eq!(editing.edit("я".repeat(LIMIT)), Err(SyncFault::TooLarge));
        assert_eq!(editing.preview().1, Some("draft"));
        let saved = RemoteSoulSnapshot::new(&plan, 5, "draft".into()).unwrap();
        editing.compare(&saved).unwrap();
        assert_eq!(editing.preview().1, None);
        assert_eq!(editing.preview().0.revision(), 5);
    }

    fn setup(tag: &str) -> (Store, Assistant, PathBuf) {
        let store = store_at(&place(tag));
        let id = store.create(personal("Thrush")).unwrap();
        let root = store.home_of(&id, "Thrush");
        fs::create_dir_all(&root).unwrap();
        store.allow_folder(&id, 1, &root).unwrap();
        let one = store.inspect().get(&id).unwrap().clone();
        (store, one, root)
    }

    fn put(root: &Path, text: &[u8]) {
        crate::atomic_file::write(&root.join(FILE), text, crate::atomic_file::PRIVATE).unwrap();
    }

    #[test]
    fn reads_a_valid_multiline_soul_md_and_stamps_it() {
        let (store, one, root) = setup("soul-read");
        assert_eq!(read_for(&store, &one), None, "a missing SOUL.md is no persona");
        assert_eq!(stamp_for(&store, &one), None);
        let text = "# Voice\n\n- Short lines\n- Plain words\n";
        put(&root, text.as_bytes());
        assert_eq!(read_for(&store, &one).as_deref(), Some(text));
        let stamp = stamp_for(&store, &one).expect("the file has a stamp");
        assert_eq!(stamp.root, crate::os_fs::canonical(&root).unwrap());
        assert_eq!(stamp.len, text.len() as u64);
        put(&root, b" \n\t\n");
        assert_eq!(read_for(&store, &one), None, "a blank SOUL.md is no persona");
        put(&root, [0xff, 0xfe].as_slice());
        assert_eq!(read_for(&store, &one), None, "text that is not UTF-8 is no persona");
    }

    #[test]
    fn refuses_a_soul_md_over_the_limit() {
        let (store, one, root) = setup("soul-big");
        put(&root, &vec![b'a'; LIMIT + 1]);
        assert_eq!(read_for(&store, &one), None);
        put(&root, &vec![b'a'; LIMIT]);
        assert_eq!(read_for(&store, &one).map(|text| text.len()), Some(LIMIT));
    }

    #[cfg(unix)]
    #[test]
    fn refuses_a_linked_or_hard_linked_soul_md() {
        let (store, one, root) = setup("soul-links");
        let outside = root.parent().unwrap().join("outside.md");
        crate::atomic_file::write(&outside, b"# Outside\n", crate::atomic_file::PRIVATE).unwrap();
        std::os::unix::fs::symlink(&outside, root.join(FILE)).unwrap();
        assert_eq!(read_for(&store, &one), None, "a linked file is never read");
        assert_eq!(stamp_for(&store, &one), None);
        fs::remove_file(root.join(FILE)).unwrap();
        fs::hard_link(&outside, root.join(FILE)).unwrap();
        assert_eq!(read_for(&store, &one), None, "a hard link has a second name");
        assert_eq!(stamp_for(&store, &one), None);
    }

    #[test]
    fn refuses_an_archived_assistant() {
        let (store, one, root) = setup("soul-archived");
        put(&root, b"# Voice\n");
        assert!(read_for(&store, &one).is_some());
        store.archive(&one.id, one.revision).unwrap();
        let archived = store.inspect().get(&one.id).unwrap().clone();
        assert!(!archived.is_active());
        assert_eq!(read_for(&store, &archived), None);
        assert_eq!(stamp_for(&store, &archived), None);
    }

    #[test]
    fn refuses_an_assistant_of_another_computer() {
        let store = store_at(&place("soul-remote"));
        let id = store.create(crate::assistants::record::Draft { host: "box".into(), ..personal("Swift") }).unwrap();
        let root = store.home_of(&id, "Swift");
        fs::create_dir_all(&root).unwrap();
        let real = crate::os_fs::canonical(&root).unwrap();
        let allowed = crate::assistants::record::Allowed {
            project: crate::assistants::id::ProjectId::of("box", &real),
            root: real.to_string_lossy().into_owned(),
            folder: None,
            since: 0,
        };
        store.change(|snapshot, now| snapshot.grant(&id, 1, allowed, now)).unwrap();
        let one = store.inspect().get(&id).unwrap().clone();
        put(&root, b"# Voice\n");
        assert_eq!(read_for(&store, &one), None, "another Computer's home is not read here");
        assert_eq!(stamp_for(&store, &one), None);
    }

    #[test]
    fn never_reads_a_soul_md_from_a_project_folder() {
        let store = store_at(&place("soul-project"));
        let folder = crate::testkit::scratch::fresh("soul-project-folder");
        let id = store.create(personal("Wren")).unwrap();
        store.allow_folder(&id, 1, &folder).unwrap();
        crate::atomic_file::write(&folder.join(FILE), b"# Not mine\n", crate::atomic_file::PRIVATE).unwrap();
        let one = store.inspect().get(&id).unwrap().clone();
        assert_eq!(read_for(&store, &one), None, "a Project is no private home");
        assert_eq!(stamp_for(&store, &one), None);
    }
}
