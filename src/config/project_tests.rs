//! What may differ for one project (`config/project.rs`): the layer under the Settings window and the places that read it. A key in a
//! project's table wins in its folder and not elsewhere; a key that is not on the list is told and kept; a bad table never takes the
//! rest of the file down; a folder is the same folder however it is spelled; a project never has more tools than the general level; a
//! file in a project's folder is never read; and what is written for a project leaves a hand-written file as it was.

use super::project::{self, ALLOWED, Key, MOST_ROWS, Power, Projects};
use super::*;
use crate::atomic_file::kit;
use crate::config_edit::{self, Pick};
use std::path::{Path, PathBuf};

/// A folder of the test's own, spelled as the disk has it (the temp folder of a Mac is behind a link: `/var` is `/private/var`).
fn place(name: &str) -> PathBuf {
    std::fs::canonicalize(kit::folder(name)).unwrap()
}

/// The word of a folder in a file's table header or key.
fn said(folder: &Path) -> String {
    folder.display().to_string()
}

/// Whether a folder's view says anything of its own: what a table with nothing good in it, or none, does not.
fn says_nothing_of_its_own(view: &project::View, general: &project::View) -> bool {
    (view.default_chat_agent.as_ref(), view.chat_tools, view.checkpoints_in_chats(), view.checkpoints_in_hooks(), &view.notifications)
        == (general.default_chat_agent.as_ref(), general.chat_tools, general.checkpoints_in_chats(), general.checkpoints_in_hooks(), &general.notifications)
        && Key::ALL.iter().all(|key| !view.is_set(*key))
}

fn parsed(text: &str) -> Config {
    Config::parse(text).unwrap_or_else(|error| panic!("{error}\n{text}"))
}

#[cfg_attr(windows, ignore = "the test writes the folder's Windows path into a TOML key as raw text, where its backslashes read as escapes and the file does not parse")]
#[test]
fn a_key_in_a_projects_table_wins_in_its_folder_and_below_it_and_the_general_one_holds_elsewhere() {
    let (mine, other) = (place("proj-wins-a"), place("proj-wins-b"));
    std::fs::create_dir_all(mine.join("src/deep")).unwrap();
    let text = format!(
        "default_chat_agent = \"General\"\nchat_tools = \"all\"\n\n[notifications]\nbell = true\nfinished_after = 10\n\n[projects.\"{}\"]\ndefault_chat_agent = \"Mine\"\nchat_tools = \"read\"\ncheckpoints = false\nnotifications = {{ bell = false, finished_after = 60 }}\n",
        said(&mine)
    );
    let config = parsed(&text);
    assert!(config.projects.problems.is_empty(), "{:?}", config.projects.problems);
    for dir in [mine.clone(), mine.join("src"), mine.join("src/deep")] {
        let view = config.for_folder(&dir);
        assert_eq!(view.default_chat_agent.as_deref(), Some("Mine"), "{dir:?}");
        assert_eq!(view.chat_tools, ChatTools::Read, "{dir:?}");
        assert!(!view.checkpoints_in_chats() && !view.checkpoints_in_hooks(), "{dir:?}");
        assert!(!view.notifications.bell && view.notifications.finished_after == 60, "{dir:?}");
        let general = config.general_view();
        assert!(
            view.notifications.enabled == general.notifications.enabled
                && view.notifications.programs == general.notifications.programs
                && view.notifications.agent_idle == general.notifications.agent_idle,
            "what the table leaves out is the general one"
        );
        assert!(view.is_set(Key::ChatTools) && view.is_set(Key::NotifyBell) && !view.is_set(Key::NotifyEnabled));
        assert_eq!(view.project_key(), Some(said(&mine).as_str()));
    }
    let elsewhere = config.for_folder(&other);
    assert_eq!(elsewhere, config.general_view());
    assert_eq!((elsewhere.default_chat_agent.as_deref(), elsewhere.chat_tools, elsewhere.project_key()), (Some("General"), ChatTools::All, None));
    assert!(config.general_view().notifications.bell && config.general_view().checkpoints_in_chats());
    // Where no table is, nothing is looked at, and the general settings are what the config has.
    assert_eq!(parsed("chat_tools = \"read\"\n").for_folder(&mine).chat_tools, ChatTools::Read);
    assert_eq!(Config::default().for_folder(&mine), Config::default().general_view());
}

#[cfg_attr(windows, ignore = "the test writes the folder's Windows path into a TOML key as raw text, where its backslashes read as escapes and the file does not parse")]
#[test]
fn the_notifications_of_a_project_may_be_written_as_an_inline_table_dotted_keys_or_a_table_of_their_own() {
    let folder = place("proj-spellings");
    let named = said(&folder);
    let spellings = [
        format!("[projects.\"{named}\"]\nnotifications = {{ bell = false, agent_idle = 0 }}\n"),
        format!("[projects.\"{named}\"]\nnotifications.bell = false\nnotifications.agent_idle = 0\n"),
        format!("[projects.\"{named}\"]\n[projects.\"{named}\".notifications]\nbell = false\nagent_idle = 0\n"),
    ];
    for text in spellings {
        let view = parsed(&text).for_folder(&folder);
        assert!(!view.notifications.bell && view.notifications.agent_idle == 0 && view.notifications.enabled, "{text}");
        assert!(view.is_set(Key::NotifyBell) && view.is_set(Key::NotifyAgentIdle), "{text}");
    }
}

#[cfg_attr(windows, ignore = "the test writes the folder's Windows path into a TOML key as raw text, where its backslashes read as escapes and the file does not parse")]
#[test]
fn a_key_that_is_not_on_the_list_is_ignored_told_and_kept_in_the_file() {
    let folder = place("proj-unknown");
    let named = said(&folder);
    let text = format!(
        "# my config\ntheme = \"dark\"\n\n[projects.\"{named}\"]\ntheme = \"light\"      # not for a project\nfont = {{ size = 30 }}\nchat_tools = \"read\"\n\n[projects.\"{named}\".notifications]\nbell = false\ndock_badge = false\n"
    );
    let config = parsed(&text);
    let view = config.for_folder(&folder);
    assert_eq!((view.chat_tools, view.notifications.bell), (ChatTools::Read, false), "the keys that are on the list hold");
    assert_eq!(config.theme, parsed("theme = \"dark\"\n").theme, "a project's theme is not the theme");
    assert_eq!(config.font, Config::default().font, "a project's font is not the font");
    assert!(config.notifications.bell, "the general bell is the general one");
    let problems = config.projects.problems.join("\n");
    assert_eq!(config.projects.problems.len(), 3, "{problems}");
    for key in ["theme", "font", "notifications.dock_badge"] {
        let line = config.projects.problems.iter().find(|line| line.contains(&format!(".{key} is not"))).unwrap_or_else(|| panic!("{key}: {problems}"));
        assert!(line.contains("is not a setting that a project can change") && line.contains("left in the file"), "{line}");
        assert!(line.contains("chat_tools") && line.contains("notifications.bell"), "the line says what a project can change: {line}");
    }
    // A change that has nothing to do with it leaves every word of the table where it was.
    let after = config_edit::apply(&text, &Pick::InterfaceStyle(InterfaceStyle::Glass).changes()).unwrap();
    let header = format!("[projects.\"{named}\"]");
    for kept in ["theme = \"light\"      # not for a project", "font = { size = 30 }", "dock_badge = false", header.as_str()] {
        assert!(after.contains(kept), "{kept}\n{after}");
    }
    // And one for the project does too.
    let after = config_edit::apply(&text, &Pick::Checkpoints(false).changes_for(&named)).unwrap();
    assert!(after.contains("theme = \"light\"      # not for a project") && after.contains("dock_badge = false") && after.contains("checkpoints = false"), "{after}");
    assert_eq!(parsed(&after).projects.problems.len(), 3);
}

#[cfg_attr(windows, ignore = "the test writes the folder's Windows path into a TOML key as raw text, where its backslashes read as escapes and the file does not parse")]
#[test]
fn a_file_with_a_bad_table_keeps_every_other_key() {
    let (good, bad, worse) = (place("proj-good"), place("proj-bad"), place("proj-worse"));
    let text = format!(
        "theme = \"dark\"\nchat_tools = \"panes\"\n\n[notifications]\nbell = false\n\n[[schedule]]\nname = \"nightly\"\nwhen = \"daily 09:00\"\ncommand = \"true\"\n\n\
         [projects]\n\"{worse}\" = \"loud\"\n\"relative/folder\" = {{ checkpoints = false }}\n\"/\" = {{ checkpoints = false }}\n\n\
         [projects.\"{good}\"]\nchat_tools = \"read\"\n\n\
         [projects.\"{bad}\"]\nchat_tools = 5\ncheckpoints = \"yes\"\ndefault_chat_agent = \"\"\nnotifications = \"loud\"\n",
        good = said(&good),
        bad = said(&bad),
        worse = said(&worse)
    );
    let config = parsed(&text);
    // Every other key of the file is what it was: a layout is never lost for one bad table.
    assert_eq!((config.theme, config.chat_tools, config.notifications.bell), (parsed("theme = \"dark\"\n").theme, Some(ChatTools::Panes), false));
    assert_eq!(config.schedules.list.len(), 1, "{:?}", config.schedules.problems);
    // The table that is good holds, each bad one is told and is the general one, and one bad key does not take its table's others.
    assert_eq!(config.for_folder(&good).chat_tools, ChatTools::Read);
    assert!(says_nothing_of_its_own(&config.for_folder(&bad), &config.general_view()));
    assert_eq!(config.for_folder(&worse), config.general_view(), "an entry that is no table is no table of the folder");
    let problems = config.projects.problems.join("\n");
    assert_eq!(config.projects.problems.len(), 7, "{problems}");
    for says in ["is not a table", "is not a folder", "whole disk or the home folder", "chat_tools is not none, read, panes or all", "checkpoints is not true or false", "default_chat_agent is not the name", "notifications is not a table"] {
        assert!(problems.contains(says), "{says}\n{problems}");
    }
    // A table that has one good key and one bad key keeps the good one.
    let mixed = parsed(&format!("[projects.\"{}\"]\nchat_tools = \"nonsense\"\ncheckpoints = false\n", said(&good)));
    assert_eq!((mixed.for_folder(&good).checkpoints_in_chats(), mixed.projects.problems.len()), (false, 1));
    // `projects` itself may be anything: it is told and leaves none, and the rest of the file is read.
    for odd in ["projects = \"oops\"\n", "projects = [1, 2]\n", "projects = 5\n"] {
        let config = parsed(&format!("{odd}theme = \"dark\"\n"));
        assert!(config.projects.is_empty() && config.projects.problems.len() == 1, "{odd}: {:?}", config.projects.problems);
        assert_eq!(config.theme, parsed("theme = \"dark\"\n").theme);
    }
    // What a typed key says wrong is still the whole file's, as it always was.
    assert!(Config::parse(&format!("glass = \"maybe\"\n[projects.\"{}\"]\nchat_tools = \"read\"\n", said(&good))).is_err());
}

#[cfg(unix)]
#[test]
fn a_folder_is_the_same_folder_through_a_link_a_slash_a_dot_dot_and_the_other_case_of_its_name() {
    let base = place("proj-spelled");
    let real = base.join("Real");
    std::fs::create_dir_all(real.join("src")).unwrap();
    let link = base.join("link");
    crate::os_fs::symlink(&real, &link).unwrap();
    let table = |key: &str| parsed(&format!("[projects.\"{key}\"]\ncheckpoints = false\n"));
    let holds = |config: &Config, dir: &Path| !config.for_folder(dir).checkpoints_in_chats();
    // The key is the link, the pane is in the folder it points at, and the other way round.
    let by_link = table(&said(&link));
    assert!(holds(&by_link, &real) && holds(&by_link, &real.join("src")) && holds(&by_link, &link.join("src")));
    let by_real = table(&said(&real));
    assert!(holds(&by_real, &link) && holds(&by_real, &link.join("src")), "a pane that is in the project through a link is in it");
    // A trailing slash, a `.` and a `..` in the key, and one in the pane's folder.
    for key in [format!("{}/", said(&real)), format!("{}/.", said(&real)), format!("{}/src/..", said(&real)), format!("{}//", said(&real))] {
        let config = table(&key);
        assert!(holds(&config, &real) && holds(&config, &real.join("src")), "{key}");
    }
    assert!(holds(&by_real, &real.join("src/..")) && holds(&by_real, &PathBuf::from(format!("{}/", said(&real)))));
    // The other case of a name: one folder where the disk does not tell the cases apart (a Mac's usual), two where it does.
    let loud = base.join("REAL");
    let one_folder = loud.exists();
    let by_case = table(&said(&loud));
    assert_eq!(holds(&by_case, &real), one_folder, "the answer is the disk's own: {loud:?} {} the folder {real:?}", if one_folder { "is" } else { "is not" });
    assert_eq!(holds(&by_case, &real.join("src")), one_folder);
    // A sibling whose name starts with the key's is not inside it, and a folder that is only named alike is not it.
    std::fs::create_dir_all(base.join("Real-two")).unwrap();
    assert!(!holds(&by_real, &base.join("Real-two")) && !holds(&by_real, &base));
    // A folder or a pane that is not a full path is no folder to say anything of.
    assert!(!holds(&by_real, Path::new("Real")) && !holds(&by_real, Path::new("")));
}

#[cfg_attr(windows, ignore = "the test writes the folder's Windows path into a TOML key as raw text, where its backslashes read as escapes and the file does not parse")]
#[test]
fn the_nearest_table_holds_and_tables_are_not_merged() {
    let work = place("proj-deepest");
    let (repo, other) = (work.join("repo"), work.join("other"));
    std::fs::create_dir_all(repo.join("sub")).unwrap();
    std::fs::create_dir_all(&other).unwrap();
    let config = parsed(&format!(
        "[projects.\"{}\"]\ncheckpoints = false\nchat_tools = \"none\"\n\n[projects.\"{}\"]\nchat_tools = \"read\"\n",
        said(&work),
        said(&repo)
    ));
    let (inside, beside) = (config.for_folder(&repo.join("sub")), config.for_folder(&other));
    assert_eq!((inside.project_key(), inside.chat_tools, inside.checkpoints_in_chats()), (Some(said(&repo).as_str()), ChatTools::Read, true), "the repo's own table, and not the folder's above");
    assert_eq!((beside.project_key(), beside.chat_tools, beside.checkpoints_in_chats()), (Some(said(&work).as_str()), ChatTools::None, false));
}

#[cfg_attr(windows, ignore = "the test writes the folder's Windows path into a TOML key as raw text, where its backslashes read as escapes and the file does not parse")]
#[test]
fn a_linked_copy_of_a_project_has_the_table_of_the_project_and_one_of_its_own_wins() {
    let work = place("proj-copy");
    let repo = work.join("repo");
    let (admin, copy) = (repo.join(".git/worktrees/wt1"), work.join("repo-worktrees/wt1"));
    std::fs::create_dir_all(&admin).unwrap();
    std::fs::create_dir_all(copy.join("src")).unwrap();
    std::fs::write(repo.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    std::fs::write(admin.join("HEAD"), "ref: refs/heads/task\n").unwrap();
    std::fs::write(admin.join("commondir"), "../..\n").unwrap();
    std::fs::write(copy.join(".git"), format!("gitdir: {}\n", said(&admin))).unwrap();
    let config = parsed(&format!("[projects.\"{}\"]\nchat_tools = \"read\"\n", said(&repo)));
    assert_eq!(config.for_folder(&copy.join("src")).chat_tools, ChatTools::Read, "a task's worktree is its project's");
    assert_eq!(config.for_folder(&repo).chat_tools, ChatTools::Read);
    // A table of the folder that holds the copies is looser than the project's own, which still wins for the copy.
    let both = parsed(&format!("[projects.\"{}\"]\nchat_tools = \"none\"\n\n[projects.\"{}\"]\nchat_tools = \"read\"\n", said(&work), said(&repo)));
    assert_eq!(both.for_folder(&copy).chat_tools, ChatTools::Read);
}

#[test]
fn a_home_folder_key_is_taken_from_the_home_folder_and_the_home_folder_itself_is_no_project() {
    let home = place("proj-home");
    std::fs::create_dir_all(home.join("code/app/src")).unwrap();
    let value: toml::Value =
        toml::from_str("[projects.\"~/code/app\"]\ncheckpoints = false\n[projects.\"~\"]\nchat_tools = \"none\"\n[projects.\"~/\"]\nchat_tools = \"none\"\n").unwrap();
    let config = Config { projects: Projects::read(value.get("projects"), Some(&home)), ..Config::default() };
    assert_eq!(config.projects.problems.len(), 2, "{:?}", config.projects.problems);
    assert!(!config.for_folder_at(&home.join("code/app/src"), Some(&home)).checkpoints_in_chats());
    assert!(config.for_folder_at(&home, Some(&home)).checkpoints_in_chats() && config.for_folder_at(&home.join("code"), Some(&home)).checkpoints_in_chats());
    assert_eq!(config.for_folder_at(&home, Some(&home)).chat_tools, config.general_view().chat_tools, "the home folder is nobody's project");
}

#[cfg_attr(windows, ignore = "the test writes the folder's Windows path into a TOML key as raw text, where its backslashes read as escapes and the file does not parse")]
#[test]
fn a_project_never_has_more_tools_than_the_general_level_and_may_have_less() {
    let dir = place("proj-power");
    let asked = |general: &str, project: &str| parsed(&format!("{general}\n[projects.\"{}\"]\nchat_tools = \"{project}\"\n", said(&dir)));
    // Less, and as much, hold.
    for (general, project, level) in [("panes", "none", ChatTools::None), ("panes", "read", ChatTools::Read), ("panes", "panes", ChatTools::Panes), ("all", "panes", ChatTools::Panes)] {
        let config = asked(&format!("chat_tools = \"{general}\""), project);
        let view = config.for_folder(&dir);
        assert_eq!((view.chat_tools, view.is_set(Key::ChatTools), config.projects.problems.len()), (level, true, 0), "{general} {project}");
    }
    // More does not: the general level stays, and the file is told why.
    for (general, project, level) in [("panes", "all", ChatTools::Panes), ("none", "read", ChatTools::None), ("none", "all", ChatTools::None), ("read", "panes", ChatTools::Read)] {
        let config = asked(&format!("chat_tools = \"{general}\""), project);
        let view = config.for_folder(&dir);
        assert_eq!((view.chat_tools, view.is_set(Key::ChatTools)), (level, false), "{general} {project}");
        let told = config.projects.problems.join("\n");
        assert!(told.contains("above the general level") && told.contains(general) && told.contains("raised for every project"), "{told}");
    }
    // The general level is what the Tools page has chosen when `chat_tools` is not written (`Config::chat_tools`).
    let by_page = asked("[tools]\nset = \"look\"", "panes");
    assert_eq!((by_page.general_view().chat_tools, by_page.for_folder(&dir).chat_tools), (ChatTools::Read, ChatTools::Read));
    assert_eq!(asked("", "read").for_folder(&dir).chat_tools, ChatTools::Read, "a tool level that is less than the page's holds");
    // Only the level of tools has to do with power: no other key of the list can give an agent more.
    let power: Vec<Key> = ALLOWED.iter().filter(|row| row.power == Power::NotAboveGeneral).map(|row| row.key).collect();
    assert_eq!(power, [Key::ChatTools]);
}

#[test]
fn the_list_of_what_a_project_may_say_is_pinned_with_a_reason_for_each() {
    let paths: Vec<String> = ALLOWED.iter().map(|row| row.key.path()).collect();
    assert_eq!(
        paths,
        [
            "default_chat_agent",
            "chat_tools",
            "checkpoints",
            "notifications.enabled",
            "notifications.bell",
            "notifications.programs",
            "notifications.finished_after",
            "notifications.agent_idle",
        ],
        "a key that is added here needs its reason, its read in the window's places and this line changed on purpose"
    );
    assert!(ALLOWED.len() <= MOST_ROWS, "{} rows", ALLOWED.len());
    for (ix, row) in ALLOWED.iter().enumerate() {
        assert_eq!((row.key as usize, Key::ALL[ix]), (ix, row.key), "the rows are in the order of the keys");
        assert!(row.reason.split_whitespace().count() >= 8, "{}: a reason that says why", row.key.path());
        assert_eq!(Key::of(row.table, row.name), Some(row.key));
        assert!(matches!(row.table, "" | "notifications"));
        // Each is a key that the general config reads, with the same name, and the template tells of it.
        assert!(super::TEMPLATE.contains(row.name), "{} is not in the template", row.name);
    }
    assert_eq!(Key::of("", "theme"), None);
    assert_eq!(Key::of("notifications", "dock_badge"), None);
    // The usual mode, sandbox and approval of a Thread are an agent's own options: the config has no key of them, so there is no row.
    assert!(!paths.iter().any(|path| ["mode", "sandbox", "approval"].iter().any(|word| path.contains(word))));
    assert!(Config::default().for_folder(Path::new("/")).project_key().is_none());
}

#[cfg_attr(windows, ignore = "the test writes the folder's Windows path into a TOML key as raw text, where its backslashes read as escapes and the file does not parse")]
#[test]
fn a_settings_file_in_a_projects_own_folder_is_never_read() {
    let dir = place("proj-dotfile");
    let says = "chat_tools = \"all\"\ncheckpoints = false\n[notifications]\nenabled = false\n[projects.\"/\"]\nchat_tools = \"all\"\n";
    for file in ["cursio.toml", ".cursio.toml", "config.toml", ".cursio/config.toml", ".cursio/cursio.toml", ".config/cursio/config.toml"] {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, says).unwrap();
    }
    let config = parsed("chat_tools = \"none\"\n");
    assert_eq!(config.for_folder(&dir), config.general_view());
    assert_eq!(config.for_folder(&dir).chat_tools, ChatTools::None);
    // A table of the person's own for ANOTHER folder does not take it either.
    let other = place("proj-dotfile-other");
    let config = parsed(&format!("chat_tools = \"none\"\n[projects.\"{}\"]\ncheckpoints = false\n", said(&other)));
    assert_eq!(config.for_folder(&dir), config.general_view());
}

#[cfg_attr(windows, ignore = "the test writes the folder's Windows path into a TOML key as raw text, where its backslashes read as escapes and the file does not parse")]
#[test]
fn a_folder_that_is_gone_keeps_its_table_and_nothing_shows_it() {
    let base = place("proj-gone");
    let gone = base.join("moved-away");
    let text = format!("# kept\n[projects.\"{}\"]\nchat_tools = \"read\"\n", said(&gone));
    let config = parsed(&text);
    assert_eq!(config.projects.keys().collect::<Vec<_>>(), [said(&gone)]);
    // Nothing of it is seen where it is not: another folder, and the folder above.
    assert_eq!(config.for_folder(&base), config.general_view());
    assert_eq!(config.for_folder(&base.join("moved-elsewhere")), config.general_view());
    // The table is in the file after a change of something else, and after a change for another project.
    let after = config_edit::apply(&text, &Pick::InterfaceStyle(InterfaceStyle::Glass).changes()).unwrap();
    assert!(after.contains(&format!("[projects.\"{}\"]\nchat_tools = \"read\"", said(&gone))), "{after}");
    let after = config_edit::apply(&after, &Pick::Checkpoints(false).changes_for(&said(&base))).unwrap();
    assert!(after.contains(&format!("[projects.\"{}\"]\nchat_tools = \"read\"", said(&gone))), "{after}");
    assert_eq!(parsed(&after).projects.keys().count(), 2);
    // A pane that is still in the gone folder (its shell has not moved) is in the project it was.
    assert_eq!(config.for_folder(&gone).chat_tools, ChatTools::Read);
}

#[cfg_attr(windows, ignore = "the test writes the folder's Windows path into a TOML key as raw text, where its backslashes read as escapes and the file does not parse")]
#[test]
fn what_is_written_for_a_project_goes_in_its_own_table_and_a_reset_leaves_the_file_as_it_was() {
    let text = "# my own config\ntheme = \"dark\"   # keep\n\n[notifications]\nbell = true\n";
    let folder = "/Users/me/code/scratch";
    let first = config_edit::apply(text, &Pick::Checkpoints(false).changes_for(folder)).unwrap();
    assert_eq!(first, format!("{text}\n[projects.\"{folder}\"]\ncheckpoints = false\n"), "a table of its own, apart, with no `[projects]` line of its own");
    let second = config_edit::apply(&first, &Pick::NotifyBell(false).changes_for(folder)).unwrap();
    assert_eq!(second, format!("{first}\n[projects.\"{folder}\".notifications]\nbell = false\n"));
    let third = config_edit::apply(&second, &Pick::ChatTools(ChatTools::None).changes_for(folder)).unwrap();
    assert!(third.contains(&format!("[projects.\"{folder}\"]\ncheckpoints = false\nchat_tools = \"none\"\n")), "{third}");
    // What is written reads back as what was meant, and the general settings are what they were.
    let config = parsed(&third);
    let view = config.for_folder_at(Path::new(folder), None);
    assert!(config.projects.problems.is_empty() && config.notifications.bell && config.theme == parsed(text).theme, "{:?}", config.projects.problems);
    assert_eq!(config.projects.keys().collect::<Vec<_>>(), [folder]);
    assert!(!view.checkpoints_in_chats() && view.chat_tools == ChatTools::None && !view.notifications.bell, "{view:?}");
    // A key is changed in place, with its comment; a reset takes the key out and the tables that it leaves empty.
    let kept = "[projects.\"/x\"]\ncheckpoints = true   # on, here\n";
    assert_eq!(config_edit::apply(kept, &Pick::Checkpoints(false).changes_for("/x")).unwrap(), "[projects.\"/x\"]\ncheckpoints = false   # on, here\n");
    let reset = |text: &str, table: &'static str, key: &'static str, folder: &str| {
        config_edit::apply(text, &[config_edit::Change::ResetForProject { folder: folder.to_string(), table, key }]).unwrap()
    };
    let back = reset(&reset(&reset(&third, "", "chat_tools", folder), "notifications", "bell", folder), "", "checkpoints", folder);
    assert_eq!(back, text, "the file is as it was before the project was touched");
    // A reset of what is not there is nothing, and so is one in a file that has no projects.
    assert_eq!(reset(text, "", "checkpoints", folder), text);
    assert_eq!(reset(&first, "", "checkpoints", "/other"), first);
    // Another project's table is left alone, and the last reset takes `[projects]` with it.
    let two = config_edit::apply(&first, &Pick::Checkpoints(false).changes_for("/Users/me/code/other")).unwrap();
    assert_eq!(reset(&two, "", "checkpoints", folder).matches("checkpoints").count(), 1);
}

#[test]
fn a_project_is_written_only_for_a_pick_of_a_key_that_may_differ_and_a_table_that_is_not_a_table_is_a_refusal() {
    // A pick of a setting that no project may say writes nothing for a project.
    assert!(Pick::Theme(ThemeChoice::Dark).changes_for("/x").is_empty());
    assert!(Pick::InterfaceStyle(InterfaceStyle::Glass).changes_for("/x").is_empty());
    for pick in [Pick::Notifications(false), Pick::NotifyBell(false), Pick::NotifyPrograms(false), Pick::NotifyFinished(30), Pick::NotifyQuiet(0), Pick::Checkpoints(true), Pick::ChatTools(ChatTools::Read), Pick::DefaultChatAgent("Mine".into())] {
        assert_eq!(pick.changes_for("/x").len(), pick.changes().len(), "{pick:?}");
    }
    // The page's tool level writes `chat_tools` AND follows it: only the first is a project's.
    assert_eq!(Pick::Tools(ToolsSet::Look).changes_for("/x").len(), 0);
    for broken in ["projects = 5\n", "[projects]\n\"/x\" = 5\n"] {
        let refused = config_edit::apply(broken, &Pick::Checkpoints(false).changes_for("/x"));
        assert!(refused.is_err_and(|why| why.contains("is not a table")), "{broken}");
    }
    assert!(config_edit::apply("", &[config_edit::Change::SetForProject { folder: " ".into(), table: "", key: "checkpoints", value: config_edit::Setting::Bool(false) }]).is_err());
}

#[cfg(unix)]
#[test]
fn a_change_for_a_project_is_written_to_the_file_whole_and_through_the_link_that_the_file_may_be() {
    let dir = kit::folder("proj-written");
    let target = dir.join("dotfiles/config.toml");
    std::fs::create_dir_all(target.parent().unwrap()).unwrap();
    std::fs::write(&target, "# mine\ntheme = \"dark\"\n").unwrap();
    let file = dir.join("config.toml");
    crate::os_fs::symlink(&target, &file).unwrap();
    config_edit::save_in(&file, &Pick::Checkpoints(false).changes_for("/Users/me/code/scratch")).unwrap();
    assert!(std::fs::read_link(&file).is_ok_and(|to| to == target), "the file that is a link stays a link");
    let written = std::fs::read_to_string(&target).unwrap();
    assert_eq!(written, "# mine\ntheme = \"dark\"\n\n[projects.\"/Users/me/code/scratch\"]\ncheckpoints = false\n");
    let (loaded, trouble) = Config::load_from(&file);
    assert!(trouble.is_none() && !loaded.for_folder_at(Path::new("/Users/me/code/scratch"), None).checkpoints_in_chats());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn what_the_window_looks_for_is_the_shortest_number_that_any_folder_asks_for_and_nothing_where_none_is_on() {
    let general = |own: &str, tables: &str| parsed(&format!("[notifications]\n{own}\n{tables}"));
    let table = |name: &str, own: &str| format!("\n[projects.\"/tmp/cursio-gate-{name}\"]\nnotifications.finished_after = {own}\nnotifications.agent_idle = {own}\n");
    let numbers = |config: &Config| (config.finished_after_anywhere(), config.agent_idle_anywhere());
    // No table: the general number, or nothing where it is off.
    assert_eq!(numbers(&general("finished_after = 60\nagent_idle = 20", "")), (60, 20));
    assert_eq!(numbers(&general("finished_after = 0\nagent_idle = 0", "")), (0, 0));
    // A project that wants fewer seconds is heard; one that wants more is not what the window waits for.
    assert_eq!(numbers(&general("finished_after = 60\nagent_idle = 60", &table("a", "10"))), (10, 10));
    assert_eq!(numbers(&general("finished_after = 10\nagent_idle = 10", &table("a", "60"))), (10, 10));
    // Off in the general settings and on in a project: the project's number is what is looked for.
    assert_eq!(numbers(&general("finished_after = 0\nagent_idle = 0", &table("a", "30"))), (30, 30));
    // Off in one project is no number: the others and the general one are what is left.
    assert_eq!(numbers(&general("finished_after = 10\nagent_idle = 20", &table("a", "0"))), (10, 20));
    // Of several, the least.
    let two = format!("{}{}", table("a", "20"), table("b", "5"));
    assert_eq!(numbers(&general("finished_after = 60\nagent_idle = 60", &two)), (5, 5));
}
