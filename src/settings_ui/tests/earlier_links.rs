//! What a link that an earlier Cursio window left in an agent's folder of skills is to Settings, Agents: one that leads to the library of a window that is gone is made again by a
//! Set up (and the row is on after it), one that leads to another Cursio's copy that is still there is left, and the row says so. A throwaway home of the test's own; no agent's real
//! folder is looked at or touched.

// The one test of this file makes a link, which needs a Unix, so the imports are a Unix's too: Windows would count them unused.
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::library::Agent as Who;
#[cfg(unix)]
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use agents_page::{Places, Setup, change, setup_of};

#[cfg(unix)]
#[test]
fn a_set_up_makes_a_link_to_a_gone_library_again_and_leaves_another_cursios_copy_and_the_row_says_so() {
    let root = Scratch::new("earlier-links");
    root.create();
    let places = Places::under(root.path());
    places.library.ensure_builtin_skill("cursio").expect("the built-in skill");
    let (claude, codex) = (places.folders.skills_dir(Who::Claude).unwrap(), places.folders.skills_dir(Who::Codex).unwrap());
    std::fs::create_dir_all(&claude).unwrap();
    std::fs::create_dir_all(&codex).unwrap();
    // Claude Code: a link into the library of a window that was thrown away. Codex: a link into another Cursio's library, whose copy is still there.
    std::os::unix::fs::symlink(root.join("cursio-trial-window/home/library/skills/cursio"), claude.join("cursio")).unwrap();
    let there = root.join("other-cursio/library/skills/cursio");
    std::fs::create_dir_all(&there).unwrap();
    std::fs::write(there.join("SKILL.md"), "another Cursio's").unwrap();
    std::os::unix::fs::symlink(&there, codex.join("cursio")).unwrap();

    let setup = |agent: welcome::Agent| setup_of(&places.look(agent));
    assert_eq!(setup(welcome::Agent::Claude), Setup::Off, "a link that leads nowhere gives the agent nothing");

    let trouble = change(&places, welcome::Agent::Claude, false);
    assert!(trouble.is_empty(), "{trouble:?}");
    assert_eq!(setup(welcome::Agent::Claude), Setup::On, "the link is made again, and the agent is set up");
    assert_eq!(std::fs::read_link(claude.join("cursio")).unwrap(), places.library.skill_dir("cursio"));

    let trouble = change(&places, welcome::Agent::Codex, false);
    assert!(trouble.is_empty(), "left alone is no failure: {trouble:?}");
    match setup(welcome::Agent::Codex) {
        Setup::Left(why) => assert!(why.contains("another Cursio's copy"), "{why}"),
        other => panic!("left alone, said {other:?}"),
    }
    assert_eq!(std::fs::read_link(codex.join("cursio")).unwrap(), there, "the link is left as it is");
    assert_eq!(std::fs::read_to_string(there.join("SKILL.md")).unwrap(), "another Cursio's");
}
