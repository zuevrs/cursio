//! What the Grok card says of how Grok is started, updated, signed in to, installed and read, one test for each fact. The words are those of Grok's own
//! documentation (docs.x.ai/build: the headless page, the enterprise page, the sessions page and the CLI reference) and of the handshake of Grok 1.0.89;
//! a fact that no page settles is not on the card, and the test that says so stands here too.

use super::update_feed::Feed;
use super::{VendorId, VendorSpec};

fn grok() -> &'static VendorSpec {
    VendorId::Grok.spec()
}

/// The entry of Grok in the table of the agents, as the window reads it: its own screen is the entry, its Thread is the twin.
fn entry() -> crate::agents::Agent {
    crate::agents::candidates(&crate::config::Config::default()).into_iter().find(|agent| agent.name == "Grok").expect("Grok is a known agent")
}

#[test]
fn a_thread_of_grok_is_started_with_no_update_check_and_its_own_screen_is_not() {
    let grok = entry();
    // The screen is the program a person types: it updates as that person chose, so its line is the plain `grok`.
    assert_eq!(grok.command, "grok");
    // The headless page says that a start for automation passes `--no-auto-update`: a background check for an update can stall the start.
    let thread = grok.twin.as_deref().and_then(crate::agents::acp_command_of).expect("Grok has a Thread");
    assert_eq!(thread, "grok --no-auto-update agent stdio");
    assert_eq!(crate::agents::chat_command_of("Grok"), Some("grok --no-auto-update agent stdio"));
    // The flag goes between the program and its subcommand, and the program that has to be installed is still `grok`.
    assert_eq!(crate::agents::needs_over_acp("Grok"), Some("grok"));
}

#[test]
fn grok_says_where_it_is_updated_and_with_which_line() {
    // The registry names the package `@xai-official/grok`, and the CLI reference lists `grok update`: the feed is where the newest version is told and
    // the line is what the Agents page types for it.
    assert_eq!(grok().update_feed, Feed::Npm("@xai-official/grok"));
    assert_eq!(grok().update_line, Some("grok update"));
}

#[test]
fn grok_is_asked_for_its_version_with_the_word_its_reference_lists() {
    // The CLI reference lists `grok version`; no page says that `grok --version` is understood, so the flag is not tried.
    assert_eq!(grok().version_args, Some(&["version"][..]));
}

// ---- item 2: how Grok is signed in to and how its version is read ------------------------------------------------------------------------------------------

use crate::welcome::Agent;

#[test]
fn grok_is_signed_in_to_with_the_command_that_its_enterprise_page_names_and_the_first_screen_types_it() {
    assert_eq!(grok().sign_in, "grok login");
    assert_eq!(crate::firstrun::sign_in_line(Agent::Grok), "grok login");
    // A command that ends brings the first screen back by itself, as it does after Codex's `codex login`: it is not Grok's own first screen that asks how. Mended to the new fact (every card has a
    // line of its own in `firstrun::own_sign_in_note`): Grok's note is no longer word for word Codex's, because it says what the enterprise page says the command does (it opens the browser), and
    // Codex's says that nobody has seen its sign-in; what this pin was for stays: both say the card comes back when the command is done, and neither sends the person to a first screen.
    let (grok, codex) = (crate::firstrun::sign_in_note(Agent::Grok), crate::firstrun::sign_in_note(Agent::Codex));
    assert!(grok.ends_with("when it is done.") && codex.ends_with("when it is done."), "{grok} / {codex}");
    assert!(!grok.contains("first screen") && !codex.contains("first screen"), "{grok} / {codex}");
    assert!(grok.contains("opens a page in your browser"), "{grok}");
}

#[test]
fn grok_is_taken_as_signed_in_by_the_variable_that_a_page_names_and_the_agents_page_offers_that_one_and_no_other() {
    // b2827: the card listed `GROK_API_KEY` beside `XAI_API_KEY`. The enterprise page names the second and no page that was read names the first, so a person who had set the first was told that
    // Grok is signed in (and was then asked to sign in by Grok itself), and the Agents page offered a variable that does nothing as a way in.
    let check = crate::firstrun::check_of(Agent::Grok);
    assert_eq!(check.vars, ["XAI_API_KEY"], "the one variable that a page names");
    let signed_in = |set: &'static str| crate::firstrun::signed_in_from(&check, &|name| name == set, &|_| false, None);
    assert_eq!(signed_in("XAI_API_KEY"), Some(true));
    assert_eq!(signed_in("GROK_API_KEY"), None, "no page says that this variable signs Grok in");
    let page = crate::catalogue::builtin();
    let row = page.iter().find(|entry| entry.name == "Grok").expect("Grok is on the Agents page");
    let hint = |name: &str| crate::catalogue::AuthHint::EnvVar(name.to_string());
    assert!(row.auth.contains(&hint("XAI_API_KEY")), "{:?}", row.auth);
    assert!(!row.auth.contains(&hint("GROK_API_KEY")), "{:?}", row.auth);
}

#[test]
fn the_power_table_reads_a_start_of_grok_with_always_approve_as_nothing_known_and_so_it_changes_no_cap() {
    use super::power::{Level, asked_by, level_by, level_of, verdict};
    // b2827: `--always-approve` is in Grok's CLI reference as the flag of a start in which nothing asks. The card has no table (`NO_POWER`: no help of Grok was read on a real machine that says which of
    // its words raise a level), and `power.rs` reads a flag only through the table of the card of the program that the line starts, so the flag changes nothing: a start with it is as little known as a
    // plain start. This pins what the reading is (the hole that it leaves is in the report: a helper that is started with the flag is not held to its Manager's level), and the day that a real help
    // names the flag a row of the table makes this test say so.
    assert!(!grok().power.is_known(), "the card says nothing of the power of any word of Grok");
    let words = |line: &str| line.split_whitespace().map(str::to_string).collect::<Vec<String>>();
    for line in ["grok --always-approve", "grok --always-approve agent stdio", "grok --no-auto-update --always-approve agent stdio", "grok agent stdio"] {
        assert_eq!(asked_by(line), Level::Unknown, "what the start asks for: {line}");
        assert_eq!(level_by(line), Level::Unknown, "what the start lets it do: {line}");
        assert_eq!(level_of(&words(line)), Some(Level::Unknown), "a Manager that is read as Grok, at no known level: {line}");
    }
    // Nothing is refused for what is not known: not a helper that asked for the most under a Manager that holds this flag, and not a helper of this start under a Manager of another card.
    let manager = words("grok --always-approve");
    for asked in [Level::Unknown, Level::Safe, Level::Edits, Level::Full] {
        assert_eq!(verdict(asked, "helper", Some(manager.as_slice())), Ok(()), "{asked:?} under a Grok with the flag");
    }
    assert_eq!(verdict(asked_by("grok --always-approve"), "helper", Some(words("claude --permission-mode plan").as_slice())), Ok(()), "a helper of this start under a Manager in plan mode");
}

#[test]
fn grok_is_got_with_the_npm_line_of_the_registry_and_its_row_on_the_agents_page_says_where_to_look() {
    // The registry's entry for Grok is the npm package `@xai-official/grok`, and `npm install` of it gave the program that answered `initialize`; no other line is on a page.
    let ways: Vec<(&str, &str)> = grok().install.iter().map(|way| (way.label, way.line)).collect();
    assert_eq!(ways, [("npm", "npm install -g @xai-official/grok")]);
    // The first screen and the band of a Thread show it (the card says nothing of Windows, so it is shown there as it is).
    for windows in [false, true] {
        assert_eq!(crate::firstrun::get_it_for(Agent::Grok, windows), Some(crate::firstrun::GetIt::Line("npm install -g @xai-official/grok")), "windows={windows}");
    }
    // The Agents page: the row has a page to look at (the documentation of Grok Build) and signs in with the line of the card.
    let page = crate::catalogue::builtin();
    let entry = page.iter().find(|entry| entry.name == "Grok").expect("Grok is on the Agents page");
    assert_eq!(entry.homepage, "https://docs.x.ai/build");
    assert!(entry.auth.contains(&crate::catalogue::AuthHint::Terminal("grok login".to_string())), "{:?}", entry.auth);
}

/// A stand-in `grok` in a folder of its own: it writes down the words it was started with, and says a version for the word `version` and for no other.
#[cfg(unix)]
fn stand_in_grok(name: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("cursio-grok-tune-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let asked = dir.join("asked");
    let program = crate::testkit::stage::executable(
        &dir.join("grok"),
        format!("#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\nif [ \"$1\" = \"version\" ]; then echo 'grok 1.0.89'; fi\n", asked.display()),
    );
    (program, asked)
}

#[cfg(unix)]
#[test]
fn the_first_screen_asks_grok_for_its_version_with_the_word_of_its_card_and_with_no_other() {
    let (program, asked) = stand_in_grok("first-screen");
    match crate::firstrun::probe(Agent::Grok, &program, None) {
        crate::firstrun::Probe::Answered { version, .. } => assert_eq!(version.as_deref(), Some("grok 1.0.89")),
        other => panic!("it answered: {other:?}"),
    }
    assert_eq!(std::fs::read_to_string(&asked).unwrap().lines().collect::<Vec<_>>(), ["version"], "only the version was asked, with the word of the card");
    let _ = std::fs::remove_dir_all(program.parent().unwrap());
}

#[cfg(unix)]
#[test]
fn the_agents_page_reads_the_version_of_grok_with_the_same_word() {
    let (program, _) = stand_in_grok("page");
    let bin = program.parent().unwrap().to_path_buf();
    let roster = crate::catalogue::agent_roster_in(&crate::config::Config::default(), std::slice::from_ref(&bin), None, std::time::Duration::from_secs(60));
    let grok = roster.iter().find(|entry| entry.id == "grok").expect("Grok is on the page");
    assert!(grok.installed);
    assert_eq!(grok.version.as_deref(), Some("grok 1.0.89"));
    let _ = std::fs::remove_dir_all(bin);
}

// ---- the door between a Thread of Grok and its own screen --------------------------------------------------------------------------------------------

/// A session id for the tests below: invented here, never copied from a person's own sessions.
const ID: &str = "3c8d5e1a-7f42-4b96-9a0d-6e1f2b3c4d57";

#[test]
fn grok_is_a_product_to_go_back_to_by_what_it_says_when_it_is_asked_and_the_word_of_its_screen_takes_the_id_of_a_session() {
    use crate::sessions::Product;
    let card = grok();
    // A card that is asked what it has is a product, as Gemini CLI and Droid are: it reads no file of Grok's, and lists what Grok says.
    assert!(Product::all().contains(&Product::Grok), "{:?}", Product::all());
    assert_eq!(Product::try_from(VendorId::Grok), Ok(Product::Grok));
    assert_eq!((Product::named("grok"), Product::named("Grok")), (Some(Product::Grok), Some(Product::Grok)));
    assert!(card.asked_sessions.is_some() && card.sessions.is_none() && !card.keeps_local_session_files && !Product::Grok.keeps_files());
    assert_eq!((Product::Grok.name(), Product::Grok.key(), card.session.wire), ("Grok", "grok", "grok"));
    // The one line that goes back to a session in its screen is the program, `--resume` and the id; it is typed the same way from a click on a row, from a Thread's switch and as a new pane.
    let screen = format!("grok --resume {ID}");
    assert_eq!(Product::Grok.resume(ID).as_deref(), Some(screen.as_str()));
    assert_eq!(Product::Grok.terminal(Some(ID)).as_deref(), Some(screen.as_str()));
    assert_eq!(Product::Grok.terminal(None).as_deref(), Some("grok"), "no session: the program alone");
    assert_eq!(Product::Grok.resume_pane(ID, false, true), Some((screen.clone(), ID.to_string())));
    // `-s/--session-id` names a NEW session, `-c` goes to the last one and `--fork-session` is not shown with `--resume` on its page: none of them is on the line, and the model of a Thread is not either (no page says it is the id that `--model` takes).
    for word in screen.split_whitespace() {
        assert!(!["-s", "--session-id", "-c", "--continue", "--fork-session", "--model", "--always-approve"].contains(&word), "{screen}");
    }
    // And as a Thread, the line that the card gives it, with `--no-auto-update` where its page says it goes, and `--resume` before the `--`.
    assert_eq!(Product::Grok.chat(Some(ID)), Some(format!("\"$CURSIO_BIN\" acp --name \"Grok\" --resume {ID} -- grok --no-auto-update agent stdio")));
    // No words fork a session in its screen, and nothing but the id is typed after `--resume`: an id that begins with a dash would be read as a flag of Grok, and one with a space in it is no id.
    assert!(matches!(card.session.fork, super::session_facts::ForkOnScreen::No));
    assert_eq!(crate::handoff::fork_route(Product::Grok, None, ID), None);
    for bad in ["", "-s", "-c", "--resume", "--session-id", "--fork-session", "a b", "a;b", "$(x)", "a/b", "'"] {
        assert_eq!(Product::Grok.resume(bad), None, "{bad:?}");
        assert_eq!(Product::Grok.terminal(Some(bad)), None, "{bad:?}");
        assert_eq!(Product::Grok.chat(Some(bad)), None, "{bad:?}");
        assert_eq!(Product::Grok.resume_pane(bad, false, true), None, "{bad:?}");
    }
}

#[test]
fn what_grok_said_when_it_was_asked_is_kept_as_its_own_file_and_listed_as_sessions_of_the_product_that_go_back_by_its_id() {
    use crate::asked::{Cache, Said};
    use crate::sessions::{Product, Reach};
    let scratch = crate::testkit::scratch::Scratch::new("grok_asked");
    let data = scratch.create().to_path_buf();
    let root = data.join("work").join("app");
    std::fs::create_dir_all(&root).unwrap();
    let folder = root.to_string_lossy().into_owned();
    let now = crate::asked::unix_now();
    let said = |id: &str, title: Option<&str>, at: Option<u64>| Said { agent: String::new(), id: id.into(), cwd: folder.clone(), title: title.map(str::to_string), at };
    let (written, blank, undated) = (ID, "4d9e6f2b-8a53-4ca7-8b1e-7f2a3c4d5e68", "5eaf7a3c-9b64-4db8-9c2f-8a3b4d5e6f79");
    let kept = Cache {
        agent: "Grok".to_string(),
        root: folder.clone(),
        machine: None,
        when: now,
        sessions: vec![said(written, Some("Fix the build"), Some(now - 600)), said(blank, None, Some(now - 1_200)), said(undated, Some("Has no time"), None)],
    };
    crate::asked::save(&data, &kept).expect("the answer is kept");
    // What is kept is one file for the agent and the folder, named by the agent in letters, as the others' are.
    let file = crate::asked::cache_file(&data, None, "Grok", &root);
    let name = file.file_name().unwrap().to_string_lossy().into_owned();
    assert!(file.exists() && name.starts_with("grok-") && name.ends_with(".json"), "{file:?}");
    let store = grok().asked_sessions.expect("it is asked");
    let found = store.sessions(std::slice::from_ref(&root), &data, Reach::ALL);
    // The session with no time is left out (it is never taken for one that is going on), and the one with no title is called by its agent.
    assert_eq!(found.iter().map(|past| (past.id.as_str(), past.title.as_str())).collect::<Vec<_>>(), [(written, "Fix the build"), (blank, "Grok")]);
    assert!(found.iter().all(|past| past.product == Product::Grok && past.file.is_none() && past.cwd == root), "Grok keeps it, and it is in the folder it was said in");
    // A session is said to have something in it when it was listed with a title; one that was not, or was listed with none, is not.
    assert!(store.has_content(&data, "Grok", &root, written));
    assert!(!store.has_content(&data, "Grok", &root, blank) && !store.has_content(&data, "Grok", &root, "6fb08b4d-ac75-4ec9-8d30-9b4c5e6f708a"));
    // The row goes back to the session in its screen by the id it said, and the word of it in what a pane keeps is `grok`.
    assert_eq!(Product::Grok.resume(&found[0].id), Some(format!("grok --resume {written}")));
    assert_eq!(serde_json::to_string(&Product::Grok).unwrap(), "\"grok\"");
    assert_eq!(serde_json::from_str::<Product>("\"grok\"").unwrap(), Product::Grok);
}
