//! The card of Devin CLI, the coding agent of Cognition (the program `devin`): one card of the registry, and its two rows of the catalogue (`devin`, and
//! `devin acp`, the server that the program carries in itself) are read from it, so that every list that reads the cards has the agent and no list has a
//! line of its own for it. What no page that was read says is `Unknown`, `None` or empty in the card with the reason over its line; the cells that
//! are filled are tested beside their slice (`devin_files_tests`, `devin_first_hour_tests`, `devin_power_tests`, `devin_look_tests`).
//!
//! These tests ask production code and never start a program: the first screen looks at files and at the places programs are looked for.

use super::{VendorId, by_binary, by_key, by_name};

#[test]
fn devin_is_one_card_that_its_names_and_its_program_find() {
    let card = VendorId::Devin.spec();
    assert_eq!((card.key, card.display_name, card.chip_label, card.tui_binary), ("devin", "Devin", "Devin", "devin"));
    assert_eq!(card.binaries, ["devin"]);
    assert_eq!(card.default_acp_command, Some("devin acp"), "the server is the program itself with a word, and no adapter stands between it and Cursio");
    assert!(!card.starts_as_thread && !card.requires_base_binary_on_path);
    for word in ["devin", "Devin", "DEVIN", "devin-cli", "Devin (ACP)", "  devin  "] {
        assert_eq!(by_key(word), Some(VendorId::Devin), "{word:?}");
    }
    for program in ["devin", "/Users/me/.local/bin/devin", "\"/opt/agents/devin\"", "devin.exe", "devin.cmd"] {
        assert_eq!(by_binary(program), Some(VendorId::Devin), "{program}");
    }
    assert_eq!(by_name("Devin CLI"), Some(VendorId::Devin), "the first word of a name is its key");
    assert_eq!(VendorId::ALL.last(), Some(&VendorId::Devin), "a new card goes last");
}

#[test]
fn the_two_catalogue_rows_of_devin_are_the_card_and_say_what_the_rows_of_their_own_said() {
    // The screen row and the Thread row of a card are made from it (`agents.rs`): the names and the commands are those that stood in the two plain rows.
    assert!(crate::agents::both_ways().contains(&"Devin"), "it is started in its own screen or as a Thread");
    assert_eq!(crate::agents::chat_command_of("Devin"), Some("devin acp"));
    assert_eq!(crate::agents::needs_over_acp("Devin"), Some("devin"));
    assert!(!crate::agents::starts_as_chat_unless_told("Devin"), "its own screen first, as it was: no turn of its Thread has been read yet");
    let agents = crate::agents::candidates(&crate::config::Config::default());
    let devin = agents.iter().find(|agent| agent.name == "Devin");
    let devin = devin.unwrap_or_else(|| panic!("the table of names has no Devin: {} entries", agents.len()));
    assert_eq!(devin.command, "devin", "its command is the card's own program");
    assert_eq!(devin.twin.as_deref(), Some("\"$CURSIO_BIN\" acp --name \"Devin\" -- devin acp"), "and its other form is the Thread that Cursio draws, as the row of `Devin (ACP)` said");
    assert_eq!(agents.iter().filter(|agent| agent.name == "Devin").count(), 1, "one entry, whatever the number of its rows");
}

#[test]
fn the_first_screen_has_devin_after_the_others_under_its_own_name() {
    let entries = crate::welcome::look_with(&[]);
    let words: Vec<&str> = entries.iter().map(|entry| entry.agent.word()).collect();
    assert_eq!(words.last(), Some(&"devin"), "a card that no list names stands after those that it names: {words:?}");
    assert_eq!(entries.last().map(|entry| entry.agent.title()), Some("Devin"));
}

/// A session id for the tests below: invented here, never copied from a person's own sessions.
const ID: &str = "7e2a9c41-5b3d-4f68-a1c7-2d8e0f6b9a35";

#[test]
fn devin_is_a_product_to_go_back_to_by_what_it_says_when_it_is_asked_and_the_word_of_its_screen_takes_the_id_of_a_session() {
    use crate::sessions::Product;
    let card = VendorId::Devin.spec();
    // A card that is asked what it has is a product, as Gemini CLI and Droid are: it reads no file of Devin's, and lists what Devin says.
    assert!(Product::all().contains(&Product::Devin), "{:?}", Product::all());
    assert_eq!(Product::try_from(VendorId::Devin), Ok(Product::Devin));
    assert_eq!((Product::named("devin"), Product::named("Devin")), (Some(Product::Devin), Some(Product::Devin)));
    assert!(card.asked_sessions.is_some() && card.sessions.is_none() && !card.keeps_local_session_files && !Product::Devin.keeps_files());
    assert_eq!((Product::Devin.name(), Product::Devin.key(), card.session.wire), ("Devin", "devin", "devin"));
    // The one line that goes back to a session in its screen is the program, `--resume` and the id; it is typed the same way from a click on a row, from a Thread's switch and as a new pane.
    let screen = format!("devin --resume {ID}");
    assert_eq!(Product::Devin.resume(ID).as_deref(), Some(screen.as_str()));
    assert_eq!(Product::Devin.terminal(Some(ID)).as_deref(), Some(screen.as_str()));
    assert_eq!(Product::Devin.terminal(None).as_deref(), Some("devin"), "no session: the program alone");
    assert_eq!(Product::Devin.resume_pane(ID, false, true), Some((screen, ID.to_string())));
    // And as a Thread, the line that the card gives it and `--resume` before the `--`.
    assert_eq!(Product::Devin.chat(Some(ID)), Some(format!("\"$CURSIO_BIN\" acp --name \"Devin\" --resume {ID} -- devin acp")));
    // No words fork a session in its screen, and nothing but the id is typed after `--resume`: an id that begins with a dash would be read as a flag of Devin, and one with a space in it is no id.
    assert!(matches!(card.session.fork, super::session_facts::ForkOnScreen::No));
    assert_eq!(crate::handoff::fork_route(Product::Devin, None, ID), None);
    for bad in ["", "-c", "--resume", "--cloud", "a b", "a;b", "$(x)", "a/b", "'"] {
        assert_eq!(Product::Devin.resume(bad), None, "{bad:?}");
        assert_eq!(Product::Devin.terminal(Some(bad)), None, "{bad:?}");
        assert_eq!(Product::Devin.chat(Some(bad)), None, "{bad:?}");
        assert_eq!(Product::Devin.resume_pane(bad, false, true), None, "{bad:?}");
    }
}

#[test]
fn what_devin_said_when_it_was_asked_is_kept_as_its_own_file_and_listed_as_sessions_of_the_product_that_go_back_by_its_id() {
    use crate::asked::{Cache, Said};
    use crate::sessions::{Product, Reach};
    let scratch = crate::testkit::scratch::Scratch::new("devin_asked");
    let data = scratch.create().to_path_buf();
    let root = data.join("work").join("app");
    std::fs::create_dir_all(&root).unwrap();
    let folder = root.to_string_lossy().into_owned();
    let now = crate::asked::unix_now();
    let said = |id: &str, title: Option<&str>, at: Option<u64>| Said { agent: String::new(), id: id.into(), cwd: folder.clone(), title: title.map(str::to_string), at };
    let (written, blank, undated) = (ID, "8f3bad52-6c4e-4a79-b2d8-3e9f1a7c0b46", "90c4be63-7d5f-4b8a-83e9-4fa02b8d1c57");
    let kept = Cache {
        agent: "Devin".to_string(),
        root: folder.clone(),
        machine: None,
        when: now,
        sessions: vec![said(written, Some("Fix the build"), Some(now - 600)), said(blank, None, Some(now - 1_200)), said(undated, Some("Has no time"), None)],
    };
    crate::asked::save(&data, &kept).expect("the answer is kept");
    // What is kept is one file for the agent and the folder, named by the agent in letters, as the others' are.
    let file = crate::asked::cache_file(&data, None, "Devin", &root);
    let name = file.file_name().unwrap().to_string_lossy().into_owned();
    assert!(file.exists() && name.starts_with("devin-") && name.ends_with(".json"), "{file:?}");
    let store = VendorId::Devin.spec().asked_sessions.expect("it is asked");
    let found = store.sessions(std::slice::from_ref(&root), &data, Reach::ALL);
    // The session with no time is left out (it is never taken for one that is going on), and the one with no title is called by its agent.
    assert_eq!(found.iter().map(|past| (past.id.as_str(), past.title.as_str())).collect::<Vec<_>>(), [(written, "Fix the build"), (blank, "Devin")]);
    assert!(found.iter().all(|past| past.product == Product::Devin && past.file.is_none() && past.cwd == root), "Devin keeps it, and it is in the folder it was said in");
    // A session is said to have something in it when it was listed with a title; one that was not, or was listed with none, is not.
    assert!(store.has_content(&data, "Devin", &root, written));
    assert!(!store.has_content(&data, "Devin", &root, blank) && !store.has_content(&data, "Devin", &root, "a1d5cf74-8e60-4c9b-94fa-50b13c9e2d68"));
    // The row goes back to the session in its screen by the id it said, and the word of it in what a pane keeps is `devin`.
    assert_eq!(Product::Devin.resume(&found[0].id), Some(format!("devin --resume {written}")));
    assert_eq!(serde_json::to_string(&Product::Devin).unwrap(), "\"devin\"");
    assert_eq!(serde_json::from_str::<Product>("\"devin\"").unwrap(), Product::Devin);
}
