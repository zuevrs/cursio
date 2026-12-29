//! Antigravity is a card (`antigravity.rs`): the twelfth of the registry, found by every name it goes by, started as its own pages say, and in the
//! catalogue as a screen and a chat (its screen was a plain row, with no facts, before it was a card).

use super::{VendorId, by_binary, by_key, by_name};

#[test]
fn it_is_the_last_card_of_the_registry_and_the_one_of_its_own_key() {
    // Mended to the new fact: the cards of Droid and Hermes Agent come before it, so there are twelve.
    // Mended to the new fact (the card of Devin CLI): Devin comes after it, so there are thirteen and Antigravity is the last but one; the name of the test says the last.
    assert_eq!(VendorId::ALL.len(), 13);
    assert_eq!(VendorId::ALL.iter().rev().nth(1), Some(&VendorId::Antigravity));
    assert_eq!(VendorId::Antigravity.spec().key, "antigravity");
    assert_eq!(super::all().iter().filter(|id| id.spec().key == "antigravity").count(), 1);
}

#[test]
fn every_name_it_goes_by_finds_it_and_the_ide_launcher_is_not_one_of_them() {
    for word in ["antigravity", "Antigravity", "agy", "Antigravity (ACP)", "antigravity-cli", "Antigravity CLI", "Google Antigravity"] {
        assert_eq!(by_key(word), Some(VendorId::Antigravity), "{word}");
    }
    // The program on the three systems, the registry's server program, and the name that the real server gave itself in `initialize`.
    for bin in ["agy", "/home/me/.local/bin/agy", "agy.exe", "agy_acp_server", "agy_acp_server.par", "./agy_acp_server.exe"] {
        assert_eq!(by_binary(bin), Some(VendorId::Antigravity), "{bin}");
    }
    assert_eq!(by_name("Antigravity ACP Server 1.5.11"), Some(VendorId::Antigravity));
    // The editor has its own launcher (`editor`): this card is the command line program and takes nothing that is the editor's.
    assert_eq!(by_binary("antigravity-ide"), None);
    assert_eq!(by_key("antigravity-ide"), None);
}

#[test]
fn it_is_started_as_its_own_pages_say() {
    let spec = VendorId::Antigravity.spec();
    assert_eq!(spec.tui_binary, "agy");
    assert_eq!(spec.default_acp_command, Some("agy acp"), "a real `agy acp` answered `initialize`; no page of the agent names ACP");
    assert!(!spec.requires_base_binary_on_path, "`agy acp` is a subcommand of the program itself");
    assert_eq!(spec.initial_prompt_flag, Some("-i "), "`-i, --prompt-interactive` continues the session; `-p` runs once and exits");
    assert_eq!(spec.terminal_model_flag, Some("--model"));
    // Mended to the new fact (a real `agy` 1.5.11, 2026-11-21): `agy --version` prints `1.5.11`, so the card says the flag; this line said no page showed one.
    assert_eq!(spec.version_args, Some(&["--version"][..]), "SEEN: `agy --version` prints `1.5.11`; `agy version` is an error");
    assert!(!spec.starts_as_thread);
    // Mended reason (the same value): one real run timed `initialize` at 0.1 s, `session/new` at 0.0 s, the first answer at 5.9 s and a turn that read a file at 30 s, on one machine's route to its
    // model. That is one run and no table of starts, so the default stays.
    assert_eq!(spec.typical_start_secs, super::DEFAULT_TYPICAL_START_SECS, "one run is no table of starts: `initialize` 0.1 s, `session/new` 0.0 s, first answer 5.9 s, a turn that read a file 30 s");
    assert!(crate::testkit::tree::read("core/src/vendors/antigravity.rs").contains("The default stays: one real run of 1.5.11 answered `initialize` in 0.1 s"), "the card gives the numbers and the reason");
    assert!(!spec.client_terminal, "false in every card until a real turn has been looked at");
}

#[test]
fn a_start_that_may_be_slow_is_given_the_wait_of_one_and_its_typical_start_stays_the_common_one() {
    let spec = VendorId::Antigravity.spec();
    // The recorded starts: seven on a quiet Mac answered `initialize` in 0.1 to 1.2 s, one signed out took 12.2 s, and three of six at a load of 36 to 50 said nothing for the 30 s that a program on the disk is given
    // (C209 of the matrix of real checks). 60 s is twice those 30; the engine holds a card's number to 30 at the least, so a number under it would add nothing, and one past it is what lengthens the wait.
    assert_eq!(spec.initialize_within_secs, Some(60), "twice the 30 s that three loaded starts overran; no start was timed past 30 s");
    assert!(spec.initialize_within_secs.is_some_and(|secs| secs > 30), "a number that is not past the 30 s that every program is given changes no wait");
    assert_eq!(spec.typical_start_secs, super::DEFAULT_TYPICAL_START_SECS, "its common start is a few seconds: the default stays, so the count of its start begins at six seconds");
    assert!(crate::testkit::tree::read("core/src/vendors/antigravity.rs").contains("three of six starts on a Mac at a load of 36 to 50"), "the card gives the numbers and the reason");
}

#[test]
fn it_stands_in_the_catalogue_once_as_a_chat_that_has_a_screen_with_its_homepage() {
    let entries = crate::catalogue::builtin();
    let found: Vec<_> = entries.iter().filter(|entry| entry.name.starts_with("Antigravity")).collect();
    assert_eq!(found.len(), 1, "its screen and its chat are one agent, and the old plain row is gone: {found:?}");
    let entry = found[0];
    assert_eq!(entry.name, "Antigravity");
    assert_eq!(entry.kind, crate::catalogue::Kind::Acp, "it speaks ACP, so the Agents page draws it as a chat");
    assert_eq!(entry.homepage, "https://antigravity.google");
    assert_eq!(entry.command, ["agy", "acp"], "the chat runs `agy acp` as the card says");
}

#[test]
fn its_mark_is_its_own_and_is_drawn_in_one_colour() {
    let spec = VendorId::Antigravity.spec();
    assert_eq!(super::by_logo(spec.logo), Some(VendorId::Antigravity));
    assert_eq!(spec.mark.ink, super::MarkInk::Mono);
    assert!(spec.mark.source.len() >= 40, "it says why no colour was sampled");
}

/// A conversation id for the tests below: invented here, never copied from a person's own conversations.
const ID: &str = "9a1b2c3d-4e5f-4a6b-8c7d-0e1f2a3b4c5d";

#[test]
fn antigravity_is_a_product_to_go_back_to_by_what_it_says_when_it_is_asked_and_the_word_of_its_screen_takes_the_id_of_a_conversation() {
    use crate::sessions::Product;
    let card = VendorId::Antigravity.spec();
    // A card that is asked what it has is a product, as Gemini CLI and Droid are: it reads no file of Antigravity's, and lists what Antigravity says.
    assert!(Product::all().contains(&Product::Antigravity), "{:?}", Product::all());
    assert_eq!(Product::try_from(VendorId::Antigravity), Ok(Product::Antigravity));
    assert_eq!((Product::named("agy"), Product::named("Antigravity")), (Some(Product::Antigravity), Some(Product::Antigravity)));
    assert!(card.asked_sessions.is_some() && card.sessions.is_none() && !card.keeps_local_session_files && !Product::Antigravity.keeps_files());
    // Its program is `agy` and its key is `antigravity`: what a pane keeps says the key, what is typed says the program.
    assert_eq!((Product::Antigravity.name(), Product::Antigravity.key(), card.session.wire), ("Antigravity", "agy", "antigravity"));
    // The one line that goes back to a conversation in its screen is the program, `--conversation` and the id; it is typed the same way from a click on a row, from a Thread's switch and as a new pane.
    let screen = format!("agy --conversation {ID}");
    assert_eq!(Product::Antigravity.resume(ID).as_deref(), Some(screen.as_str()));
    assert_eq!(Product::Antigravity.terminal(Some(ID)).as_deref(), Some(screen.as_str()));
    assert_eq!(Product::Antigravity.terminal(None).as_deref(), Some("agy"), "no session: the program alone");
    assert_eq!(Product::Antigravity.resume_pane(ID, false, true), Some((screen, ID.to_string())));
    // And as a Thread, the line that the card gives it and `--resume` before the `--` (that is the flag of `cursio acp`, not of the agent).
    assert_eq!(Product::Antigravity.chat(Some(ID)), Some(format!("\"$CURSIO_BIN\" acp --name \"Antigravity\" --resume {ID} -- agy acp")));
    // No words fork a conversation in its screen, and nothing but the id is typed after `--conversation`: an id that begins with a dash would be read as a flag of Antigravity, and one with a space in it is no id.
    assert!(matches!(card.session.fork, super::session_facts::ForkOnScreen::No));
    assert_eq!(crate::handoff::fork_route(Product::Antigravity, None, ID), None);
    for bad in ["", "-c", "--conversation", "--resume", "a b", "a;b", "$(x)", "a/b", "'"] {
        assert_eq!(Product::Antigravity.resume(bad), None, "{bad:?}");
        assert_eq!(Product::Antigravity.terminal(Some(bad)), None, "{bad:?}");
        assert_eq!(Product::Antigravity.chat(Some(bad)), None, "{bad:?}");
        assert_eq!(Product::Antigravity.resume_pane(bad, false, true), None, "{bad:?}");
    }
}

#[test]
fn the_flag_of_its_screen_is_taken_out_when_the_line_goes_on_to_another_conversation() {
    use crate::sessions::Product;
    // The flag that a line already had is not carried to the line that goes back to another conversation, where a second one would follow the first, and the person's own flags are kept.
    // (The line that starts a pane is read back into the agent and the conversation it is in by `server_lineage_tests`.)
    let other = "1b2c3d4e-5f60-4b7c-9d8e-1f2a3b4c5d6e";
    let carried = Product::Antigravity.resume_args(other, &["agy", "--conversation", ID, "--model", "some-model"]);
    assert_eq!(carried, Some(["agy", "--conversation", other, "--model", "some-model"].map(str::to_string).to_vec()));
    let joined = format!("--conversation={ID}");
    assert_eq!(Product::Antigravity.preserve_native_args(&["agy", joined.as_str(), "--model", "some-model"]), ["--model", "some-model"]);
    // The flag is Antigravity's own: another agent's line that carries the word keeps it as a flag of its own.
    assert_eq!(Product::Claude.preserve_native_args(&["claude", "--conversation", ID]), ["--conversation", ID]);
}

#[test]
fn what_antigravity_said_when_it_was_asked_is_kept_as_its_own_file_and_listed_as_sessions_of_the_product_that_go_back_by_its_id() {
    use crate::asked::{Cache, Said};
    use crate::sessions::{Product, Reach};
    let scratch = crate::testkit::scratch::Scratch::new("antigravity_asked");
    let data = scratch.create().to_path_buf();
    let root = data.join("work").join("app");
    std::fs::create_dir_all(&root).unwrap();
    let folder = root.to_string_lossy().into_owned();
    let now = crate::asked::unix_now();
    let said = |id: &str, title: Option<&str>, at: Option<u64>| Said { agent: String::new(), id: id.into(), cwd: folder.clone(), title: title.map(str::to_string), at };
    let (written, blank, undated) = (ID, "2c3d4e5f-6071-4c8d-8e9f-2a3b4c5d6e7f", "3d4e5f60-7182-4d9e-9fa0-3b4c5d6e7f80");
    let kept = Cache {
        agent: "Antigravity".to_string(),
        root: folder.clone(),
        machine: None,
        when: now,
        sessions: vec![said(written, Some("Fix the build"), Some(now - 600)), said(blank, None, Some(now - 1_200)), said(undated, Some("Has no time"), None)],
    };
    crate::asked::save(&data, &kept).expect("the answer is kept");
    // What is kept is one file for the agent and the folder, named by the agent in letters (not by its program), as the others' are.
    let file = crate::asked::cache_file(&data, None, "Antigravity", &root);
    let name = file.file_name().unwrap().to_string_lossy().into_owned();
    assert!(file.exists() && name.starts_with("antigravity-") && name.ends_with(".json"), "{file:?}");
    let store = VendorId::Antigravity.spec().asked_sessions.expect("it is asked");
    let found = store.sessions(std::slice::from_ref(&root), &data, Reach::ALL);
    // The session with no time is left out (it is never taken for one that is going on), and the one with no title is called by its agent.
    assert_eq!(found.iter().map(|past| (past.id.as_str(), past.title.as_str())).collect::<Vec<_>>(), [(written, "Fix the build"), (blank, "Antigravity")]);
    assert!(found.iter().all(|past| past.product == Product::Antigravity && past.file.is_none() && past.cwd == root), "Antigravity keeps it, and it is in the folder it was said in");
    // A session is said to have something in it when it was listed with a title; one that was not, or was listed with none, is not.
    assert!(store.has_content(&data, "Antigravity", &root, written));
    assert!(!store.has_content(&data, "Antigravity", &root, blank) && !store.has_content(&data, "Antigravity", &root, "4e5f6071-8293-4eaf-a0b1-4c5d6e7f8091"));
    // The row goes back to the conversation in its screen by the id it said, and the word of it in what a pane keeps is the card's key.
    assert_eq!(Product::Antigravity.resume(&found[0].id), Some(format!("agy --conversation {written}")));
    assert_eq!(serde_json::to_string(&Product::Antigravity).unwrap(), "\"antigravity\"");
    assert_eq!(serde_json::from_str::<Product>("\"antigravity\"").unwrap(), Product::Antigravity);
}
