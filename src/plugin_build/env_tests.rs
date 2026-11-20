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
