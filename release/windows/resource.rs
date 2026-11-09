//! What is built into the two programs of Windows that this package makes, `cursio.exe` and `cursio-launch.exe`: the icon of the file and of its
//! windows, and, as the next commits add them, its version block and its manifest. `build.rs` writes one script of resources for each program with
//! `Resource::script`, has the resource compiler of GPUI's own build compile it (`embed()`), and has the linker put the result into that program and into
//! no other. The tests of the package (`win_image_tests`) read what the test build of each program holds and say that it is what the files of the tree say.
//!
//! This file is the build script's, which includes it on a Windows host only (`build.rs`), and the tests', which include it to try the script that it makes
//! on every system: it uses nothing of the package, and of the crates only the resource compiler, in the build script and not in the tests.

/// The number that the icon has in the program. GPUI makes the class of its windows with the icon that is numbered 1 (`load_icon` of `gpui-pre-windows`),
/// so that the caption, the button of the taskbar and Alt+Tab show it, and Explorer shows the first group of icons that a program has for the file.
pub const ICON_NUMBER: u32 = 1;

/// The programs of the package that have resources, by the name Cargo gives them (`cursio.exe` is the app and `cursio-launch.exe` is what a double-click
/// starts), and the icon that each has: the same one.
pub const PROGRAMS: [&str; 2] = ["cursio", "cursio-launch"];

/// What the script of resources of one program is made of.
pub struct Resource<'a> {
    /// The file name of the icon, which the resource compiler looks for in the folders that it is given.
    pub icon: &'a str,
}

impl Resource<'_> {
    /// The script, in the language of the resource compiler (`rc.exe`): ASCII only, with the line ends it reads.
    pub fn script(&self) -> String {
        format!("{ICON_NUMBER} ICON \"{}\"\r\n", self.icon)
    }
}

/// Compiles the script of each program of the package and has it linked into that program (`cargo:rustc-link-arg-bin`), for a program that is for
/// Windows; for any other nothing is done. A program of the package that Cargo has not got is an error of Cargo's, which says so.
#[cfg(not(test))]
pub fn embed() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let root = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("Cargo says where the package is"));
    let here = root.join("release").join("windows");
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("Cargo says where a build script writes"));
    for file in ["resource.rs", "cursio.ico"] {
        println!("cargo:rerun-if-changed=release/windows/{file}");
    }
    for program in PROGRAMS {
        let script = out.join(format!("{program}.rc"));
        std::fs::write(&script, Resource { icon: "cursio.ico" }.script()).unwrap_or_else(|why| panic!("cannot write {}: {why}", script.display()));
        embed_resource::compile_for(&script, [program], embed_resource::ParamsIncludeDirs([&here]))
            .manifest_required()
            .unwrap_or_else(|why| panic!("the resources of {program}.exe could not be compiled: {why}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_script_of_resources_names_the_icon_by_the_number_that_the_window_class_loads() {
        let script = Resource { icon: "cursio.ico" }.script();
        assert_eq!(script, "1 ICON \"cursio.ico\"\r\n");
        assert!(script.is_ascii(), "the resource compiler reads the script in the code page of the machine: it is ASCII only");
    }

    #[test]
    fn both_programs_of_the_package_have_resources_and_they_are_the_two_that_cargo_has() {
        assert_eq!(PROGRAMS, ["cursio", "cursio-launch"]);
    }
}
