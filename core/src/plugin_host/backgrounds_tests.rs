//! The scenes that a plugin gives for the ground behind an empty Thread, as its manifest says them (`[[backgrounds]]`, `backgrounds.rs`, b2697): read layer by layer, DATA ONLY (a plugin
//! may have no `run`), held to its limits, and named to the Cursio that reads them, so that an older one refuses the plugin through `engines.cursio`. Nothing here starts a program.

use super::needs::turn_on_refusal;
use super::*;
use crate::plugin_scenes::ReducedMotion;
use crate::testkit::scratch::Scratch;

const DAWN: &str = "[[backgrounds]]\nid = \"dawn\"\nname = \"Forest dawn\"\nparallax = { x = 12, y = 6 }\nreduced_motion = \"off\"\n\n[[backgrounds.layers]]\npicture = \"scenes/dawn/sky.png\"\ndepth = 0\n\n[[backgrounds.layers]]\npicture = \"scenes/dawn/trees.webp\"\ndepth = 1.5\n";

/// One layer that is good, for a scene that is under test for something else.
const LAYER: &str = "[[backgrounds.layers]]\npicture = \"a.png\"\n";

/// The lines that name the Cursio that reads scenes.
fn engines() -> String {
    format!("[engines]\ncursio = \"{BACKGROUNDS_SINCE}\"\n")
}

/// A manifest with a program, then `extra`.
fn with_run(extra: &str) -> String {
    format!("id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nprotocol = 1\nrun = [\"sh\", \"run.sh\"]\n{extra}")
}

/// A manifest with no program, then `extra`.
fn data_only(extra: &str) -> String {
    format!("id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nprotocol = 1\n{extra}")
}

fn parsed(raw: &str) -> PluginManifest {
    parse_manifest(raw, "demo").unwrap_or_else(|why| panic!("{raw:?}: {why}"))
}

fn refused(raw: &str) -> String {
    parse_manifest(raw, "demo").expect_err(raw)
}

/// A manifest with one scene whose head is `head` (its `id`, `name` and the rest) and whose layers are `layers`.
fn scene_of(head: &str, layers: &str) -> String {
    with_run(&format!("{}[[backgrounds]]\n{head}\n{layers}", engines()))
}

const HEAD: &str = "id = \"a\"\nname = \"A\"";

// ---- what a manifest says -------------------------------------------------------------------------------

#[test]
fn a_manifest_with_scenes_is_read_layer_by_layer_in_the_order_it_was_written() {
    let manifest = parsed(&with_run(&format!("{}{DAWN}", engines())));
    assert_eq!(manifest.backgrounds.len(), 1);
    let scene = &manifest.backgrounds[0];
    assert_eq!((scene.id.as_str(), scene.name.as_str()), ("dawn", "Forest dawn"));
    assert_eq!(scene.parallax, PluginParallax { x: 12.0, y: 6.0 });
    assert_eq!(scene.reduced_motion, ReducedMotion::Off);
    let layers: Vec<(&str, f32)> = scene.layers.iter().map(|layer| (layer.picture.as_str(), layer.depth)).collect();
    assert_eq!(layers, [("scenes/dawn/sky.png", 0.0), ("scenes/dawn/trees.webp", 1.5)], "from the back to the front, as written");
    assert!(manifest.unknown.is_empty(), "the table is one that this build knows: {:?}", manifest.unknown);
    assert!(!manifest.is_data_only(), "it has a program as well");
}

#[test]
fn a_scene_that_says_only_what_it_must_stands_still_and_does_not_follow_the_pointer() {
    let manifest = parsed(&scene_of(HEAD, LAYER));
    let scene = &manifest.backgrounds[0];
    assert_eq!(scene.parallax, PluginParallax::default(), "no parallax is none");
    assert_eq!(scene.reduced_motion, ReducedMotion::Still, "a window that asks for less motion gets the layers at rest");
    assert_eq!(scene.layers[0].depth, 0.0);
}

#[test]
fn scenes_written_as_an_array_of_inline_tables_are_read_the_same() {
    let inline = "backgrounds = [{ id = \"dawn\", name = \"Forest dawn\", parallax = { x = 12, y = 6 }, reduced_motion = \"off\", layers = [{ picture = \"scenes/dawn/sky.png\", depth = 0 }, { picture = \"scenes/dawn/trees.webp\", depth = 1.5 }] }]\n";
    let array = parsed(&with_run(&format!("{inline}{}", engines())));
    let tables = parsed(&with_run(&format!("{}{DAWN}", engines())));
    assert_eq!(array.backgrounds, tables.backgrounds);
    // Both are the scene that was written: two manifests that read as no scene at all are the same too.
    assert_eq!(array.backgrounds.len(), 1, "the scene is read");
    assert_eq!(array.backgrounds[0].layers.len(), 2, "with both of its layers");
}

#[test]
fn a_wrong_kind_of_value_or_a_missing_one_is_refused_with_the_line_of_the_word() {
    let said = refused(&scene_of("id = \"a\"\nname = \"A\"\nreduced_motion = \"sometimes\"", LAYER));
    assert!(said.starts_with("line 11:") && said.contains("sometimes") && said.contains("still"), "{said}");
    let said = refused(&scene_of("name = \"A\"", LAYER));
    assert!(said.contains("missing field `id`"), "{said}");
    let said = refused(&scene_of(HEAD, "[[backgrounds.layers]]\ndepth = 1\n"));
    assert!(said.contains("missing field `picture`"), "{said}");
    let said = refused(&scene_of(HEAD, "[[backgrounds.layers]]\npicture = \"a.png\"\ndepth = \"deep\"\n"));
    assert!(said.contains("depth") || said.contains("deep"), "{said}");
}

// ---- a plugin that is data only -------------------------------------------------------------------------

#[test]
fn a_plugin_with_no_run_is_data_only_when_it_gives_scenes_and_holds_nothing_a_program_would_answer() {
    let manifest = parsed(&data_only(&format!("{}{DAWN}", engines())));
    assert!(manifest.run.is_empty() && manifest.is_data_only());
    assert_eq!(manifest.backgrounds.len(), 1);
    // Words that ask nothing of a program stay allowed.
    let words = data_only(&format!("description = \"Scenes\"\ncapabilities = [\"ui.scenes\"]\n{}{DAWN}", engines()));
    assert!(parse_manifest(&words, "demo").is_ok(), "{:?}", parse_manifest(&words, "demo"));
}

#[test]
fn no_run_and_no_scene_is_refused_in_the_words_it_always_was() {
    assert_eq!(refused(&data_only("")), "line 1: `run` must be a non-empty argv list with no `..` path traversal");
    assert!(refused(&data_only(&engines())).contains("`run` must be a non-empty argv list"), "a table with no scene in it is no scene");
    assert!(refused(&data_only("run = []\n")).contains("`run` must be a non-empty argv list"), "an empty list is no program");
}

#[test]
fn a_plugin_with_no_run_that_also_holds_what_a_program_answers_is_refused_in_words_that_name_it() {
    // (the key, the line at the top of the file, the table below it)
    let held: [(&str, &str, &str); 12] = [
        ("build", "build = [\"make\"]\n", ""),
        ("checks_turns", "checks_turns = true\n", ""),
        ("commands", "", "[[commands]]\nid = \"go\"\ntitle = \"Go\"\n"),
        ("rail", "", "[[rail]]\nid = \"chip\"\ntitle = \"Chip\"\n"),
        ("panels", "", "[[panels]]\nid = \"p\"\ntitle = \"P\"\n"),
        ("fences", "", "[[fences]]\nlang = \"demo\"\n"),
        ("settings", "", "[[settings]]\nkey = \"team\"\nkind = \"text\"\ntitle = \"Team\"\ndefault = \"ENG\"\n"),
        ("pane_actions", "", "[[pane_actions]]\nid = \"a\"\ntitle = \"A\"\nicon = \"play\"\n"),
        ("composer_actions", "", "[[composer_actions]]\nid = \"a\"\ntitle = \"A\"\nicon = \"play\"\n"),
        ("openers", "", "[[openers]]\nid = \"o\"\ntitle = \"O\"\nglob = [\"*.db\"]\n"),
        ("tools", "", "[[tools]]\nname = \"t\"\n"),
        ("cli", "", "[[cli]]\nname = \"c\"\n"),
    ];
    for (key, top, table) in held {
        let said = refused(&data_only(&format!("{top}{}{table}{DAWN}", engines())));
        assert!(said.contains(&format!("a plugin with no `run` is data only, and `{key}` would need a program")), "{key}: {said}");
        // The same file with a program is read: the rule is about having none.
        assert!(parse_manifest(&with_run(&format!("{top}{}{table}{DAWN}", engines())), "demo").is_ok(), "{key}");
    }
    let two = refused(&data_only(&format!("checks_turns = true\n{}[[rail]]\nid = \"chip\"\ntitle = \"Chip\"\n{DAWN}", engines())));
    assert!(two.contains("`checks_turns`, `rail`") || two.contains("`rail`, `checks_turns`"), "every one is named: {two}");
}

// ---- an older Cursio refuses through engines.cursio -----------------------------------------------------

#[test]
fn an_older_cursio_refuses_a_plugin_that_gives_scenes_by_the_lowest_build_it_names() {
    let dir = Scratch::new("backgrounds-engines");
    dir.create();
    assert!(crate::update_version::is_version(BACKGROUNDS_SINCE), "the build that first reads scenes is a version");
    for raw in [with_run(&format!("{}{DAWN}", engines())), data_only(&format!("{}{DAWN}", engines()))] {
        let manifest = parsed(&raw);
        assert_eq!(manifest.engines.cursio.as_deref(), Some(BACKGROUNDS_SINCE), "every manifest with scenes that this build reads names the build that reads them");
        let words = turn_on_refusal(&manifest, &dir, "0.1.0-alpha.4").expect("the build before scenes refuses the plugin");
        assert_eq!(words, format!("plugin `demo` needs Cursio {BACKGROUNDS_SINCE} or newer, and this is Cursio 0.1.0-alpha.4: update Cursio, then turn it on"));
        assert_eq!(turn_on_refusal(&manifest, &dir, BACKGROUNDS_SINCE), None, "the build that reads them takes it");
        assert_eq!(turn_on_refusal(&manifest, &dir, "0.1.0"), None, "and so does a later one");
    }
}

#[test]
fn a_manifest_that_has_scenes_and_does_not_name_the_build_that_reads_them_is_refused_here_in_words() {
    let wants = format!("`[[backgrounds]]` needs `engines.cursio = \"{BACKGROUNDS_SINCE}\"` or newer");
    for (engines, named) in [("", None), ("[engines]\ncursio = \"0.1.0-alpha.4\"\n", Some("0.1.0-alpha.4")), ("[engines]\ncursio = \"0.0.1\"\n", Some("0.0.1"))] {
        let said = refused(&with_run(&format!("{engines}{DAWN}")));
        assert!(said.contains(&wants), "{engines:?}: {said}");
        assert_eq!(said.contains("it names"), named.is_some(), "a manifest that names a build says which: {said}");
        if let Some(named) = named {
            assert!(said.contains(named), "{said}");
        }
    }
    // The line is where the scenes begin: the sixth, after the five lines of a manifest with a program.
    assert!(refused(&with_run(DAWN)).starts_with("line 6:"));
    for newer in [BACKGROUNDS_SINCE, "0.1.0-alpha.6", "0.1.0", "0.2.0"] {
        parsed(&with_run(&format!("[engines]\ncursio = \"{newer}\"\n{DAWN}")));
    }
}

#[test]
fn a_manifest_with_no_scene_is_asked_nothing_of_the_build_it_names() {
    parsed(&with_run(""));
    parsed(&with_run("[engines]\ncursio = \"0.1.0-alpha.1\"\n"));
}

// ---- limits ---------------------------------------------------------------------------------------------

#[test]
fn a_scene_is_held_to_its_limits_in_words_that_say_which() {
    let id = |text: &str| format!("id = \"{text}\"\nname = \"A\"");
    let name = |text: &str| format!("id = \"a\"\nname = \"{text}\"");
    let many_layers = LAYER.repeat(MAX_BACKGROUND_LAYERS + 1);
    let too_many = format!("background `a` has {} layers (at most {MAX_BACKGROUND_LAYERS} allowed)", MAX_BACKGROUND_LAYERS + 1);
    let cases: Vec<(String, String, &str)> = vec![
        (id("A"), LAYER.to_string(), "background id `A` must be lower-case letters"),
        (id(""), LAYER.to_string(), "background id `` must be lower-case letters"),
        (id("a b"), LAYER.to_string(), "background id `a b` must be lower-case letters"),
        (id("a/b"), LAYER.to_string(), "background id `a/b` must be lower-case letters"),
        (id(&"a".repeat(41)), LAYER.to_string(), "must be lower-case letters"),
        (name(""), LAYER.to_string(), "needs a name of 1 to 32 letters"),
        (name("   "), LAYER.to_string(), "needs a name of 1 to 32 letters"),
        (name(&"n".repeat(33)), LAYER.to_string(), "needs a name of 1 to 32 letters"),
        (name("a\\nb"), LAYER.to_string(), "needs a name of 1 to 32 letters"),
        (name("a\\u202eb"), LAYER.to_string(), "needs a name of 1 to 32 letters"),
        (HEAD.to_string(), String::new(), "background `a` has no layers"),
        (HEAD.to_string(), many_layers, &too_many),
    ];
    for (head, layers, wanted) in cases {
        let said = refused(&scene_of(&head, &layers));
        assert!(said.starts_with("line ") && said.contains(wanted), "{head:?}: {said}");
    }
    parsed(&scene_of(&name(&"n".repeat(32)), LAYER));
    parsed(&scene_of(&name("  padded  "), LAYER));
    parsed(&scene_of(HEAD, &LAYER.repeat(MAX_BACKGROUND_LAYERS)));
    parsed(&scene_of(&id(&"a".repeat(40)), LAYER));
}

#[test]
fn a_manifest_has_no_more_scenes_than_the_host_reads_and_each_has_its_own_id() {
    let scenes = |count: usize| with_run(&format!("{}{}", engines(), (0..count).map(|n| format!("[[backgrounds]]\nid = \"s{n}\"\nname = \"S\"\n{LAYER}")).collect::<String>()));
    assert_eq!(parsed(&scenes(MAX_BACKGROUNDS)).backgrounds.len(), MAX_BACKGROUNDS);
    let said = refused(&scenes(MAX_BACKGROUNDS + 1));
    // MENDED to the new fact: the most scenes a plugin may declare went from sixteen to thirty-two and then to sixty-four, for Open Scenes has thirty-eight; the line names the number that the host reads.
    assert!(said.contains(&format!("plugin declares {} backgrounds (at most {MAX_BACKGROUNDS} allowed)", MAX_BACKGROUNDS + 1)), "{said}");
    let twice = with_run(&format!("{}[[backgrounds]]\n{HEAD}\n{LAYER}[[backgrounds]]\n{HEAD}\n{LAYER}", engines()));
    let said = refused(&twice);
    assert!(said.contains("duplicate background id `a`") && said.starts_with("line 13:"), "the line of the second: {said}");
}

#[test]
fn the_path_of_a_picture_stays_below_the_plugins_folder_and_names_a_picture() {
    let bad: [(String, &str); 15] = [
        ("/etc/sky.png".to_string(), "must lie inside the plugin's folder"),
        ("../sky.png".to_string(), "must not use `.` or `..`"),
        ("a/../sky.png".to_string(), "must not use `.` or `..`"),
        ("./sky.png".to_string(), "must not use `.` or `..`"),
        ("a//sky.png".to_string(), "has an empty part"),
        ("a/sky.png/".to_string(), "has an empty part"),
        ("a\\sky.png".to_string(), "has a character that a path in a manifest does not"),
        ("C:sky.png".to_string(), "has a character that a path in a manifest does not"),
        ("a\tsky.png".to_string(), "has a character that a path in a manifest does not"),
        ("a\u{202e}sky.png".to_string(), "has a character that a path in a manifest does not"),
        ("sky.gif".to_string(), "must be a PNG, JPEG or WebP picture"),
        ("sky".to_string(), "must be a PNG, JPEG or WebP picture"),
        ("sky.png.txt".to_string(), "must be a PNG, JPEG or WebP picture"),
        // A file whose whole name is the ending has no ending: it is a hidden file, not a picture.
        ("a/.png".to_string(), "must be a PNG, JPEG or WebP picture"),
        (format!("{}.png", "a".repeat(MAX_PICTURE_PATH - 3)), "is too long"),
    ];
    for (path, wanted) in &bad {
        let said = refused(&scene_of(HEAD, &format!("[[backgrounds.layers]]\npicture = '{path}'\n")));
        assert!(said.starts_with("line ") && said.contains("picture `") && said.contains(wanted), "{path:?}: {said}");
    }
    // No picture at all is a layer that only carries others (a part of a scene made of parts) and then it must move; with no table it is no layer.
    let said = refused(&scene_of(HEAD, "[[backgrounds.layers]]\npicture = ''\n"));
    assert!(said.starts_with("line ") && said.contains("has no picture") && said.contains("needs a table of motion"), "{said}");
    for good in ["a.png", "scenes/dawn/sky.PNG", "x/y.z/w.jpeg", "a b/c d.webp", "ü.jpg", "deep/er/and/er/still.JPG"] {
        let manifest = parsed(&scene_of(HEAD, &format!("[[backgrounds.layers]]\npicture = '{good}'\n")));
        assert_eq!(manifest.backgrounds[0].layers[0].picture, good);
    }
}

#[test]
fn a_depth_and_a_parallax_stay_inside_their_ranges_and_are_numbers() {
    let layer = |depth: &str| format!("[[backgrounds.layers]]\npicture = \"a.png\"\ndepth = {depth}\n");
    for (depth, wanted) in [("-1", "depth -1 must be from 0 to 8"), ("8.5", "depth 8.5 must be from 0 to 8"), ("9", "depth 9 must be from 0 to 8")] {
        let said = refused(&scene_of(HEAD, &layer(depth)));
        assert!(said.contains(wanted), "{depth}: {said}");
    }
    for depth in ["0", "0.0", "3.25", "8", "8.0"] {
        parsed(&scene_of(HEAD, &layer(depth)));
    }
    for depth in ["nan", "inf", "-inf", "+inf"] {
        assert!(parse_manifest(&scene_of(HEAD, &layer(depth)), "demo").is_err(), "{depth} is no depth");
    }
    let head = |parallax: &str| format!("{HEAD}\nparallax = {parallax}");
    for (parallax, wanted) in [("{ x = 41, y = 0 }", "parallax x 41 must be from -40 to 40"), ("{ x = 0, y = -40.5 }", "parallax y -40.5 must be from -40 to 40")] {
        let said = refused(&scene_of(&head(parallax), LAYER));
        assert!(said.contains(wanted), "{parallax}: {said}");
    }
    parsed(&scene_of(&head("{ x = 40, y = -40 }"), LAYER));
    parsed(&scene_of(&head("{ y = 5 }"), LAYER));
    for parallax in ["{ x = nan }", "{ y = inf }", "5", "\"wide\""] {
        assert!(parse_manifest(&scene_of(&head(parallax), LAYER), "demo").is_err(), "{parallax} is no parallax");
    }
}

// ---- the engine never starts a program for data ---------------------------------------------------------

#[test]
fn a_plugin_that_is_only_data_is_on_the_moment_it_is_enabled_and_approved_and_no_program_is_started() {
    let dir = Scratch::new("backgrounds-engine");
    dir.create();
    let t0 = Instant::now();
    let manifest = parsed(&data_only(&format!("{}{DAWN}", engines())));
    let disc = DiscoveredPlugin { id: "demo".to_string(), dir: dir.to_path_buf(), manifest_sha256: Some("sha1".to_string()), run_sha256: None, manifest: Ok(manifest) };
    let mut approvals = ApprovalStore::default();
    approvals.approve("demo", "sha1", "cli", 1);
    let mut engine = Engine::new(Budgets::default(), dir.to_path_buf(), None, false);
    let starts = |effects: &[EngineEffect]| effects.iter().any(|effect| matches!(effect, EngineEffect::Spawn { .. } | EngineEffect::BuildAndStart { .. }));

    let enabled = HashSet::from(["demo".to_string()]);
    let effects = engine.sync(vec![disc.clone()], &enabled, &approvals, &BTreeMap::new(), t0);
    assert!(!starts(&effects), "a program was started for a plugin that has none");
    assert_eq!(engine.slots["demo"].status, PluginStatus::Running, "it is on");
    assert_eq!(engine.slots["demo"].run_id, None, "with no process behind it");

    let effects = engine.reload("demo", disc.clone(), &approvals, t0 + Duration::from_secs(1)).expect("a reload of a plugin that is on");
    assert!(!starts(&effects), "nor by a reload");
    assert_eq!(engine.slots["demo"].status, PluginStatus::Running);
    assert!(engine.tick(t0 + Duration::from_secs(60)).is_empty(), "nothing to supervise: no restart, no deadline");

    let off = engine.sync(vec![disc.clone()], &HashSet::new(), &approvals, &BTreeMap::new(), t0 + Duration::from_secs(2));
    assert!(!starts(&off));
    assert_eq!(engine.slots["demo"].status, PluginStatus::Off, "turned off, it is off");
    let unapproved = engine.sync(vec![disc], &enabled, &ApprovalStore::default(), &BTreeMap::new(), t0 + Duration::from_secs(3));
    assert!(!starts(&unapproved));
    assert_eq!(engine.slots["demo"].status, PluginStatus::NeedsApproval, "and one that is not approved asks for it as any plugin does");
}

/// The lines of a manifest are counted for a refusal and for nothing else: a scene made of parts has hundreds of layers, a manifest of hundreds of kilobytes, and a count up to each layer before anything was
/// wrong was most of the seconds that the window took to start. So a manifest of the size that ships is read whole, and the one refusal in it still names the line of the layer that is wrong.
#[test]
fn a_manifest_of_many_scenes_of_many_layers_is_read_whole_and_a_refusal_in_it_names_the_line_of_the_layer() {
    let mut scenes = String::new();
    for scene in 0..MAX_BACKGROUNDS {
        scenes.push_str(&format!("[[backgrounds]]\nid = \"s{scene}\"\nname = \"Scene {scene}\"\n"));
        for layer in 0..MAX_BACKGROUND_LAYERS - 1 {
            scenes.push_str(&format!("[[backgrounds.layers]]\npicture = \"img/s{scene}-{layer}.png\"\n"));
        }
    }
    let good = data_only(&format!("{}{scenes}", engines()));
    let manifest = parsed(&good);
    assert_eq!(manifest.backgrounds.len(), MAX_BACKGROUNDS);
    assert!(manifest.backgrounds.iter().all(|scene| scene.layers.len() == MAX_BACKGROUND_LAYERS - 1));

    let bad = format!("{good}[[backgrounds.layers]]\npicture = \"../x.png\"\n");
    let line = good.matches('\n').count() + 2;
    let said = refused(&bad);
    assert!(said.starts_with(&format!("line {line}: ")), "the layer is on line {line}: {said}");
}

/// A refusal about a scene names the line where that scene begins, however far down the manifest it is, and one about a setting that the window answers itself names the line of the setting: the line is
/// counted when the refusal is printed and from the place of its own scene, not from one that an earlier scene left, and a manifest that is right is not searched for lines at all.
#[test]
fn a_refusal_names_the_line_of_its_own_scene_and_of_its_setting_far_down_a_manifest_of_many_scenes() {
    let mut scenes = String::new();
    let mut began = Vec::new();
    for scene in 0..MAX_BACKGROUNDS {
        began.push(data_only(&format!("{}{scenes}", engines())).matches('\n').count() + 1);
        let id = if scene == 20 { 3 } else { scene };
        scenes.push_str(&format!("[[backgrounds]]\nid = \"s{id}\"\nname = \"Scene {scene}\"\n"));
        for layer in 0..MAX_BACKGROUND_LAYERS - 1 {
            scenes.push_str(&format!("[[backgrounds.layers]]\npicture = \"img/s{scene}-{layer}.png\"\n"));
        }
    }
    let said = refused(&data_only(&format!("{}{scenes}", engines())));
    let line = began[20];
    assert!(said.starts_with(&format!("line {line}: duplicate background id `s3`")), "the twenty-first scene begins on line {line}: {said}");

    let unique = scenes.replacen("id = \"s3\"\nname = \"Scene 20\"", "id = \"s20\"\nname = \"Scene 20\"", 1);
    let good = data_only(&format!("{}{unique}", engines()));
    assert_eq!(parsed(&good).backgrounds.len(), MAX_BACKGROUNDS, "with its own id the same manifest is read whole");

    let wrong = format!("{good}\n[[settings]]\nkey = \"motion\"\nkind = \"text\"\ntitle = \"Motion\"\ndefault = \"normal\"\n");
    let line = good.matches('\n').count() + 3;
    let said = refused(&wrong);
    assert!(said.starts_with(&format!("line {line}: setting `motion`")), "the setting is on line {line}: {said}");
}
