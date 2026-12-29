//! The file that an agent reads for the rules of a project, for the agents whose own `/init` cannot be run from the Thread: Codex's `/init` is a command of its own screen (the
//! card lists it among the commands that only the screen has), and Gemini CLI's is a word that no door names. A Thread of one of them offers to have that file written (b4769), by
//! one plain message that the person could have typed: the agent writes it with its own tools, under its own permissions, and the window writes nothing and calls no one.
//!
//! An agent whose `/init` runs as words in the Thread (Claude Code, omp, OpenCode) is not here: the Thread already sends it. Devin, Grok and Antigravity list no `/init` at all
//! and are not here either, because nothing was seen that tells which file each reads first (a guess is never the answer, as in `session_reach`).

use super::VendorId;
use std::path::Path;

/// The rules file of an agent: the name that is offered, and the other names that count as the project having one already.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RulesFile {
    /// The name that the agent reads first, and that the offer asks for.
    pub name: &'static str,
    /// Names that the agent reads in its place: a project that has one of them has its rules.
    pub also: &'static [&'static str],
}

/// The rules file of this agent, where a Thread offers to have one written.
pub fn offered(vendor: VendorId) -> Option<RulesFile> {
    match vendor {
        VendorId::Codex => Some(RulesFile { name: "AGENTS.md", also: &["AGENTS.override.md"] }),
        VendorId::Gemini => Some(RulesFile { name: "GEMINI.md", also: &[] }),
        VendorId::Claude
        | VendorId::Omp
        | VendorId::Pi
        | VendorId::Devin
        | VendorId::Antigravity
        | VendorId::Cursor
        | VendorId::OpenCode
        | VendorId::Grok
        | VendorId::Dsh
        | VendorId::Droid
        | VendorId::Hermes => None,
        #[cfg(any(test, test_support))]
        VendorId::Tenth => None,
    }
}

impl RulesFile {
    /// Whether the project that works in `folder` has its rules file: in the folder, or in one above it up to the root of the repository that holds it (an agent reads the files
    /// of the folders on that way too, so a folder in the middle of a repository whose root has the file has its rules). A folder that is in no repository counts only itself.
    pub fn is_in(&self, folder: &Path) -> bool {
        let has = |dir: &Path| std::iter::once(self.name).chain(self.also.iter().copied()).any(|name| dir.join(name).is_file());
        // The root of the repository is the nearest folder with a `.git` (a folder there, or a file in a worktree); the folders looked in are the ones from this one up to it.
        match folder.ancestors().find(|dir| dir.join(".git").exists()) {
            None => has(folder),
            Some(root) => folder.ancestors().take_while(|dir| dir.starts_with(root)).any(has),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of its own under the temporary one.
    fn scratch(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-rules-file-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a folder");
        dir
    }

    #[test]
    fn the_agents_whose_init_runs_as_words_in_the_thread_are_not_offered_a_file() {
        for vendor in [VendorId::Claude, VendorId::Omp, VendorId::OpenCode] {
            assert_eq!(offered(vendor), None, "{vendor:?}: the Thread already sends its /init");
        }
        assert_eq!(offered(VendorId::Codex).map(|file| file.name), Some("AGENTS.md"));
        assert_eq!(offered(VendorId::Gemini).map(|file| file.name), Some("GEMINI.md"));
    }

    #[test]
    fn codex_lists_init_among_the_commands_of_its_own_screen() {
        let card = VendorId::Codex.spec();
        assert!(card.screen_only.contains(&"init"), "the offer stands in for a command that the Thread cannot run");
    }

    #[test]
    fn a_folder_has_its_rules_when_the_file_is_in_it() {
        let dir = scratch("in");
        let codex = offered(VendorId::Codex).unwrap();
        assert!(!codex.is_in(&dir));
        std::fs::write(dir.join(codex.name), "rules").unwrap();
        assert!(codex.is_in(&dir));
        assert!(!offered(VendorId::Gemini).unwrap().is_in(&dir), "the file of another agent is not this agent's");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_folder_in_a_repository_has_the_rules_of_the_root_and_not_those_above_the_repository() {
        let dir = scratch("root");
        let (repository, inner) = (dir.join("repo"), dir.join("repo").join("a").join("b"));
        std::fs::create_dir_all(&inner).unwrap();
        std::fs::create_dir_all(repository.join(".git")).unwrap();
        let codex = offered(VendorId::Codex).unwrap();
        // A file above the repository is not the project's.
        std::fs::write(dir.join(codex.name), "of the folder above").unwrap();
        assert!(!codex.is_in(&inner));
        std::fs::write(repository.join(codex.name), "of the repository").unwrap();
        assert!(codex.is_in(&inner), "the file at the root of the repository counts for a folder in it");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_folder_that_is_in_no_repository_counts_only_itself() {
        let dir = scratch("alone");
        let inner = dir.join("inner");
        std::fs::create_dir_all(&inner).unwrap();
        let codex = offered(VendorId::Codex).unwrap();
        std::fs::write(dir.join(codex.name), "of the folder above").unwrap();
        assert!(!codex.is_in(&inner));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
