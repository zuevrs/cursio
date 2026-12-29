//! The template of `cursio plugin new ID --luau`: the files it writes, a manifest that the host reads and a scene that the window reads, a folder that `plugin check` finds well, what it refuses,
//! and that the guides and the briefing send an agent to it.

use super::*;
use crate::plugin_proto::PluginKind;
use crate::testkit::scratch::Scratch;

fn made(name: &str, id: &str) -> (Scratch, PathBuf) {
    let root = Scratch::new(name);
    let dir = scaffold_luau_in(root.create(), id, Some("Dusk behind the Thread")).expect("the template is made");
    (root, dir)
}

#[test]
fn the_template_is_a_whole_plugin_that_has_no_program_and_a_scene_that_the_window_reads() {
    let (root, dir) = made("visual-template", "my-look");
    assert_eq!(dir, root.path().join("my-look"));
    for file in ["plugin.toml", "init.luau", "README.md", "img/sky.png", "img/far.png", "img/near.png"] {
        assert!(dir.join(file).is_file(), "{file} is not there");
    }
    let text = fs::read_to_string(dir.join("plugin.toml")).unwrap();
    let manifest = crate::plugin_host::parse_manifest(&text, "my-look").expect("the manifest reads");
    assert_eq!((manifest.id.as_str(), manifest.name.as_str(), manifest.description.as_str()), ("my-look", "My Look", "Dusk behind the Thread"));
    assert_eq!(manifest.kind, PluginKind::Luau);
    assert!(manifest.run.is_empty() && manifest.build.is_none(), "no program and nothing to build");
    assert_eq!(manifest.capabilities, ["places"]);

    let found = crate::plugin_scenes::read_pack(&manifest, &dir);
    assert!(found.skipped.is_empty(), "{:?}", found.skipped);
    let [scene] = found.scenes.as_slice() else { panic!("one scene: {:?}", found.scenes) };
    assert_eq!((scene.plugin.as_str(), scene.id.as_str(), scene.layers.len()), ("my-look", "dusk", 3));
}

#[test]
fn the_pictures_are_the_same_each_time_and_a_whole_png_of_a_soft_size() {
    let (_first_root, first) = made("visual-pictures-a", "my-look");
    let (_second_root, second) = made("visual-pictures-b", "other-look");
    for picture in ["img/sky.png", "img/far.png", "img/near.png"] {
        let bytes = fs::read(first.join(picture)).unwrap();
        assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"), "{picture} is a PNG");
        assert!(bytes.len() < 64 * 1024, "{picture} is {} bytes: a template is small", bytes.len());
        assert_eq!(bytes, fs::read(second.join(picture)).unwrap(), "{picture} is drawn the same each time");
    }
}

#[test]
fn an_id_that_is_no_plugin_s_and_a_name_that_is_taken_are_refused_and_nothing_is_overwritten() {
    let root = Scratch::new("visual-refused");
    let plugins = root.create();
    for bad in ["", "-bad", "BadUpper", "bad$char", "a/b", "../escape"] {
        let said = scaffold_luau_in(plugins, bad, None).unwrap_err();
        assert!(said.contains("invalid plugin id"), "`{bad}`: {said}");
    }
    let dir = scaffold_luau_in(plugins, "mine", None).expect("made");
    fs::write(dir.join("init.luau"), "-- the person's own words\n").unwrap();
    let said = scaffold_luau_in(plugins, "mine", None).unwrap_err();
    assert!(said.contains("already exists"), "{said}");
    assert_eq!(fs::read_to_string(dir.join("init.luau")).unwrap(), "-- the person's own words\n");

    fs::write(plugins.join("a-file"), "x").unwrap();
    assert!(scaffold_luau_in(plugins, "a-file", None).unwrap_err().contains("already exists"));
    assert!(!plugins.join("a-file").is_dir(), "a file that stands where the folder would is left as it is");
}

#[test]
fn a_description_is_kept_as_it_was_given_and_a_missing_one_says_what_the_plugin_is() {
    let root = Scratch::new("visual-description");
    let said = "He said \"hi\"\nand left \\ and a tab\there";
    let dir = scaffold_luau_in(root.create(), "words", Some(said)).unwrap();
    let manifest = crate::plugin_host::parse_manifest(&fs::read_to_string(dir.join("plugin.toml")).unwrap(), "words").expect("a manifest that reads");
    assert_eq!(manifest.description, said);
    let none = scaffold_luau_in(root.path(), "plain", Some("  ")).unwrap();
    let manifest = crate::plugin_host::parse_manifest(&fs::read_to_string(none.join("plugin.toml")).unwrap(), "plain").expect("a manifest that reads");
    assert!(!manifest.description.is_empty(), "a plugin that says nothing of itself is told as a look");
}

#[cfg(feature = "luau")]
#[test]
fn the_check_finds_the_template_well_and_reads_back_its_chip_and_its_scene() {
    let (_root, dir) = made("visual-check", "my-look");
    let report = crate::plugin_check::check_folder(&dir, None);
    assert!(report.ok, "{}", report.words());
    assert_eq!((report.kind, report.id.as_str()), ("luau", "my-look"));
    let [chip] = report.places.as_slice() else { panic!("one chip: {:?}", report.places) };
    assert_eq!((chip.place.as_str(), chip.tone), ("pane.chip", Some("accent")));
    assert!(report.words().contains("dusk"), "the scene is listed: {}", report.words());
}

#[test]
fn the_readme_of_the_template_and_the_whole_guide_say_the_same_of_a_visual_plugin() {
    let (_root, dir) = made("visual-readme", "my-look");
    let readme = fs::read_to_string(dir.join("README.md")).unwrap();
    assert!(readme.starts_with("# Writing a Cursio Plugin (Luau)"), "{readme}");
    let guide = crate::plugin_scaffold::plugin_authoring_guide_md();
    assert!(readme.contains(VISUAL.trim()) && guide.contains(VISUAL.trim()), "the part about Luau is one text");
    for must in ["--luau", "kind = \"luau\"", "[[backgrounds]]", "cursio plugin check", "Never turn the plugin on yourself", "Never edit the original"] {
        assert!(guide.contains(must), "the guide does not say `{must}`");
    }
    assert!(!guide.contains("JSON-RPC 2.0"));
}

#[test]
fn the_guide_says_what_a_file_viewer_is_given_in_the_numbers_that_the_host_holds_and_the_template_says_it_too() {
    use crate::plugin_host::file_viewers::{MAX_KEYS, MAX_TITLE_LETTERS, MAX_VIEWERS};
    use crate::plugin_host::viewer_grant::MAX_BYTES;
    let (_root, dir) = made("visual-viewer", "my-look");
    let readme = fs::read_to_string(dir.join("README.md")).unwrap();
    // The page is read as words: where a line of it breaks does not matter.
    let one_line = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    for (place, text) in [("the guide", one_line(crate::plugin_scaffold::plugin_authoring_guide_md())), ("the README of the template", one_line(&readme))] {
        for needle in [
            format!("lists up to {MAX_VIEWERS} `[[file_viewers]]` tables"),
            format!("`title` ({MAX_TITLE_LETTERS} letters)"),
            format!("{MAX_KEYS} of each at most"),
            format!("({} KiB at most", MAX_BYTES / 1024),
            format!("`engines = {{ cursio = \"{}\" }}`", crate::plugin_proto::FILE_VIEWERS_SINCE),
            "`capabilities = [\"file_viewers\"]`".to_string(),
            "`view_ID(input)`".to_string(),
            "`cursio plugin check <dir> --call view_ID --with JSON`".to_string(),
        ] {
            assert!(text.contains(&needle), "{place} does not say: {needle}");
        }
        assert!(!text.contains("no files of the person's, no shell"), "{place} still says that the code gets no file of the person's, where a viewer is given the one that is opened");
    }
}

#[test]
fn the_command_takes_one_language_and_the_skill_and_the_help_name_the_visual_one() {
    let new = crate::plugin_cmd::SUBCOMMANDS.iter().find(|(name, _)| *name == "new").map(|(_, handler)| *handler).expect("the subcommand new");
    for flags in [["--luau", "--rust"], ["--python", "--luau"], ["--node", "--luau"]] {
        let said = new(&["x".to_string(), flags[0].to_string(), flags[1].to_string()]).unwrap_err();
        assert!(said.contains("one language") && said.contains("--luau"), "{flags:?}: {said}");
    }
    let said = new(&["--luau".to_string()]).unwrap_err();
    assert!(said.starts_with("which plugin?") && said.contains("--luau"), "{said}");
    assert!(crate::plugin_cmd::usage_on(false).contains("--luau"));

    let skill = crate::library::builtin_cursio_plugins_skill_md();
    assert!(skill.contains("--luau") && skill.contains("Luau"), "{skill}");
}
