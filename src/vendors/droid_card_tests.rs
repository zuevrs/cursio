//! Droid (Factory's coding agent) is ONE card (`droid.rs`), and the places that name agents read it from there: what finds it, the line that starts its Thread, and
//! the first screen's list. The tests find the card by its key at run time, so that a card that is missing is a red test and not a program that does not build.

use super::*;

fn droid() -> &'static VendorSpec {
    by_key("droid").expect("Droid has a card").spec()
}

#[test]
fn droid_is_one_card_that_its_key_its_alias_its_program_and_its_name_all_find() {
    let card = by_key("droid").expect("Droid has a card");
    for word in ["Droid", "DROID", "factory-droid", "Droid (ACP)"] {
        assert_eq!(by_key(word), Some(card), "{word}");
    }
    for program in ["droid", "/Users/me/.local/bin/droid", "/Users/me/.factory/bin/droid", "droid.exe", "\"droid\"", "droid@1.14.0"] {
        assert_eq!(by_binary(program), Some(card), "{program}");
    }
    assert_eq!(by_name("Droid"), Some(card));
    let spec = card.spec();
    assert_eq!((spec.key, spec.display_name, spec.chip_label, spec.tui_binary), ("droid", "Droid", "Droid", "droid"));
    assert_eq!(spec.binaries, ["droid"]);
    assert!(all().contains(&card) && VendorId::ALL.contains(&card), "it is one of the cards of every build");
    // A program that only has the word in its name is another program.
    for other in ["droidcam", "my-droid", "factory", "droid-acp"] {
        assert_ne!(by_binary(other), Some(card), "{other}");
    }
}

#[test]
fn its_chat_is_the_line_of_the_registry_run_by_the_installed_program_and_no_npm_adapter() {
    let spec = droid();
    assert_eq!(spec.default_acp_command, Some("droid exec --output-format acp-daemon"));
    // The registry's own words begin with `npx droid@1.14.0`. A line that begins with `npx` makes an agent an npm adapter, which Cursio installs and starts as a
    // script (`adapters::known`), and Droid is a program that is installed by itself and run as itself.
    assert!(spec.default_acp_command.is_some_and(|line| !line.starts_with("npx") && !line.contains('@')), "{:?}", spec.default_acp_command);
    assert!(crate::adapters::known().iter().all(|adapter| adapter.name != "droid"), "Droid is no npm adapter");
    assert!(!spec.requires_base_binary_on_path, "the line runs the program itself");
    // Nothing real has been seen of a turn of it, so a new tab of it is its own screen.
    assert!(!spec.starts_as_thread);
}

#[test]
fn the_first_screen_knows_droid_by_its_program_and_its_title() {
    let agent = crate::welcome::Agent::of_program("droid").expect("the first screen has Droid");
    assert_eq!((agent.title(), agent.word()), ("Droid", "droid"));
    assert!(crate::welcome::Agent::all().contains(&agent));
}

/// A session id as Droid writes one (a UUID): invented here, never copied from a person's own sessions.
const ID: &str = "6d1f2c3e-4a5b-4c6d-8e7f-0a1b2c3d4e5f";

#[test]
fn droid_is_a_product_to_go_back_to_by_what_it_says_when_it_is_asked_and_the_word_of_its_screen_takes_the_id_of_a_session() {
    use crate::sessions::Product;
    let spec = droid();
    // A card that is asked what it has is a product, as Gemini CLI is: it reads no file of Droid's, and lists what Droid says.
    assert!(Product::all().contains(&Product::Droid), "{:?}", Product::all());
    assert_eq!(Product::try_from(VendorId::Droid), Ok(Product::Droid));
    assert_eq!((Product::named("droid"), Product::named("Droid")), (Some(Product::Droid), Some(Product::Droid)));
    assert!(spec.asked_sessions.is_some() && spec.sessions.is_none() && !spec.keeps_local_session_files && !Product::Droid.keeps_files());
    assert_eq!((Product::Droid.name(), Product::Droid.key(), spec.session.wire), ("Droid", "droid", "droid"));
    // The one line that goes back to a session in its screen is the program, `--resume` and the id; it is typed the same way from a click on a row, from a Thread's switch and as a new pane.
    let screen = format!("droid --resume {ID}");
    assert_eq!(Product::Droid.resume(ID).as_deref(), Some(screen.as_str()));
    assert_eq!(Product::Droid.terminal(Some(ID)).as_deref(), Some(screen.as_str()));
    assert_eq!(Product::Droid.terminal(None).as_deref(), Some("droid"), "no session: the program alone");
    assert_eq!(Product::Droid.resume_pane(ID, false, true), Some((screen, ID.to_string())));
    // And as a Thread, the line that the card gives it and `--resume` before the `--`.
    assert_eq!(
        Product::Droid.chat(Some(ID)),
        Some(format!("\"$CURSIO_BIN\" acp --name \"Droid\" --resume {ID} -- droid exec --output-format acp-daemon"))
    );
}

#[test]
fn an_id_that_droid_could_not_have_written_is_not_typed_to_its_screen_and_never_as_a_flag_of_it() {
    use crate::sessions::Product;
    // An id that begins with a dash would be read by the program as one of its flags (`-r` is the level of effort of `droid exec`, `--skip-permissions-unsafe` lifts every check), and one with a space or a
    // shell's own word in it is no id.
    for bad in ["", "-r", "--resume", "--fork", "--skip-permissions-unsafe", "a b", "a;b", "$(x)", "a/b", "'"] {
        assert_eq!(Product::Droid.resume(bad), None, "{bad:?}");
        assert_eq!(Product::Droid.terminal(Some(bad)), None, "{bad:?}");
        assert_eq!(Product::Droid.chat(Some(bad)), None, "{bad:?}");
        assert_eq!(Product::Droid.resume_pane(bad, false, true), None, "{bad:?}");
        assert_eq!(crate::handoff::fork_route(Product::Droid, None, bad), None, "{bad:?}");
    }
}

#[test]
fn its_screen_forks_a_session_by_its_own_flag_and_a_thread_of_it_forks_only_when_it_says_it_can() {
    use crate::handoff::{Capabilities, Route, fork_route};
    use crate::sessions::Product;
    // `droid --fork <id>` is Factory's own word for a copy of a session that goes on by itself, and `{id}` in the card is where the session stands.
    assert!(matches!(droid().session.fork, session_facts::ForkOnScreen::ResumeFlag(["--fork", "{id}"])));
    let route = fork_route(Product::Droid, None, ID).expect("its screen forks");
    assert_eq!(route, Route::ResumeFlag(vec!["--fork".to_string(), ID.to_string()]));
    assert_eq!(route.command(Product::Droid, ID), Some(format!("droid --fork {ID}")));
    assert!(!route.is_chat());
    // A Thread of it says nothing of forking, so none is offered there; it is the agent that says whether it can.
    assert_eq!(fork_route(Product::Droid, Some(Capabilities::default()), ID), None);
    assert_eq!(fork_route(Product::Droid, Some(Capabilities { fork: true }), ID), Some(Route::AcpFork));
}

#[test]
fn what_droid_said_when_it_was_asked_is_kept_as_its_own_file_and_listed_as_sessions_of_the_product_that_go_back_by_its_id() {
    use crate::asked::{Cache, Said};
    use crate::sessions::{Product, Reach};
    let scratch = crate::testkit::scratch::Scratch::new("droid_asked");
    let data = scratch.create().to_path_buf();
    let root = data.join("work").join("app");
    std::fs::create_dir_all(&root).unwrap();
    let folder = root.to_string_lossy().into_owned();
    let now = crate::asked::unix_now();
    let said = |id: &str, title: Option<&str>, at: Option<u64>| Said { agent: String::new(), id: id.into(), cwd: folder.clone(), title: title.map(str::to_string), at };
    let (written, blank, undated) = (ID, "0a1b2c3d-4e5f-4a6b-8c7d-9e0f1a2b3c4d", "1b2c3d4e-5f60-4b7c-9d8e-0f1a2b3c4d5e");
    let kept = Cache {
        agent: "Droid".to_string(),
        root: folder.clone(),
        machine: None,
        when: now,
        sessions: vec![said(written, Some("Fix the build"), Some(now - 600)), said(blank, None, Some(now - 1_200)), said(undated, Some("Has no time"), None)],
    };
    crate::asked::save(&data, &kept).expect("the answer is kept");
    // What is kept is one file for the agent and the folder, named by the agent in letters, as the others' are.
    let file = crate::asked::cache_file(&data, None, "Droid", &root);
    let name = file.file_name().unwrap().to_string_lossy().into_owned();
    assert!(file.exists() && name.starts_with("droid-") && name.ends_with(".json"), "{file:?}");

    let store = droid().asked_sessions.expect("it is asked");
    let found = store.sessions(std::slice::from_ref(&root), &data, Reach::ALL);
    // The session with no time is left out (it is never taken for one that is going on), and the one with no title is called by its agent.
    assert_eq!(found.iter().map(|past| (past.id.as_str(), past.title.as_str())).collect::<Vec<_>>(), [(written, "Fix the build"), (blank, "Droid")]);
    assert!(found.iter().all(|past| past.product == Product::Droid && past.file.is_none() && past.cwd == root), "Droid keeps it, and it is in the folder it was said in");
    // A session is said to have something in it when it was listed with a title; one that was not, or was listed with none, is not.
    assert!(store.has_content(&data, "Droid", &root, written));
    assert!(!store.has_content(&data, "Droid", &root, blank) && !store.has_content(&data, "Droid", &root, "2c3d4e5f-6071-4c8d-8e9f-1a2b3c4d5e6f"));
    // The row goes back to the session in its screen by the id it said.
    assert_eq!(Product::Droid.resume(&found[0].id), Some(format!("droid --resume {written}")));
}

#[test]
fn the_word_of_droid_in_what_a_cursio_keeps_of_a_pane_is_droid_and_a_word_that_no_card_has_is_an_error_that_names_it() {
    use crate::sessions::Product;
    assert_eq!(serde_json::to_string(&Product::Droid).unwrap(), "\"droid\"");
    assert_eq!(serde_json::from_str::<Product>("\"droid\"").unwrap(), Product::Droid);
    // What an older Cursio does with this word (`unknown variant`) is its own, and it is told here only so that the word is not changed by a card that is renamed.
    let err = serde_json::from_str::<Product>("\"quasar\"").unwrap_err().to_string();
    assert!(err.contains("unknown variant `quasar`"), "{err}");
}
