//! Installing and updating a plugin of kind `luau` (b2707): the folder is the plugin and there is nothing to build, so a folder of Luau code installs OFF with no build (a `--build` asked for
//! builds nothing, and a folder that has a `Cargo.toml` is not built), the report says where the code runs, a folder with no `init.luau` is refused and nothing of it is installed, and an update
//! says whether any Luau file of the code changed. Sources are folders of the test's own; no git is run and no program is started.

use super::*;
use crate::plugin_proto::LUAU_SINCE;
use crate::testkit::scratch::Scratch;

fn options(root: &Path) -> InstallOptions {
    InstallOptions {
        plugins_dir: root.join("config_plugins"),
        data_dir: root.join("data"),
        catalogs: Vec::new(),
        from_pane: false,
        max_total_bytes: MAX_TOTAL_BYTES,
        max_file_bytes: MAX_SINGLE_FILE_BYTES,
        git_timeout: Duration::from_secs(30),
        budgets: Budgets::default(),
    }
}

/// A folder `<root>/src/<id>` that is a plugin of kind `luau` with the files `files` (a path below the folder, and what it holds).
fn source(root: &Path, id: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = root.join("src").join(id);
    fs::create_dir_all(&dir).unwrap();
    let manifest = format!(
        "id = \"{id}\"\nname = \"Luau {id}\"\nversion = \"0.1.0\"\ndescription = \"Luau code for a test\"\nkind = \"luau\"\nengines = {{ cursio = \"{LUAU_SINCE}\" }}\n"
    );
    fs::write(dir.join("plugin.toml"), manifest).unwrap();
    for (path, body) in files {
        let at = dir.join(path);
        fs::create_dir_all(at.parent().unwrap()).unwrap();
        fs::write(at, body).unwrap();
    }
    dir
}

fn nothing_was_built(opts: &InstallOptions, id: &str) {
    assert!(!crate::plugin_build::build_status_path(&opts.data_dir, id).exists(), "a build left its status");
    assert!(!crate::plugin_build::build_log_path(&opts.data_dir, id).exists(), "a build left its log");
}

#[test]
fn a_folder_of_luau_code_is_installed_off_and_the_report_says_where_the_code_runs() {
    let scratch = Scratch::new("luau-install");
    let root = scratch.create().to_path_buf();
    let opts = options(&root);
    let dir = source(&root, "code", &[("init.luau", "return 1"), ("lib/util.luau", "return 2"), ("README.md", "notes")]);

    let outcome = install_plugin(&dir.to_string_lossy(), None, false, &opts).expect("a folder of Luau code installs");
    assert_eq!(outcome.id, "code");
    assert!(outcome.manifest.is_luau());
    assert!(outcome.summary_text.contains("Runs:") && outcome.summary_text.contains("Luau"), "the report says where the code runs: {}", outcome.summary_text);
    assert!(outcome.summary_text.contains("installed OFF"), "{}", outcome.summary_text);
    assert_eq!(outcome.source.rev, "folder");
    for file in ["plugin.toml", "init.luau", "lib/util.luau", "README.md"] {
        assert!(opts.plugins_dir.join("code").join(file).is_file(), "{file} is in the folder that was installed");
    }
    nothing_was_built(&opts, "code");

    let found = plugin_host::discover_one("code", &opts.plugins_dir.join("code"));
    assert!(found.manifest.as_ref().is_ok_and(PluginManifest::is_luau), "{:?}", found.manifest);
    assert!(found.run_sha256.is_some(), "the code that was installed is what the approval will pin");
}

#[test]
fn a_program_that_is_installed_has_no_report_line_of_luau() {
    let scratch = Scratch::new("luau-install-program");
    let root = scratch.create().to_path_buf();
    let opts = options(&root);
    let dir = root.join("src").join("script");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("plugin.toml"), "id = \"script\"\nname = \"Script\"\nversion = \"0.1.0\"\nprotocol = 1\nrun = [\"sh\", \"run.sh\"]\n").unwrap();
    fs::write(dir.join("run.sh"), "#!/bin/sh\nexit 0\n").unwrap();
    let outcome = install_plugin(&dir.to_string_lossy(), None, false, &opts).unwrap();
    assert!(!outcome.manifest.is_luau());
    assert!(!outcome.summary_text.contains("Runs:") && !outcome.summary_text.contains("Luau"), "{}", outcome.summary_text);
}

#[test]
fn asking_for_a_build_of_luau_code_builds_nothing_even_in_a_folder_that_has_a_cargo_toml() {
    let scratch = Scratch::new("luau-install-build");
    let root = scratch.create().to_path_buf();
    let opts = options(&root);
    let dir = source(&root, "built", &[("init.luau", "return 1"), ("Cargo.toml", "this is not toml [[[\n")]);

    let outcome = install_plugin(&dir.to_string_lossy(), None, true, &opts).expect("`--build` on code is no error");
    assert!(outcome.manifest.is_luau());
    nothing_was_built(&opts, "built");
    assert!(!outcome.summary_text.to_lowercase().contains("cargo"), "{}", outcome.summary_text);
}

#[test]
fn a_folder_with_no_init_luau_is_refused_with_a_line_and_nothing_of_it_is_installed() {
    let scratch = Scratch::new("luau-install-lost");
    let root = scratch.create().to_path_buf();
    let opts = options(&root);
    let dir = source(&root, "lost", &[("lib/util.luau", "return 2")]);

    let err = install_plugin(&dir.to_string_lossy(), None, false, &opts).expect_err("a Luau plugin with no entry is not installed");
    assert!(err.starts_with("line ") && err.contains("init.luau"), "{err}");
    assert!(!opts.plugins_dir.join("lost").exists(), "nothing was put in the plugins' folder");
    assert!(read_source_record(&opts.data_dir, "lost").is_none(), "and no record of where it came from");

    // A folder that is a program with no `run` is refused as it was: the kind is what makes the difference.
    let bare = root.join("src").join("bare");
    fs::create_dir_all(&bare).unwrap();
    fs::write(bare.join("plugin.toml"), "id = \"bare\"\nname = \"Bare\"\nversion = \"0.1.0\"\n").unwrap();
    let err = install_plugin(&bare.to_string_lossy(), None, false, &opts).expect_err("no run");
    assert!(err.contains("`run` must be a non-empty argv list"), "{err}");
}

#[test]
fn an_update_of_luau_code_builds_nothing_and_says_whether_the_code_changed() {
    let scratch = Scratch::new("luau-update");
    let root = scratch.create().to_path_buf();
    let opts = options(&root);
    let dir = source(&root, "again", &[("init.luau", "return 1"), ("lib/util.luau", "return 2"), ("Cargo.toml", "this is not toml [[[\n")]);
    install_plugin(&dir.to_string_lossy(), None, false, &opts).unwrap();

    let same = update_plugin("again", &opts).expect("an update of code that did not change");
    assert!(!same.manifest_changed && !same.program_changed, "nothing changed: {same:?}");
    nothing_was_built(&opts, "again");

    fs::write(dir.join("lib/util.luau"), "return 3").unwrap();
    let changed = update_plugin("again", &opts).expect("an update of code that changed");
    assert!(changed.program_changed && !changed.manifest_changed, "one Luau file was written again: {changed:?}");
    assert_eq!(fs::read_to_string(opts.plugins_dir.join("again/lib/util.luau")).unwrap(), "return 3");

    fs::write(dir.join("README.md"), "notes that are no code").unwrap();
    let notes = update_plugin("again", &opts).expect("an update that changed no code");
    assert!(!notes.program_changed, "a file that is no code is not a change of the program: {notes:?}");

    fs::write(dir.join("lib/more.luau"), "return 4").unwrap();
    let added = update_plugin("again", &opts).expect("an update that added a file");
    assert!(added.program_changed, "a Luau file that is new is code that the approval has not seen: {added:?}");
    nothing_was_built(&opts, "again");
}

#[test]
fn an_update_whose_source_lost_its_init_luau_is_rolled_back_and_the_code_stays_as_it_was() {
    let scratch = Scratch::new("luau-update-lost");
    let root = scratch.create().to_path_buf();
    let opts = options(&root);
    let dir = source(&root, "fragile", &[("init.luau", "return 1")]);
    install_plugin(&dir.to_string_lossy(), None, false, &opts).unwrap();

    fs::remove_file(dir.join("init.luau")).unwrap();
    let err = update_plugin("fragile", &opts).expect_err("the new folder is no Luau plugin's");
    assert!(err.contains("rolled back") && err.contains("init.luau"), "{err}");
    assert_eq!(fs::read_to_string(opts.plugins_dir.join("fragile/init.luau")).unwrap(), "return 1", "the code that was installed is back");
}
