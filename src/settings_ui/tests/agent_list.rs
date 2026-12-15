//! The one list of agents: what Cursio can set up in each agent, how far each is set up, what each row says and has, and what Set up
//! writes. Everything here is a function of facts, or reads and writes a throwaway home of its own: no real agent's folder is
//! looked at or touched, and no agent is run.

use super::*;
use crate::catalogue::{self, Entry, State};
use crate::library::{Agent as Who, State as Has};
use crate::welcome::Standing as Hooks;
use agents_page::{Can, Look, Places, Setup, can_of, change, follows, line_of, opens_as, setup_of, setup_words, status_of};
use catalogue_page::rows::{self, Step};

fn entry(name: &str) -> Entry {
    Entry {
        id: catalogue::slug(name),
        name: name.to_string(),
        kind: catalogue::Kind::Acp,
        command: vec![name.to_lowercase()],
        how_to_install: Vec::new(),
        homepage: String::new(),
        auth: Vec::new(),
        notes: String::new(),
        cwd: None,
        needs: name.to_lowercase(),
        own: false,
    }
}

fn throwaway(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-agent-list-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn each_agent_of_the_first_run_can_have_hooks_and_a_skill_but_omp_has_no_hooks_and_two_have_no_skill() {
    use welcome::Agent as A;
    // Mended to the new fact (the card of Droid): its card names no hooks and no folder of skills, so there is nothing of Cursio's to put into it, and the table said nine.
    let droid = A::of_program("droid").expect("Droid has a card");
    // The twelfth card has no constant (a card added later needs none): it is found by its card.
    let antigravity = A::all().iter().copied().find(|agent| agent.id() == crate::vendors::VendorId::Antigravity).expect("Antigravity is an agent of the first run");
    let table = [
        (A::Claude, true, true),
        (A::Codex, true, true),
        (A::Cursor, true, true),
        (A::Pi, true, true),
        (A::OpenCode, true, true),
        // dsh reads `~/.dsh/skills` (its own docs, `p3_11_dsh_skills`; it was one of the three here that had no folder of skills).
        (A::Dsh, true, true),
        // omp tells Cursio how it is by itself: a skill, and nothing for hooks.
        (A::Omp, false, true),
        // These two have a place for hooks and no folder of skills.
        (A::Gemini, true, false),
        (A::Grok, true, false),
        // Mended to the new fact (the real Droid 1.17.0, 2026-11-21, `vendors/droid_hooks_tests.rs`): Droid's card has hooks now (`hooks.json` of its folder), and still no folder of skills; the row said that there was
        // nothing of Cursio's to put into it.
        (droid, true, false),
        // Hermes Agent has no folder of skills. Its card said no hooks (what its Thread says comes over its protocol), so its row said nothing of being set up.
        // Mended to the new fact (the real Hermes 0.23.2, 2026-11-21, `vendors/hermes_hooks_tests.rs`): its card has hooks now (a `hooks:` block of `config.yaml` and Cursio's pairs in its allowlist).
        (A::from(crate::vendors::VendorId::Hermes), true, false),
        // Mended to the new fact (a real `agy` 1.5.11, 2026-11-21, `vendors/antigravity_hooks_tests.rs`): Antigravity's card has hooks now (its named hook `cursio` in `config/hooks.json`), and its skills are not in a
        // folder under its own, so there is no skill of Cursio's to give it; the row said that nothing was written for it.
        (antigravity, true, false),
        // Mended to the new fact (the real look of Devin's card): Devin has hooks that Cursio sets up now (six events of a run were seen) and no folder of skills that is known.
        (A::from(crate::vendors::VendorId::Devin), true, false),
    ];
    assert_eq!(table.len(), A::all().len(), "every agent of the first run is in the table");
    for (agent, hooks, skill) in table {
        assert_eq!(can_of(agent), Can { hooks, skill }, "{}", agent.title());
    }
}

#[test]
fn a_row_is_an_agent_of_the_first_run_by_its_name_and_by_nothing_else() {
    assert_eq!(follows(&entry("Claude Code")), Some(welcome::Agent::Claude));
    assert_eq!(follows(&entry("Cursor Agent")), Some(welcome::Agent::Cursor));
    assert_eq!(follows(&entry("omp")), Some(welcome::Agent::Omp));
    // What is only like a name is not one, and an agent that the first run does not know has nothing to set up.
    assert_eq!(follows(&entry("claude code")), None);
    assert_eq!(follows(&entry("Claude")), None);
    assert_eq!(follows(&entry("Goose")), None);
    // The person's own agent that is called as a known one is it: the catalogue reads it so too (`signed_in_evidence`).
    assert_eq!(follows(&Entry { own: true, ..entry("Codex") }), Some(welcome::Agent::Codex));
}

#[test]
fn how_far_an_agent_is_set_up_is_read_from_the_state_of_its_hooks_and_of_its_skill() {
    let look = |hooks: Option<Hooks>, skill: Option<Has>| setup_of(&Look { hooks, skill, ..Look::default() });
    let different = || Has::Different("~/.claude/skills/cursio is a folder of its own".to_string());
    // Both in place, neither, one of the two.
    assert_eq!(look(Some(Hooks::Done), Some(Has::Installed)), Setup::On);
    assert_eq!(look(Some(Hooks::Open), Some(Has::Not)), Setup::Off);
    assert_eq!(look(Some(Hooks::Absent), Some(Has::Not)), Setup::Off);
    assert_eq!(look(Some(Hooks::Done), Some(Has::Not)), Setup::Part(vec!["skill"]));
    assert_eq!(look(Some(Hooks::Open), Some(Has::Installed)), Setup::Part(vec!["status"]));
    // Some of the hooks, Codex's trust that it has not been told, an older extension of pi or OpenCode: in place, and not all of it.
    assert_eq!(look(Some(Hooks::Some(2, 7)), Some(Has::Not)), Setup::Part(vec!["part of the status", "skill"]));
    assert_eq!(look(Some(Hooks::Untrusted), Some(Has::Installed)), Setup::Part(vec!["trust for the status"]));
    assert_eq!(look(Some(Hooks::Old), Some(Has::Installed)), Setup::Part(vec!["the newer extension"]));
    // What cannot be read, and a skill that is somebody else's, are left alone, and the row says why.
    assert_eq!(look(Some(Hooks::Trouble("settings.json is not valid JSON".to_string())), Some(Has::Not)), Setup::Left("settings.json is not valid JSON".to_string()));
    assert_eq!(look(Some(Hooks::Done), Some(different())), Setup::Left("~/.claude/skills/cursio is a folder of its own".to_string()));
    // An agent with a skill and no hooks (omp), and one with hooks and no skill (Gemini), are set up when the one they have is in place.
    assert_eq!((look(None, Some(Has::Installed)), look(None, Some(Has::Not))), (Setup::On, Setup::Off));
    assert_eq!((look(Some(Hooks::Done), None), look(Some(Hooks::Open), None)), (Setup::On, Setup::Off));
    assert_eq!(look(None, None), Setup::Nothing);
}

#[test]
fn a_row_says_how_far_the_agent_is_set_up_and_why_it_has_one_of_the_two_only() {
    let both = Can { hooks: true, skill: true };
    // A row says only how the agent stands: what Set up does is said once, in the head of the list, and not again under every name (P3-6).
    let (on, look_at) = setup_words(both, &Setup::On).unwrap();
    assert_eq!((on.as_str(), look_at), ("Set up.", false));
    let (off, look_at) = setup_words(both, &Setup::Off).unwrap();
    assert_eq!(off, "Not set up.", "the sentence of the head is not said again on a row");
    assert!(!look_at, "an agent that is not set up is nothing to look at");
    let (part, look_at) = setup_words(both, &Setup::Part(vec!["status", "skill"])).unwrap();
    assert_eq!((part.as_str(), look_at), ("Partly set up. Missing: status, skill.", true));
    let (left, look_at) = setup_words(both, &Setup::Left("a folder of its own".to_string())).unwrap();
    assert_eq!((left.as_str(), look_at), ("Left alone: a folder of its own", true));
    // The agents that have the one of the two say why they have not both.
    let (gemini, _) = setup_words(Can { hooks: true, skill: false }, &Setup::On).unwrap();
    assert_eq!(gemini, "Set up. No skill to teach.");
    let (gemini_off, _) = setup_words(Can { hooks: true, skill: false }, &Setup::Off).unwrap();
    assert_eq!(gemini_off, "Not set up. No skill to teach.");
    let (omp, _) = setup_words(Can { hooks: false, skill: true }, &Setup::Off).unwrap();
    assert_eq!(omp, "Not set up. It tells Cursio its status by itself.");
    let (omp_on, _) = setup_words(Can { hooks: false, skill: true }, &Setup::On).unwrap();
    assert_eq!(omp_on, "Set up. It tells Cursio its status by itself.");
    // Where there is nothing to set up, a row says nothing of it.
    assert_eq!(setup_words(Can { hooks: false, skill: false }, &Setup::Nothing), None);
    assert_eq!(setup_words(both, &Setup::Nothing), None);
}

#[test]
fn the_one_sentence_over_the_page_has_no_jargon_and_what_set_up_does_is_said_in_its_tooltip() {
    // the calm Agents page (build6_settings_agents): the paragraph of two sentences that headed the list is gone. The page has one plain
    // sentence over it, and what Set up does is the tooltip of its button on the page of an agent, said where it is wanted.
    let sentence = rows::SENTENCE;
    assert!(sentence.ends_with('.') && !sentence.contains(". "), "one sentence: {sentence}");
    let lower = sentence.to_lowercase();
    for jargon in ["hook", "skill", "mcp", "acp", "set up", "check"] {
        assert!(!lower.contains(jargon), "{jargon} is not said over the list: {sentence}");
    }
    assert!(!rows::SET_UP_TIP.is_empty() && !rows::SET_UP_TIP.ends_with('.'), "a tooltip is a line, not a paragraph: {}", rows::SET_UP_TIP);
    assert!(rows::SET_UP_TIP.contains("works or waits") && rows::SET_UP_TIP.contains("teaches"), "{}", rows::SET_UP_TIP);
    // And no row says it again, in any state of any of the three kinds of agent.
    for can in [Can { hooks: true, skill: true }, Can { hooks: true, skill: false }, Can { hooks: false, skill: true }] {
        for setup in [Setup::On, Setup::Off, Setup::Part(vec!["skill"])] {
            let (words, _) = setup_words(can, &setup).unwrap();
            assert!(!words.contains("teaches") && !words.contains("Status shows") && !words.contains("works or waits"), "{words}");
        }
    }
}

#[test]
fn the_state_of_an_agent_is_said_in_one_word_that_checking_hides() {
    assert_eq!(status_of(&State::Ready, false), "ready");
    assert_eq!(status_of(&State::NeedsSignIn, false), "needs sign-in");
    assert_eq!(status_of(&State::Found, false), "found");
    assert_eq!(status_of(&State::Failed("no".into()), false), "check failed");
    assert_eq!(status_of(&State::NotFound, false), "not found");
    assert_eq!(status_of(&State::Ready, true), "checking\u{2026}");
}

#[test]
fn rows_for_a_table_of_agent_states_have_the_status_the_choice_the_word_and_the_one_button_that_the_state_gives() {
    // the calm Agents page (build6_settings_agents): the Set up switch is gone, and what it was is how far the row is set up (`setup`),
    // the word the row shows (one of five) and the ONE button it has at rest.
    // What each agent's files say, as the table gives it: the rows are decided from facts, and read no file.
    let on = |agent: welcome::Agent| match agent {
        welcome::Agent::Omp => Look { hooks: None, skill: Some(Has::Installed), ..Look::default() },
        welcome::Agent::Gemini => Look { hooks: Some(Hooks::Done), skill: None, ..Look::default() },
        _ => Look { hooks: Some(Hooks::Done), skill: Some(Has::Installed), ..Look::default() },
    };
    let off = |agent: welcome::Agent| match agent {
        welcome::Agent::Omp => Look { hooks: None, skill: Some(Has::Not), ..Look::default() },
        welcome::Agent::Gemini => Look { hooks: Some(Hooks::Open), skill: None, ..Look::default() },
        _ => Look { hooks: Some(Hooks::Open), skill: Some(Has::Not), ..Look::default() },
    };
    let mine = Entry { own: true, ..entry("My agent") };
    // (the entry, its state, whether the config has it open as a thread, whether it opens both ways, the files' look,
    //  the status that is said, the choice, how far it is set up, the word of the row, its one button)
    type Row<'a> = (Entry, State, bool, bool, &'a dyn Fn(welcome::Agent) -> Look, &'static str, Option<bool>, Setup, &'static str, &'static str);
    let table: [Row; 9] = [
        // Found and signed in, set up: ready, and nothing to press. Found and needing to sign in, not set up: the word is the sign-in's.
        (entry("Claude Code"), State::Ready, true, true, &on, "ready", Some(true), Setup::On, "Ready", "no button"),
        (entry("Codex"), State::NeedsSignIn, false, true, &off, "needs sign-in", Some(false), Setup::Off, "Needs sign-in", "Sign in"),
        // Found and never asked, the one with a skill and no hooks (found: nothing says that it is signed in, so the word is not ready, and nothing is left to press), the one with hooks and no
        // skill (one step left). MENDED to the new fact: the row of a program that was only found says `Installed`, not `Found`.
        (entry("omp"), State::Found, true, true, &on, "found", Some(true), Setup::On, "Installed", "no button"),
        (entry("Gemini CLI"), State::Found, false, true, &off, "found", Some(false), Setup::Off, "Needs setup", "Set up"),
        // Not on this computer: nothing is set up in what is not there, though the choice of how it would open is the person's. This
        // entry has no line to install it by (as dsh has none; Grok had none until 2026-11-19), so the row has no button.
        (entry("Cursor Agent"), State::NotFound, true, true, &on, "not found", Some(true), Setup::Nothing, "Not installed", "no button"),
        // The person's own agent, and one that Cursio has no hooks or skill for: a row, a state and nothing to set up; one way to open.
        (mine, State::Found, false, false, &on, "found", None, Setup::Nothing, "Installed", "no button"),
        (entry("Goose"), State::Ready, false, false, &on, "ready", None, Setup::Nothing, "Ready", "no button"),
        // A check that failed (the fifth word, and Check again as its button), and one that is set up.
        (entry("OpenCode"), State::Failed("did not answer".to_string()), false, true, &off, "check failed", Some(false), Setup::Off, "Check failed", "Check"),
        (entry("pi"), State::Found, false, true, &on, "found", Some(false), Setup::On, "Installed", "no button"),
    ];
    for (entry, state, thread, both, look, status, opens, setup, word, button) in table {
        let line = line_of(&entry, &state, false, both.then_some(thread), look);
        assert_eq!((line.status, line.opens, line.setup.clone()), (status, opens, setup), "{} ({state:?})", entry.name);
        let stand = rows::stand_of(&state, &line);
        let step = rows::step_of(&entry, &line, stand).map_or("no button", Step::label);
        assert_eq!((rows::word_of(stand, None), step), (word, button), "{} ({state:?})", entry.name);
    }
    // While Check asks it, the word says so, and nothing else about the row moves.
    let checking = line_of(&entry("Claude Code"), &State::Ready, true, Some(true), &on);
    assert_eq!((checking.status, checking.opens, checking.setup), ("checking\u{2026}", Some(true), Setup::On));
    assert_eq!(rows::working_of(true, None), Some("Checking\u{2026}"));
    assert_eq!(rows::working_of(false, Some(true)), Some("Setting up\u{2026}"));
    assert_eq!(rows::working_of(false, Some(false)), Some("Taking out\u{2026}"));
    assert_eq!(rows::working_of(false, None), None);
}

/// The row of the list and the line of what was heard of the agent both tell where it opens by this one answer (`opens_as`).
#[test]
fn where_an_agent_opens_is_the_choice_of_its_person_for_an_agent_of_two_ways_and_none_for_an_agent_of_one() {
    let claude = entry("Claude Code");
    let screen = crate::config::Config::parse("own_screen_agents = [\"Claude Code\"]\n").unwrap();
    assert_eq!(opens_as(&crate::config::Config::default(), &claude), Some(true), "a Thread where nothing is said");
    assert_eq!(opens_as(&screen, &claude), Some(false), "the Terminal where the list says it");
    let word = crate::config::Config::parse("own_screen_agents = [\"Claude Code\"]\n\n[agent_start.claude]\nopen_in = \"thread\"\n").unwrap();
    assert_eq!(opens_as(&word, &claude), Some(true), "the word of its card beats the older list");
    // An agent that has no other form, and a program of the person's own that goes by no name of the table's: there is no choice to ask, whatever the config says.
    for config in [&crate::config::Config::default(), &screen] {
        assert_eq!(opens_as(config, &entry("Aider")), None, "Aider has no Thread of its own");
        assert_eq!(opens_as(config, &Entry { own: true, ..entry("My agent") }), None);
    }
}

#[test]
fn a_row_that_is_part_way_set_up_needs_one_step_so_that_set_up_finishes_it() {
    // the calm Agents page (build6_settings_agents): the switch that stood at off so that turning it on finished the job is the word `Needs
    // one step` and its button, Set up, which finishes it the same way.
    let part = |_: welcome::Agent| Look { hooks: Some(Hooks::Done), skill: Some(Has::Not), ..Look::default() };
    let claude = entry("Claude Code");
    let line = line_of(&claude, &State::Ready, false, Some(true), &part);
    assert_eq!(line.setup, Setup::Part(vec!["skill"]));
    let stand = rows::stand_of(&State::Ready, &line);
    assert_eq!(rows::word_of(stand, None), "Needs setup");
    assert_eq!(rows::step_of(&claude, &line, stand), Some(Step::SetUp(welcome::Agent::Claude)));
    // What Cursio cannot read, or what is somebody else's, is left alone: the row is ready, has no button, and its panel says why.
    let left = |_: welcome::Agent| Look { hooks: Some(Hooks::Trouble("not JSON".to_string())), skill: Some(Has::Not), ..Look::default() };
    let line = line_of(&claude, &State::Ready, false, Some(true), &left);
    assert_eq!(line.setup, Setup::Left("not JSON".to_string()));
    let stand = rows::stand_of(&State::Ready, &line);
    assert_eq!((rows::word_of(stand, None), rows::step_of(&claude, &line, stand)), ("Ready", None));
}

#[test]
fn the_set_up_switch_puts_hooks_and_skill_into_each_agent_in_a_throwaway_home_and_turning_it_off_takes_only_cursios_out() {
    if !crate::testkit::links::allowed() { return; }
    use welcome::Agent as A;
    let home = throwaway("switch");
    let places = Places::under(&home);
    places.library.ensure_builtin_skill("cursio").expect("the built-in skill");
    // Claude has a hook of the person's own in its settings: taking Cursio out leaves it.
    std::fs::create_dir_all(home.join(".claude")).unwrap();
    let mine = r#"{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"my-own-hook"}]}]}}"#;
    std::fs::write(home.join(".claude/settings.json"), mine).unwrap();
    let setup = |agent: A| setup_of(&places.look(agent));
    for agent in [A::Claude, A::Codex, A::Cursor, A::Gemini, A::Grok, A::Dsh, A::Omp] {
        assert_eq!(setup(agent), Setup::Off, "{} is not set up to begin with", agent.title());
        let trouble = change(&places, agent, false);
        assert!(trouble.is_empty(), "{}: {trouble:?}", agent.title());
        assert_eq!(setup(agent), Setup::On, "{} is set up after the switch is turned on", agent.title());
    }
    // The skill is a link in the folder of each that has one; the hooks are in the file of each that has them. dsh is one that has a folder
    // since `p3_11_dsh_skills` (it reads `~/.dsh/skills`); it was not in this list because it had none.
    for who in [Who::Claude, Who::Codex, Who::Cursor, Who::Omp, Who::Dsh] {
        let link = places.folders.skills_dir(who).unwrap().join("cursio");
        assert!(link.join("SKILL.md").is_file(), "{who:?}: the skill is linked at {}", link.display());
    }
    let claude = std::fs::read_to_string(home.join(".claude/settings.json")).unwrap();
    assert!(claude.contains("SessionStart") && claude.contains("my-own-hook"), "{claude}");
    // An agent with no skills folder has no skill written for it, and an agent with no hooks no hooks.
    assert!(!places.folders.gemini.join("skills").exists());
    assert!(!home.join(".omp/agent/settings.json").exists() && !home.join(".omp/agent/hooks.json").exists());

    for agent in [A::Claude, A::Codex, A::Cursor, A::Gemini, A::Grok, A::Dsh, A::Omp] {
        let trouble = change(&places, agent, true);
        assert!(trouble.is_empty(), "{}: {trouble:?}", agent.title());
        assert_eq!(setup(agent), Setup::Off, "{} is taken out after the switch is turned off", agent.title());
    }
    let cleaned = std::fs::read_to_string(home.join(".claude/settings.json")).unwrap();
    assert!(cleaned.contains("my-own-hook") && !cleaned.contains("SessionStart"), "{cleaned}");
    assert!(!places.folders.skills_dir(Who::Claude).unwrap().join("cursio").exists());
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn a_skill_that_is_somebody_elses_is_left_alone_and_the_switch_says_why() {
    let home = throwaway("different");
    let places = Places::under(&home);
    places.library.ensure_builtin_skill("cursio").expect("the built-in skill");
    // A folder of the person's own where the link would go.
    let skills = places.folders.skills_dir(Who::Claude).unwrap();
    std::fs::create_dir_all(skills.join("cursio")).unwrap();
    std::fs::write(skills.join("cursio/SKILL.md"), "mine").unwrap();
    // MENDED to the new fact: what the agent has of its own where the link would go is left alone and is no failure, so a Set up has no line to report (it reported one, and the
    // first screen stayed on it for an agent that was in no trouble). The row below still says that it was left alone, and why.
    let trouble = change(&places, welcome::Agent::Claude, false);
    assert!(trouble.is_empty(), "{trouble:?}");
    assert_eq!(std::fs::read_to_string(skills.join("cursio/SKILL.md")).unwrap(), "mine", "the person's folder is left as it is");
    match setup_of(&places.look(welcome::Agent::Claude)) {
        Setup::Left(why) => assert!(why.contains("folder of its own"), "{why}"),
        other => panic!("left alone, said {other:?}"),
    }
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn an_extension_of_pi_or_opencode_is_written_in_a_throwaway_home_as_the_skill_is() {
    if !crate::testkit::links::allowed() { return; }
    use welcome::Agent as A;
    let home = throwaway("extension");
    let places = Places::under(&home);
    places.library.ensure_builtin_skill("cursio").expect("the built-in skill");
    for agent in [A::Pi, A::OpenCode] {
        assert!(change(&places, agent, false).is_empty());
        // MENDED to the new fact (fix365, the owner's A741): the extension is written in the test's own folder as `cursio hooks install` writes it in the real
        // one, so a test that presses `Install extension` can see a file change. It was left out, the agent stood `Part(status)` after a Set up, and no test
        // of that button proved anything of it.
        assert_eq!(setup_of(&places.look(agent)), Setup::On, "{}", agent.title());
        let which = crate::plugins::Which::from_word(agent.spec().key).expect("pi and OpenCode have an extension");
        let who = Who::try_from(crate::vendors::VendorId::from(agent)).expect("and a folder of the library");
        assert!(which.file_in(places.folders.folder(who)).is_file(), "{}: the extension is in its folder", agent.title());
    }
    let _ = std::fs::remove_dir_all(&home);
}
