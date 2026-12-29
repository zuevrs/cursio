//! What a profile comes to (build150 t2, research31d R10): the line that starts it, what a Manager reads of it in `agent list`, and why one cannot be
//! started from, in words. Nothing runs: the programs are stand-in files in a folder of the test's own, which are looked for and never started.

use super::*;
use crate::catalogue::RosterEntry;

fn profile(name: &str, agent: &str, model: Option<&str>, effort: Option<&str>, mode: Option<&str>, when: Option<&str>) -> ProfileConfig {
    let own = |word: Option<&str>| word.map(str::to_string);
    ProfileConfig { name: name.into(), agent: agent.into(), model: own(model), effort: own(effort), mode: own(mode), when_to_use: own(when) }
}

fn review() -> ProfileConfig {
    profile("Review", "claude", Some("opus"), Some("high"), Some("plan"), Some("A second look at a change before it is merged"))
}

fn config_with(profiles: Vec<ProfileConfig>) -> Config {
    Config { profiles, ..Config::default() }
}

/// A folder with stand-ins for `programs`, and the path to it as a list of one. On Windows a program is a file with the ending of one (`claude.cmd`, which is what npm makes of an
/// agent): it is looked for and never started.
fn bin_with(tag: &str, programs: &[&str]) -> Vec<PathBuf> {
    let dir = std::env::temp_dir().join(format!("cursio-profiles-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for program in programs {
        #[cfg(unix)]
        crate::testkit::stage::executable(&dir.join(program), "#!/bin/sh\nexit 0\n");
        #[cfg(windows)]
        std::fs::write(dir.join(format!("{program}.cmd")), "@exit /b 0\r\n").unwrap();
    }
    vec![dir]
}

fn tidy(dirs: &[PathBuf]) {
    for dir in dirs {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn a_profile_comes_to_the_line_of_a_thread_with_its_model_effort_and_mode_before_the_agents_own_words() {
    let dirs = bin_with("line", &["claude", "npx"]);
    let config = config_with(vec![review()]);
    // The name is found in any case, with the spaces of a typed word.
    let resolved = resolve(&config, "  REVIEW ", &dirs).expect("an installed agent");
    assert_eq!(resolved.card, VendorId::Claude);
    let (line, thread) = line_for(&resolved, None).unwrap();
    assert!(thread, "{line}");
    let (ours, agents) = line.split_once(" -- ").expect("the agent's own words follow a `--`");
    assert!(ours.contains("--model opus") && ours.contains("--effort high") && ours.contains("--mode plan"), "{line}");
    assert!(agents.contains("claude-agent-acp"), "{line}");
    assert!(agents::acp_command_of(&line).is_some(), "it is still a Thread's line: {line}");
    // A Manager's `--model` says another model, and the profile's own is not on the line at all.
    let (other, _) = line_for(&resolved, Some("sonnet")).unwrap();
    assert!(other.contains("--model sonnet") && !other.contains("opus"), "{other}");
    // A profile that says nothing but its agent starts exactly what `agent start claude` starts.
    let plain = resolve(&config_with(vec![profile("Plain", "claude", None, None, None, None)]), "plain", &dirs).unwrap();
    let found = found_in(&config, &dirs);
    let as_started = crate::control::with_agent_model(agents::start_line(&["claude".to_string()], &config, &found), None).unwrap();
    assert_eq!(line_for(&plain, None).unwrap(), as_started);
    // A mode typed as the name of a row of the card, or in another case, goes on the line as the card's id: the power of the start is read from it
    // there, and the agent is asked for it word for word. A word that no row names is handed on as it was.
    for (typed, id) in [("Plan", "plan"), ("PLAN", "plan"), ("accept edits", "acceptEdits"), ("Accept Edits", "acceptEdits"), ("acceptEdits", "acceptEdits"), ("brand-new", "brand-new")] {
        let by_hand = resolve(&config_with(vec![profile("Typed", "claude", None, None, Some(typed), None)]), "typed", &dirs).unwrap();
        let (typed_line, _) = line_for(&by_hand, None).unwrap();
        assert!(typed_line.contains(&format!("--mode {id} -- ")), "{typed}: {typed_line}");
    }
    // The agent may be written as its program or its name: the card is the same one.
    let by_name = resolve(&config_with(vec![profile("Named", "Claude Code", None, None, None, None)]), "named", &dirs).unwrap();
    assert_eq!(by_name.card, VendorId::Claude);
    tidy(&dirs);
}

#[test]
fn a_profile_that_cannot_be_started_from_says_why_in_words_and_no_line_is_made() {
    let dirs = bin_with("why", &["claude", "npx"]);
    let none = Config::default();
    let said = resolve(&none, "Review", &dirs).unwrap_err();
    assert_eq!(said, "no profile is called Review: none is set (Settings, Agents, Profiles)");
    let config = config_with(vec![review(), profile("Quick", "claude", None, None, None, None)]);
    assert_eq!(resolve(&config, "Nope", &dirs).unwrap_err(), "no profile is called Nope (profiles: Review, Quick)");
    assert!(resolve(&config, "   ", &dirs).unwrap_err().starts_with("no profile is called "), "an empty name is no profile");
    // The cards are the only list of agents: a profile that names another is kept in the file and cannot start anything.
    let strange = config_with(vec![profile("Odd", "aider", None, None, None, None)]);
    let said = resolve(&strange, "odd", &dirs).unwrap_err();
    assert!(said.starts_with("profile Odd names aider, which is no agent that Cursio knows ("), "{said}");
    assert!(said.contains("claude") && said.contains("dsh") && said.contains("antigravity"), "the cards are named, the last of them too: {said}");
    // An agent that is a card and is not here is told with its program, and the same list has the way to install it (Find an agent).
    let said = resolve(&config_with(vec![profile("Cx", "codex", None, None, None, None)]), "cx", &dirs).unwrap_err();
    assert_eq!(said, "profile Cx starts Codex, which is not installed here (`codex` is not on the path)");
    tidy(&dirs);
}

#[test]
fn an_agent_that_opens_in_a_terminal_takes_a_model_and_nothing_else_and_a_profile_that_asks_for_more_is_refused() {
    // Claude Code here without `npx`: nothing speaks to it as a Thread, so it opens in its own screen.
    let dirs = bin_with("terminal", &["claude"]);
    let with_effort = config_with(vec![review()]);
    let said = resolve(&with_effort, "review", &dirs).unwrap_err();
    assert!(said.starts_with("profile Review sets an effort or a mode, which only a Thread can take, and Claude Code opens in a Terminal here"), "{said}");
    // A model alone goes by the agent's own flag, as `agent start --model` sends it.
    let only_model = config_with(vec![profile("Fast", "claude", Some("haiku"), None, None, None)]);
    let resolved = resolve(&only_model, "fast", &dirs).unwrap();
    let (line, thread) = line_for(&resolved, None).unwrap();
    assert!(!thread, "{line}");
    assert!(line.starts_with("claude") && line.contains("haiku"), "{line}");
    tidy(&dirs);
}

#[test]
fn effort_and_mode_go_before_the_dashes_and_are_never_put_on_a_line_that_is_no_threads() {
    let thread = "\"$CURSIO_BIN\" acp --name 'Claude Code' -- npx -y @agentclientprotocol/claude-agent-acp".to_string();
    assert_eq!(
        with_effort_and_mode(thread.clone(), Some("high"), Some("plan")).unwrap(),
        "\"$CURSIO_BIN\" acp --name 'Claude Code' --effort high --mode plan -- npx -y @agentclientprotocol/claude-agent-acp"
    );
    assert_eq!(with_effort_and_mode(thread.clone(), None, Some("plan")).unwrap(), thread.replace(" -- ", " --mode plan -- "));
    assert_eq!(with_effort_and_mode(thread.clone(), None, None).unwrap(), thread, "nothing asked, nothing changed");
    // A word with a space in it is one word of the line, and the first `--` is still the one that begins the agent.
    let spaced = with_effort_and_mode(thread.clone(), Some("extra high"), None).unwrap();
    assert!(spaced.contains("--effort 'extra high' -- npx"), "{spaced}");
    assert_eq!(agents::acp_command_of(&spaced), Some("npx -y @agentclientprotocol/claude-agent-acp"));
    // A word that is nothing, or has a control character in it, is no word of the agent's.
    for bad in ["", "   ", "pl\u{7}an", "high\nlow"] {
        assert!(with_effort_and_mode(thread.clone(), Some(bad), None).is_err(), "{bad:?}");
        assert!(with_effort_and_mode(thread.clone(), None, Some(bad)).is_err(), "{bad:?}");
    }
    // The agent's own screen has no place for them.
    assert_eq!(with_effort_and_mode("claude".into(), Some("high"), None).unwrap_err(), "an effort and a mode can only be set for a Thread");
    assert_eq!(with_effort_and_mode("claude".into(), None, None).unwrap(), "claude");
}

fn roster(entries: &[(&str, bool)]) -> Vec<RosterEntry> {
    entries
        .iter()
        .map(|(id, installed)| RosterEntry {
            id: id.to_string(),
            name: id.to_string(),
            command: id.to_string(),
            installed: *installed,
            version: None,
            opens: "Thread",
            signed_in: "unknown",
            models: None,
        })
        .collect()
}

#[test]
fn what_a_manager_reads_adds_the_profiles_after_the_agents_and_is_what_it_was_without_any() {
    let here = roster(&[("claude", true), ("codex", false)]);
    let none = Config::default();
    // No profile: both lists are the agents' own, byte for byte.
    assert_eq!(crate::control::agent_list_json(&none, &here), crate::control::agent_list_json(&Config::default(), &here));
    assert!(json_entries(&none, &here).is_empty() && word_lines(&none, &here).is_empty());
    let agents_only = crate::control::agent_list_words(&none, &here);
    assert!(!agents_only.contains("profile"), "{agents_only}");

    let config = config_with(vec![
        review(),
        profile("Cx", "Codex", None, None, None, None),
        // A profile that names no card is not offered: nothing could start from it.
        profile("Odd", "aider", None, None, None, None),
    ]);
    let entries = json_entries(&config, &here);
    assert_eq!(entries.len(), 2, "the odd one is left out: {entries:?}");
    assert_eq!(
        entries[0],
        json!({
            "profile": true, "name": "Review", "agent": "claude", "installed": true, "model": "opus", "effort": "high", "mode": "plan",
            "when_to_use": "A second look at a change before it is merged",
        })
    );
    assert_eq!(
        entries[1],
        json!({ "profile": true, "name": "Cx", "agent": "codex", "installed": false, "model": null, "effort": null, "mode": null, "when_to_use": null })
    );
    let listed = crate::control::agent_list_json(&config, &here);
    let all = listed.as_array().unwrap();
    assert_eq!(all.len(), 2 + 2);
    assert!(all[..2].iter().all(|entry| entry.get("profile").is_none()), "an agent's entry has no `profile` key");
    assert_eq!(all[2], entries[0]);

    let lines = word_lines(&config, &here);
    assert_eq!(
        lines,
        vec![
            "profile Review: claude (installed) | model: opus | effort: high | mode: plan | when to use: A second look at a change before it is merged".to_string(),
            "profile Cx: codex (not installed) | model: the agent's own | effort: the agent's own | mode: the agent's own".to_string(),
        ]
    );
    let words = crate::control::agent_list_words(&config, &here);
    assert!(words.starts_with(&agents_only) && words.ends_with(&lines.join("\n")), "{words}");
}
