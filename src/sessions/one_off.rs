//! The one-off sessions of "Write for me" (`workspace/ship_text.rs`): how they are told from a person's own, left out of every list that a
//! person reads, and taken out of an agent's own folder where the agent keeps them as files.
//!
//! `acp::write_within` asks an agent ONE question, in a throwaway folder of its own. The agent makes a session for it, as it does for any
//! conversation, and the first words of that session are `MARK`: that is what an agent's own list shows for it. Four agents keep a session
//! as a file (Claude Code, Codex, omp and pi), so the file would stand in the agent's own list of sessions, in Cursio's Sessions panel and in
//! the one search. The others keep nothing that Cursio can read and say what they have (Cursor Agent, OpenCode, dsh: `asked`). What is done:
//!
//! - an agent that says in `initialize` that it can delete a session (`sessionCapabilities.delete`) is asked to, once it has answered (`acp::write`);
//! - a file of the four that the question made is removed once the agent has ended (`sweep`);
//! - every list that Cursio makes of sessions leaves such a session out (`hidden`), however it was told of: by a file, or by an agent's words.
//!
//! Nothing is taken away on the word of a title. ALL of these must be so, for a file: it is a plain file (never a link) inside the agent's
//! own folder, it was written after the question began, the session was in the throwaway folder that this very question made (a folder that
//! no one else has ever been in), and the first words said in it are `MARK`.

use super::*;

/// The first words of the question of every one-off: what an agent's own list shows for the session that it makes of it.
pub(crate) const MARK: &str = "[Cursio one-off]";

/// How the name of the throwaway folder of one question begins: `acp::write_within` makes it new each time in the temporary folder, as
/// `cursio-write-PID-COUNT`.
pub(crate) const FOLDER: &str = "cursio-write";

/// Whether the first words of a session are the mark of a one-off.
pub(crate) fn marked(title: &str) -> bool {
    title.trim_start().starts_with(MARK)
}

/// Whether `cwd` is the throwaway folder of one question: a folder of the name `write_within` gives, in the temporary folder. It is told by
/// its name and its place and not by looking at the disk, for the folder is gone by the time the sessions are listed. A temporary folder
/// on a Mac is behind a link (`/var` is `/private/var`) and an agent says its folder as it likes, so the place is read without the link; on
/// Windows it is read as Windows reads it, whatever the case of the drive and the letters, the slashes and the `\\?\` in front.
pub(crate) fn throwaway(cwd: &Path) -> bool {
    let Some(name) = cwd.file_name().and_then(|name| name.to_str()) else { return false };
    let numbered = name
        .strip_prefix(FOLDER)
        .and_then(|rest| rest.strip_prefix('-'))
        .and_then(|rest| rest.split_once('-'))
        .is_some_and(|(process, count)| [process, count].iter().all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit())));
    let Some(parent) = cwd.parent().filter(|_| numbered) else { return false };
    let bare = |path: &Path| match path.strip_prefix("/private") {
        Ok(rest) => Path::new("/").join(rest),
        Err(_) => path.to_path_buf(),
    };
    let temp = std::env::temp_dir();
    let same = |one: &Path, other: &Path| crate::os_fs::same_place(&bare(one), &bare(other));
    same(parent, &temp) || crate::os_fs::canonical(&temp).is_ok_and(|real| same(parent, &real))
}

/// Whether a session is a one-off, by either of the two things that tell it: its first words, or the folder it was in. An agent that names
/// its sessions itself (omp writes a title of its own, OpenCode one from what it was asked) does not keep the first words as the title,
/// and the folder is what is left.
pub(crate) fn hidden(past: &Past) -> bool {
    marked(&past.title) || throwaway(&past.cwd)
}

/// Whether one of the first records of a session file says the mark as its words: a string, at any depth of the record, that begins with it.
/// The agents word their records in four ways, and which of them is the person's first message is not asked of each; the mark is a word of
/// its own that only the question begins with.
fn says_the_mark(file: &Path) -> bool {
    fn within(value: &Value, depth: usize) -> bool {
        if depth > 8 {
            return false;
        }
        match value {
            Value::String(words) => marked(words),
            Value::Array(items) => items.iter().any(|item| within(item, depth + 1)),
            Value::Object(fields) => fields.values().any(|item| within(item, depth + 1)),
            _ => false,
        }
    }
    let Some(lines) = head_lines(file, HEAD) else { return false };
    lines.iter().filter_map(|line| serde_json::from_str::<Value>(line).ok()).any(|record| within(&record, 0))
}

/// Removes the session files that the agents which keep them made for the question that was asked in `folder` since `began`, and the folder
/// that an agent made for them where it is empty now. `homes` is where the agents keep what they remember. It says which files went, and
/// whose each was. It is for the end of the question, when the agent has ended: a file that it still writes to would come back.
pub(crate) fn sweep(folder: &Path, homes: &Homes, began: SystemTime) -> Vec<(Product, PathBuf)> {
    let mut roots = vec![folder.to_path_buf()];
    if let Ok(real) = crate::os_fs::canonical(folder)
        && real != folder
    {
        roots.push(real);
    }
    // Written since the question began: an older file is not opened at all.
    let reach = Reach { files: MOST_FILES, since: Some(began), only: None };
    let mut gone = Vec::new();
    for product in [Product::Claude, Product::Codex, Product::Omp, Product::Pi] {
        // Where both are told to keep their sessions in one folder, whose is which cannot be told: they are omp's (`earlier` does the same).
        if product == Product::Pi && homes.pi == homes.omp {
            continue;
        }
        let Some(store) = product.spec().sessions else { continue };
        let home = store.home_in(homes);
        // The sessions that are going on as well: the agent has ended, but a file written a moment ago is read as one that goes on.
        for past in store.sessions(&roots, home, SystemTime::now(), true, reach) {
            let Some(file) = past.file.as_deref() else { continue };
            let plain = std::fs::symlink_metadata(file).is_ok_and(|meta| meta.file_type().is_file());
            let ours = plain && file.starts_with(home) && roots.iter().any(|root| crate::os_fs::is_within(&past.cwd, root)) && says_the_mark(file);
            if !ours || std::fs::remove_file(file).is_err() {
                continue;
            }
            // Only a folder with nothing in it goes, and never the agent's own folder or one above it.
            if let Some(parent) = file.parent().filter(|parent| *parent != home && parent.starts_with(home)) {
                let _ = std::fs::remove_dir(parent);
            }
            gone.push((product, file.to_path_buf()));
        }
    }
    gone
}

#[cfg(test)]
mod tests;
#[cfg(all(test, windows))]
mod windows_spelling_tests;
