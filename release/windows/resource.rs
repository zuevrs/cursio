//! What is built into the two programs of Windows that this package makes, `cursio.exe` and `cursio-launch.exe`: the icon of the file and of its
//! windows, the version block that the Details of its Properties show and its manifest. `build.rs` writes one script of
//! resources for each program with `Resource::script`, from the fields of the package, has the resource compiler of GPUI's own build compile it (`embed()`),
//! and has the linker put the result into that program and into no other. The tests of the package (`win_image_tests`) read what the test build of each
//! program holds and say that it is what the files of the tree say.
//!
//! This file is the build script's, which includes it on a Windows host only (`build.rs`), and the tests', which include it to try the script that it makes
//! on every system: it uses nothing of the package, and of the crates only the resource compiler, in the build script and not in the tests.

/// The number that the icon has in the program. GPUI makes the class of its windows with the icon that is numbered 1 (`load_icon` of `gpui-pre-windows`),
/// so that the caption, the button of the taskbar and Alt+Tab show it, and Explorer shows the first group of icons that a program has for the file.
pub const ICON_NUMBER: u32 = 1;

/// The number of the version block, which is the one that Windows reads (`VS_VERSION_INFO` is looked for as number 1).
pub const VERSION_NUMBER: u32 = 1;

/// The number and the kind of the manifest: Windows reads the resource of kind 24 (`RT_MANIFEST`) that is numbered 1 (`CREATEPROCESS_MANIFEST_RESOURCE_ID`).
pub const MANIFEST_NUMBER: u32 = 1;
const RT_MANIFEST: u32 = 24;

/// The programs of the package that have resources, by the name Cargo gives them (`cursio.exe` is the app and `cursio-launch.exe` is what a double-click
/// starts), and the icon that each has: the same one.
pub const PROGRAMS: [&str; 2] = ["cursio", "cursio-launch"];

/// What the script of resources of one program is made of.
pub struct Resource<'a> {
    /// The file name of the icon, which the resource compiler looks for in the folders that it is given.
    pub icon: &'a str,
    /// The file name of the manifest to carry (`release/windows/cursio.manifest`). None for the app with its window: GPUI links its own manifest into that
    /// program, Windows reads one, and the linker refuses a second (CVT1100), so ours is merged into the app after the link (`release/windows/package.ps1`).
    pub manifest: Option<&'a str>,
    /// The name that Cargo gives the program (`cursio`): the file is `<program>.exe`.
    pub program: &'a str,
    /// What the file is called in its Details: the description, the product and the company are the one name, as the Start entry and the installer say it.
    pub name: &'a str,
    /// The version of the package, as Cargo.toml writes it (`0.1.0-alpha.3`).
    pub version: &'a str,
    /// The line of NOTICES.md that says who holds the copyright: the licence (`LICENSE`, the Apache License 2.0 as it came) names no holder.
    pub copyright: &'a str,
}

/// The four numbers of the fixed part of a version block, cut from the version of the package: its major, minor and patch numbers, and the number that ends
/// the word after the dash (`alpha.3` is 3, and a version that has no such number is 0), so that 0.1.0-alpha.3 is 0.1.0.3 and 1.2.3 is 1.2.3.0. Four numbers
/// of 16 bits are all that Windows keeps there; the text of the version is kept whole beside them (`ProductVersion`).
pub fn quad(version: &str) -> Option<[u16; 4]> {
    let version = version.split('+').next()?;
    let (core, pre) = match version.split_once('-') {
        Some((core, pre)) => (core, Some(pre)),
        None => (version, None),
    };
    let mut parts = core.split('.').map(|part| part.parse::<u16>().ok());
    let (major, minor, patch) = (parts.next()??, parts.next()??, parts.next()??);
    if parts.next().is_some() {
        return None;
    }
    let last = match pre.and_then(|pre| pre.rsplit('.').next()) {
        Some(word) if !word.is_empty() && word.bytes().all(|byte| byte.is_ascii_digit()) => word.parse::<u16>().ok()?,
        _ => 0,
    };
    Some([major, minor, patch, last])
}

/// The first line of a page that says who holds the copyright, as it is written there.
pub fn copyright_in(page: &str) -> Option<&str> {
    page.lines().map(str::trim).find(|line| line.starts_with("Copyright"))
}

/// A text as the resource compiler reads it inside quotes: a quote is written twice and a backslash is one of two.
fn quoted(text: &str) -> String {
    assert!(text.is_ascii(), "the resource compiler reads the script in the code page of the machine: '{text}' is not ASCII");
    text.replace('\\', "\\\\").replace('"', "\"\"")
}

impl Resource<'_> {
    /// The script, in the language of the resource compiler (`rc.exe`): ASCII only, with the line ends it reads.
    pub fn script(&self) -> String {
        let numbers = quad(self.version).unwrap_or_else(|| panic!("the version '{}' is not x.y.z or x.y.z-word.N, which a version block can hold", self.version));
        let commas = numbers.map(|number| number.to_string()).join(",");
        let dots = numbers.map(|number| number.to_string()).join(".");
        let strings = [
            ("CompanyName", self.name.to_string()),
            ("FileDescription", self.name.to_string()),
            ("FileVersion", dots),
            ("InternalName", self.program.to_string()),
            ("LegalCopyright", self.copyright.to_string()),
            ("OriginalFilename", format!("{}.exe", self.program)),
            ("ProductName", self.name.to_string()),
            ("ProductVersion", self.version.to_string()),
        ];
        let mut script = format!("{ICON_NUMBER} ICON \"{}\"\r\n", quoted(self.icon));
        if let Some(manifest) = self.manifest {
            script += &format!("{MANIFEST_NUMBER} {RT_MANIFEST} \"{}\"\r\n", quoted(manifest));
        }
        // 0x40004 is a program of Windows NT for Win32, and 1 is an application; the flags say nothing special (not a debug build, not a patch).
        script += &format!("{VERSION_NUMBER} VERSIONINFO\r\nFILEVERSION {commas}\r\nPRODUCTVERSION {commas}\r\nFILEFLAGSMASK 0x3fL\r\nFILEFLAGS 0x0L\r\nFILEOS 0x40004L\r\nFILETYPE 0x1L\r\nFILESUBTYPE 0x0L\r\n");
        script += "BEGIN\r\n  BLOCK \"StringFileInfo\"\r\n  BEGIN\r\n    BLOCK \"040904B0\"\r\n    BEGIN\r\n";
        for (name, text) in strings {
            script += &format!("      VALUE \"{name}\", \"{}\"\r\n", quoted(&text));
        }
        // English (United States), in Unicode: the one language of the block, which the Details show for any language of the person.
        script += "    END\r\n  END\r\n  BLOCK \"VarFileInfo\"\r\n  BEGIN\r\n    VALUE \"Translation\", 0x0409, 0x04B0\r\n  END\r\nEND\r\n";
        script
    }
}

/// The name of the product as people read it: the name of the package with its first letter in capitals (`cursio` is Cursio).
fn product_name(package: &str) -> String {
    let mut letters = package.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => package.to_string(),
    }
}

/// Compiles the script of each program of the package and has it linked into that program (`cargo:rustc-link-arg-bin`), for a program that is for
/// Windows; for any other nothing is done. A program of the package that Cargo has not got is an error of Cargo's, which says so.
#[cfg(not(test))]
pub fn embed() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let var = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("Cargo does not say {name}"));
    let root = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("Cargo says where the package is"));
    let here = root.join("release").join("windows");
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("Cargo says where a build script writes"));
    for file in ["resource.rs", "cursio.ico", "cursio.manifest"] {
        println!("cargo:rerun-if-changed=release/windows/{file}");
    }
    // The holder is read from the notices: the licence of the tree is the Apache License 2.0 as it came, which names none.
    println!("cargo:rerun-if-changed=NOTICES.md");
    let notices = std::fs::read_to_string(root.join("NOTICES.md")).unwrap_or_else(|why| panic!("cannot read NOTICES.md: {why}"));
    let copyright = copyright_in(&notices).expect("NOTICES.md says who holds the copyright");
    let name = product_name(&var("CARGO_PKG_NAME"));
    let version = var("CARGO_PKG_VERSION");
    for program in PROGRAMS {
        let script = out.join(format!("{program}.rc"));
        // The app with its window has GPUI's manifest from the link, and ours is merged into it after the link; every other program (the launcher, and the
        // app without its window) has no GPUI, and carries ours.
        let has_gpui = program == "cursio" && std::env::var_os("CARGO_FEATURE_GUI").is_some();
        let manifest = (!has_gpui).then_some("cursio.manifest");
        let text = Resource { icon: "cursio.ico", manifest, program, name: &name, version: &version, copyright }.script();
        std::fs::write(&script, text).unwrap_or_else(|why| panic!("cannot write {}: {why}", script.display()));
        embed_resource::compile_for(&script, [program], embed_resource::ParamsIncludeDirs([&here]))
            .manifest_required()
            .unwrap_or_else(|why| panic!("the resources of {program}.exe could not be compiled: {why}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resource<'a>(program: &'a str) -> Resource<'a> {
        Resource {
            icon: "cursio.ico",
            manifest: Some("cursio.manifest"),
            program,
            name: "Cursio",
            version: "0.1.0-alpha.3",
            copyright: "Copyright (c) 2026 zuevrs",
        }
    }

    #[test]
    fn a_program_that_carries_our_manifest_has_it_as_the_one_that_windows_reads() {
        for program in PROGRAMS {
            let script = resource(program).script();
            assert!(script.contains("\r\n1 24 \"cursio.manifest\"\r\n"), "{program}: {script}");
        }
    }

    #[test]
    fn the_app_with_gpuis_manifest_is_given_none_of_ours_because_the_linker_refuses_a_second() {
        let script = Resource { manifest: None, ..resource("cursio") }.script();
        assert!(!script.contains(" 24 "), "{script}");
        assert!(script.starts_with("1 ICON \"cursio.ico\"\r\n"), "the icon is still there");
    }

    #[test]
    fn both_programs_of_the_package_have_resources_and_they_are_the_two_that_cargo_has() {
        assert_eq!(PROGRAMS, ["cursio", "cursio-launch"]);
    }

    #[test]
    fn the_script_of_resources_names_the_icon_by_the_number_that_the_window_class_loads() {
        let script = resource("cursio").script();
        assert!(script.starts_with("1 ICON \"cursio.ico\"\r\n"), "{script}");
        assert!(script.is_ascii(), "the resource compiler reads the script in the code page of the machine: it is ASCII only");
        assert!(!script.replace("\r\n", "").contains(['\r', '\n']), "every line of the script ends with the two bytes that the resource compiler reads");
    }

    #[test]
    fn four_numbers_are_cut_from_the_version_of_the_package_and_a_version_that_does_not_fit_in_them_is_not_cut() {
        assert_eq!(quad("0.1.0-alpha.3"), Some([0, 1, 0, 3]), "the version of this package");
        assert_eq!(quad("1.2.3"), Some([1, 2, 3, 0]));
        assert_eq!(quad("2.0.0-rc.12"), Some([2, 0, 0, 12]));
        assert_eq!(quad("1.2.3-beta"), Some([1, 2, 3, 0]), "a word with no number ends in nought");
        assert_eq!(quad("1.2.3+build.9"), Some([1, 2, 3, 0]), "what follows a plus is no part of a version");
        for refused in ["1.2", "1.2.3.4", "1.x.3", "70000.0.0", "1.2.3-alpha.70000", ""] {
            assert_eq!(quad(refused), None, "{refused}");
        }
    }

    #[test]
    fn the_version_block_of_each_program_says_what_the_details_of_its_file_show() {
        for program in PROGRAMS {
            let script = resource(program).script();
            for line in [
                "FILEVERSION 0,1,0,3\r\n",
                "PRODUCTVERSION 0,1,0,3\r\n",
                "VALUE \"FileVersion\", \"0.1.0.3\"\r\n",
                "VALUE \"ProductVersion\", \"0.1.0-alpha.3\"\r\n",
                "VALUE \"FileDescription\", \"Cursio\"\r\n",
                "VALUE \"ProductName\", \"Cursio\"\r\n",
                "VALUE \"CompanyName\", \"Cursio\"\r\n",
                "VALUE \"LegalCopyright\", \"Copyright (c) 2026 zuevrs\"\r\n",
                "VALUE \"Translation\", 0x0409, 0x04B0\r\n",
            ] {
                assert!(script.contains(line), "{program}: no {line:?} in\n{script}");
            }
            assert!(script.contains(&format!("VALUE \"InternalName\", \"{program}\"\r\n")), "{program}: {script}");
            assert!(script.contains(&format!("VALUE \"OriginalFilename\", \"{program}.exe\"\r\n")), "{program}: {script}");
        }
    }

    #[test]
    fn the_two_programs_are_told_apart_by_their_file_name_and_by_nothing_else() {
        let apart = |program: &str| {
            let script = resource(program).script();
            script.lines().filter(|line| !line.contains("InternalName") && !line.contains("OriginalFilename")).map(str::to_string).collect::<Vec<_>>().join("\n")
        };
        assert_eq!(apart("cursio-launch"), apart("cursio"));
    }

    #[test]
    fn a_quote_and_a_backslash_in_a_field_are_written_as_the_resource_compiler_reads_them() {
        let script = Resource { name: "A \"b\" c\\d", ..resource("cursio") }.script();
        assert!(script.contains("VALUE \"ProductName\", \"A \"\"b\"\" c\\\\d\"\r\n"), "{script}");
    }

    #[test]
    fn the_product_is_called_by_the_name_of_the_package_with_its_first_letter_in_capitals() {
        assert_eq!(product_name("cursio"), "Cursio");
        assert_eq!(product_name(""), "");
    }

    #[test]
    fn the_holder_of_the_copyright_is_the_first_line_of_the_page_that_names_one() {
        assert_eq!(copyright_in("# Notices\n\n## Cursio\n\nCopyright (c) 2026 zuevrs\n\nA test version comes as it is"), Some("Copyright (c) 2026 zuevrs"));
        assert_eq!(copyright_in("# Notices\r\n\r\nCopyright (c) 2026 zuevrs\r\n"), Some("Copyright (c) 2026 zuevrs"));
        assert_eq!(copyright_in("no holder here"), None);
    }

    #[test]
    fn the_copyright_that_the_programs_take_from_the_notices_of_the_tree_names_zuevrs_and_not_contributors() {
        // The holder is the one person whose name the history of the tree carries, and the line of the notices is what the Details of both programs show. The
        // licence of the tree is the Apache License 2.0 as it came and names no holder, so the line is read from NOTICES.md.
        let notices = std::fs::read_to_string(crate::testkit::tree::root().join("NOTICES.md")).expect("NOTICES.md is in the tree");
        let copyright = copyright_in(&notices).expect("NOTICES.md says who holds the copyright");
        assert_eq!(copyright, "Copyright (c) 2026 zuevrs", "the holder is the author, not a group of contributors");
        for program in PROGRAMS {
            let script = Resource { copyright, ..resource(program) }.script();
            assert!(script.contains("VALUE \"LegalCopyright\", \"Copyright (c) 2026 zuevrs\"\r\n"), "{program}: {script}");
        }
    }
}
