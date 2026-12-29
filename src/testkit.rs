//! Tests only: what the fuzz tests share (`mutate`: the inputs), the tests of the readers that have a public face (`fuzz`), a git
//! that reads none of the settings of whoever runs them (`git`) and a home that is the test's own (`home`). A reader that is private to
//! its module has a `fuzz` module beside it, which uses `mutate` in the same way. `keys` reads the keystrokes that a test writes in words
//! (the window's tests only). `steps` (the window's tests only), `small` and `term` hold what many test files had written again for themselves. `tree` says where the source tree is (`CURSIO_TREE` first, the folder of the build second), for a test that reads a file of it.

pub mod agent_program;
/// A program that says what it was started with, for the tests of how the words of a command become the line that Windows gives a program (a Windows only).
#[cfg(windows)]
pub mod argv_echo;
pub mod antigravity_screen;
pub mod alloc;
/// Displays with the task bar along each edge in turn, the windows that the tests of the places of new windows start from, and where Windows puts a window that is asked for at a place (the window's tests only).
#[cfg(feature = "gui")]
pub mod bars;
pub mod confuse;
pub mod crowd;
/// A count of what the program asks the disk about the places that a test watches (`os_fs::canonicalize`, from any thread), and a share of Windows below a watch answered "not found" so that no test goes to a network.
pub mod disk_watch;
/// A disk that is none, for the looks at the files that words name (`stuck_disk::files_among`): every path a look reads is written down and answered from what the test gave, and none is given to the system.
pub mod fake_disk;
/// What happens to a program's file after a version was kept for it, as a table of cases that each reader of a kept version is tried against (a Unix only: the programs are shell scripts).
#[cfg(unix)]
pub mod file_changes;
/// An agent that stands on a computer in more than one place, and an update that does what a test says (a Unix only: the copies are shell scripts and nothing of a vendor is run).
#[cfg(unix)]
pub mod fake_update;
pub mod gemini_screen;
pub mod git;
pub mod holds;
pub mod hostile;
#[cfg(feature = "gui")]
pub mod keys;
pub mod matrix;
pub mod mcp_stand;
pub mod mutate;
pub mod odd;
pub mod past;
pub mod programs_first;
#[cfg(all(windows, feature = "gui"))]
pub mod recorder;
/// Whether the window of a test says its keys as a PC's (`as_a_pc`), which `os_words::windows_keys` asks in a test build.
pub mod pc_keys;
/// How many files and threads the program holds, for the tests that open and close a thing many times (the consoles of a pane on Windows, a thousand sessions of a window).
#[cfg(any(windows, unix))]
pub mod process_counts;
/// A measurement that is made on purpose, in a program of its own, and ends at once in an ordinary run of the tests. A measure of a window test (`pictures_idle_memory`) asks it on every system,
/// so that the tests of the window build on Windows too; its own tests start programs of a Unix (`/bin/sh`, `kill`) and are tried there only.
pub mod measure;
pub mod release_server;
pub mod script_interpreters;
/// An agent that answers `session/list` late, never, or ends before it does (the lookup of a switch to a Thread waits on one; a Unix only: the agents are shell scripts).
#[cfg(unix)]
pub mod slow_list;
pub mod text_folding_pairs;
pub mod child_runs;
pub mod quiet_child;
pub mod computers;
pub mod dispatch_sim;
/// A Computer in this process whose folders answer as a test says, at once, late or not until it lets them (the tests of a window that asks a Computer about its folders).
pub mod far_computer;
pub mod mac_words;
pub mod os_lines;
pub mod picture_heads;
pub mod plugin_folders;
#[cfg(unix)]
pub mod relative_way;
pub mod rs_files;
pub mod shapes;
pub mod test_files;
pub mod theme_files;
/// What a look is, as values that two windows and two moments are compared by: the Terminal, the code and the chrome of a window, and what the component library paints with (the window tests that follow a look from one window to another).
#[cfg(all(feature = "gui", feature = "offscreen"))]
pub mod look_surfaces;
/// A TIFF written by hand with as many directories as a test asks for (the sheets of a scan, the small copy and the picture of a camera's raw file).
#[cfg(feature = "gui")]
pub mod tiff_pages;
pub mod words;

mod fuzz;
mod fuzz_git;
pub mod stage;
pub mod stage_windows;
pub mod scratch;
pub mod small;
pub mod term;
/// The steps of a window test that its files each wrote again for themselves: time passes and the window draws, the pointer moves, goes down and comes up, keys are pressed.
#[cfg(feature = "offscreen")]
pub mod steps;
pub mod scale;
pub mod wall;
pub mod ports;
pub mod slack;
pub mod repo;
pub mod sources;
pub mod tree;
pub mod home;
/// A plugin that gives two scenes, written by the test with its pictures drawn by the test (the pictures are written through the `image` crate, which the offscreen build has).
#[cfg(feature = "offscreen")]
pub mod scene_plugin;
/// The chord that a window test presses for a shortcut (`secondary`: Command on a Mac, Control elsewhere).
#[cfg(feature = "gui")]
pub mod chords;
/// Whether a test may make a symbolic link here (a Windows without Developer Mode refuses, error 1314).
#[cfg(feature = "gui")]
pub mod links;

pub use slack::{slack, slack_below, slack_for};

/// What the engine builds only for its own tests, by the path that a test that is not the engine's takes to it.
mod engine;
pub(crate) use engine::*;

/// A program that every machine has, for the agent of a test that is only asked whether its program is here and never runs it: `sh` on a Unix, and `cmd` on
/// Windows, which has no `sh` of its own.
#[cfg(feature = "gui")]
pub const PROGRAM_HERE: &str = if cfg!(windows) { "cmd" } else { "sh" };

/// The program of a command that starts a Thread (`... acp -- PROGRAM`) for a test where the program has to be on the machine: `/bin/sh` on a Unix, where it
/// always is, and on Windows, which has no such file, the program that runs the test by its whole path in double quotes, so that a folder with a blank
/// in its name is still one word. It is only asked whether it is there and is never started.
pub fn program_that_is_there() -> String {
    if cfg!(windows) {
        format!("\"{}\"", std::env::current_exe().expect("the program that runs the test is somewhere").display())
    } else {
        "/bin/sh".to_string()
    }
}

/// The address of a file as the engine writes it: `file://` and the path. A Windows path is told with `/` after three slashes, the drive being the first
/// part of the path of the address (`file:///C:/Users/me/a.png`); a Unix path begins with the slash that the third one is.
#[cfg(feature = "gui")]
pub fn file_address(path: &std::path::Path) -> String {
    let text = path.display().to_string();
    if cfg!(windows) { format!("file:///{}", text.replace('\\', "/")) } else { format!("file://{text}") }
}

/// A path that a test writes as a Unix does, from the root (`/work/app`), spelled as a whole path of the system that runs the test: the same text on a Unix,
/// and on Windows the same names under a drive with `\` between them (`C:\work\app`), for a path with no drive is no whole path there. A text that does not
/// begin with `/` is no whole path on any system and is as it was.
pub fn whole(text: &str) -> String {
    if cfg!(windows) && text.starts_with('/') { format!("C:{}", text.replace('/', "\\")) } else { text.to_string() }
}

/// What `whole` made, said as a Unix says it again: the drive taken off the front and `/` between the names (`C:\work\app` is `/work/app`). A test that
/// has the paths of a result in a list says them so, to set them beside the words that it was written with.
pub fn spelled_as_unix(text: &str) -> String {
    if cfg!(windows) { text.strip_prefix("C:").unwrap_or(text).replace('\\', "/") } else { text.to_string() }
}

/// A path as the text of a TOML string between double quotes (a key of `[projects."..."]`, a value): a backslash of a Windows path is written twice and a
/// quote is written with its own backslash, so that the file reads back the path that it was written from. A path of a Unix with neither is as it was.
pub fn in_toml(path: &std::path::Path) -> String {
    path.display().to_string().replace('\\', "\\\\").replace('"', "\\\"")
}

/// A path as the text of a JSON string between double quotes, which is spelled as TOML spells it for the two characters that matter here.
pub fn in_json(path: &std::path::Path) -> String {
    in_toml(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_written_into_a_string_of_toml_and_of_json_and_read_back_as_it_was() {
        for text in [r"C:\Users\me\work", "/home/me/work", r#"/tmp/a "quoted" name"#, r"C:\a\b\"] {
            let path = std::path::Path::new(text);
            let toml: toml::Value = toml::from_str(&format!("key = \"{}\"\n", in_toml(path))).unwrap();
            assert_eq!(toml["key"].as_str(), Some(text));
            let json: serde_json::Value = serde_json::from_str(&format!("{{\"key\": \"{}\"}}", in_json(path))).unwrap();
            assert_eq!(json["key"].as_str(), Some(text));
        }
    }

    #[test]
    fn a_path_written_from_the_root_is_spelled_whole_for_the_system_and_said_back_as_it_was() {
        for text in ["/", "/work/app", "/Users/me/\u{41c}\u{43e}\u{438} \u{434}\u{43e}\u{43a}", "/tmp/it's"] {
            assert!(std::path::Path::new(&whole(text)).is_absolute(), "{text}");
            assert_eq!(spelled_as_unix(&whole(text)), text);
        }
        assert_eq!(whole("relative/place"), "relative/place", "a path with no root is not made whole");
        assert_eq!(spelled_as_unix("relative/place"), "relative/place");
        assert_eq!(whole("/work/app"), if cfg!(windows) { r"C:\work\app" } else { "/work/app" });
    }
}

/// The same synthetic release archive for staging and recovery tests.
#[cfg(any(windows, target_os = "macos"))]
pub(crate) mod release_zip {
    pub(crate) use crate::win_install::zip_tests::{release, write_zip};
}

/// Match the services of the enclosing test binary. Standalone engine tests need only default hooks.
pub(crate) fn host_hooks() -> crate::host::Hooks {
    #[cfg(feature = "gui")]
    { crate::host_gui::hooks() }
    #[cfg(not(feature = "gui"))]
    { crate::host::Hooks::default() }
}
