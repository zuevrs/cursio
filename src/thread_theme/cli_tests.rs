//! `cursio plugin theme` in folders of its own: a theme goes out of one computer through a file and comes in on another as a plugin that is off; a look and a "no" write nothing; a file that holds
//! code is refused; and an agent's pane may look and may not say yes.

use super::*;
use crate::plugin_host;
use crate::thread_theme::file::MOST_FILE_BYTES;
use crate::thread_theme::support::{Home, Kind, file_of, home, looks, plugin, png, resource, scene, small_file, snapshot};
use std::fs;

/// The words of a call (`cursio plugin theme WORDS`), with where plugins come from, where they go, and whether it is said in an agent's pane: what it answered, and what it said.
fn say(words: &[&str], places: &Places, roots: &Roots, in_pane: bool) -> (Result<i32, String>, String) {
    let rest: Vec<String> = words.iter().map(|word| word.to_string()).collect();
    let mut out = Vec::new();
    let answer = run(&rest, places, roots, "off", in_pane, &mut out);
    (answer, String::from_utf8(out).expect("the words are text"))
}

fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder).expect("the folder").flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

/// One computer that has the plugin (the roots), and another that has nothing (the home) and a theme file made from the first.
struct Pair {
    _fixture: looks::Fixture,
    from: Roots,
    there: Home,
    file: String,
}

fn pair(name: &str) -> Pair {
    let fixture = looks::install_with(&format!("{name}-from"), looks::STEPS);
    let from = Roots { own: fixture.plugins.clone(), included: None };
    let there = home(&format!("{name}-there"));
    let file = there.root().join("look.cursio-theme").to_string_lossy().to_string();
    let (made, out) = say(&["export", looks::PLUGIN, "--out", &file], &there.places, &from, false);
    assert_eq!(made, Ok(0), "{out}");
    Pair { _fixture: fixture, from, there, file }
}

#[test]
fn a_theme_goes_out_through_a_file_and_comes_in_on_another_computer_as_a_plugin_that_is_off() {
    let pair = pair("theme-cli-round");
    let (places, roots) = (&pair.there.places, &pair.from);
    let text = fs::read_to_string(&pair.file).expect("the file is written");
    assert!(text.lines().any(|line| line == "format = \"cursio-thread-theme\""), "the file says what it is: {:?}", text.lines().next());
    let (_, said) = say(&["export", looks::PLUGIN, "--out", &pair.file, "--force"], places, roots, false);
    assert!(said.contains("2 scenes") && said.contains("Pale morning") && said.contains(&pair.file), "{said}");

    // A look says what is in it and writes nothing, and so does an import that is not told yes.
    let before = snapshot(pair.there.root());
    let (checked, said) = say(&["check", &pair.file], places, roots, false);
    assert_eq!(checked, Ok(0));
    assert!(said.contains("Pale morning") && said.contains("Night pines") && said.contains("Nothing was written."), "{said}");
    let (asked, said) = say(&["import", &pair.file], places, roots, false);
    assert_eq!(asked, Ok(0));
    assert!(said.contains("Nothing was added"), "{said}");
    assert_eq!(snapshot(pair.there.root()), before, "a look and a question write nothing");
    assert!(names_in(&places.plugins_dir).is_empty());

    // Told yes, it is added: a plugin of its own that gives the same scenes and is switched off.
    let (added, said) = say(&["import", &pair.file, "--yes"], places, roots, false);
    assert_eq!(added, Ok(0), "{said}");
    assert_eq!(names_in(&places.plugins_dir), ["scene-fixture"]);
    assert!(said.lines().last().is_some_and(|line| line.starts_with("scene-fixture: added, switched off")), "{said}");
    let dir = places.plugins_dir.join("scene-fixture");
    let manifest = plugin_host::discover_one("scene-fixture", &dir).manifest.expect("the copy reads");
    assert!(manifest.is_data_only());
    let ids: Vec<&str> = manifest.backgrounds.iter().map(|scene| scene.id.as_str()).collect();
    assert_eq!(ids, [looks::PALE, looks::NIGHT]);
    assert!(!places.config_file.as_ref().expect("a settings file is named").exists(), "it is not turned on");

    // The same file again is another plugin and never the first one written over.
    let first = snapshot(&dir);
    let (again, said) = say(&["import", &pair.file, "--yes"], places, roots, false);
    assert_eq!(again, Ok(0), "{said}");
    assert!(said.lines().last().is_some_and(|line| line.starts_with("scene-fixture-2: added")), "{said}");
    assert_eq!(names_in(&places.plugins_dir), ["scene-fixture", "scene-fixture-2"]);
    assert_eq!(snapshot(&dir), first);
}

#[test]
fn a_command_that_runs_in_an_agents_pane_may_look_and_may_not_say_yes() {
    let pair = pair("theme-cli-pane");
    let (places, roots) = (&pair.there.places, &pair.from);
    let before = snapshot(pair.there.root());
    let (looked, said) = say(&["check", &pair.file], places, roots, true);
    assert_eq!(looked, Ok(0), "{said}");
    let (asked, said) = say(&["import", &pair.file], places, roots, true);
    assert_eq!(asked, Ok(0), "{said}");
    let (told, said) = say(&["import", &pair.file, "--yes"], places, roots, true);
    let refusal = told.expect_err("an agent may not add a theme");
    assert!(refusal.contains("terminal of your own"), "{refusal}");
    assert!(!said.contains(": added, switched off"), "the line that says it was added is not there: {said}");
    assert_eq!(snapshot(pair.there.root()), before, "nothing was written");
}

#[test]
fn a_file_is_not_written_over_unless_it_is_said_to_be() {
    let fixture = looks::install("theme-cli-over");
    let roots = Roots { own: fixture.plugins.clone(), included: None };
    let there = home("theme-cli-over-there");
    let file = there.root().join("mine.cursio-theme").to_string_lossy().to_string();
    fs::write(&file, "something of the person's own").expect("a file that is there");
    let (refused, _) = say(&["export", looks::PLUGIN, "--out", &file], &there.places, &roots, false);
    assert!(refused.expect_err("the file is there").contains("already there"));
    assert_eq!(fs::read_to_string(&file).expect("the file"), "something of the person's own");
    let (replaced, said) = say(&["export", looks::PLUGIN, "--out", &file, "--force"], &there.places, &roots, false);
    assert_eq!(replaced, Ok(0), "{said}");
    assert!(fs::read_to_string(&file).expect("the file").lines().any(|line| line == "format = \"cursio-thread-theme\""), "the file that stood is replaced by a theme");
}

#[test]
fn an_export_that_is_not_told_where_the_file_goes_says_what_stays_behind_and_writes_nothing() {
    let there = home("theme-cli-export-look");
    plugin(&there.places.plugins_dir, "program-one", Kind::Program, "", &[("dawn", png(4, 3, 30))]);
    let roots = Roots { own: there.places.plugins_dir.clone(), included: None };
    let before = snapshot(there.root());
    let behind = lost::words("program");

    // A look: what stays behind is told before the line that says that no file was made, and no file is made in the folder that the call was made in either.
    let (looked, said) = say(&["export", "program-one"], &there.places, &roots, false);
    assert_eq!(looked, Ok(0), "{said}");
    let (left, none) = (said.find(&behind), said.find("Nothing was written."));
    assert!(left.is_some() && none.is_some() && left < none, "{said}");
    assert!(!said.contains("Written to"), "{said}");
    assert_eq!(snapshot(there.root()), before, "a look writes nothing");
    assert!(!Path::new(&format!("program-one.{EXTENSION}")).exists());

    // Told where, it writes, and says so after it has said what it leaves behind.
    let file = there.root().join("out.cursio-theme").to_string_lossy().to_string();
    let (written, said) = say(&["export", "program-one", "--out", &file], &there.places, &roots, false);
    assert_eq!(written, Ok(0), "{said}");
    let (left, done) = (said.find(&behind), said.find("Written to"));
    assert!(left.is_some() && done.is_some() && left < done, "{said}");
    assert!(Path::new(&file).is_file());
}

#[test]
fn a_call_that_asks_for_something_that_is_not_there_says_so_and_writes_nothing() {
    let fixture = looks::install("theme-cli-asked");
    let roots = Roots { own: fixture.plugins.clone(), included: None };
    let there = home("theme-cli-asked-there");
    let before = snapshot(there.root());
    let call = |words: &[&str]| say(words, &there.places, &roots, false).0.expect_err("a refusal");
    assert!(call(&[]).contains("what to do"));
    assert!(call(&["bake"]).contains("is not a theme command"));
    assert!(call(&["export"]).contains("which plugin"));
    assert!(call(&["export", "../up"]).contains("is not a plugin id"));
    assert!(call(&["export", "nothing-here"]).contains("no plugin is called"));
    assert!(call(&["export", looks::PLUGIN, "--scene", "no-such-scene"]).contains("no-such-scene"));
    assert!(call(&["export", looks::PLUGIN, "--unknown"]).contains("--unknown"));
    assert!(call(&["check"]).contains("which file"));
    assert!(call(&["check", "a", "b"]).contains("which file"));
    assert!(call(&["check", "--yes", "x"]).contains("--yes"), "only an import may be told yes");
    let missing = there.root().join("missing.cursio-theme").to_string_lossy().to_string();
    assert!(call(&["check", &missing]).contains(&missing));
    let folder = there.root().to_string_lossy().to_string();
    assert!(call(&["import", &folder]).contains("is not a file"));
    assert_eq!(snapshot(there.root()), before);
}

#[test]
fn a_file_that_holds_code_or_a_permission_is_refused_and_the_computer_is_as_it_was() {
    let there = home("theme-cli-hostile");
    let roots = Roots { own: there.places.plugins_dir.clone(), included: None };
    let picture = resource("img/first.png", &png(4, 3, 120));
    let hostile = [
        // A scene that carries a command.
        file_of("", &[scene("dawn", "img/first.png", "run = [\"sh\", \"-c\", \"id\"]\n"), picture.clone()]),
        // A header that asks for a permission and a program.
        file_of("capabilities = [\"files\"]\nrun = [\"sh\"]\n", &[scene("dawn", "img/first.png", ""), picture.clone()]),
        // A picture that is a program in a picture's name.
        file_of("", &[scene("dawn", "img/first.png", ""), resource("img/first.png", b"#!/bin/sh\nrm -rf ~\n")]),
        // A picture that leaves the folder.
        file_of("", &[scene("dawn", "../../first.png", ""), resource("../../first.png", &png(4, 3, 120))]),
        // Not a theme at all.
        "id = \"x\"\nrun = [\"sh\"]\n".to_string(),
        String::new(),
    ];
    for (number, text) in hostile.iter().enumerate() {
        let file = there.root().join(format!("hostile-{number}.cursio-theme"));
        fs::write(&file, text).expect("the file");
        let path = file.to_string_lossy().to_string();
        let before = snapshot(there.root());
        let (looked, said) = say(&["check", &path], &there.places, &roots, false);
        assert!(looked.expect_err(&format!("file {number} is refused: {said}")).contains("was not taken"));
        let (told, said) = say(&["import", &path, "--yes"], &there.places, &roots, false);
        assert!(told.expect_err(&format!("file {number} is refused: {said}")).contains("was not taken"));
        assert_eq!(snapshot(there.root()), before, "file {number} left nothing behind");
    }
    assert!(names_in(&there.places.plugins_dir).is_empty());
    // The first one says what is wrong in a way that a person can act on.
    let (answer, _) = say(&["check", &there.root().join("hostile-0.cursio-theme").to_string_lossy()], &there.places, &roots, false);
    assert!(answer.expect_err("refused").contains("code or a permission"));
}

#[test]
fn a_file_that_is_larger_than_a_theme_may_be_is_told_so_and_is_not_read_whole() {
    let there = home("theme-cli-big");
    let roots = Roots { own: there.places.plugins_dir.clone(), included: None };
    let file = there.root().join("big.cursio-theme");
    fs::write(&file, vec![b'#'; MOST_FILE_BYTES + 1]).expect("a big file");
    let (answer, _) = say(&["check", &file.to_string_lossy()], &there.places, &roots, false);
    let refusal = answer.expect_err("too big");
    assert!(refusal.contains("was not taken") && refusal.contains("more than a theme may"), "{refusal}");
}

#[test]
fn the_smallest_whole_file_is_added_by_name_from_a_plain_folder_of_the_persons_own() {
    let there = home("theme-cli-small");
    let roots = Roots { own: there.places.plugins_dir.clone(), included: None };
    let file = there.root().join("small.cursio-theme");
    fs::write(&file, small_file()).expect("the file");
    let (answer, said) = say(&["import", &file.to_string_lossy(), "--yes"], &there.places, &roots, false);
    assert_eq!(answer, Ok(0), "{said}");
    assert_eq!(names_in(&there.places.plugins_dir), ["demo-theme"]);
}
