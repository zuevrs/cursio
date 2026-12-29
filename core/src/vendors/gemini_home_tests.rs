//! Gemini CLI's home folder is shared: Antigravity keeps its files in `~/.gemini/antigravity-cli`, inside it (b2804). A home that holds only that folder is Antigravity's, and two places took
//! "the folder is there" for "Gemini CLI has been here": the Library's `here` and the reading of what Gemini CLI's hooks say (`is_installed_in`: `NotHere` is what makes the first screen call
//! it absent where its program is not found). A folder is Gemini CLI's home where it holds a file of its own, which its card names. The check of an adapter (`been_here`) took it too, until
//! an agent was counted as present only where its own program is found: it asks for the program now, and no folder or sign-in file that is left behind answers it.

use super::*;
use crate::install::Hooked;
use crate::library::{Agent, Folders};
use crate::testkit::scratch::Scratch;
use crate::welcome::{self, Standing};

fn gemini() -> &'static VendorSpec {
    VendorId::Gemini.spec()
}

/// A home that holds only what Antigravity keeps: its folder inside `.gemini`, with the settings file that its page names in it.
fn home_of_antigravity_only(scratch: &Scratch) -> PathBuf {
    let home = scratch.create().to_path_buf();
    let folder = home.join(".gemini").join("antigravity-cli");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("settings.json"), "{}").unwrap();
    home
}

/// What the first screen says of Gemini CLI for the folder that it reads, with its program here or not.
fn standing_in(folder: &Path, program_here: bool) -> (Hooked, Standing) {
    let (hooked, _) = gemini().hooks.expect("Gemini CLI has hooks").is_installed_in(folder);
    let standing = welcome::standing_of(&hooked, program_here);
    (hooked, standing)
}

/// The sign-in file of Gemini CLI, which its card names as a place under the home (`first_screen.signed_in.files`): a file that only Gemini CLI writes.
fn its_sign_in_file(home: &Path) -> PathBuf {
    let rel = gemini().first_screen.signed_in.files.first().expect("its card names the file that holds its sign-in");
    crate::os_paths::below(home, rel)
}

#[test]
fn the_library_gives_nothing_to_gemini_cli_for_a_home_that_holds_only_antigravitys_folder() {
    let scratch = Scratch::new("gemini-home-library");
    let home = home_of_antigravity_only(&scratch);
    assert!(home.join(".gemini").is_dir(), "`.gemini` is there, for Antigravity's folder is inside it");
    assert!(!Folders::under(&home).here(Agent::Gemini), "a folder that only Antigravity made is not a sign that Gemini CLI has been here");
}

#[test]
fn the_first_screen_calls_gemini_cli_absent_for_a_home_that_holds_only_antigravitys_folder_unless_its_program_is_here() {
    let scratch = Scratch::new("gemini-home-first-screen");
    let folder = home_of_antigravity_only(&scratch).join(".gemini");
    // The folder says nothing of Gemini CLI: without its program it is absent, and with its program, never run, it is one that can be set up.
    assert_eq!(standing_in(&folder, false), (Hooked::NotHere, Standing::Absent), "a home of Antigravity is not a sign of Gemini CLI");
    assert_eq!(standing_in(&folder, true), (Hooked::NotHere, Standing::Open), "its program is here and it was never run: it can be set up");
}

#[test]
fn a_home_that_holds_a_file_of_gemini_clis_own_is_one_where_it_has_been_with_antigravity_beside_it_or_not() {
    for (name, with_antigravity) in [("gemini-home-own-file", false), ("gemini-home-own-file-and-antigravity", true)] {
        let scratch = Scratch::new(name);
        let home = if with_antigravity { home_of_antigravity_only(&scratch) } else { scratch.create().to_path_buf() };
        let own = its_sign_in_file(&home);
        std::fs::create_dir_all(own.parent().unwrap()).unwrap();
        std::fs::write(&own, "{}").unwrap();
        assert!(Folders::under(&home).here(Agent::Gemini), "{name}: its sign-in file is in its folder");
        let (hooked, standing) = standing_in(&home.join(".gemini"), false);
        assert_ne!(hooked, Hooked::NotHere, "{name}");
        assert_eq!(standing, Standing::Open, "{name}: it was here, and nothing of Cursio's is in its settings");
    }
}

// MENDED TO THE NEW FACT (the pin said that the folder of an agent answers `been_here` where no program is looked for): a folder, even with the agent's own sign-in file in it, is left
// behind by an agent that was taken off the Mac or that never ran here, and the agent is on the Mac when its program is.
#[cfg(unix)]
#[test]
fn the_check_of_an_adapter_asks_for_the_program_of_the_agent_and_never_for_a_folder_that_is_left_behind() {
    let scratch = Scratch::new("gemini-home-adapter");
    let home = home_of_antigravity_only(&scratch);
    std::fs::write(its_sign_in_file(&home), "{}").unwrap();
    let _home = crate::procinfo::pin_home_in_test(home.clone());
    // Gemini CLI has no adapter, so the adapter is a stand-in with its name.
    let adapter = crate::adapters::Adapter { name: gemini().key, display: gemini().display_name, package: String::new(), pin: None };
    let no_program = crate::adapters::Where { home: home.join("adapters"), path: std::ffi::OsString::new() };
    assert!(!crate::adapters::been_here(&no_program, &adapter), "its own sign-in file is in its folder, and its program is nowhere: the person does not have Gemini CLI");
    let bin = scratch.create().join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    crate::testkit::stage::executable(&bin.join(gemini().tui_binary), "#!/bin/sh\nexit 0\n");
    let with_program = crate::adapters::Where { home: home.join("adapters"), path: bin.into_os_string() };
    assert!(crate::adapters::been_here(&with_program, &adapter), "its program is on the path");
}
