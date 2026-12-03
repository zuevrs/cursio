//! What a real Droid 1.17.0 showed on 2026-11-21 (a private home, no sign-in, no real model of Factory's, nothing of the person's own), as the
//! card of Droid says it now: the variable that names its home, the flag that prints its version, the file of its servers, what its first screen and its screen's model are, and the header that tells
//! what was SEEN from what only a page says. Its hooks are `droid_hooks_tests`. Nothing here starts a program, and no file is read from a home that is not the test's own.

use super::droid::{self, HOME_VARIABLE, START_ENV};
use super::session_facts::ForkOnScreen;
use super::*;
use crate::customize::{World, read};
use crate::testkit::scratch::Scratch;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

fn card() -> &'static VendorSpec {
    by_key("droid").expect("Droid has a card").spec()
}

/// An environment of the test's own, as a function: the variable that is named is the one that is set, and no other.
fn set(name: &'static str, value: &'static str) -> impl Fn(&str) -> Option<OsString> {
    move |asked| (asked == name).then(|| OsString::from(value))
}

// ---- item 2: the variable that names its HOME -----------------------------------------------

#[test]
fn the_variable_of_droid_names_the_home_that_holds_its_folder_and_every_other_card_s_names_the_folder_itself() {
    // SEEN on 1.17.0: with `FACTORY_HOME_OVERRIDE=<dir>` Droid read `<dir>/.factory/settings.json`.
    assert_eq!(HOME_VARIABLE, HomeVariable::Parent);
    assert_eq!(card().home_variable(), HomeVariable::Parent);
    let home = Some(PathBuf::from("/Users/ann"));
    assert_eq!(card().home_given(set("FACTORY_HOME_OVERRIDE", "/tmp/dir"), home.clone()), Path::new("/tmp/dir").join(".factory"), "the value is the HOME: the folder is `.factory` below it");
    assert_eq!(card().home_given(|_| None, home.clone()), Path::new("/Users/ann").join(".factory"), "no word: the folder below the person's home");
    assert_eq!(card().home_given(set("FACTORY_HOME_OVERRIDE", ""), home.clone()), Path::new("/Users/ann").join(".factory"), "an empty word is no word");
    assert_eq!(card().home_given(set("FACTORY_API_KEY", "x"), home), Path::new("/Users/ann").join(".factory"), "a variable that is not the card's names nothing");
    // The cards whose variable names the folder itself are as they were: `CLAUDE_CONFIG_DIR=/x` makes `/x` the folder, and the folder under the home is what no variable moves.
    let claude = by_key("claude").unwrap().spec();
    assert_eq!(claude.home_variable(), HomeVariable::Folder);
    assert_eq!(claude.home_given(set("CLAUDE_CONFIG_DIR", "/tmp/c"), Some(PathBuf::from("/Users/ann"))), PathBuf::from("/tmp/c"));
    assert_eq!(claude.home_given(|_| None, Some(PathBuf::from("/Users/ann"))), Path::new("/Users/ann").join(".claude"));
    // And Droid's is the one card that names a parent: nothing is special-cased by name where the value is read, the card says it.
    let parents: Vec<&str> = VendorId::ALL.iter().map(|vendor| vendor.spec()).filter(|spec| spec.home_variable() == HomeVariable::Parent).map(|spec| spec.key).collect();
    assert_eq!(parents, ["droid"]);
    // The card names the variable, and it is one that Cursio does not set for an isolated profile of an account (`config_env_var`).
    assert_eq!(card().config_env_vars, ["FACTORY_HOME_OVERRIDE"]);
    assert!(card().config_env_var.is_none());
}

#[test]
fn the_folder_of_droid_that_its_hooks_and_the_window_use_is_the_one_the_card_gives_for_the_environment_that_it_is_in() {
    // Where the process has no word of it: `.factory` below the home of this thread, which a test pins to a folder of its own.
    if std::env::var_os("FACTORY_HOME_OVERRIDE").is_some() {
        return;
    }
    let home = crate::testkit::home::ThrowawayHome::new("droid-seen-home-pin");
    assert_eq!(droid::droid_folder(), home.path().join(".factory"));
    assert_eq!(card().current_home(), droid::droid_folder(), "the window asks the hooks, whose folder it is");
    assert_eq!(card().hooks.expect("hooks").folder(), droid::droid_folder());
}

// ---- item 3: the flag that prints its version -----------------------------------------------

#[test]
fn droid_is_asked_for_its_version_with_the_flag_that_printed_it_and_the_line_of_a_thread_is_not_changed_by_that() {
    // SEEN: `droid --version` printed `1.17.0` and nothing else.
    assert_eq!(card().version_args, Some(&["--version"][..]));
    // `initialize` over ACP was answered the same on 1.14.0 and on 1.17.0, which his Droid reached by updating itself: so the line that starts a Thread is the one it always was, with the two variables that
    // keep the program from updating in the middle of a session, and the switch that removes the sign-in is never one of them.
    assert_eq!(card().default_acp_command, Some("droid exec --output-format acp-daemon"));
    assert_eq!(START_ENV, [("DROID_DISABLE_AUTO_UPDATE", "true"), ("FACTORY_DROID_AUTO_UPDATE_ENABLED", "false")]);
    assert!(START_ENV.iter().all(|(name, _)| !name.contains("AIRGAP")), "`FACTORY_AIRGAP_ENABLED` hides the sign-in wall: Cursio never sets it for a person");
    assert!(!card().outer_session_env.iter().any(|name| name.contains("AIRGAP")) && !card().config_env_vars.iter().any(|name| name.contains("AIRGAP")));
}

// ---- item 4: its servers ---------------------------------------------------------------------

/// What `droid mcp add` wrote (SEEN, 1.17.0): `{"mcpServers": {NAME: {"type", "command", "args", "disabled"}}}` for a program, and `{"url", "oauth", "disabled", "type"}` for a remote server. The two
/// entries are laid out as that command writes them, the file as a string.
const MCP_JSON: &str = r#"{
  "mcpServers": {
    "echo": {
      "type": "stdio",
      "command": "/bin/echo",
      "args": ["hi"],
      "disabled": false
    },
    "remote": {
      "url": "https://example.invalid/mcp",
      "oauth": false,
      "disabled": false,
      "type": "http"
    }
  }
}
"#;

#[test]
fn the_servers_that_droid_mcp_add_wrote_are_read_by_the_customize_view_through_the_card() {
    let scratch = Scratch::new("droid-seen-mcp");
    let home = scratch.create().to_path_buf();
    std::fs::create_dir_all(home.join(".factory")).unwrap();
    std::fs::write(home.join(".factory/mcp.json"), MCP_JSON).unwrap();
    let spec = card();
    assert_eq!(spec.mcp_file_under_home(&home), Some(home.join(".factory").join("mcp.json")));
    assert_eq!(spec.mcp_top_key(), "mcpServers");
    assert_eq!(spec.mcp_remote_url_key, "url");
    assert!(spec.mcp_entry_has_type);
    let list = read(&World::under(&home, None));
    assert!(list.here.contains(&VendorId::Droid), "its folder is there: {:?}", list.here);
    let servers: Vec<(&str, Option<VendorId>)> = list.entries[super::customize::Kind::Servers.index()].iter().map(|entry| (entry.name.as_str(), entry.agent)).collect();
    assert_eq!(servers, [("echo", Some(VendorId::Droid)), ("remote", Some(VendorId::Droid))], "{:?}", list.notes);
}

#[test]
fn the_commands_that_add_and_take_off_a_server_were_run_and_so_droid_is_an_agent_of_mcp_setup() {
    // Mended to the new fact (A1061b item 2, 2026-11-22): `mcp_install` is true only where the machinery that exists writes the shape that the real program wrote, or runs a command that was run. The
    // real 1.17.0 was given `droid mcp add cursio -- PROGRAM mcp` and `droid mcp remove cursio` in a private home (the entry has `disabled: false` and a `type`, which a writer of Cursio's would not
    // give), so the card says the commands (as Devin's does), is on, and `cursio mcp install droid` runs them. The pin said that nobody had run them.
    let spec = card();
    assert!(spec.mcp_install);
    // The pair is on the card: the real `--help` of 1.17.0 (`mcp_help.txt`) lists `remove [name]` beside the `add [options] <name> <urlOrCommand...>`, and the `--` before the program, which commander
    // ends its options with, ran (the words of a level after `mcp` were not run behind it).
    let cli = spec.mcp_cli_setup.expect("the card says how a server is added and taken off");
    assert_eq!(cli.add_prefix, ["mcp", "add", "cursio", "--"]);
    assert_eq!(cli.remove_args, ["mcp", "remove", "cursio"]);
    assert!(!cli.deferred_description);
    assert!(crate::mcp_setup::Agent::all().iter().any(|agent| agent.spec().key == "droid"), "`cursio mcp install droid` runs those commands");
    let seen: serde_json::Value = serde_json::from_str(MCP_JSON).unwrap();
    assert_eq!(seen["mcpServers"]["echo"]["disabled"], false);
    assert!(seen["mcpServers"]["remote"].get("url").is_some() && seen["mcpServers"]["remote"].get("type").is_some());
}

// ---- item 5: the first screen ----------------------------------------------------------------

#[test]
fn the_first_screen_of_droid_is_the_standard_one_and_says_nothing_that_the_sign_in_wall_contradicts() {
    let spec = card();
    let screen = &spec.first_screen;
    assert_eq!(screen.gives, first_hour::FirstScreen::STANDARD.gives);
    assert!(screen.tells_when_it_asks && !screen.tells_by_itself && !screen.needs_its_program, "its hooks say when it asks (`Notification`) and its folder says it is here");
    // The words of what setting it up gives say what the hooks give, and never that Droid needs nothing from the person: SEEN, a screen with no sign-in is a wall (`Please login with your Factory account to
    // continue.`, then `Login`, `Sign in to a Factory Custom Deployment` and `Exit`), and the sign-in, or a key of his own, stays his.
    let words = screen.gives.to_lowercase();
    for claim in ["nothing", "no account", "no sign", "airgap", "anonymous"] {
        assert!(!words.contains(claim), "{:?} says {claim}", screen.gives);
    }
    assert_eq!(spec.sign_in, "droid", "the program's own first screen asks, so that is what is typed");
    let check = &screen.signed_in;
    assert!(check.files.is_empty() && check.vars.is_empty() && check.command.is_none(), "no file and no variable says that Droid is signed in: the key is the person's own");
}

/// A real window of 2026-11-21 (the first with a real Droid in it): the Welcome screen said `Droid ready`, and the table of `What exactly?` had no row for
/// Droid, so that Continue gave it no hooks, no skill and no note. The row is the plan's `Gets` of the agent, and the file it names is the one that the card's hooks say they write.
#[test]
fn the_table_of_what_exactly_has_a_row_for_droid_that_names_the_file_of_its_hooks_and_gives_no_skill_for_no_folder_of_skills_is_known() {
    use crate::firstrun::{Probe, Row};
    use crate::welcome::plan::{Watching, plan};
    use crate::welcome::{Agent, Standing, standing_of};
    if std::env::var_os("FACTORY_HOME_OVERRIDE").is_some() {
        return;
    }
    let _home = crate::testkit::home::ThrowawayHome::new("droid-table-row");
    let agent = Agent::of_program("droid").expect("the first screen has Droid");
    // What the first run reads of Droid's folder (`welcome::look`: the card's hooks say how they stand and in which file): no folder yet, and the program is here, so its hooks are open to be set up.
    let (hooked, place) = card().hooks.expect("the card has hooks").is_installed();
    let standing = standing_of(&hooked, true);
    assert_eq!(standing, Standing::Open, "{hooked:?}");
    assert!(place.replace('\\', "/").ends_with(".factory/hooks.json"), "the file that an install would write is named: {place}");
    let row = Row {
        agent,
        here: true,
        program: Some(PathBuf::from("/stand-in")),
        probe: Probe::Answered { version: Some("1.17.0".into()), signed_in: None },
        hooks: standing,
        place: place.clone(),
    };
    let table = plan(&[row], true);
    assert_eq!(table.gets().len(), 1, "Droid has a row in the table: {:?}", table.gets());
    let gets = &table.gets()[0];
    // Mended to the new fact (2026-12-01): its skills folders are known and read now, and no skill is put in them because no page says that it follows a link out of `skills/`; the pin said that no folder was known.
    assert_eq!((gets.agent, gets.watching, gets.skill, gets.note), (agent, Watching::Writes, false, false), "hooks are written for it; no skill is linked into its folders, so no skill and no note");
    assert_eq!(gets.place, place, "the table names the file of its hooks, as it does `~/.cursor/hooks.json` for Cursor Agent");
    // Mended to the NEW fact (b4943): the line that names Droid is ONE line for every agent that is not taught (`Plan::not_taught_line`), and the reason is its row's own in the table (`why_not_taught`); the words are not pinned (a pin of look).
    assert!(
        table.not_taught_line().is_some_and(|line| line.contains("Droid")) && gets.why_not_taught().is_some(),
        "and the screen says that it is given less than the sentence, and why: {:?}",
        table.not_taught_line()
    );
}

// ---- item 6: the model of its screen and how it goes back -------------------------------------

#[test]
fn the_screen_of_droid_has_no_flag_for_a_model_and_goes_back_to_a_session_by_the_words_of_its_help() {
    let spec = card();
    // SEEN in the `--help` of 1.17.0 (`help.txt`): `-m` is a flag of `droid exec` alone, and the model of the screen is changed with `ctrl+N`.
    assert!(spec.terminal_model_flag.is_none());
    // `droid --resume <id>` and `droid --fork <id>` are in that help too (and `--last`, which the card has no field for: it goes back by an id).
    assert_eq!(spec.session.resume_words, ["droid", "--resume"]);
    assert!(matches!(spec.session.fork, ForkOnScreen::ResumeFlag(words) if words == ["--fork", "{id}"]), "droid --fork <id>");
    assert_eq!(spec.session.wire, "droid");
    // SEEN since (a trial window with the airgap switch): `droid --resume <id>` of the id of a Thread opens the screen on
    // the same conversation. That is the screen's way back and the card's `session` words; it is no recorded handshake of ACP's `session/load` or `session/resume` coming back with what was said, which is
    // what `wake` asks for, so a Thread of Droid is still not let go of.
    assert!(matches!(spec.wake, wake::Wake::Never(_)));
    assert!(spec.sessions.is_none() && !spec.keeps_local_session_files, "Cursio reads no file of the sessions that Droid keeps");
}

// ---- item 7: the header says what was seen --------------------------------------------------

#[test]
fn the_header_says_which_facts_are_seen_on_1_17_0_and_which_are_from_pages_and_names_the_switch_for_no_account() {
    let source = include_str!("droid.rs");
    let header: String = source.lines().take_while(|line| line.starts_with("//!")).map(|line| line.trim_start_matches("//!").trim()).collect::<Vec<_>>().join(" ");
    for said in ["SEEN", "PAGES", "1.17.0", "1.14.0", "FACTORY_HOME_OVERRIDE", "FACTORY_AIRGAP_ENABLED", "airgapped-user", "Authentication required", "never sets it", "droid exec"] {
        assert!(header.contains(said), "the header of the card does not say {said}");
    }
    // The first screen and the setup row do not claim that Droid needs nothing from the person, and the card says that a custom model of `droid exec` runs with no sign-in.
    assert!(source.contains("custom model") && source.contains("no sign-in"), "one line says that `droid exec` runs a custom model with no sign-in");
    assert!(card().known_bad.is_empty());
    assert_eq!(card().typical_start_secs, DEFAULT_TYPICAL_START_SECS, "the cold `initialize` took 14 s and a warm one 0.5 to 3.6 s: under the 20 s that the others have, so the default stands");
    assert_eq!(card().power.words.len(), 6, "the table of what its start words allow is not touched");
}
