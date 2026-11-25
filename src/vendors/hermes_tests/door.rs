//! The door of Hermes Agent between its Thread and its own screen (the card has `session.resume_words` and `asked_sessions`, and so it is a `Product`): the one line that goes back to a session
//! in its screen, the Thread's line, the ids that are refused, and what it said when it was asked, kept as a file of its own and listed as its sessions. The window's side of it (the head draws the
//! switch, a press types the line) is `workspace/switch_agents_door_tests.rs`.
//!
//! These tests ask production code and never start a program.

use super::hermes;
use crate::config::Config;
use crate::vendors::VendorId;

/// A session id for the tests below: invented here in the shape that `session/new` of a real run gave (`local-` and 64 hex characters, one word for `acpSessionId`,
/// `currentHermesSessionId` and `rootHermesSessionId`), never copied from a person's own sessions.
const ID: &str = "local-3680ad15530a4b0a2ef5ed78e942afddd87c7e177812151cfc37efeccf490000";

#[test]
fn hermes_is_a_product_to_go_back_to_by_what_it_says_when_it_is_asked_and_the_word_of_its_screen_takes_the_id_of_a_session() {
    use crate::sessions::Product;
    let card = hermes();
    // A card that is asked what it has is a product, as Gemini CLI, Droid and Devin are: it reads no file of Hermes' (its sessions are rows of `state.db`), and lists what Hermes says.
    assert!(Product::all().contains(&Product::Hermes), "{:?}", Product::all());
    assert_eq!(Product::try_from(VendorId::Hermes), Ok(Product::Hermes));
    assert_eq!((Product::named("hermes"), Product::named("Hermes Agent")), (Some(Product::Hermes), Some(Product::Hermes)));
    assert!(card.asked_sessions.is_some() && card.sessions.is_none() && !card.keeps_local_session_files && !Product::Hermes.keeps_files());
    assert_eq!((Product::Hermes.name(), Product::Hermes.key(), card.session.wire), ("Hermes Agent", "hermes", "hermes"));
    // The one line that goes back to a session in its screen is the program, `--resume` and the id (SEEN in its `--help`: `--resume SESSION`, "ID or title, or 'latest'"); it is typed the same way
    // from a click on a row, from a Thread's switch and as a new pane.
    let screen = format!("hermes --resume {ID}");
    assert_eq!(Product::Hermes.resume(ID).as_deref(), Some(screen.as_str()));
    assert_eq!(Product::Hermes.terminal(Some(ID)).as_deref(), Some(screen.as_str()));
    assert_eq!(Product::Hermes.terminal(None).as_deref(), Some("hermes"), "no session: the program alone");
    assert_eq!(Product::Hermes.resume_pane(ID, false, true), Some((screen, ID.to_string())));
    // And as a Thread, the line that the card gives it and `--resume` before the `--`.
    assert_eq!(Product::Hermes.chat(Some(ID)), Some(format!("\"$CURSIO_BIN\" acp --name \"Hermes Agent\" --resume {ID} -- hermes acp")));
    // Mended to the new fact (a real Hermes Agent 0.23.2, 2026-11-25: `session/fork` of a session that a protocol run began and of one that its own screen began each made another session): its PROTOCOL forks,
    // so the card says `Acp` and the route of a session that is over is `AcpFork`; the pin said `No` and none. What stays true of the sentence that stood here is that no flag of its SCREEN forks a session,
    // and that nothing but the id is typed after `--resume`: an id that begins with a dash would be read as a flag of Hermes, and one with a space in it is no id.
    assert!(matches!(card.session.fork, crate::vendors::session_facts::ForkOnScreen::Acp));
    assert_eq!(crate::handoff::fork_route(Product::Hermes, None, ID), Some(crate::handoff::Route::AcpFork));
    for bad in ["", "-c", "--resume", "--yolo", "a b", "a;b", "$(x)", "a/b", "'"] {
        assert_eq!(Product::Hermes.resume(bad), None, "{bad:?}");
        assert_eq!(Product::Hermes.terminal(Some(bad)), None, "{bad:?}");
        assert_eq!(Product::Hermes.chat(Some(bad)), None, "{bad:?}");
        assert_eq!(Product::Hermes.resume_pane(bad, false, true), None, "{bad:?}");
    }
}

#[test]
fn a_hermes_row_that_is_over_offers_fork_and_the_line_it_types_asks_the_agent_to_fork_that_session_over_its_protocol() {
    use crate::handoff::{Capabilities, Route, fork_route};
    use crate::sessions::Product;
    // The row of a session that is over has no Thread to ask what the agent can do (`row_carry_lines` asks `fork_route` with none), so what it offers is what the card says: Hermes forks over its protocol
    // (`ForkOnScreen::Acp`, as omp does: `handoff::tests` has omp's), and the fork is a Thread and not its screen, which has no flag for it.
    let route = fork_route(Product::Hermes, None, ID).expect("a row of Hermes that is over offers Fork");
    assert_eq!(route, Route::AcpFork);
    assert!(route.is_chat());
    // What the row types is the line that goes back to the session with `--fork` where `--resume` stands: a Thread of `hermes acp` that is asked for the fork by the id, and given no first message.
    assert_eq!(route.command(Product::Hermes, ID), Some(format!("\"$CURSIO_BIN\" acp --name \"Hermes Agent\" --fork {ID} -- hermes acp")));
    // A Thread of it that is up forks when it says that it can and not when it says nothing (the pane's own Fork this session): the card's cell is not what decides there.
    assert_eq!(fork_route(Product::Hermes, Some(Capabilities::default()), ID), None);
    assert_eq!(fork_route(Product::Hermes, Some(Capabilities { fork: true }), ID), Some(Route::AcpFork));
    // An id that Hermes could not have written is no session to fork, and no line is made of it.
    for bad in ["", "-c", "--fork", "--yolo", "a b", "a;b", "$(x)", "a/b", "'"] {
        assert_eq!(fork_route(Product::Hermes, None, bad), None, "{bad:?}");
        assert_eq!(fork_route(Product::Hermes, Some(Capabilities { fork: true }), bad), None, "{bad:?}");
    }
}

#[test]
fn a_palette_entry_of_it_starts_its_screen_unless_the_person_said_otherwise_and_the_door_changes_nothing_of_that() {
    // `starts_as_thread` is false in the card (`card.rs`), and the palette's entry of an agent starts the screen unless the cell of its card says a Thread (`agents::starts_as_chat_unless_told`) or the
    // person said so. Before the door the Thread had no switch to its screen (`Product::named` found no product): the door adds the switch and changes no entry. What the new tab's page opens
    // is the page's own, and in a real window it opened a Thread for it, before the door and as it does for the other agents that were given one.
    assert!(!hermes().starts_as_thread);
    assert!(!crate::agents::starts_as_chat_unless_told("Hermes Agent"));
    assert!(!crate::agents::starts_as_chat(&Config::default(), "Hermes Agent"));
    // A person who chose its Thread for it gets the Thread, as for every card.
    assert!(crate::agents::starts_as_chat(&Config::parse("acp_agents = [\"Hermes Agent\"]").unwrap(), "hermes agent"));
}

#[test]
fn what_hermes_said_when_it_was_asked_is_kept_as_its_own_file_and_listed_as_sessions_of_the_product_that_go_back_by_its_id() {
    use crate::asked::{Cache, Said};
    use crate::sessions::{Product, Reach};
    let scratch = crate::testkit::scratch::Scratch::new("hermes_asked");
    let data = scratch.create().to_path_buf();
    let root = data.join("work").join("app");
    std::fs::create_dir_all(&root).unwrap();
    let folder = root.to_string_lossy().into_owned();
    let now = crate::asked::unix_now();
    let said = |id: &str, title: Option<&str>, at: Option<u64>| Said { agent: String::new(), id: id.into(), cwd: folder.clone(), title: title.map(str::to_string), at };
    let (written, blank, undated) = (ID, "local-b7e9f284f32d84b7df8cc01d5912e20b34d9da0e0798a1bf5f77e20cfd7354ac", "local-48c083ed333e44efa3208d8d3049990f6fa1799985733979e56547ee953cc5d7");
    let kept = Cache {
        agent: "Hermes Agent".to_string(),
        root: folder.clone(),
        machine: None,
        when: now,
        sessions: vec![said(written, Some("Fix the build"), Some(now - 600)), said(blank, None, Some(now - 1_200)), said(undated, Some("Has no time"), None)],
    };
    crate::asked::save(&data, &kept).expect("the answer is kept");
    // What is kept is one file for the agent and the folder, named by the agent in letters (two words: `hermes-agent-`), as the others' are.
    let file = crate::asked::cache_file(&data, None, "Hermes Agent", &root);
    let name = file.file_name().unwrap().to_string_lossy().into_owned();
    assert!(file.exists() && name.starts_with("hermes-agent-") && name.ends_with(".json"), "{file:?}");
    let store = hermes().asked_sessions.expect("it is asked");
    let found = store.sessions(std::slice::from_ref(&root), &data, Reach::ALL);
    // The session with no time is left out (it is never taken for one that is going on), and the one with no title is called by its agent.
    assert_eq!(found.iter().map(|past| (past.id.as_str(), past.title.as_str())).collect::<Vec<_>>(), [(written, "Fix the build"), (blank, "Hermes Agent")]);
    assert!(found.iter().all(|past| past.product == Product::Hermes && past.file.is_none() && past.cwd == root), "Hermes keeps it, and it is in the folder it was said in");
    // A session is said to have something in it when it was listed with a title; one that was not, or was listed with none, is not.
    assert!(store.has_content(&data, "Hermes Agent", &root, written));
    assert!(!store.has_content(&data, "Hermes Agent", &root, blank) && !store.has_content(&data, "Hermes Agent", &root, "local-3394f2edf1f5c5c647cc6eb615d2f651706650088c2e735eef4d3ccbfb338f14"));
    // The row goes back to the session in its screen by the id it said, and the word of it in what a pane keeps is `hermes`.
    assert_eq!(Product::Hermes.resume(&found[0].id), Some(format!("hermes --resume {written}")));
    assert_eq!(serde_json::to_string(&Product::Hermes).unwrap(), "\"hermes\"");
    assert_eq!(serde_json::from_str::<Product>("\"hermes\"").unwrap(), Product::Hermes);
}
