//! What an agent does with the folder it is STARTED in (`fix181`, t2, b714).
//!
//! omp 18.14.0 started in the person's HOME folder moves itself to `/tmp` before it does anything else: the sessions it files are of `/tmp`
//! (`--private-tmp--`, a header that says `cwd: /tmp`) and its tools work there, while the Thread that started it says `~`. Its own flag
//! `--cwd=<dir>` is honoured, whatever folder it was run from. And its `switch_session` answers `cancelled` for a session file whose header says
//! another folder than the one it works in, so a side of such a Thread (a copy of the session, sent to the program by `switch_session`) has to be
//! started in the SAME folder as the Thread was. A card says this once (`VendorSpec::launch_folder`); the functions here decide whether a start line
//! needs the flag and put it in, and `acp/cli.rs::command_to_start` (the Thread's start, the side's start and the wake) and `handoff::command_kept_in`
//! (the line that a hand-off types for an agent's own screen) ask them, so no other place types `--cwd` for an agent.

use std::path::Path;

/// The facts of one card about the folder its agent is started in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LaunchFolder {
    /// Whether the agent works in another folder when it is started in the person's home folder, as its program was MEASURED to do (omp 18.14.0 moves
    /// itself to `/tmp`: the card says it in a comment and not in a value, which nothing would read and which a Windows build would count as a `/tmp`).
    /// False for an agent that works where it was started.
    pub leaves_home: bool,
    /// The agent's own flag that says the folder it starts in (`--cwd`, given as `--cwd=<dir>`), whatever folder the program was run from. None
    /// where it has none.
    pub flag: Option<&'static str>,
}

impl LaunchFolder {
    /// What says nothing: an agent that works in the folder it was started in.
    pub const STAYS: LaunchFolder = LaunchFolder { leaves_home: false, flag: None };

    /// The word that keeps the agent in `folder` (`--cwd=<folder>`), when the card says it would move away from it and the line does not say a folder
    /// already. None when `folder` is not the person's home folder (an agent that is started anywhere else stays where it is), when the line names the
    /// flag (whoever wrote it chose, in either spelling), when it is empty, and for a card with no such fact.
    pub fn flag_for(&self, command: &[String], folder: &Path, home: Option<&Path>) -> Option<String> {
        let (true, Some(flag)) = (self.leaves_home, self.flag) else { return None };
        let at_home = home.is_some_and(|home| same_folder(folder, home));
        let said_already = command.iter().any(|word| names_the_flag(word, flag));
        (at_home && !command.is_empty() && !said_already).then(|| format!("{flag}={}", folder.display()))
    }

    /// `command` with that word in it: the last word of the line, or the last before a `--` (which ends the flags), so that whatever looks at the first
    /// words of a line sees it as it was. The line itself when no word is wanted.
    pub fn kept_in(&self, command: &[String], folder: &Path, home: Option<&Path>) -> Vec<String> {
        let Some(word) = self.flag_for(command, folder, home) else { return command.to_vec() };
        let at = command.iter().position(|word| word == "--").unwrap_or(command.len());
        let mut line = command.to_vec();
        line.insert(at, word);
        line
    }
}

/// Whether `word` is the flag `flag` of a line, given alone (`--cwd`, its value the next word) or joined to its value (`--cwd=<dir>`).
fn names_the_flag(word: &str, flag: &str) -> bool {
    word == flag || word.strip_prefix(flag).is_some_and(|rest| rest.starts_with('='))
}

/// Whether two paths are the same folder: the same path, or the same folder that a link or a different spelling of the path comes to (a home that is a
/// link, a folder said through one). False where one of the two is not on the disk to be compared.
pub fn same_folder(one: &Path, other: &Path) -> bool {
    one == other || matches!((crate::os_fs::canonical(one), crate::os_fs::canonical(other)), (Ok(one), Ok(other)) if one == other)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vendors::VendorId;

    const OMP: LaunchFolder = LaunchFolder { leaves_home: true, flag: Some("--cwd") };

    fn line(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| word.to_string()).collect()
    }

    /// A scratch folder of this test, with a link to it beside it.
    #[cfg(unix)]
    fn folder_and_link(name: &str) -> (std::path::PathBuf, std::path::PathBuf) {
        let base = std::env::temp_dir().join(format!("cursio-launch-folder-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let real = base.join("real");
        std::fs::create_dir_all(&real).expect("a folder");
        let link = base.join("link");
        crate::os_fs::symlink(&real, &link).expect("a link to it");
        (real, link)
    }

    #[test]
    fn the_flag_is_the_last_word_where_the_folder_is_the_home_folder() {
        let home = Path::new("/Users/zuevrs");
        assert_eq!(OMP.kept_in(&line(&["omp", "--mode", "rpc"]), home, Some(home)), line(&["omp", "--mode", "rpc", "--cwd=/Users/zuevrs"]));
        assert_eq!(OMP.flag_for(&line(&["omp"]), home, Some(home)).as_deref(), Some("--cwd=/Users/zuevrs"));
    }

    #[test]
    fn a_project_folder_no_home_and_a_card_with_no_such_fact_leave_the_line_alone() {
        let home = Path::new("/Users/zuevrs");
        let command = line(&["omp", "--mode", "rpc"]);
        assert_eq!(OMP.kept_in(&command, Path::new("/Users/zuevrs/proj"), Some(home)), command, "a folder under the home is not the home");
        assert_eq!(OMP.kept_in(&command, Path::new("/Users"), Some(home)), command, "the folder above it is not either");
        assert_eq!(OMP.kept_in(&command, home, None), command, "with no home to compare with, nothing is known");
        assert_eq!(LaunchFolder::STAYS.kept_in(&command, home, Some(home)), command, "a card that says nothing is left as it is");
        let only_one_half = LaunchFolder { leaves_home: true, flag: None };
        assert_eq!(only_one_half.kept_in(&command, home, Some(home)), command, "a move with no flag to stop it cannot be mended here");
        assert_eq!(OMP.kept_in(&[], home, Some(home)), Vec::<String>::new(), "an empty line stays empty");
    }

    #[cfg(unix)]
    #[test]
    fn a_home_that_is_a_link_is_the_same_folder_as_the_folder_it_leads_to() {
        let (real, link) = folder_and_link("home-link");
        assert!(same_folder(&real, &link) && same_folder(&link, &real));
        let command = line(&["omp", "--mode", "rpc"]);
        let kept = OMP.kept_in(&command, &real, Some(&link));
        assert_eq!(kept.last().map(String::as_str), Some(format!("--cwd={}", real.display()).as_str()), "the flag names the folder that the Thread works in");
        assert!(!same_folder(&real, &real.join("nowhere")), "a folder that is not there is not the home");
        let _ = std::fs::remove_dir_all(real.parent().expect("the scratch folder"));
    }

    #[test]
    fn the_flag_goes_before_a_double_dash_and_is_never_said_twice() {
        let home = Path::new("/Users/zuevrs");
        assert_eq!(OMP.kept_in(&line(&["omp", "--", "go on"]), home, Some(home)), line(&["omp", "--cwd=/Users/zuevrs", "--", "go on"]));
        for said in [line(&["omp", "--cwd=/x", "--mode", "rpc"]), line(&["omp", "--cwd", "/x", "--mode", "rpc"])] {
            assert_eq!(OMP.kept_in(&said, home, Some(home)), said, "a line that names a folder is left as whoever wrote it chose");
        }
        let near = line(&["omp", "--cwd-is-not-this", "--mode", "rpc"]);
        assert_eq!(OMP.kept_in(&near, home, Some(home)).len(), near.len() + 1, "another flag that begins with the same letters is not the flag");
    }

    #[test]
    fn a_name_with_spaces_or_unusual_letters_is_one_word() {
        let home = Path::new("/Users/zu ev/Ünï \u{1F600}");
        let kept = OMP.kept_in(&line(&["omp"]), home, Some(home));
        assert_eq!(kept, vec!["omp".to_string(), format!("--cwd={}", home.display())]);
    }

    #[test]
    fn omp_is_the_only_card_that_has_the_fact_and_it_says_what_was_measured() {
        for vendor in VendorId::ALL {
            let card = vendor.spec();
            if vendor == VendorId::Omp {
                assert_eq!(card.launch_folder, OMP, "omp 18.14.0 started in the home folder works in /tmp, and `--cwd` is its own flag");
            } else {
                assert_eq!(card.launch_folder, LaunchFolder::STAYS, "{}: no agent but omp was found to leave the folder it was started in", card.key);
            }
        }
    }
}
