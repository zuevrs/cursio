//! Tests only: what the two sheets that take Cursio out decide with no window (`leave.rs`): which agents are out and why not, where the app stands for the last button, and the four
//! steps about the agents run on a home of the test's own through the stand-ins (`stand_in_tests.rs`): their order, what each takes out, a step that cannot be done, and that the one-agent
//! button of the Agents page (`Take Cursio out of it`) and the sheet leave the same files. Nothing here reaches beyond the test's folders.

use super::stand_in_tests::{Record, Stand, tree};
use super::*;
use crate::welcome::Agent;
use std::collections::BTreeSet;

fn has(agent: VendorId, hooks: bool, skill: bool, tools: bool, status_line: bool) -> Has {
    Has { agent, hooks, skill, tools, status_line }
}

#[test]
fn an_agent_with_nothing_of_cursios_left_is_out_whatever_was_said_and_one_that_has_something_is_told_by_its_cause_or_by_what_is_left() {
    let before = [has(VendorId::Claude, true, true, false, true), has(VendorId::Codex, true, false, true, false), has(VendorId::Cursor, false, true, false, false)];
    // Claude Code and Cursor Agent are clean afterwards, whatever a step said of them on the way; Codex still has its tools on its list.
    let after = [has(VendorId::Codex, false, false, true, false)];
    let said = [Trouble { agent: VendorId::Claude, text: "Claude Code: a line that no longer matters".to_string() }];
    let found = verdicts(&before, &after, &said);
    assert_eq!(found.iter().map(|one| one.agent).collect::<Vec<_>>(), [VendorId::Claude, VendorId::Codex, VendorId::Cursor], "in the order the agents had something");
    assert_eq!(found[0].why, None, "what an agent has no more is out, whatever was said");
    assert_eq!(found[2].why, None);
    let by_what_is_left = found[1].why.clone().expect("an agent that still has something is not out");
    assert!(!by_what_is_left.trim().is_empty(), "with no cause said it is told by what is left in it");
    // With a cause said by a step, it is the cause, as the step wrote it.
    let said = [Trouble { agent: VendorId::Codex, text: "Codex: its list cannot be edited".to_string() }];
    let found = verdicts(&before, &after, &said);
    assert_eq!(found[1].why.as_deref(), Some("Codex: its list cannot be edited"));
    assert_ne!(found[1].why.as_deref(), Some(by_what_is_left.as_str()));
    // An agent that was not read after the steps is out: it is not there to have anything.
    assert!(verdicts(&before, &[], &[]).iter().all(|one| one.why.is_none()));
    // And one that had nothing before is not in the list at all.
    assert!(verdicts(&[], &after, &said).is_empty());
}

#[test]
fn the_name_of_an_agent_is_taken_off_the_front_of_a_line_only_when_it_is_the_name_and_the_colon_and_nothing_else() {
    assert_eq!(without_name("Codex: its list cannot be edited", "Codex"), "its list cannot be edited");
    assert_eq!(without_name("its list cannot be edited", "Codex"), "its list cannot be edited");
    assert_eq!(without_name("Codex Pro: it is there", "Codex"), "Codex Pro: it is there", "another name that begins with it is no prefix of it");
    assert_eq!(without_name("Codex", "Codex"), "Codex", "a name with no line after it is left whole");
}

#[test]
fn the_last_button_moves_the_app_only_from_applications_and_shows_it_anywhere_else() {
    let home = Path::new("/Users/someone");
    let app = |at: &str| Some(PathBuf::from(at));
    assert_eq!(last_of(app("/Applications/Cursio.app").as_deref(), home), Last::Trash(PathBuf::from("/Applications/Cursio.app")));
    assert_eq!(last_of(app("/Users/someone/Applications/Cursio.app").as_deref(), home), Last::Trash(PathBuf::from("/Users/someone/Applications/Cursio.app")));
    for elsewhere in ["/Users/someone/Downloads/Cursio.app", "/Volumes/Cursio/Cursio.app", "/Applications/Tools/Cursio.app", "/Users/other/Applications/Cursio.app"] {
        assert_eq!(last_of(app(elsewhere).as_deref(), home), Last::Show(PathBuf::from(elsewhere)), "{elsewhere}");
    }
    assert_eq!(last_of(None, home), Last::NoApp, "a program that is not an app has nothing to move");
}

#[test]
fn the_agents_door_runs_the_four_steps_about_the_agents_and_the_mac_door_every_step_after_them() {
    assert_eq!(Which::Agents.steps(), AGENT_STEPS);
    assert_eq!(Which::Mac.steps(), uninstall::titles().len());
    assert!(Which::Agents.steps() < Which::Mac.steps(), "the Mac's door has steps that the agents' door has not");
    assert_eq!(AGENT_STEPS, 4, "hooks, the skill link, the tools and Claude Code's status line");
}

#[test]
fn the_sheet_says_that_the_login_item_is_on_only_where_it_is_this_installs_to_take_away() {
    use uninstall::Login;
    let says = |login| ahead_lines(&Ahead { links: Vec::new(), login, server: uninstall::Server::NotRunning, in_a_pane: false }, uninstall::LOGIN_AT);
    assert_eq!(says(Login::On), [tr!("On now")]);
    assert_eq!(says(Login::WaitingForApproval), [tr!("On now")]);
    // A login item that starts another install is not this one's to take away, and the sheet does not promise it: it says nothing under the step, as for one that is off or that it cannot read.
    for login in [Login::Off, Login::CannotTell, Login::Another, Login::NotHere] {
        assert!(says(login).is_empty(), "{login:?}: {:?}", says(login));
    }
}

// ---- the steps, on a home of the test's own -----------------------------------------------------------------------------------------

/// A home that is the test's own, with these agents set up in it as the page sets them up (`Set up`).
fn set_up(name: &str, agents: &[VendorId]) -> (PathBuf, Places) {
    let home = crate::testkit::scratch::fresh(&format!("leave-logic-{name}"));
    let places = Places::under(&home);
    places.library.ensure_builtin_skill("cursio").expect("the built-in skill");
    std::fs::create_dir_all(home.join(".claude")).unwrap();
    for &id in agents {
        let agent = Agent::from(id);
        assert!(agents_page::change(&places, agent, false).is_empty(), "{} is set up in the test's own home", agent.title());
    }
    (home, places)
}

fn hooks_stand(places: &Places, agent: VendorId) -> Option<welcome::Standing> {
    places.look(Agent::from(agent)).hooks
}

fn skill_stand(places: &Places, agent: VendorId) -> Option<crate::library::State> {
    places.look(Agent::from(agent)).skill
}

#[test]
fn the_sheet_reads_what_each_agent_has_from_the_pages_own_reading_and_from_the_lists_and_leaves_out_the_agents_that_have_nothing() {
    if !crate::testkit::links::allowed() {
        return;
    }
    let (home, places) = set_up("reads", &[VendorId::Claude, VendorId::Codex]);
    let stand = Stand::new(&home);
    stand.tools.lock().unwrap().listed.insert(VendorId::Codex);
    stand.tools.lock().unwrap().status_line = true;
    let have = stand.outside(places.clone()).agents_have();
    let who: BTreeSet<VendorId> = have.iter().map(|one| one.agent).collect();
    assert_eq!(who, BTreeSet::from([VendorId::Claude, VendorId::Codex]), "an agent with nothing of Cursio's is not in the plan");
    for one in &have {
        let look = places.look(Agent::from(one.agent));
        assert_eq!(one.hooks, look.hooks.as_ref().is_some_and(|hooks| matches!(hooks, welcome::Standing::Done | welcome::Standing::Some(..) | welcome::Standing::Untrusted | welcome::Standing::Old)), "{:?}", one.agent);
        assert_eq!(one.skill, look.skill == Some(crate::library::State::Installed), "{:?}", one.agent);
        assert_eq!(one.tools, one.agent == VendorId::Codex, "{:?}: the list is the one that the stand-in holds", one.agent);
        assert_eq!(one.status_line, one.agent == VendorId::Claude, "{:?}: only Claude Code has a status line to give back", one.agent);
    }
    assert!(have.iter().all(Has::any));
}

#[test]
fn the_four_steps_run_in_the_order_of_the_command_each_takes_out_its_own_and_every_agent_is_out_after_them() {
    if !crate::testkit::links::allowed() {
        return;
    }
    let (home, places) = set_up("order", &[VendorId::Claude, VendorId::Codex]);
    let stand = Stand::new(&home);
    {
        let mut tools = stand.tools.lock().unwrap();
        tools.listed.extend([VendorId::Claude, VendorId::Codex]);
        tools.status_line = true;
    }
    let (host, outside) = (stand.host(), stand.outside(places.clone()));
    let runner = Runner::new(&host, &*outside);
    let plan = outside.agents_have();
    assert_eq!(plan.len(), 2);
    let agents = [VendorId::Claude, VendorId::Codex];
    let skills: Vec<_> = agents.iter().map(|&agent| skill_stand(&places, agent)).collect();
    assert!(skills.contains(&Some(crate::library::State::Installed)), "the skill link is in at least one of them before the steps: {skills:?}");

    // Step 1: the hooks. The skill link, the tools and the status line are as they were.
    let first = runner.step(0, &plan);
    assert_eq!(first.came, Came::Done, "{first:?}");
    for (agent, skill) in agents.iter().zip(&skills) {
        assert!(!matches!(hooks_stand(&places, *agent), Some(welcome::Standing::Done | welcome::Standing::Some(..))), "{agent:?}: the hooks are out after the first step");
        assert_eq!(&skill_stand(&places, *agent), skill, "{agent:?}: the skill link waits for the second");
    }
    assert!(stand.record.of("tools off").is_empty() && stand.record.of("status line back").is_empty(), "the tools and the status line wait for their steps");

    // Step 2: the skill link, where it was.
    assert_eq!(runner.step(1, &plan).came, Came::Done);
    for (agent, skill) in agents.iter().zip(&skills) {
        let now = skill_stand(&places, *agent);
        if *skill == Some(crate::library::State::Installed) {
            assert_eq!(now, Some(crate::library::State::Not), "{agent:?}: the skill link is out after the second step");
        } else {
            assert_eq!(&now, skill, "{agent:?}: what is not Cursio's link is not touched");
        }
    }
    assert!(stand.record.of("tools off").is_empty());

    // Step 3: the tools, for each agent that has them on its list, one agent at a time. Step 4: the status line, once.
    assert_eq!(runner.step(2, &plan).came, Came::Done);
    let mut asked = stand.record.of("tools off");
    asked.sort();
    assert_eq!(asked, ["claude", "codex"].map(String::from), "each agent's list is asked about in its own turn");
    assert!(stand.tools.lock().unwrap().listed.is_empty());
    assert!(stand.record.of("status line back").is_empty());
    assert_eq!(runner.step(3, &plan).came, Came::Done);
    assert_eq!(stand.record.of("status line back").len(), 1);
    assert!(!stand.tools.lock().unwrap().status_line);

    // After the four, nothing of Cursio's is left in either agent, and every verdict says so.
    let after = outside.agents_have();
    assert!(after.is_empty(), "{after:?}");
    assert!(verdicts(&plan, &after, &[]).iter().all(|one| one.why.is_none()));
    assert!(stand.record.of("verb").is_empty(), "no step was run as the command line runs it");
    // The same steps again have nothing to do: the sheet may be pressed twice.
    let again = outside.agents_have();
    assert_eq!(runner.step(0, &again).came, Came::Nothing);
    assert_eq!(runner.step(3, &again).came, Came::Nothing);
}

#[test]
fn a_step_that_cannot_be_done_for_one_agent_is_told_for_that_agent_and_the_others_are_still_taken_out() {
    if !crate::testkit::links::allowed() {
        return;
    }
    let (home, places) = set_up("fails", &[VendorId::Claude, VendorId::Codex]);
    let stand = Stand::new(&home);
    {
        let mut tools = stand.tools.lock().unwrap();
        tools.listed.extend([VendorId::Claude, VendorId::Codex]);
        tools.refuse.insert(VendorId::Codex);
    }
    let (host, outside) = (stand.host(), stand.outside(places.clone()));
    let runner = Runner::new(&host, &*outside);
    let plan = outside.agents_have();
    let mut trouble = Vec::new();
    for at in 0..AGENT_STEPS {
        trouble.extend(runner.step(at, &plan).trouble);
    }
    // Only Codex's list was refused: the one cause, for the one agent, and the step that said it is the one that failed.
    assert_eq!(trouble.len(), 1, "{trouble:?}");
    assert_eq!(trouble[0].agent, VendorId::Codex);
    let after = outside.agents_have();
    assert_eq!(after.iter().map(|one| one.agent).collect::<Vec<_>>(), [VendorId::Codex], "Claude Code is out and Codex still has its tools: {after:?}");
    let found = verdicts(&plan, &after, &trouble);
    let claude = found.iter().find(|one| one.agent == VendorId::Claude).unwrap();
    let codex = found.iter().find(|one| one.agent == VendorId::Codex).unwrap();
    assert_eq!(claude.why, None);
    assert_eq!(codex.why.as_deref(), Some(trouble[0].text.as_str()), "the cause of the step is what the agent is told by");
    // The step of the tools failed as a whole, and says what the first cause was.
    let tools_step = runner.step(2, &plan);
    assert_eq!(tools_step.came, Came::Failed(trouble[0].text.clone()));
}

#[test]
fn hooks_that_cannot_be_read_are_not_taken_out_and_the_agent_says_why_it_is_not_out() {
    if !crate::testkit::links::allowed() {
        return;
    }
    let (home, places) = set_up("unreadable", &[VendorId::Claude, VendorId::Codex]);
    // Claude Code's settings stop being JSON, as a person's own edit can leave them.
    let file = places.hooks_file(Agent::Claude).expect("Claude Code's hooks are in a file of its folder");
    std::fs::write(&file, "{ \"hooks\": ").unwrap();
    let stand = Stand::new(&home);
    let (host, outside) = (stand.host(), stand.outside(places.clone()));
    let runner = Runner::new(&host, &*outside);
    let plan = outside.agents_have();
    assert!(plan.iter().any(|one| one.agent == VendorId::Claude && one.hooks), "settings that cannot be read are not taken for settings with no hooks in them: {plan:?}");
    let ran = runner.step(0, &plan);
    assert!(matches!(ran.came, Came::Failed(_)), "{ran:?}");
    assert!(ran.trouble.iter().all(|one| one.agent == VendorId::Claude), "only Claude Code's file was the trouble: {:?}", ran.trouble);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "{ \"hooks\": ", "a file that cannot be read is left exactly as it is");
    // The other three steps run after it, as the sheet runs them: Codex is out of everything whatever Claude Code's file is, and Claude Code says why it is not.
    let mut trouble = ran.trouble.clone();
    for at in 1..AGENT_STEPS {
        trouble.extend(runner.step(at, &plan).trouble);
    }
    let after = outside.agents_have();
    let found = verdicts(&plan, &after, &trouble);
    assert!(found.iter().any(|one| one.agent == VendorId::Claude && one.why.is_some()));
    assert!(found.iter().any(|one| one.agent == VendorId::Codex && one.why.is_none()), "Codex is out of everything whatever Claude Code's file is: {found:?}");
}

#[test]
fn the_button_of_one_agent_and_the_two_steps_of_the_sheet_leave_the_same_files() {
    if !crate::testkit::links::allowed() {
        return;
    }
    // Two homes set up alike: in one the page's own `Take Cursio out of it` is pressed, in the other the two steps that the sheet runs for the agent.
    let (home_a, places_a) = set_up("same-a", &[VendorId::Claude, VendorId::Codex]);
    let (home_b, places_b) = set_up("same-b", &[VendorId::Claude, VendorId::Codex]);
    assert_eq!(tree(&home_a), tree(&home_b), "the two homes begin alike");
    for id in [VendorId::Claude, VendorId::Codex] {
        let agent = Agent::from(id);
        assert!(agents_page::change(&places_a, agent, true).is_empty());
        assert!(agents_page::take_out_skill(&places_b, agent).is_empty());
        assert!(agents_page::take_out_hooks(&places_b, agent).is_empty());
    }
    assert_eq!(tree(&home_a), tree(&home_b), "one way to take Cursio out of an agent");
}

#[test]
fn a_window_that_keeps_its_data_apart_takes_nothing_out_of_the_folders_of_the_agents_and_says_so() {
    if !crate::testkit::links::allowed() {
        return;
    }
    let (home, _own) = set_up("trial", &[VendorId::Claude, VendorId::Codex]);
    let data = crate::testkit::scratch::fresh("leave-logic-trial-data");
    let trial = Places::trial_under(&data, &home);
    assert!(trial.keeps_apart());
    let before = tree(&home);
    for id in [VendorId::Claude, VendorId::Codex] {
        let agent = Agent::from(id);
        assert!(!agents_page::take_out_skill(&trial, agent).is_empty(), "it says that it left the folders alone");
        assert!(!agents_page::take_out_hooks(&trial, agent).is_empty());
    }
    assert_eq!(tree(&home), before, "nothing was taken out");
    assert!(!Places::under(&home).keeps_apart());
}

#[test]
fn the_record_of_a_stand_in_keeps_what_it_was_asked_in_order() {
    let record = Record::default();
    record.note("tools off claude");
    record.note("status line back");
    record.note("tools off codex");
    assert_eq!(record.of("tools off"), ["claude", "codex"].map(String::from));
    assert_eq!(record.lines().len(), 3);
}

#[test]
fn the_head_of_the_done_sheet_counts_the_agents_in_the_form_of_their_number() {
    // A person with one agent, whose one step failed, is told of 1 agent and not of "1 agents"; the sentence for every agent is not touched by it.
    let _english = crate::testkit::i18n::forced::speak(crate::i18n::Lang::En);
    let one = out_words(0, 1);
    assert!(one.contains("1 agent") && !one.contains("1 agents"), "{one}");
    assert!(out_words(1, 3).contains("3 agents"), "{}", out_words(1, 3));
    assert!(out_words(2, 2).contains("all 2 agents"), "{}", out_words(2, 2));
    // In Russian the noun after the number has the form of the number: 1 агента, 2 агентов, 5 агентов, 21 агента.
    let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
    for (all, noun) in [(1, "агента"), (2, "агентов"), (5, "агентов"), (11, "агентов"), (21, "агента"), (22, "агентов")] {
        let said = out_words(0, all);
        assert!(said.contains(&format!("{all} {noun}")), "{said}");
    }
}
