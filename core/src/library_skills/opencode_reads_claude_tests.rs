//! OpenCode reads Claude Code's folder of skills as well as its own and logs a skill that stands in both as a duplicate at every start (b3968): while Claude Code's link of a skill
//! stands, OpenCode is given none of its own and the library notes that it was given the skill (`Library::covered_file`); when Claude Code's link goes, OpenCode's own is made.
//! Every folder here is the test's own.

use super::*;
use crate::testkit::scratch::Scratch;
use crate::vendors::VendorId;
use crate::vendors::customize::{Kind, readers_of};

/// A library with the skill `pdf` and a home in which Claude Code and OpenCode both have a folder; the scratch folder goes away with the test.
fn world(name: &str) -> (Scratch, Folders, Library) {
    let root = Scratch::new(name);
    root.create();
    let folders = Folders::under(&root.join("home"));
    for agent in [Agent::Claude, Agent::OpenCode] {
        std::fs::create_dir_all(folders.folder(agent)).unwrap();
    }
    let library = Library::at(root.join("lib"));
    library.add_skill("pdf", "Make a PDF", "Step one", false).unwrap();
    (root, folders, library)
}

fn names() -> Vec<String> {
    vec!["pdf".to_string()]
}

fn plan(library: &Library, folders: &Folders, agent: Agent, remove: bool) -> Plan {
    skills_plan(library, agent, folders, &names(), remove)
}

/// Does what the plan says and says that nothing failed.
fn done(plan: &Plan) {
    let lines = apply(plan);
    assert!(lines.iter().all(|line| !line.bad), "{:?}: {lines:?}", plan.steps);
}

fn link_of(folders: &Folders, agent: Agent) -> PathBuf {
    folders.skills_dir(agent).unwrap().join("pdf")
}

fn there(link: &Path) -> bool {
    std::fs::symlink_metadata(link).is_ok()
}

#[test]
fn the_cards_say_that_opencode_reads_the_folder_of_claude_code() {
    assert!(readers_of(Kind::Skills, Some(VendorId::Claude)).contains(&VendorId::OpenCode));
}

#[test]
fn a_skill_that_claude_codes_link_gives_is_not_linked_again_for_opencode_and_reads_as_given_there() {
    let (_root, folders, library) = world("cover");
    done(&plan(&library, &folders, Agent::Claude, false));

    let for_opencode = plan(&library, &folders, Agent::OpenCode, false);
    assert!(matches!(for_opencode.steps.as_slice(), [Step::Cover { .. }]), "{:?}", for_opencode.steps);
    assert!(!for_opencode.changes() && for_opencode.touches().is_empty(), "no path is made or taken away");
    done(&for_opencode);

    assert!(there(&link_of(&folders, Agent::Claude)) && !there(&link_of(&folders, Agent::OpenCode)), "one link, in the folder that both read");
    assert_eq!(state_for(&library, &folders, Agent::OpenCode, "pdf"), State::Installed);
    assert_eq!(state_in(&library, &folders.skills_dir(Agent::OpenCode).unwrap(), "pdf"), State::Not, "its own folder has nothing: the note says it");
    let chips = chips(&library, &folders, "pdf");
    assert!(chips.contains(&(Agent::Claude, State::Installed)) && chips.contains(&(Agent::OpenCode, State::Installed)), "{chips:?}");
    // Said again, it is already so.
    let again = plan(&library, &folders, Agent::OpenCode, false);
    assert!(matches!(again.steps.as_slice(), [Step::Cover { .. }]) && apply(&again).iter().all(|line| !line.bad));
    assert_eq!(covered(&library), ["pdf"], "noted once");
}

#[test]
fn an_opencode_link_that_stood_first_is_taken_away_when_claude_codes_is_made() {
    let (_root, folders, library) = world("step-aside");
    done(&plan(&library, &folders, Agent::OpenCode, false));
    assert!(there(&link_of(&folders, Agent::OpenCode)), "alone, OpenCode gets its own link");

    let for_claude = plan(&library, &folders, Agent::Claude, false);
    assert!(matches!(for_claude.steps.as_slice(), [Step::Link { .. }, Step::GiveWay { .. }]), "{:?}", for_claude.steps);
    assert_eq!(for_claude.touches().len(), 3, "the folder of skills that is made, Claude Code's link, and OpenCode's that goes");
    done(&for_claude);

    assert!(there(&link_of(&folders, Agent::Claude)) && !there(&link_of(&folders, Agent::OpenCode)));
    assert_eq!(state_for(&library, &folders, Agent::OpenCode, "pdf"), State::Installed, "it is still given the skill, by the other folder");
}

#[test]
fn a_pair_of_links_that_an_earlier_window_made_is_healed_by_giving_claude_code_the_skill_again() {
    let (_root, folders, library) = world("heal");
    done(&plan(&library, &folders, Agent::OpenCode, false));
    std::fs::create_dir_all(folders.skills_dir(Agent::Claude).unwrap()).unwrap();
    crate::os_fs::link_folder(&library.skill_dir("pdf"), &link_of(&folders, Agent::Claude)).unwrap();
    assert_eq!(state_in(&library, &folders.skills_dir(Agent::Claude).unwrap(), "pdf"), State::Installed);

    let again = plan(&library, &folders, Agent::Claude, false);
    assert!(matches!(again.steps.as_slice(), [Step::Keep { .. }, Step::GiveWay { .. }]), "{:?}", again.steps);
    done(&again);
    assert!(there(&link_of(&folders, Agent::Claude)) && !there(&link_of(&folders, Agent::OpenCode)));
    assert_eq!(state_for(&library, &folders, Agent::OpenCode, "pdf"), State::Installed);
}

#[test]
fn taking_claude_codes_link_away_gives_opencode_its_own_again_and_drops_the_note() {
    let (_root, folders, library) = world("put-back");
    done(&plan(&library, &folders, Agent::Claude, false));
    done(&plan(&library, &folders, Agent::OpenCode, false));

    let out = plan(&library, &folders, Agent::Claude, true);
    assert!(matches!(out.steps.as_slice(), [Step::Unlink { .. }, Step::PutBack { .. }]), "{:?}", out.steps);
    done(&out);

    assert!(!there(&link_of(&folders, Agent::Claude)));
    let own = link_of(&folders, Agent::OpenCode);
    assert!(library.is_our_link(&own), "OpenCode's own link, to the library's copy");
    assert_eq!(state_in(&library, &folders.skills_dir(Agent::OpenCode).unwrap(), "pdf"), State::Installed);
    assert!(covered(&library).is_empty() && !library.covered_file().exists(), "nothing is noted any more, and no file is left for it");
}

#[test]
fn unticking_opencode_while_claude_codes_link_stands_drops_the_note_and_leaves_the_link() {
    let (_root, folders, library) = world("untick-opencode");
    done(&plan(&library, &folders, Agent::Claude, false));
    done(&plan(&library, &folders, Agent::OpenCode, false));

    let out = plan(&library, &folders, Agent::OpenCode, true);
    assert!(matches!(out.steps.as_slice(), [Step::Uncover { .. }]), "{:?}", out.steps);
    done(&out);
    assert!(there(&link_of(&folders, Agent::Claude)), "Claude Code is as it was");
    assert_eq!(state_for(&library, &folders, Agent::OpenCode, "pdf"), State::Not);
    assert!(covered(&library).is_empty());

    // Claude Code taken off afterwards: OpenCode was not asked to have it, so nothing is made for it.
    let out = plan(&library, &folders, Agent::Claude, true);
    assert!(matches!(out.steps.as_slice(), [Step::Unlink { .. }]), "{:?}", out.steps);
    done(&out);
    assert!(!there(&link_of(&folders, Agent::OpenCode)));
}

#[test]
fn opencode_ticked_while_claude_code_is_not_gets_a_link_of_its_own() {
    let (_root, folders, library) = world("alone");
    let alone = plan(&library, &folders, Agent::OpenCode, false);
    assert!(matches!(alone.steps.as_slice(), [Step::Link { .. }]), "{:?}", alone.steps);
    done(&alone);
    assert!(library.is_our_link(&link_of(&folders, Agent::OpenCode)));
    assert!(covered(&library).is_empty());
    assert_eq!(chips(&library, &folders, "pdf").iter().find(|(agent, _)| *agent == Agent::OpenCode), Some(&(Agent::OpenCode, State::Installed)));
}

#[test]
fn a_note_is_no_state_where_claude_codes_link_is_gone_and_a_skill_that_leaves_is_not_put_back() {
    let (_root, folders, library) = world("gone");
    done(&plan(&library, &folders, Agent::Claude, false));
    done(&plan(&library, &folders, Agent::OpenCode, false));
    // Somebody took Claude Code's link away by hand: OpenCode reads nothing from it, and says so.
    crate::os_fs::remove_link(&link_of(&folders, Agent::Claude)).unwrap();
    assert_eq!(state_for(&library, &folders, Agent::OpenCode, "pdf"), State::Not);
    // Ticked again, it gets a link of its own, as when Claude Code is not there.
    let again = plan(&library, &folders, Agent::OpenCode, false);
    assert!(matches!(again.steps.as_slice(), [Step::Link { .. }]), "{:?}", again.steps);
    done(&again);
    assert_eq!(state_for(&library, &folders, Agent::OpenCode, "pdf"), State::Installed);

    // A skill that goes out of the library is taken from both without the second being made first.
    let (_root, folders, library) = world("leaving");
    done(&plan(&library, &folders, Agent::Claude, false));
    done(&plan(&library, &folders, Agent::OpenCode, false));
    let lines = forget(&library, &folders, "pdf");
    assert!(lines.iter().all(|line| !line.bad), "{lines:?}");
    assert!(!there(&link_of(&folders, Agent::Claude)) && !there(&link_of(&folders, Agent::OpenCode)));
    assert!(covered(&library).is_empty());
}

#[test]
fn something_of_opencodes_own_where_its_link_would_go_is_left_alone_and_not_noted() {
    let (_root, folders, library) = world("own");
    let own = link_of(&folders, Agent::OpenCode);
    std::fs::create_dir_all(&own).unwrap();
    std::fs::write(own.join("SKILL.md"), "my own").unwrap();
    done(&plan(&library, &folders, Agent::Claude, false));

    let for_opencode = plan(&library, &folders, Agent::OpenCode, false);
    assert!(for_opencode.left_alone() && matches!(for_opencode.steps.as_slice(), [Step::Refuse { .. }]), "{:?}", for_opencode.steps);
    assert!(covered(&library).is_empty());
    assert_eq!(std::fs::read_to_string(own.join("SKILL.md")).unwrap(), "my own");
}
