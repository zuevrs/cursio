//! A session found by its id alone, wherever its agent filed it.
//!
//! The lookups of a project (`earlier`, `live_in`) read the folders that are named after the project's, and the sessions whose own header says
//! they were in it: that is what a list of a project is. A Thread asks another thing: it KNOWS the session by its id, and wants to know whether the
//! agent wrote it. The folder it was begun in is not always where the agent filed it: omp does not work in the home folder, it moves itself to
//! `/tmp` and files the session under `--private-tmp--` with `/tmp` in its header (the real check of 2026-11-02, C54), and an agent may say
//! a folder by another spelling than the pane's. So when the folders of the project have no session of that id, every folder of the agent is
//! looked into, by the NAMES of its files only: each agent puts the id in the name of the file, and only the one file that has it is opened.

use super::*;
use crate::vendors::claude::claude_head_to;
use std::collections::HashSet;

// The switch off is for the one test that shows what a switch did before the lookup existed (`workspace::switch_matrix_tests`, a window test of
// the `offscreen` build), so it is made only where that test is: in the other shapes of the tests nothing would use it (an unused item is a
// warning, and the lint jobs of the gate and of CI refuse a warning).
#[cfg(all(any(test, test_support), feature = "offscreen"))]
thread_local! {
    /// Whether the lookup by id is off in this thread: a test that shows what a switch did before the lookup (`workspace::switch_matrix_tests`).
    static OFF: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// While it lives the lookup by id finds nothing, so that a test can run a switch as it went before this lookup existed and then as it goes now.
#[cfg(all(any(test, test_support), feature = "offscreen"))]
pub struct Off;

#[cfg(all(any(test, test_support), feature = "offscreen"))]
impl Drop for Off {
    fn drop(&mut self) {
        OFF.with(|off| off.set(false));
    }
}

/// Turns the lookup by id off in this thread until the guard is dropped.
#[cfg(all(any(test, test_support), feature = "offscreen"))]
pub fn off_for_test() -> Off {
    OFF.with(|off| off.set(true));
    Off
}

/// The one session `id` of `product`, wherever it is filed under `homes`, with something asked in it: its file, its folder as its header says, and
/// what was asked first. None where the agent keeps no file of its own, where no file has the id in its name, and where nothing was asked in the
/// one that has. An id that could not be a name (`valid_session_id`) is looked up nowhere: it is made into no path.
pub(super) fn anywhere(product: Product, homes: &Homes, id: &str) -> Option<Past> {
    if !valid_session_id(id) {
        return None;
    }
    #[cfg(all(any(test, test_support), feature = "offscreen"))]
    if OFF.with(|off| off.get()) {
        return None;
    }
    // One folder for omp's sessions and pi's: whose is which cannot be said, and neither is looked for twice.
    if product == Product::Pi && homes.pi == homes.omp {
        return None;
    }
    let store = product.spec().sessions?;
    let home = store.home_in(homes);
    match product.spec().session.format? {
        SessionFormat::Claude => claude(home, id),
        SessionFormat::Codex => codex::sessions(
            home,
            codex::Ask { roots: None, going: true, archived: false, within: None, reach: Reach::one(id) },
            SystemTime::now(),
        )
        .into_iter()
        .find(|past| past.id == id),
        SessionFormat::Omp => {
            crate::vendors::omp::omp_every_session(product, home, SystemTime::now(), true, Reach::one(id), 1).into_iter().find(|past| past.id == id)
        }
        SessionFormat::Dsh => None,
    }
}

/// Claude Code files `projects/<folder>/<id>.jsonl`: the folder is looked for by the name of the file in each of them, which is one look each.
fn claude(home: &Path, id: &str) -> Option<Past> {
    let name = format!("{id}.jsonl");
    for folder in std::fs::read_dir(home.join("projects")).ok()?.flatten() {
        let path = folder.path().join(&name);
        let Ok(meta) = std::fs::metadata(&path) else { continue };
        if !meta.is_file() {
            continue;
        }
        // A copy that cannot be opened, or has nothing asked in it (a header and no more: it is not a session that was written), is no reason
        // not to look in the folders after it for a copy of the same session that has.
        let Some(head) = claude_head_to(&path, Reach::one(id).head()) else { continue };
        let Some((title, named)) = head.shown() else { continue };
        return Some(Past {
            product: Product::Claude,
            id: id.to_string(),
            title,
            cwd: head.cwd.unwrap_or_default(),
            at: meta.modified().unwrap_or(UNIX_EPOCH),
            file: Some(path),
            archived: false,
            named,
        });
    }
    None
}

/// The sessions of omp or of pi that Threads of `roots` recorded (`thread_usage::sessions_in`) and that the lists of the folders did not have
/// (`listed`): the agent filed them in another folder than the one the Thread was begun in (omp, begun in the home folder, works in `/tmp`).
/// Each is a row of the project, with the folder its own header says. Nothing where no Thread recorded one.
pub(super) fn recorded_in(roots: &[PathBuf], homes: &Homes, now: SystemTime, listed: &[Past]) -> Vec<Past> {
    let recorded = crate::thread_usage::sessions_in(roots, now);
    if recorded.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for product in [Product::Omp, Product::Pi] {
        let ids: HashSet<String> = recorded
            .iter()
            .filter(|row| row.product == product && valid_session_id(&row.session))
            .filter(|row| !listed.iter().any(|past| past.product == product && past.id == row.session))
            .map(|row| row.session.clone())
            .collect();
        out.extend(among(product, homes, &ids, now));
    }
    out
}

/// The sessions of omp or pi named by `ids`, found by the NAMES of the files in every folder of the agent's sessions in ONE pass (a file is named
/// `<time>_<id>.jsonl`, and only a file that has one of the ids is opened), that are not being written to now (`LIVE`) and have something asked in
/// them. The cost is a name for each file, whatever the number of ids.
fn among(product: Product, homes: &Homes, ids: &HashSet<String>, now: SystemTime) -> Vec<Past> {
    // One folder for omp's sessions and pi's: whose is which cannot be said (see `earlier`).
    if ids.is_empty() || !matches!(product, Product::Omp | Product::Pi) || (product == Product::Pi && homes.pi == homes.omp) {
        return Vec::new();
    }
    let Some(store) = product.spec().sessions else { return Vec::new() };
    let Ok(folders) = std::fs::read_dir(store.home_in(homes).join("sessions")) else { return Vec::new() };
    let mut found = Vec::new();
    for folder in folders.flatten().filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir())) {
        let Ok(inside) = std::fs::read_dir(folder.path()) else { continue };
        for file in inside.flatten() {
            let name = file.file_name();
            let Some(stem) = name.to_str().and_then(|name| name.strip_suffix(".jsonl")) else { continue };
            // The id ends the name, after the time and an underscore.
            if !ids.contains(stem.rsplit_once('_').map_or(stem, |(_, id)| id)) {
                continue;
            }
            let Some(at) = file.metadata().ok().filter(|meta| meta.is_file()).and_then(|meta| meta.modified().ok()) else { continue };
            if written_lately(at, now) {
                continue;
            }
            let Some(head) = crate::vendors::omp::omp_head_to(&file.path(), product, Reach::ALL.head()) else { continue };
            let (Some(id), Some(cwd), Some(title)) = (head.id, head.cwd, head.title) else { continue };
            if ids.contains(&id) {
                found.push(Past { product, id, title, cwd, at, file: Some(file.path()), archived: false, named: false });
            }
        }
    }
    found
}
