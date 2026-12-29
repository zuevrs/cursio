//! Resolve the original source after a rename. Only the launch Project
//! participates in readiness. Manual sync can report several Projects at once.

use super::home::Home;
use super::manifest::{Mode, Sync as SkillSync};
use crate::assistants::id::ProjectId;
use crate::assistants::record::Assistant;
use crate::assistants::store::Store as AssistantStore;
use std::io::{self, ErrorKind};
use std::path::{Component, Path, PathBuf};

pub type SkillRows = Vec<(String, bool)>;

// Keep paused directories outside both the agent's discovery path and Home::sync's
// source. Moving the whole validated directory preserves edits and never copies a preview.
pub struct SkillFolders {
    active: Home,
    root: PathBuf,
    paused: PathBuf,
}

impl SkillFolders {
    pub fn open(store: &AssistantStore, one: &Assistant) -> io::Result<Self> {
        // The original home can outlive even the bounded list of former names.
        let current = store.home_of(&one.id, &one.name);
        let owner = current.parent().ok_or(ErrorKind::InvalidData)?;
        let mut original = None;
        if owner.try_exists()? {
            if !std::fs::symlink_metadata(owner)?.is_dir() { return Err(ErrorKind::InvalidData.into()); }
            for item in std::fs::read_dir(owner)? {
                let item = item?;
                if !item.file_type()?.is_dir() || item.file_name() == ".paused-skills" { continue; }
                if item.path().join("skills").try_exists()? {
                    let name = item.file_name().into_string().map_err(|_| ErrorKind::InvalidData)?;
                    if store.home_of(&one.id, &name) != item.path() || original.replace(name).is_some() {
                        return Err(ErrorKind::InvalidData.into());
                    }
                }
            }
        }
        let name = original.as_ref().unwrap_or(&one.name);
        let root = store.home_of(&one.id, name).join("skills");
        Ok(Self { active: Home::new(store, &one.id, name), root, paused: owner.join(".paused-skills") })
    }

    pub fn rows(&self) -> io::Result<SkillRows> {
        if !self.root.try_exists()? { return Ok(Vec::new()); }
        let mut rows: SkillRows = self.active.list(0)?.into_iter().map(|p| (p.slug, true)).collect();
        if self.paused.try_exists()? {
            crate::atomic_file::private_folder(&self.paused)?;
            for item in std::fs::read_dir(&self.paused)? {
                let item = item?;
                let slug = item.file_name().into_string().map_err(|_| ErrorKind::InvalidData)?;
                if !item.file_type()?.is_dir() || slug.is_empty() || slug.len() > 64
                    || !slug.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                    || rows.iter().any(|(p, _)| p.eq_ignore_ascii_case(&slug)) {
                    return Err(ErrorKind::InvalidData.into());
                }
                rows.push((slug, false));
            }
        }
        rows.sort();
        Ok(rows)
    }

    pub fn toggle(&self, slug: &str, enabled: bool) -> io::Result<()> {
        let turn = crate::install::hold(&self.root.join("SKILL.md"));
        if turn.gave_up() { return Err(ErrorKind::WouldBlock.into()); }
        if !self.rows()?.iter().any(|(p, on)| p == slug && *on != enabled) {
            return Err(ErrorKind::InvalidInput.into());
        }
        crate::atomic_file::private_folder(&self.paused)?;
        let (from, to) = if enabled { (&self.paused, &self.root) } else { (&self.root, &self.paused) };
        let (source, target) = (from.join(slug), to.join(slug));
        if target.try_exists()? || !std::fs::symlink_metadata(source.join("SKILL.md"))?.is_file()
            || std::fs::read_dir(&source)?.count() != 1 {
            return Err(ErrorKind::InvalidData.into());
        }
        crate::os_fs::rename_over(source, target)
    }

    pub fn exists(&self) -> io::Result<bool> {
        self.root.try_exists()
    }

    /// The caller checks the Project grant or private Worktree before
    /// passing its root. Never follow a redirected installation folder.
    pub fn install(&self, root: &Path, provider: &str) -> io::Result<SkillSync> {
        use crate::vendors::customize::{Base, Shape, SHARED};
        if !self.exists()? { return Ok(SkillSync::default()) }
        let spec = crate::vendors::by_key(provider).ok_or(ErrorKind::Unsupported)?.spec();
        let spot = spec.customize.skills.place().and_then(|place| {
            place.spots.iter().chain(SHARED.skills.iter().filter(|_| place.shared))
                .find(|spot| spot.base == Base::Project && spot.shape == Shape::SkillDirs)
        });
        let Some(spot) = spot else {
            if self.active.list(0)?.is_empty() { return Ok(SkillSync::default()) }
            return Err(ErrorKind::Unsupported.into());
        };
        let mode = if spec.skills_subdir.is_some() { Mode::PreferLink } else { Mode::Copy };
        let mut dir = root.to_path_buf();
        if !root.is_absolute() || !std::fs::symlink_metadata(root)?.is_dir() {
            return Err(ErrorKind::PermissionDenied.into());
        }
        for part in Path::new(spot.path).components() {
            let Component::Normal(name) = part else { return Err(ErrorKind::InvalidInput.into()) };
            dir.push(name);
            if super::home::metadata(&dir)?.is_some() {
                super::home::directory(&dir)?;
            }
        }
        self.active.sync_for(&dir, provider, mode)
    }

    pub fn sync(&self, one: &Assistant, skip: Option<&ProjectId>) -> io::Result<SkillSync> {
        if one.allowed.is_empty() { return Err(ErrorKind::PermissionDenied.into()); }
        let mut all = SkillSync::default();
        for allowed in one.allowed.iter().filter(|a| Some(&a.project) != skip) {
            let root = Path::new(&allowed.root);
            let result = one.check_use("", root).ok().filter(|clear| clear.project == allowed.project)
                .ok_or_else(|| io::Error::from(ErrorKind::PermissionDenied))
                .and_then(|clear| self.install(&clear.root, &one.talks.agent));
            match result {
                Ok(report) => {
                    all.linked.extend(report.linked);
                    all.copied.extend(report.copied);
                    all.removed.extend(report.removed);
                    all.conflicts.extend(report.conflicts.into_iter().map(|name| format!("{} · {name}", root.display())));
                }
                Err(error) => all.failed.push((allowed.root.clone(), error.kind())),
            }
        }
        Ok(all)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistants::{fixtures::personal, sheet::allow};
    use crate::atomic_file::{self, PRIVATE};
    use std::fs;

    #[test]
    fn unavailable_project_and_local_edit_do_not_block_the_next_project() {
        let root = crate::testkit::scratch::fresh("independent-skills").canonicalize().unwrap();
        let store = AssistantStore::at(root.join("assistants.json"));
        let id = store.create(personal("Reader")).unwrap();
        for name in ["first", "offline", "last"] {
            let path = root.join(name);
            fs::create_dir(&path).unwrap();
            allow(&store, &id, &path).unwrap();
        }
        let people = store.read();
        let one = people.get(&id).unwrap();
        let folders = SkillFolders::open(&store, one).unwrap();
        folders.active.save("review", "original").unwrap();
        let first = root.join("first/.claude/skills");
        folders.active.sync(&first, Mode::Copy).unwrap();
        let local = first.join("review/SKILL.md");
        atomic_file::write(&local, b"my changes", PRIVATE).unwrap();
        fs::remove_dir(root.join("offline")).unwrap();
        folders.active.save("review", "updated").unwrap();
        let result = folders.sync(one, None).unwrap();
        assert_eq!(result.failed.len(), 1);
        assert!(Path::new(&result.failed[0].0).ends_with("offline"));
        assert_eq!(result.conflicts.len(), 1);
        assert!(result.conflicts[0].contains("first") && result.conflicts[0].contains("review"));
        assert_eq!(fs::read_to_string(&local).unwrap(), "my changes");
        assert_eq!(fs::read_to_string(root.join("last/.claude/skills/review/SKILL.md")).unwrap(), "updated");
        assert!(folders.install(&root.join("first"), "claude").unwrap().conflicts.contains(&"review".to_owned()));
        assert_eq!(fs::read_to_string(local).unwrap(), "my changes");
        assert!(!root.join("offline").exists());
    }

    #[test]
    fn the_actual_provider_and_worker_checkout_each_get_the_current_source() {
        let root = crate::testkit::scratch::fresh("provider-skills").canonicalize().unwrap();
        let store = AssistantStore::at(root.join("assistants.json"));
        let id = store.create(personal("Reader")).unwrap();
        let people = store.read();
        let one = people.get(&id).unwrap();
        let folders = SkillFolders::open(&store, one).unwrap();
        let project = root.join("project");
        let worker = root.join("worker");
        fs::create_dir(&project).unwrap();
        fs::create_dir(&worker).unwrap();
        folders.active.save("review", "first").unwrap();
        folders.install(&project, &one.talks.agent).unwrap();
        assert_eq!(fs::read_to_string(project.join(".claude/skills/review/SKILL.md")).unwrap(), "first");
        assert!(!project.join(".codex").exists());
        folders.active.save("review", "second").unwrap();
        for dir in [&project, &worker] {
            folders.install(dir, "codex").unwrap();
            assert_eq!(fs::read_to_string(dir.join(".codex/skills/review/SKILL.md")).unwrap(), "second");
        }
        assert!(!worker.join(".claude").exists());
    }
}
