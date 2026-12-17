//! b724: which files are an agent's own (`own_files`), the way a person or a hostile folder can say a path. The function takes its places and its
//! home as arguments, so none of these reads the real home of whoever runs the test.

use super::own_files::{Disk, Places, is_agents_own, owns_by_words, owns_in, places_under};
use std::path::{Path, PathBuf};

/// A home of its own for one test, and the places that the cards name under it.
fn world(name: &str) -> (PathBuf, Places) {
    let home = crate::testkit::scratch::fresh(name);
    let places = Places::new(places_under(&home), &home);
    (home, places)
}

fn owns(places: &Places, home: &Path, path: &str, cwd: &str) -> bool {
    owns_in(path, cwd, home, places, &mut Disk::default())
}

fn text(path: PathBuf) -> String {
    path.to_string_lossy().into_owned()
}

#[test]
fn a_plan_that_claude_writes_is_its_own_and_so_is_a_file_in_every_card_home() {
    let (home, places) = world("own-plan");
    assert!(owns(&places, &home, &text(home.join(".claude/plans/quiet-fox.md")), ""));
    assert!(owns(&places, &home, "~/.claude/plans/quiet-fox.md", ""), "the way an agent says a home folder");
    for id in crate::vendors::all() {
        let card = id.spec();
        let file = text(card.default_home_in(&home).join("notes/today.md"));
        assert!(owns(&places, &home, &file, ""), "{}: {file}", card.key);
        for rel in card.own_places {
            assert!(owns(&places, &home, &text(home.join(rel).join("data.json")), ""), "{}: {rel}", card.key);
        }
    }
}

#[test]
fn opencode_keeps_its_sessions_in_a_data_folder_that_its_card_names() {
    let (home, places) = world("own-opencode");
    assert!(owns(&places, &home, &text(home.join(".local/share/opencode/storage/session.json")), ""));
    assert!(owns(&places, &home, &text(home.join(".config/opencode/opencode.json")), ""));
    assert!(!owns(&places, &home, &text(home.join(".local/share/other/x.json")), ""), "another program's data is not its");
}

#[test]
fn what_is_the_persons_own_is_not() {
    let (home, places) = world("own-persons");
    for path in ["work/proj/src/main.rs", "notes.txt", ".claude-notes/today.md", ".claudette/x.md", ".config/other/x", "Documents/.claude"] {
        assert!(!owns(&places, &home, &text(home.join(path)), ""), "{path}");
    }
    assert!(!owns(&places, &home, "/etc/hosts", ""));
    assert!(!owns(&places, &home, "", ""), "no path is no file");
    assert!(!owns(&places, &home, "   ", ""));
    assert!(!owns(&places, &home, "a\0b/.claude/plans/x.md", &text(home.clone())), "a NUL is no path");
}

#[test]
fn a_dot_claude_folder_inside_the_persons_project_is_the_persons_own() {
    let (home, places) = world("own-project");
    let project = text(home.join("work/proj"));
    assert!(!owns(&places, &home, &format!("{project}/.claude/settings.json"), &project));
    assert!(!owns(&places, &home, ".claude/settings.json", &project), "the same, as the agent says it with the project as its folder");
    assert!(!owns(&places, &home, ".claude/commands/review.md", &project));
    assert!(!owns(&places, &home, "~/work/proj/.claude/commands/review.md", ""));
}

#[test]
fn dots_and_slashes_say_the_same_place() {
    let (home, places) = world("own-dots");
    let own = |path: String| owns(&places, &home, &path, "");
    assert!(own(format!("{}/work/../.claude/plans/x.md", home.display())), "`..` that leads in");
    assert!(!own(format!("{}/.claude/../work/x.md", home.display())), "`..` that leads out");
    assert!(own(format!("{}/./.claude/./plans/x.md", home.display())));
    assert!(own(format!("{}/.claude//plans//x.md", home.display())), "a double slash");
    assert!(own(format!("{}/.claude/plans/", home.display())), "a slash at the end");
    assert!(own(format!("{}/.claude/", home.display())), "the folder itself");
    assert!(own(format!("{}/.claude", home.display())));
    assert!(own(format!("{}/.claude/plans/../../.claude/plans/x.md", home.display())));
    assert!(!own(format!("{}/.claude/../../elsewhere/x.md", home.display())), "out of the home altogether");
    assert!(own("~/work/../.claude/x.md".to_string()));
    assert!(!own("~/.claude/../x.md".to_string()));
    assert!(!own("/../../.claude/plans/x.md".to_string()), "`..` above the root stays at the root");
}

#[test]
fn a_path_that_differs_in_case_is_the_same_on_macos_and_on_windows_only() {
    let (home, places) = world("own-case");
    let shouted = text(home.join(".CLAUDE/Plans/x.md"));
    let folds = cfg!(any(target_os = "macos", windows));
    assert_eq!(owns(&places, &home, &shouted, ""), folds, "a Mac and a Windows PC do not tell the two folders apart");
    assert_eq!(owns(&places, &home, "~/.Codex/sessions/x.jsonl", ""), folds);
    assert!(!owns(&places, &home, &text(home.join(".CLAUDE-notes/x.md")), ""), "whatever the case, whole folders only");
}

#[test]
fn a_relative_path_is_under_the_folder_of_the_thread() {
    let (home, places) = world("own-relative");
    let project = text(home.join("work/proj"));
    assert!(owns(&places, &home, "../../.claude/plans/x.md", &project), "up from the project and down into the agent's folder");
    assert!(!owns(&places, &home, "../notes.md", &project), "a file of the person's, beside the project");
    assert!(!owns(&places, &home, "plans/x.md", &text(home.join("work"))));
    assert!(owns(&places, &home, "../.claude/plans/x.md", "~/work"), "a folder that is said with `~`");
    assert!(!owns(&places, &home, ".claude/plans/x.md", ""), "no folder is known: nothing to put the path under");
    assert!(!owns(&places, &home, ".claude/plans/x.md", "work/proj"), "a folder that is itself relative gives nothing either");
    // A Thread that works INSIDE the folder of an agent (to mend its settings, say) has the files in that folder as its own work.
    let inside = text(home.join(".claude/projects/some-project"));
    assert!(!owns(&places, &home, "../../plans/x.md", &inside), "the folder of the agent is the project: its files are the person's");
    assert!(owns(&places, &home, "../../../.codex/x.md", &inside), "the folder of another agent is still its own");
}

#[test]
fn a_home_that_is_itself_the_project_makes_the_agents_folder_its_own_and_nothing_else() {
    let (home, places) = world("own-home-project");
    let cwd = text(home.clone());
    assert!(owns(&places, &home, ".claude/plans/x.md", &cwd));
    assert!(owns(&places, &home, ".codex/sessions/2026/x.jsonl", "~"));
    assert!(!owns(&places, &home, "notes.txt", &cwd), "the person's own file in the home is his");
    assert!(!owns(&places, &home, "~/notes.txt", &cwd));
    assert!(!owns(&places, &home, &text(home.join("notes.txt")), &cwd));
    assert!(!owns(&places, &home, "src/.claude/x.md", &cwd), "a `.claude` that is not in the home itself");
}

#[cfg(unix)]
#[test]
fn a_link_that_leads_into_the_home_of_an_agent_is_followed() {
    use std::os::unix::fs::symlink;
    let (home, places) = world("own-links");
    let plans = home.join(".claude/plans");
    std::fs::create_dir_all(&plans).unwrap();
    std::fs::write(plans.join("old.md"), "# plan\n").unwrap();
    let project = crate::testkit::scratch::fresh("own-links-project");
    symlink(&plans, project.join("plans-link")).unwrap();
    symlink(plans.join("old.md"), project.join("PLAN.md")).unwrap();
    symlink(plans.join("not-yet.md"), project.join("NEW.md")).unwrap();
    symlink(&project, project.join("loop")).unwrap();
    std::fs::create_dir_all(project.join("real")).unwrap();
    symlink(project.join("real"), project.join("real-link")).unwrap();
    let cwd = text(project.clone());
    assert!(owns(&places, &home, "plans-link/new.md", &cwd), "a folder that is a link into the plans, and a file that is not there yet");
    assert!(owns(&places, &home, &text(project.join("plans-link/old.md")), &cwd), "the same, said whole");
    assert!(owns(&places, &home, "PLAN.md", &cwd), "a file that is a link into them");
    assert!(owns(&places, &home, "NEW.md", &cwd), "a link whose target is not written yet");
    assert!(!owns(&places, &home, "real-link/x.md", &cwd), "a link that leads to the person's own folder");
    assert!(!owns(&places, &home, "loop/loop/loop/x.md", &cwd), "a link that leads round and round is nobody's");
    assert!(!owns(&places, &home, "src/main.rs", &cwd));
}

#[cfg(unix)]
#[test]
fn the_words_of_a_path_tell_an_agents_file_with_no_look_at_the_disk_and_a_link_on_its_way_is_left_to_the_look_that_may_wait() {
    use std::os::unix::fs::symlink;
    let (home, places) = world("own-words");
    let plans = home.join(".claude/plans");
    std::fs::create_dir_all(&plans).unwrap();
    let project = crate::testkit::scratch::fresh("own-words-project");
    symlink(&plans, project.join("plans-link")).unwrap();
    let (home_words, cwd) = (text(home.clone()), text(project.clone()));
    for (path, from) in [("~/.claude/plans/x.md", ""), (".claude/plans/x.md", home_words.as_str()), ("src/main.rs", cwd.as_str()), ("plans/x.md", cwd.as_str())] {
        assert_eq!(owns_by_words(path, from, &home, &places), owns(&places, &home, path, from), "{path} from `{from}`: where no link is on the way the words say all that the whole look says");
    }
    assert!(owns_by_words("~/.claude/plans/x.md", "", &home, &places), "and what they say is the agent's");
    assert!(owns(&places, &home, "plans-link/x.md", &cwd), "the whole look follows a folder that is a link into the plans");
    assert!(!owns_by_words("plans-link/x.md", &cwd, &home, &places), "the words alone do not: the disk is not asked");
}

#[cfg(unix)]
#[test]
fn a_home_that_is_itself_a_link_is_the_same_place_by_both_names() {
    use std::os::unix::fs::symlink;
    let home = crate::testkit::scratch::fresh("own-home-link");
    let dotfiles = home.join("dotfiles/claude");
    std::fs::create_dir_all(dotfiles.join("plans")).unwrap();
    symlink(&dotfiles, home.join(".claude")).unwrap();
    let places = Places::new(places_under(&home), &home);
    assert!(owns(&places, &home, &text(home.join(".claude/plans/x.md")), ""), "by the name that the agent says");
    assert!(owns(&places, &home, &text(dotfiles.join("plans/x.md")), ""), "by the name that the folder is in the dotfiles");
    assert!(!owns(&places, &home, &text(home.join("dotfiles/other/x.md")), ""));
}

#[cfg(unix)]
#[test]
fn a_link_that_leads_to_the_home_itself_makes_no_place() {
    use std::os::unix::fs::symlink;
    let home = crate::testkit::scratch::fresh("own-home-loop");
    symlink(&home, home.join(".claude")).unwrap();
    let places = Places::new(places_under(&home), &home);
    assert!(!owns(&places, &home, &text(home.join("notes.txt")), ""), "`~/.claude` that is a link to `~` must not make every file the agent's");
    assert!(!owns(&places, &home, &text(home.join("work/x.rs")), &text(home.clone())));
}

#[test]
fn a_place_that_would_hold_the_whole_home_is_dropped() {
    let home = crate::testkit::scratch::fresh("own-sane");
    let parent = home.parent().unwrap().to_path_buf();
    let wild = vec![PathBuf::from("/"), home.clone(), parent, PathBuf::new(), PathBuf::from(".claude"), home.join(".claude")];
    let places = Places::new(wild, &home);
    assert!(!owns(&places, &home, &text(home.join("notes.txt")), ""), "a `CLAUDE_CONFIG_DIR` that says the home is no place");
    assert!(!owns(&places, &home, "/etc/hosts", ""), "nor is `/`");
    assert!(!owns(&places, &home, ".claude/x.md", "work"), "a relative place is none");
    assert!(owns(&places, &home, &text(home.join(".claude/x.md")), ""), "the one that is a place stays");
}

#[test]
fn every_card_home_is_a_place_under_the_home_and_never_the_home() {
    let home = crate::testkit::scratch::fresh("own-cards");
    let places = places_under(&home);
    for id in crate::vendors::all() {
        let card = id.spec();
        assert!(!card.default_home_rel.is_empty(), "{}", card.key);
        assert!(places.contains(&card.default_home_in(&home)), "{}", card.key);
        for rel in card.own_places {
            assert!(Path::new(rel).is_relative() && !rel.is_empty(), "{}: {rel}", card.key);
            assert!(places.contains(&home.join(rel)), "{}: {rel}", card.key);
        }
    }
    assert!(!places.contains(&home), "no card makes the home a place");
}

#[test]
fn a_tenth_card_is_a_place_with_no_other_change() {
    let home = crate::testkit::scratch::fresh("own-tenth");
    let without = places_under(&home);
    assert!(!without.contains(&home.join(".tenth")));
    crate::vendors::with_tenth(|| assert!(places_under(&home).contains(&home.join(".tenth")), "the card says it; nothing else lists it"));
}

#[test]
fn the_one_function_of_the_process_reads_the_home_of_the_process_and_remembers() {
    let home = crate::testkit::scratch::fresh("own-process");
    let other = crate::testkit::scratch::fresh("own-process-other");
    let _pin = crate::procinfo::pin_home_in_test(home.clone());
    let plan = text(home.join(".claude/plans/x.md"));
    let mine = text(home.join("work/x.rs"));
    assert!(is_agents_own(&plan, ""));
    assert!(is_agents_own("~/.claude/plans/x.md", ""));
    assert!(!is_agents_own(&mine, ""));
    assert!(is_agents_own(&plan, ""), "asked again: the same");
    assert!(!is_agents_own(&mine, ""));
    assert!(is_agents_own(".claude/plans/x.md", &text(home.clone())), "a relative path under the folder of the thread");
    assert!(!is_agents_own(".claude/plans/x.md", &text(other.clone())), "the same words under a folder that is not the home");
    drop(_pin);
    let _pin = crate::procinfo::pin_home_in_test(other.clone());
    assert!(!is_agents_own(&plan, ""), "another home: the first one's plan is only a file now");
    assert!(is_agents_own(&text(other.join(".codex/sessions/x.jsonl")), ""));
}
