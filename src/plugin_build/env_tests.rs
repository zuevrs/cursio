//! The environment that a plugin's build is given (`build_env`) on a system that has names of its own for what a toolchain cannot start without. Nothing here
//! starts a program.

use super::*;

/// A process that has the names of a Windows account and of a Visual Studio prompt, and a token that no build is to be given.
fn process(name: &str) -> Option<String> {
    let value = match name {
        "PATH" => r"C:\Windows\system32;C:\Windows",
        "SystemRoot" | "windir" => r"C:\Windows",
        "SystemDrive" => "C:",
        "ComSpec" => r"C:\Windows\system32\cmd.exe",
        "PATHEXT" => ".COM;.EXE;.BAT;.CMD",
        "TEMP" | "TMP" => r"C:\Users\zoe\AppData\Local\Temp",
        "USERPROFILE" => r"C:\Users\zoe",
        "APPDATA" => r"C:\Users\zoe\AppData\Roaming",
        "LOCALAPPDATA" => r"C:\Users\zoe\AppData\Local",
        "INCLUDE" => r"C:\VS\include",
        "LIB" => r"C:\VS\lib",
        "LIBPATH" => r"C:\VS\libpath",
        "GITHUB_TOKEN" => "ghp_secret",
        _ => return None,
    };
    Some(value.to_string())
}

/// A build with the environment of the old list never linked on Windows for a person without the rights to the Windows folder: the linker writes its files in the
/// folder of `TMP` or `TEMP`, and in the Windows folder when it is given neither (`LINK : fatal error LNK1104: cannot open file 'C:\windows\lnk...tmp'`); and
/// where the compiler is found by what a Visual Studio prompt sets, it said `LNK1181: cannot open input file 'kernel32.lib'` for want of `LIB`.
#[test]
fn a_build_is_given_the_names_that_a_toolchain_on_windows_cannot_start_without_and_a_unix_has_none_to_give() {
    let env = build_env("demo", Path::new("plugins").join("demo").as_path(), process);
    for name in [
        "SystemRoot", "SystemDrive", "windir", "ComSpec", "PATHEXT", "TEMP", "TMP", "USERPROFILE", "APPDATA", "LOCALAPPDATA", "INCLUDE", "LIB", "LIBPATH",
    ] {
        assert_eq!(env.contains_key(name), cfg!(windows), "{name}: Windows hands it on to the build, and a Unix has no such name to hand on");
    }
    if cfg!(windows) {
        assert_eq!(env.get("TEMP").map(String::as_str), Some(r"C:\Users\zoe\AppData\Local\Temp"), "as the process has it");
        assert_eq!(env.get("LIB").map(String::as_str), Some(r"C:\VS\lib"), "as the process has it");
    }
    assert!(!env.contains_key("GITHUB_TOKEN"), "no secret goes through, on any system");
    assert!(env.contains_key("CARGO_TARGET_DIR") && !env.contains_key("CURSIO_SOCK"), "what the build is given of its own stands");
}

/// A program that was started before Rust was installed has no `.cargo` folder on its PATH, and a build that looks for the toolchain where rustup puts it works without a restart (a Mac's
/// app that was opened from the Finder has a short PATH as well). The account's home is `HOME` on a Unix and `USERPROFILE` on Windows, which has no `HOME`: a build there that read
/// `HOME` alone had no folder to add, and said that `cargo` was not found for a toolchain that was in its place.
#[test]
fn a_build_looks_for_the_toolchain_in_the_home_of_the_account_by_the_name_that_the_system_gives_it() {
    let (name_of_home, home, system) = if cfg!(windows) { ("USERPROFILE", r"C:\Users\zoe", r"C:\Windows\system32") } else { ("HOME", "/home/zoe", "/usr/bin") };
    let env = build_env("demo", Path::new("plugins").join("demo").as_path(), |name| match name {
        "PATH" => Some(system.to_string()),
        name if name == name_of_home => Some(home.to_string()),
        _ => None,
    });
    let first = env["PATH"].split(crate::os_exec::path_separator()).next().unwrap_or_default().to_string();
    assert_eq!(Path::new(&first), Path::new(home).join(".cargo").join("bin"), "PATH: {}", env["PATH"]);
    assert!(env["PATH"].split(crate::os_exec::path_separator()).any(|part| part == system), "what the process had is still there: {}", env["PATH"]);
}

/// The base environment of a plugin adds two places of a Unix to the PATH, `/opt/homebrew/bin` and `/usr/local/bin`, after it has taken the folders of the person's own from the root
/// alone (`agents::path_dirs`, which every other lookup of Cursio goes by). A Unix has them. On Windows a name that starts with a slash and has no drive is read as a folder of the current
/// drive, `C:\usr\local\bin` for the second: a folder that nobody made there and that any account may make, where a program of the same name as the one a build runs would be found.
#[test]
fn a_build_looks_for_its_programs_in_the_folders_named_from_the_root_alone_and_the_two_places_of_a_unix_are_not_among_them_on_windows() {
    let system = if cfg!(windows) { r"C:\Windows\system32" } else { "/usr/bin" };
    let env = build_env("demo", Path::new("plugins").join("demo").as_path(), |name| (name == "PATH").then(|| system.to_string()));
    let folders: Vec<&str> = env["PATH"].split(crate::os_exec::path_separator()).collect();
    assert!(folders.contains(&system), "the folders of the person are all there: {folders:?}");
    for place in ["/opt/homebrew/bin", "/usr/local/bin"] {
        assert_eq!(folders.contains(&place), !cfg!(windows), "{place} in {folders:?}: a Unix keeps its two places, and Windows has none of that name");
    }
    assert!(folders.iter().all(|folder| Path::new(folder).is_absolute()), "every folder of the PATH is named from the root: {folders:?}");
}
