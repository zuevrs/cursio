//! A thing of the library that cannot be read is a row that says so and has the Remove of every row of the library: looked at first, done at Apply, and the page is drawn all the same.

use super::*;
use crate::settings_ui::customize::Stand;
use crate::settings_ui::window_tests::{click, drawn, said, settings_window};
use gpui_kit::TestAppContext;

fn broken_of_dir(kind: store::Kind, dir: &std::path::Path, problems: &[&str]) -> (Vec<(String, String)>, Vec<String>) {
    let mut broken = Vec::new();
    let rest = super::broken_of(kind, dir, problems.iter().map(|line| line.to_string()).collect(), &mut broken);
    (broken.into_iter().map(|row| (row.name, row.why)).collect(), rest)
}

#[test]
fn a_problem_of_a_folder_is_a_row_only_when_it_is_one_thing_that_the_library_could_hold() {
    let dir = std::path::Path::new("/lib/skills");
    let sep = std::path::MAIN_SEPARATOR;
    let line = |name: &str, why: &str| format!("{}{sep}{name}: {why}", dir.display());
    let (rows, rest) = broken_of_dir(
        store::Kind::Skill,
        dir,
        &[&line("hollow", "has no SKILL.md"), &line("Not A Name", "`Not A Name` must be lowercase letters, digits and hyphens (a-z, 0-9, -)"), "Claude Code: cannot be read"],
    );
    assert_eq!(rows, [("hollow".to_string(), "has no SKILL.md".to_string())]);
    assert_eq!(rest.len(), 2, "a name that the library cannot hold has no Remove to offer, and what is no folder of the library is trouble as it was: {rest:?}");
    // A prompt is a file with an ending that is not part of its name.
    let (rows, rest) = broken_of_dir(store::Kind::Prompt, std::path::Path::new("/lib/prompts"), &[&format!("/lib/prompts{sep}outer.md: is called inner inside, and outer outside")]);
    assert_eq!((rows.len(), rest.len()), (1, 0));
    assert_eq!(rows[0].0, "outer");
}

#[gpui_kit::test]
fn a_skill_folder_with_no_skill_file_is_a_row_that_can_be_taken_away_after_a_look(cx: &mut TestAppContext) {
    let stand = Stand::new("library-broken");
    stand.file("library/skills/hollow/notes.txt", "kept in the library by hand\n");
    stand.file("library/skills/fine/SKILL.md", "---\nname: fine\ndescription: Reads\n---\nSteps\n");
    let (_guard, handle, view) = settings_window(cx, Page::Customize, &Config::default());
    cx.background_executor.run_until_parked();
    let boxes = drawn(cx, handle);
    boxes.at("library-broken-skill-hollow");
    boxes.at("library-remove-skill-hollow");
    assert!(!boxes.has("library-broken-skill-fine"), "a skill that can be read is no broken row");
    let seen = said(cx, &view);
    assert!(seen.contains("library broken: skill hollow: "), "{seen}");
    assert!(seen.contains("library skill fine"), "the others are listed all the same: {seen}");

    // The press looks first and takes nothing away.
    click(cx, handle, "library-remove-skill-hollow");
    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(seen.contains("library preview: ") && seen.contains("(apply offered)"), "{seen}");
    // The path is said as a person reads a place (`install::shown`: with the backslashes of a PC and the name of its folder of temporary files, as it is on a Mac), and not as a path is written in a program.
    let hollow = crate::install::shown(&stand.home().join("library").join("skills").join("hollow"));
    assert!(seen.contains(&hollow), "the path that goes is said before it goes: {seen}");
    assert!(stand.home().join("library/skills/hollow/notes.txt").is_file(), "the look took nothing away");

    // Apply takes the folder away, and only it.
    click(cx, handle, "library-apply");
    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(!seen.contains("library broken: "), "{seen}");
    assert!(!stand.home().join("library/skills/hollow").exists());
    assert!(stand.home().join("library/skills/fine/SKILL.md").is_file(), "what can be read is not touched");
}
