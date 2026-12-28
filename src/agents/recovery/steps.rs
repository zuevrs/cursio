//! A synchronous setup may visit several vendor writers, even twice for one file
//! (the skill also installs hooks). Keep only successful replacements until the
//! action returns. Never infer ownership from an empty object or a backup name.
use std::cell::RefCell;
use std::io;
use std::rc::Rc;
use std::path::{Path, PathBuf};

struct Edit {
    path: PathBuf,
    before: Option<String>,
    after: String,
}

#[derive(Default)]
struct Batch {
    owner: Rc<()>,
    edits: Vec<Edit>,
}

thread_local! {
    static RUNS: RefCell<Vec<Batch>> = const { RefCell::new(Vec::new()) };
}

#[must_use]
pub(crate) struct Run(Rc<()>);

impl Drop for Run {
    fn drop(&mut self) {
        RUNS.with(|runs| { runs.borrow_mut().retain(|batch| !Rc::ptr_eq(&batch.owner, &self.0)); });
    }
}

pub(crate) fn begin() -> Run {
    let batch = Batch::default();
    let run = Run(batch.owner.clone());
    RUNS.with(|runs| runs.borrow_mut().push(batch));
    run
}

pub(crate) fn active() -> bool {
    RUNS.with(|runs| !runs.borrow().is_empty())
}

pub(crate) fn recorded(path: &Path, before: Option<&str>, after: &str) {
    RUNS.with(|runs| {
        if let Some(run) = runs.borrow_mut().last_mut() {
            run.edits.push(Edit { path: path.into(), before: before.map(str::to_owned), after: after.into() });
        }
    });
}

pub(crate) fn unchanged(path: &Path, expected: &str) -> io::Result<()> {
    let metadata = path.symlink_metadata()?;
    if metadata.is_file() && !metadata.permissions().readonly() && std::fs::read(path)? == expected.as_bytes() {
        Ok(())
    } else {
        Err(io::ErrorKind::InvalidData.into())
    }
}

impl Run {
    pub(crate) fn undo<L>(&self, mut lock: impl FnMut(&Path) -> L, mut merge: impl FnMut(&Path, &str) -> io::Result<()>, mut restore: impl FnMut(&Path, &str, &str) -> io::Result<()>) -> Vec<PathBuf> {
        // An older action must never consume the edits of a nested setup.
        let edits = RUNS.with(|runs| {
            let mut runs = runs.borrow_mut();
            let Some(batch) = runs.iter_mut().find(|batch| Rc::ptr_eq(&batch.owner, &self.0)) else { return Vec::new() };
            std::mem::take(&mut batch.edits)
        });
        let mut conflicts = Vec::new();
        for edit in edits.into_iter().rev() {
            if conflicts.contains(&edit.path) {
                continue;
            }
            let _guard = lock(&edit.path);
            let result = match unchanged(&edit.path, &edit.after) {
                Err(_) if edit.before.is_none() => merge(&edit.path, &edit.after),
                Err(error) => Err(error),
                Ok(()) => match edit.before {
                    Some(old) => restore(&edit.path, &edit.after, &old),
                    None => std::fs::remove_file(&edit.path),
                },
            };
            if result.is_err() {
                conflicts.push(edit.path);
            }
        }
        conflicts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_setup_reverses_only_committed_steps_in_reverse_order() {
        let root = std::env::temp_dir().join(format!("cursio-recovery-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let config = root.join("settings");
        let created = root.join("hooks");
        assert!(!active());
        let run = begin();
        assert!(active());
        std::fs::write(&config, "original").unwrap();
        for (old, new) in [("original", "installed"), ("installed", "updated")] {
            std::fs::write(&config, new).unwrap();
            recorded(&config, Some(old), new);
        }
        std::fs::write(&created, "installed").unwrap();
        recorded(&created, None, "installed");
        assert!(run.undo(|_| (), |_, _| Err(io::ErrorKind::InvalidData.into()), |path, _, old| std::fs::write(path, old)).is_empty());
        assert_eq!(std::fs::read(&config).unwrap(), b"original");
        assert!(!created.exists());

        std::fs::write(&created, r#"{"mine":[]}"#).unwrap();
        recorded(&created, None, "{}");
        assert_eq!(run.undo(|_| (), |_, _| Err(io::ErrorKind::InvalidData.into()), |_, _, _| unreachable!()), [created.clone()]);
        assert_eq!(std::fs::read(&created).unwrap(), br#"{"mine":[]}"#);
        std::fs::remove_file(created).unwrap();
        std::fs::remove_file(config).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
}
