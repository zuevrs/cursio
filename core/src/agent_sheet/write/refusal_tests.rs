//! What the writer of the settings sheet refuses, and what it says. Every refusal leaves the file as it was, to the byte, makes no folder and keeps no
//! backup; none puts a word of the file, a token or a word of the system into a sentence. The tokens here are fakes in throwaway files.

use super::tests::*;
use super::*;

/// A file that is as it was, with nothing made beside it and no backup.
fn untouched(bench: &Bench, text: &str) {
    assert_eq!(bench.text(), text, "the file is as it was");
    assert!(!bench.copies.exists(), "a refused change keeps no backup");
    assert_eq!(bench.in_the_folder(), ["config.toml"], "and leaves nothing beside the file");
}

#[test]
fn a_provider_a_token_a_server_or_any_key_that_is_not_the_cards_is_refused_before_the_file_is_read() {
    let bench = Bench::with("refuse-not-a-key", RICH);
    let paths: [&[&str]; 12] = [
        &["model_providers", "acme", "experimental_bearer_token"],
        &["model_providers", "acme", "name"],
        &["model_providers", "acme"],
        &["model_providers"],
        &["mcp_servers", "cursio", "command"],
        // The keys that the page shows and has no words for (the card's `Text` keys) are not written either.
        &["model"],
        &["model_reasoning_summary"],
        &["model_verbosity"],
        &["sandbox_workspace_write"],
        &["approval_policy", "extra"],
        &["Approval_Policy"],
        &[],
    ];
    for path in paths {
        assert_eq!(bench.set(path, Put::Word("never")), Err(Refusal::NotAKey), "set {path:?}");
        assert_eq!(bench.set(path, Put::Flag(true)), Err(Refusal::NotAKey), "set {path:?}");
        assert_eq!(bench.unset(path), Err(Refusal::NotAKey), "unset {path:?}");
        assert_eq!(bench.back(path, &Was::Value("\"never\"".to_string())), Err(Refusal::NotAKey), "put back {path:?}");
        assert_eq!(bench.back(path, &Was::Unset), Err(Refusal::NotAKey), "put back nothing {path:?}");
    }
    untouched(&bench, RICH);
    assert!(bench.text().contains(FAKE));
}

#[test]
fn the_key_is_looked_at_before_the_file_so_a_file_that_may_hold_a_secret_is_never_opened_for_a_wrong_path() {
    let bench = Bench::without_file("refuse-order");
    std::fs::create_dir(&bench.file).unwrap();
    // A directory in the place of the file is a refusal of its own, but only for a key that the page writes.
    assert_eq!(bench.set(&["model_providers", "acme", "experimental_bearer_token"], Put::Word("x")), Err(Refusal::NotAKey));
    assert_eq!(bench.set(APPROVAL, Put::Word("never")), Err(Refusal::NotAFile));
    assert_eq!(bench.unset(APPROVAL), Err(Refusal::NotAFile));
}

#[test]
fn only_the_keys_that_a_card_marks_are_written_and_each_agent_refuses_the_keys_of_the_others() {
    // Mended for the settings of the agents that the window changes (b5527): the four keys of Codex's card, and now the keys of pi's (`theme`, `hideThinkingBlock`) and of Cursor Agent's
    // (`editor.vimMode`, `display.showThinkingBlocks`, and later `display.showLineNumbers`, mended again to the new fact). His answer `d69_writes` kept the writes to Codex's file; the task of b5527 gives
    // the window the few keys of Cursor Agent's and pi's own files that are safe to change, one press at a time (`facts.md`).
    let mut written: Vec<(VendorId, &str, Vec<String>)> = Vec::new();
    for vendor in VendorId::ALL {
        let Some(sheet) = vendor.spec().settings_sheet else { continue };
        for key in sheet.keys {
            if key.kind.is_written() {
                assert!([VendorId::Codex, VendorId::Pi, VendorId::Cursor].contains(&vendor), "{vendor:?} {} is written", key.id);
                assert_eq!(key.paths.len(), 1, "a key that is written is at one path: {}", key.id);
                written.push((vendor, key.id, key.paths[0].iter().map(|part| part.to_string()).collect()));
                // A key that can hold a secret, an address, a program or a header is never one that is written.
                for part in key.paths[0] {
                    for secret in ["provider", "token", "header", "secret", "password", "bearer", "auth", "env", "mcp", "url", "command", "args", "key"] {
                        assert!(!part.contains(secret), "{} writes {part}", key.id);
                    }
                }
            }
        }
    }
    let ids: Vec<(VendorId, &str)> = written.iter().map(|(vendor, id, _)| (*vendor, *id)).collect();
    assert_eq!(
        ids,
        [
            (VendorId::Codex, "approval"),
            (VendorId::Codex, "sandbox"),
            (VendorId::Codex, "network"),
            (VendorId::Codex, "effort"),
            (VendorId::Pi, "theme"),
            (VendorId::Pi, "hide_thinking"),
            (VendorId::Cursor, "vim"),
            (VendorId::Cursor, "thinking"),
            (VendorId::Cursor, "line_numbers"),
        ]
    );
    // A refusal for every agent that is asked for a key of another's card, with a file of its own named by the card, and the file untouched.
    for vendor in VendorId::ALL {
        let bench = Bench::with("refuse-other-agents", RICH);
        let place = Place { vendor, file: &bench.file, copies: bench.copies.clone(), day: DAY.to_string() };
        for (owner, _, path) in &written {
            if *owner == vendor {
                continue;
            }
            let path: Vec<&str> = path.iter().map(|part| &**part).collect();
            assert_eq!(change(&place, &path, Act::Set(Put::Word("never"))), Err(Refusal::NotAKey), "{vendor:?}");
            assert_eq!(change(&place, &path, Act::Set(Put::Flag(true))), Err(Refusal::NotAKey), "{vendor:?}");
        }
        untouched(&bench, RICH);
    }
}

#[test]
fn a_word_that_is_not_one_of_the_cards_words_for_the_key_is_refused_and_so_is_the_wrong_kind_of_value() {
    let bench = Bench::with("refuse-not-a-choice", RICH);
    let cases: [(&[&str], Put<'_>); 15] = [
        (APPROVAL, Put::Word("bypass")),
        // Words that Codex may know but that the card has not seen in Codex's own words are shown, never written.
        (APPROVAL, Put::Word("untrusted")),
        (APPROVAL, Put::Word("on-failure")),
        (APPROVAL, Put::Word("Never")),
        (APPROVAL, Put::Word("")),
        (APPROVAL, Put::Flag(true)),
        (SANDBOX, Put::Word("danger")),
        (SANDBOX, Put::Word("workspace-write ")),
        (SANDBOX, Put::Flag(false)),
        (NETWORK, Put::Word("true")),
        (NETWORK, Put::Word("on")),
        (EFFORT, Put::Word("max")),
        (EFFORT, Put::Word("high\"\nmodel_providers = 1")),
        (EFFORT, Put::Flag(true)),
        (SANDBOX, Put::Word("read-only\n[x]")),
    ];
    for (path, put) in cases {
        assert_eq!(bench.set(path, put), Err(Refusal::NotAChoice), "{path:?} {put:?}");
    }
    untouched(&bench, RICH);
}

#[test]
fn an_undo_that_is_not_one_value_is_refused_and_a_number_a_date_or_a_literal_is_taken_as_it_was_spelled() {
    let bench = Bench::with("refuse-put-back", RICH);
    for text in ["{ a = 1 }", "[1, 2]", "\"never\" # x", "", "never", "\"never", "1\n2", "\"a\"\n[x]"] {
        assert_eq!(bench.back(APPROVAL, &Was::Value(text.to_string())), Err(Refusal::NotOneValue), "{text:?}");
    }
    untouched(&bench, RICH);
    for text in ["3", "1.5", "'never'", "\"never\"", "true", "2026-11-10"] {
        let bench = Bench::with("refuse-put-back-ok", RICH);
        bench.back(APPROVAL, &Was::Value(text.to_string())).unwrap();
        assert!(bench.text().contains(&format!("approval_policy = {text}\n")), "{text:?}: {}", bench.text());
    }
}

#[test]
fn a_file_that_is_not_valid_is_left_as_it_is_and_the_page_says_where() {
    let text = "model = \"x\"\n\n[sandbox_workspace_write\nnetwork_access = false\n";
    let bench = Bench::with("refuse-invalid", text);
    let refusal = bench.set(NETWORK, Put::Flag(true)).unwrap_err();
    let Refusal::NotValid { line: Some(line) } = refusal else { panic!("{refusal:?}") };
    assert!((3..=4).contains(&line), "the mistake is in the header: line {line}");
    untouched(&bench, text);
    let words = refusal.words("Codex");
    assert!(words.contains(&format!("line {line}")) && words.contains("TOML") && words.contains("left it as it is"), "{words}");
    for broken in ["approval_policy = = \"never\"\n", "approval_policy = \"never\n", "= 1\n", "[a]\n[a]\n", "a = 1\na = 2\n", "\"unclosed = 1\n"] {
        let bench = Bench::with("refuse-invalid-many", broken);
        assert!(matches!(bench.set(APPROVAL, Put::Word("never")), Err(Refusal::NotValid { .. })), "{broken:?}");
        assert!(matches!(bench.unset(APPROVAL), Err(Refusal::NotValid { .. })), "{broken:?}");
        untouched(&bench, broken);
    }
}

#[test]
fn a_list_or_a_table_where_one_value_goes_is_not_replaced_and_not_taken_out() {
    for text in [
        "approval_policy = { granular = { sandbox_approval = true } }\n",
        "approval_policy = [\"on-request\"]\n",
        "[approval_policy]\nx = 1\n",
        "[[approval_policy]]\nx = 1\n",
    ] {
        let bench = Bench::with("refuse-not-one-value", text);
        assert_eq!(bench.set(APPROVAL, Put::Word("never")), Err(Refusal::NotOneValue), "{text:?}");
        assert_eq!(bench.unset(APPROVAL), Err(Refusal::NotOneValue), "{text:?}");
        assert_eq!(bench.back(APPROVAL, &Was::Value("\"never\"".to_string())), Err(Refusal::NotOneValue), "{text:?}");
        untouched(&bench, text);
    }
    // A value where the table of the sandbox goes.
    for text in ["sandbox_workspace_write = \"x\"\n", "sandbox_workspace_write = [1]\n", "[[sandbox_workspace_write]]\nnetwork_access = true\n"] {
        let bench = Bench::with("refuse-not-a-table", text);
        assert_eq!(bench.set(NETWORK, Put::Flag(true)), Err(Refusal::NotOneValue), "{text:?}");
        assert_eq!(bench.unset(NETWORK), Err(Refusal::NotOneValue), "{text:?}");
        untouched(&bench, text);
    }
}

#[test]
fn a_file_that_is_not_text_or_not_a_file_or_very_large_or_with_two_kinds_of_line_ends_is_left_alone() {
    let bench = Bench::with("refuse-bytes", "x");
    std::fs::write(&bench.file, [0xff, 0xfe, 0x00, 0x41]).unwrap();
    assert_eq!(bench.set(APPROVAL, Put::Word("never")), Err(Refusal::NotText));
    assert_eq!(std::fs::read(&bench.file).unwrap(), [0xff, 0xfe, 0x00, 0x41]);
    let mixed = "model = \"x\"\r\napproval_policy = \"on-request\"\n";
    let bench = Bench::with("refuse-mixed", mixed);
    assert_eq!(bench.set(APPROVAL, Put::Word("never")), Err(Refusal::MixedBreaks));
    assert_eq!(bench.unset(APPROVAL), Err(Refusal::MixedBreaks));
    untouched(&bench, mixed);
    // Larger than any settings file: it is not opened (a file of that size is made without writing it).
    let bench = Bench::with("refuse-large", "");
    std::fs::OpenOptions::new().write(true).open(&bench.file).unwrap().set_len(MAX_BYTES + 1).unwrap();
    assert_eq!(bench.set(APPROVAL, Put::Word("never")), Err(Refusal::TooBig));
    assert_eq!(std::fs::metadata(&bench.file).unwrap().len(), MAX_BYTES + 1);
}

#[test]
fn a_file_that_may_not_be_written_says_why_in_the_words_of_the_system_and_stays_as_it_is() {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let bench = Bench::with("refuse-readonly", RICH);
        std::fs::set_permissions(&bench.file, std::fs::Permissions::from_mode(0o444)).unwrap();
        let refusal = bench.set(APPROVAL, Put::Word("never")).unwrap_err();
        assert_eq!(refusal, Refusal::Failed("permission was denied".to_string()));
        assert_eq!(refusal.words("Codex"), "The file was not saved: permission was denied.");
        assert_eq!(bench.unset(APPROVAL), Err(Refusal::Failed("permission was denied".to_string())));
        assert_eq!(std::fs::metadata(&bench.file).unwrap().permissions().mode() & 0o777, 0o444, "the person's word about the file is kept");
        std::fs::set_permissions(&bench.file, std::fs::Permissions::from_mode(0o644)).unwrap();
        untouched(&bench, RICH);
    }
}

#[test]
fn a_backup_that_cannot_be_kept_stops_the_change() {
    let bench = Bench::with("refuse-no-backup", RICH);
    // The place of the folder of backups is a file.
    bench.home.write("cursio/settings-backups/codex", "not a folder");
    let refusal = bench.set(APPROVAL, Put::Word("never")).unwrap_err();
    assert!(matches!(refusal, Refusal::NoBackup(_)), "{refusal:?}");
    assert_eq!(bench.text(), RICH, "a change that could not be kept is not made");
    assert_eq!(bench.in_the_folder(), ["config.toml"]);
    let words = refusal.words("Codex");
    assert!(words.starts_with("Cursio could not keep a backup of the file first (") && words.ends_with("so it changed nothing."), "{words}");
    assert!(!words.contains("os error"), "{words}");
}

#[test]
fn a_file_that_is_written_by_somebody_else_between_the_reading_and_the_writing_is_not_written_over() {
    // The window of time is a hair, so the check is tried on the function that holds it: the file is not what it was when it was read.
    let bench = Bench::with("refuse-changed", RICH);
    let disk = read(&bench.file).unwrap().unwrap();
    std::fs::write(&bench.file, format!("{RICH}# somebody else\n")).unwrap();
    let refusal = save(&bench.place(DAY), Some(&disk), "approval_policy = \"never\"\n".to_string()).unwrap_err();
    assert_eq!(refusal, Refusal::Changed);
    assert_eq!(bench.text(), format!("{RICH}# somebody else\n"));
    assert!(!bench.copies.exists());
}

#[test]
fn the_words_of_every_refusal_are_a_sentence_that_carries_nothing_of_the_file_and_nothing_of_the_system() {
    let refusals = [
        Refusal::NotAKey,
        Refusal::NotAChoice,
        Refusal::NotValid { line: Some(7) },
        Refusal::NotValid { line: None },
        Refusal::NotOneValue,
        Refusal::NotAFile,
        Refusal::TooBig,
        Refusal::NotText,
        Refusal::MixedBreaks,
        Refusal::Reformats,
        Refusal::NoFolder,
        Refusal::Changed,
        Refusal::NoBackup("the disk is full".to_string()),
        Refusal::Failed("permission was denied".to_string()),
    ];
    for refusal in &refusals {
        let words = refusal.words("Codex");
        assert!(words.chars().next().is_some_and(char::is_uppercase) && words.ends_with('.'), "{words}");
        for bad in ["os error", "toml_edit", "Err(", "Refusal", "FAKE", "`"] {
            assert!(!words.contains(bad), "{words}");
        }
    }
    assert_eq!(Refusal::NoFolder.words("Codex"), "Codex has no folder here yet, so there is nowhere to save this.");
    assert_eq!(Refusal::NotValid { line: Some(7) }.words("Codex"), "The file is not valid TOML at line 7, so Cursio left it as it is. Mend it in the file.");
}

#[test]
fn the_parse_error_of_a_file_with_a_secret_names_a_line_and_nothing_of_the_line() {
    // `toml_edit`'s own message quotes the text around the mistake: the refusal keeps the place and leaves the text out.
    let text = "[model_providers.acme]\nexperimental_bearer_token = \"FAKE-SECRET-VALUE-0042\" oops\n";
    let bench = Bench::with("refuse-secret-parse", text);
    let refusal = bench.set(APPROVAL, Put::Word("never")).unwrap_err();
    assert!(matches!(refusal, Refusal::NotValid { line: Some(2) }), "{refusal:?}");
    assert!(!format!("{refusal:?}").contains(FAKE) && !refusal.words("Codex").contains(FAKE));
    untouched(&bench, text);
}
