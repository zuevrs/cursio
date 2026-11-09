//! Tests only: what the fuzz tests share (`mutate`: the inputs), the tests of the readers that have a public face (`fuzz`), a git
//! that reads none of the settings of whoever runs them (`git`) and a home that is the test's own (`home`). A reader that is private to
//! its module has a `fuzz` module beside it, which uses `mutate` in the same way.

pub mod alloc;
pub mod git;
pub mod hostile;
pub mod matrix;
pub mod mutate;
pub mod text_folding_pairs;

mod fuzz;
mod fuzz_git;
pub mod stage;
pub mod scratch;
pub mod scale;
pub mod wall;
pub mod slack;
pub mod home;
/// The chord that a window test presses for a shortcut (`secondary`: Command on a Mac, Control elsewhere).
#[cfg(feature = "gui")]
pub mod chords;
/// Whether a test may make a symbolic link here (a Windows without Developer Mode refuses, error 1314).
#[cfg(feature = "gui")]
pub mod links;

pub use slack::{slack, slack_below, slack_for};

/// A program that every machine has, for the agent of a test that is only asked whether its program is here and never runs it: `sh` on a Unix, and `cmd` on
/// Windows, which has no `sh` of its own.
#[cfg(feature = "gui")]
pub const PROGRAM_HERE: &str = if cfg!(windows) { "cmd" } else { "sh" };

/// The address of a file as the engine writes it: `file://` and the path. A Windows path is told with `/` after three slashes, the drive being the first
/// part of the path of the address (`file:///C:/Users/me/a.png`); a Unix path begins with the slash that the third one is.
#[cfg(feature = "gui")]
pub fn file_address(path: &std::path::Path) -> String {
    let text = path.display().to_string();
    if cfg!(windows) { format!("file:///{}", text.replace('\\', "/")) } else { format!("file://{text}") }
}
