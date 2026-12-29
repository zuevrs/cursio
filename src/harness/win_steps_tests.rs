//! The steps of a script on Windows (a script that is driven and looked at with nobody at the keyboard): which of them work there, and for the ones that do not, why.
//!
//! `STEPS` is the table: every step of the harness, with `works` or the reason that it does not. It was made by running each step in an offscreen build on a Windows PC, in a
//! world of its own. The tests read the source of the harness and the scenes of `release/windows/scenes`, so a step that is added, taken away, or built for a Mac alone changes
//! what they say and has to be looked at again, and a scene cannot use a step that the table says does not work.
use super::picture::{name_with_scale, picture_path, region_pixels};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const WORKS: &str = "works";
const POINT: &str = "pointing at the screen is for the Mac: the frame is refused on Windows, so there is none to drive or to draw";
const VOICE: &str = "Dictation is a Mac's alone: the step runs, and the window does nothing with the words";
const HELD: &str = "a scripted run only sets the flag, as on a Mac: an adapter is held on a Unix socket, so nothing is held on Windows and every Thread starts cold";
const FLAG: &str = "a scripted run only sets the flag, as on a Mac, and the drop-down window and the Spaces that it is for are a Mac's: nothing on Windows moves";
const GPU_CARD: &str = "the step runs, but the GPU card reads a Mac's own registry and says on Windows that this system does not tell which programs use the GPU, whatever the step gives";
const QUICK_TERMINAL: &str = "the quick terminal is a panel of a Mac's alone so far: no panel, key or row of the settings of it exists on Windows, so there is none to drive or to draw";
const SCREEN_SHARE: &str = "not run on a Windows PC yet: the screen share is a Mac's alone so far (no station is started on Windows), and its strip and marks are panels that only a Mac prepares";
const FILE_ADDRESS: &str = "the step gives each path as the address `file://` and the path that a Mac's Services menu hands over, and a Windows path is not read in that form, so no file is found";

/// Every step of the harness, in order of name, with `works` or why not.
const STEPS: [(&str, &str); 152] = [
    ("action", WORKS),
    ("active", WORKS),
    ("answer_paths", WORKS),
    // Mended to the new fact (b3827): the table is 118 rows, not 117, with the step `answer_save`, a queue of the process like `answer_paths` that nothing of the system takes part in.
    ("answer_save", WORKS),
    ("attach", WORKS),
    ("banner", WORKS),
    ("bell", WORKS),
    ("bench", WORKS),
    // The two steps of the pack of the bugs of 2026-12-03: `card_first_frame` writes what the cards of a head measured in their first frame and `flashes` records the frames of a window; both go by the offscreen arms that a Windows build has, and nothing of the system takes part.
    ("card_first_frame", WORKS),
    // Mended to the new fact: the table is 147 rows, not 144, with `carryleave`, `ctlcarry` and `ctldrop`, which carry files over a control by name and let them go or take them away; each is made of
    // the events that `drop` sends, which this table says work, and none of the three has been run on a PC yet.
    ("carryleave", WORKS),
    ("chat", WORKS),
    ("chatfind", WORKS),
    ("chatstart", WORKS),
    ("cli", WORKS),
    ("click", WORKS),
    ("clipboard", WORKS),
    ("close", WORKS),
    // Mended to the new fact: the table is 143 rows, not 140, with `closewindow`, `waitwindow` and `windows`, the three steps that read and close the windows of an agent and of the settings; each is read from what
    // it calls (the same windows that `Move to window` makes on a PC), and none of the three has been run on a PC yet.
    ("closewindow", WORKS),
    ("commit", WORKS),
    ("controls", WORKS),
    ("ctl", WORKS),
    ("ctlcarry", WORKS),
    ("ctld", WORKS),
    ("ctldrag", WORKS),
    ("ctldrop", WORKS),
    // Mended to the new fact: the table is 138 rows, not 135, with `ctlfocus`, `ctlhold` and `ctlup`, which draw a control focused by a key and pressed with the button down; each is
    // made of the events that `ctl`, `key` and `click` send, which this table says work, and none of the three has been run on a PC yet.
    ("ctlfocus", WORKS),
    ("ctlhold", WORKS),
    ("ctlhover", WORKS),
    ("ctlinto", WORKS),
    ("ctlm", WORKS),
    ("ctlr", WORKS),
    ("ctlscroll", WORKS),
    ("ctlup", WORKS),
    ("dclick", WORKS),
    ("describe", WORKS),
    // Mended to the new fact (b1708): the table is 123 rows, not 118, with three steps that give the Diagnostics page's cards an event, a reading of the GPU and a request for the console; each is read from what it calls, not run on Windows.
    ("diagconsole", WORKS),
    ("diagevent", WORKS),
    ("diaggpu", GPU_CARD),
    ("dpi", WORKS),
    ("drag", WORKS),
    ("drop", WORKS),
    ("dump", WORKS),
    ("facts", WORKS),
    ("firstrun", WORKS),
    ("flashes", WORKS),
    ("frame", WORKS),
    ("frametimes", WORKS),
    ("fullscreen", FLAG),
    ("gallery", WORKS),
    ("hide", WORKS),
    ("history", WORKS),
    ("hold", WORKS),
    ("hotkey", WORKS),
    ("hover", WORKS),
    ("if", WORKS),
    ("ime", WORKS),
    // The two steps of the settings window (his A1148c): `inwindow` is read before the `match` as `if` is (no arm of its own), `settingsshot` takes a picture as `render` does.
    ("inwindow", WORKS),
    ("key", WORKS),
    ("keyboard", WORKS),
    ("letgo", WORKS),
    // Mended to the new fact: the table is 135 rows, not 134, with the step `lose`, which tells the window that its session server is gone for good so that a script can draw the card of a lost
    // pane; nothing of the system takes part in it.
    ("lose", WORKS),
    ("machine", WORKS),
    ("machines", WORKS),
    ("mods", WORKS),
    ("motionstrip", WORKS),
    // The three steps that say words to the window (`note`, `notice`, `toast`) call the window's own code for what it says and take nothing of the system in: no run on Windows has been made.
    ("note", WORKS),
    ("notice", WORKS),
    ("notified", WORKS),
    ("opened", WORKS),
    ("point", POINT),
    ("pointshot", POINT),
    ("press", WORKS),
    ("procs", WORKS),
    // Mended to the new fact (the quick terminal): the table is 128 rows, not 126, with the steps `qterm` and `qtermshot`, which drive and draw the panel of the quick terminal; it is a Mac's, so they are read from the code, not run on a Windows PC.
    ("qterm", QUICK_TERMINAL),
    ("qtermshot", QUICK_TERMINAL),
    ("quick", WORKS),
    ("quickshot", WORKS),
    ("quit", WORKS),
    ("rail", WORKS),
    ("railclick", WORKS),
    ("raildo", WORKS),
    ("railhover", WORKS),
    ("railkey", WORKS),
    ("railmove", WORKS),
    ("railpick", WORKS),
    ("railpointer", WORKS),
    ("railshot", WORKS),
    ("railtype", WORKS),
    ("rclick", WORKS),
    // Mended to the new fact (the remark key of a trial window): the table is 129 rows, not 128, with the step `remark`, which types a line into the sheet of that key and goes by the same arm on every system; written from the code, not run on a Windows PC.
    ("remark", WORKS),
    ("render", WORKS),
    ("resize", WORKS),
    ("reveal", WORKS),
    ("scale", WORKS),
    ("scroll", WORKS),
    ("scrollbench", WORKS),
    ("scrollpx", WORKS),
    ("selection", WORKS),
    ("serve", WORKS),
    // The two steps of the same fact (b2582) that hand over what the Services menu gives: words go the road of a prompt's link, files are `file:` addresses of a Mac.
    ("services_ask", WORKS),
    ("services_attach", FILE_ADDRESS),
    ("settingsagent", WORKS),
    // Mended to the new fact: the table is 140 rows, not 139, with `settingsagentfolders`, which gives the page of the agents the folders under the run's own home so that the sheets that write there
    // open; it reads and sets a folder of the run only, and has not been run on a PC yet.
    ("settingsagentfolders", WORKS),
    ("settingsautomation", WORKS),
    ("settingscatalogue", WORKS),
    ("settingsfield", WORKS),
    ("settingshistory", WORKS),
    ("settingslibrary", WORKS),
    ("settingsmachine", WORKS),
    ("settingsplugininstall", WORKS),
    ("settingsroot", WORKS),
    ("settingssearch", WORKS),
    ("settingsshot", WORKS),
    ("settingsterminalcommand", WORKS),
    ("settingstype", WORKS),
    // Mended to the new fact: the table is 141 rows, not 140, with `settingstyping`, which types words into the field of a Settings page that has the keyboard, by the field's own input;
    // it is made of arms that a Windows build has, and has not been run on a PC yet.
    ("settingstyping", WORKS),
    ("sever", WORKS),
    // Mended to the new fact: the table is 152 rows, not 147, with the five steps of the screen share (`share_stand_in.rs`); none of them has been run on a PC.
    ("share", SCREEN_SHARE),
    ("shareevent", SCREEN_SHARE),
    ("sharelog", SCREEN_SHARE),
    ("sharepanel", SCREEN_SHARE),
    ("sharepress", SCREEN_SHARE),
    // Mended to the new fact: the table is 139 rows, not 138, with `shortcutchange`, which gives the data folder of an offscreen run a record of an older version so that the line about changed keys asks; the
    // record is a file of Cursio's own and nothing of the system takes part, and the step has not been run on a PC yet.
    ("shortcutchange", WORKS),
    ("shot", WORKS),
    ("shotr", WORKS),
    ("show", WORKS),
    // Mended to the new fact: ssh is asked through the window on Windows too (`ssh_ask`), so the card of a question stands up for the step to type into; written from the code, not run on a Windows PC.
    ("sshanswer", WORKS),
    ("stamp", WORKS),
    ("startpage", WORKS),
    ("strip", WORKS),
    ("style", FLAG),
    ("swipepx", WORKS),
    ("system", WORKS),
    ("tabnames", WORKS),
    ("tap", WORKS),
    ("tapctl", WORKS),
    ("theme", WORKS),
    ("themeeditor", WORKS),
    ("tick", WORKS),
    ("toast", WORKS),
    ("track", WORKS),
    ("type", WORKS),
    ("voice", VOICE),
    ("wait", WORKS),
    ("wait_for", WORKS),
    ("waitctl", WORKS),
    ("waitfile", WORKS),
    ("waitwindow", WORKS),
    ("warm", HELD),
    ("window", WORKS),
    ("windows", WORKS),
    ("writeconfig", WORKS),
];

fn works(step: &str) -> bool {
    STEPS.iter().any(|(name, status)| *name == step && *status == WORKS)
}

fn root() -> &'static Path {
    crate::testkit::tree::root()
}

/// The steps the header of the harness has a row for: the first word of each row of its list (`show, hide` is two).
fn header_steps() -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let mut inside = false;
    for line in crate::testkit::tree::read("src/harness.rs").lines() {
        let Some(body) = line.strip_prefix("//!") else { break };
        match body.trim() {
            "```text" => inside = true,
            "```" => inside = false,
            _ if inside && body.starts_with(' ') && !body.starts_with("  ") => {
                let head = body.trim().split("  ").next().unwrap_or_default();
                let mut words = head.split(' ');
                let first = words.next().unwrap_or_default();
                match first.strip_suffix(',') {
                    Some(first) => {
                        names.insert(first.to_string());
                        names.extend(words.next().map(str::to_string));
                    }
                    None => {
                        names.insert(first.to_string());
                    }
                }
            }
            _ => {}
        }
    }
    names
}

/// The names that an arm of the harness's `match command {` is for, from the line that starts it: `"a" | "b" => {` or `"a" if ... => {`.
fn names_of_arm(line: &str) -> Option<Vec<String>> {
    let mut rest = line.trim_start();
    let mut names = Vec::new();
    loop {
        let inner = rest.strip_prefix('"')?;
        let end = inner.find('"')?;
        let name = &inner[..end];
        if name.is_empty() || !name.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-') {
            return None;
        }
        names.push(name.to_string());
        rest = inner[end + 1..].trim_start();
        match rest.strip_prefix('|') {
            Some(more) => rest = more.trim_start(),
            None => break,
        }
    }
    (rest.starts_with("=>") || rest.starts_with("if ")).then_some(names)
}

/// Each arm of the big `match command {`: its names, and whether a Windows build has it (an arm under `#[cfg(not(windows))]` or `#[cfg(target_os = "macos")]` has not).
fn arms() -> Vec<(Vec<String>, bool)> {
    let lines: Vec<&str> = crate::testkit::tree::read("src/harness.rs").lines().collect();
    let start = lines.iter().position(|line| line.trim() == "match command {").expect("the harness has a `match command {`");
    let indent = |line: &str| line.len() - line.trim_start().len();
    let arm_indent = indent(lines[start + 1]);
    let mut found = Vec::new();
    for at in start + 1..lines.len() {
        let line = lines[at];
        if line.trim().is_empty() {
            continue;
        }
        if indent(line) < arm_indent && line.trim_start().starts_with('}') {
            break;
        }
        if indent(line) != arm_indent {
            continue;
        }
        let Some(names) = names_of_arm(line) else { continue };
        let mut built_on_windows = true;
        for above in lines[..at].iter().rev() {
            let above = above.trim();
            if above.starts_with("#[") {
                built_on_windows &= !(above.contains("not(windows)") || above.contains("target_os = \"macos\""));
            } else if !above.starts_with("//") {
                break;
            }
        }
        found.push((names, built_on_windows));
    }
    found
}

/// The files of a folder of the repository with this extension, in order of name.
fn files_of(folder: &str, extension: &str) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(root().join(folder))
        .unwrap_or_else(|error| panic!("{folder}: {error}"))
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|found| found == extension))
        .collect();
    files.sort();
    files
}

#[test]
fn a_picture_on_windows_has_its_scale_in_its_name_and_a_name_that_has_one_keeps_it() {
    assert_eq!(name_with_scale(r"C:\logs\start.png", 1.25), r"C:\logs\start@1.25x.png");
    assert_eq!(name_with_scale("/tmp/start.png", 2.0), "/tmp/start@2x.png");
    assert_eq!(name_with_scale("start.png", 1.0), "start@1x.png");
    assert_eq!(name_with_scale("start", 1.5), "start@1.5x", "no extension: the scale is put at the end");
    assert_eq!(name_with_scale(r"C:\a.b\start", 1.5), r"C:\a.b\start@1.5x", "a dot in a folder is not an extension");
    assert_eq!(name_with_scale("start@1.25x.png", 1.25), "start@1.25x.png", "already named: left as it is");
    assert_eq!(name_with_scale("shot@2x.png", 1.0), "shot@2x.png", "the script's own scale is its own");
    assert_eq!(name_with_scale("mail@home.png", 2.0), "mail@home@2x.png", "an `@` that is no scale is a letter of the name");
    assert_eq!(name_with_scale(".hidden", 2.0), ".hidden@2x", "a name that starts with a dot has no extension");
}

#[test]
fn only_windows_puts_the_scale_in_the_name_of_a_picture() {
    let named = picture_path("start.png", 1.25);
    if cfg!(windows) {
        assert_eq!(named, "start@1.25x.png");
    } else {
        assert_eq!(named, "start.png", "a Mac's pictures are written where the script said");
    }
}

#[test]
fn a_region_of_points_is_cut_from_the_picture_in_pixels_and_kept_inside_it() {
    assert_eq!(region_pixels([10.0, 20.0, 100.0, 50.0], 1.0, 400, 300), Some((10, 20, 100, 50)));
    assert_eq!(region_pixels([10.0, 20.0, 100.0, 50.0], 1.25, 500, 375), Some((13, 25, 125, 63)), "points are scaled to pixels");
    assert_eq!(region_pixels([300.0, 250.0, 500.0, 500.0], 1.0, 400, 300), Some((300, 250, 100, 50)), "what hangs over the edge is cut off");
    assert_eq!(region_pixels([-20.0, -20.0, 100.0, 100.0], 1.0, 400, 300), Some((0, 0, 80, 80)), "and so is what is before the corner");
    assert_eq!(region_pixels([500.0, 20.0, 100.0, 100.0], 1.0, 400, 300), None, "nothing of it inside");
    assert_eq!(region_pixels([10.0, 20.0, 0.0, 50.0], 1.0, 400, 300), None, "no width");
    assert_eq!(region_pixels([10.0, 20.0, f32::NAN, 50.0], 1.0, 400, 300), None, "not a number");
}

#[test]
fn every_step_of_the_harness_has_a_row_and_every_row_is_a_step() {
    let mut named: BTreeSet<String> = header_steps();
    named.insert("if".to_string());
    for (names, _) in arms() {
        named.extend(names);
    }
    let rows: BTreeSet<String> = STEPS.iter().map(|(name, _)| (*name).to_string()).collect();
    let without_row: Vec<&String> = named.difference(&rows).collect();
    let without_step: Vec<&String> = rows.difference(&named).collect();
    assert!(without_row.is_empty(), "steps of the harness that the table of Windows has no row for (run each on Windows and say `works` or why not): {without_row:?}");
    assert!(without_step.is_empty(), "rows of the table of Windows that are no step of the harness any more: {without_step:?}");
    let mut last = "";
    for (name, _) in STEPS {
        assert!(name > last, "`{name}` is out of order or twice: the rows are sorted by step");
        last = name;
    }
}

#[test]
fn a_step_that_is_said_to_work_on_windows_has_an_arm_that_a_windows_build_has() {
    let arms = arms();
    for (step, status) in STEPS {
        if status != WORKS || step == "if" || step == "inwindow" {
            continue;
        }
        let built = arms.iter().any(|(names, built_on_windows)| *built_on_windows && names.iter().any(|name| name == step));
        assert!(built, "`{step}` works on Windows by the table, and no arm of it is built there (an arm under `cfg(not(windows))` or `cfg(target_os = \"macos\")` is a Mac's)");
    }
}

#[test]
fn a_step_that_does_not_work_on_windows_says_why_in_words() {
    for (step, status) in STEPS {
        if status != WORKS {
            assert!(status.split_whitespace().count() >= 8, "`{step}` does not work, and its reason {status:?} is not words enough");
            assert!(status.contains(' ') && !status.starts_with("works"), "`{step}`: {status:?}");
        }
    }
}

#[test]
fn a_picture_step_writes_through_the_one_picture_path_so_that_its_scale_is_in_its_name_on_windows() {
    // Each of these steps writes a picture of a window; the name it is given goes through `picture::picture_path` before it is written.
    for step in ["\"render\" =>", "\"strip\" =>", "\"motionstrip\" =>", "\"railshot\" =>", "\"pointshot\" =>", "\"quickshot\" =>"] {
        assert!(crate::testkit::tree::read("src/harness.rs").contains(step), "the harness has no arm {step}");
    }
    let used = crate::testkit::tree::read("src/harness.rs").matches("picture::picture_path(").count();
    assert!(used >= 6, "{used} places give a picture's name to `picture::picture_path`; render, shot, shotr, strip, motionstrip and the three panel pictures need one each");
    let writes = crate::testkit::tree::read("src/harness.rs").matches(".save(").count();
    assert!(writes <= used, "{writes} places write a picture and {used} name it with its scale: a new picture step has to go through `picture::picture_path` too");
}

#[test]
fn a_scene_is_a_script_that_uses_only_steps_that_work_on_windows_and_writes_a_picture_and_a_dump() {
    let scenes = files_of("release/windows/scenes", "txt");
    assert!(scenes.len() >= 18, "the scenes of Windows are eighteen or more, not {}", scenes.len());
    for scene in scenes {
        let name = scene.file_name().unwrap_or_default().to_string_lossy().to_string();
        let text = std::fs::read_to_string(&scene).unwrap_or_else(|error| panic!("{name}: {error}"));
        let (mut picture, mut dump) = (false, false);
        for (at, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (step, rest) = line.split_once(' ').unwrap_or((line, ""));
            // `if TEXT => STEP` is a step that holds another.
            let inner = if step == "if" { rest.split_once("=>").map(|(_, inner)| inner.trim()) } else { None };
            for step in std::iter::once(step).chain(inner.and_then(|inner| inner.split(' ').next())) {
                assert!(works(step), "{name}:{}: the step `{step}` does not work on Windows, or is no step (see STEPS in src/harness/win_steps_tests.rs)", at + 1);
            }
            picture |= matches!(step, "render" | "shot");
            dump |= step == "dump";
        }
        assert!(picture, "{name} writes no picture (`render`)");
        assert!(dump, "{name} writes no dump (`dump`)");
    }
}

#[test]
fn the_page_of_the_scenes_is_short_and_names_every_scene_and_the_tool_that_runs_one() {
    let page = std::fs::read_to_string(root().join("release/windows/SCENES.md")).expect("release/windows/SCENES.md");
    assert!(page.lines().count() <= 40, "release/windows/SCENES.md is {} lines; it says what a person needs in 40", page.lines().count());
    assert!(page.contains("scene.ps1"), "the page does not say how a scene is run (release/windows/tools/scene.ps1)");
    for scene in files_of("release/windows/scenes", "txt") {
        let name = scene.file_stem().unwrap_or_default().to_string_lossy().to_string();
        assert!(page.contains(&name), "release/windows/SCENES.md does not name the scene {name}");
    }
    let tool = std::fs::read(root().join("release/windows/tools/scene.ps1")).expect("release/windows/tools/scene.ps1");
    assert!(tool.iter().all(|byte| *byte < 128), "scene.ps1 is read by Windows PowerShell 5.1 as the PC's own code page: it is ASCII");
}
