//! What the card of the hooks that Codex skips asks of its writer and says of the answer (`customize/trust.rs`): the key and hash of what was SHOWN, grouped by the file they are in; the
//! program cut so that it still reads as itself; and the line after a press, which says so when a hook was not what it was shown as. No window here.

use super::trust::{Ask, asks_of, said_after, shown_command};
use crate::codex_hooks::{Skipped, Trust};
use crate::customize::HookToTrust;
use crate::vendors::codex::Trusted;
use std::path::PathBuf;

fn one(file: &str, key: &str, hash: &str) -> HookToTrust {
    HookToTrust {
        skipped: Skipped { event: "Stop".into(), key: key.into(), hash: hash.into(), command: "notify".into(), trust: Trust::Not },
        file: PathBuf::from(file),
        config: PathBuf::from(file).with_file_name("config.toml"),
    }
}

#[test]
fn a_press_asks_for_the_key_and_the_hash_that_were_shown_and_the_hooks_of_one_file_go_together() {
    let (a, b, c) = (one("/home/a/.codex/hooks.json", "a:stop:0:0", "sha256:a"), one("/work/.codex/hooks.json", "b:stop:0:0", "sha256:b"), one("/home/a/.codex/hooks.json", "a:stop:1:0", "sha256:c"));
    assert_eq!(
        asks_of(&[&a, &b, &c]),
        [
            Ask {
                file: PathBuf::from("/home/a/.codex/hooks.json"),
                config: PathBuf::from("/home/a/.codex/config.toml"),
                hooks: vec![("a:stop:0:0".into(), "sha256:a".into()), ("a:stop:1:0".into(), "sha256:c".into())]
            },
            Ask { file: PathBuf::from("/work/.codex/hooks.json"), config: PathBuf::from("/work/.codex/config.toml"), hooks: vec![("b:stop:0:0".into(), "sha256:b".into())] },
        ],
        "one write for each file, and each hook with the hash it had when it was drawn"
    );
}

#[test]
fn a_program_is_shown_whole_up_to_three_lines_and_cut_with_a_mark_beyond_that() {
    assert_eq!(shown_command("sh -c 'echo fired'"), "sh -c 'echo fired'");
    assert_eq!(shown_command("one\ntwo\nthree"), "one\ntwo\nthree");
    assert_eq!(shown_command("one\ntwo\nthree\nfour"), "one\ntwo\nthree\u{2026}", "the fourth line is not shown, and the mark says so");
    let long = "x".repeat(600);
    let shown = shown_command(&long);
    assert_eq!(shown.chars().count(), 401, "400 letters and the mark: {shown:?}");
    assert!(shown.ends_with('\u{2026}'));
    assert_eq!(shown_command("echo \u{1b}[31mred\u{7}"), "echo  [31mred ", "a character that a terminal would act on is shown as a space");
    assert_eq!(shown_command("a\tb"), "a\tb", "a tab is the person's own layout");
}

#[test]
fn the_line_after_a_press_says_what_was_done_and_says_so_when_a_hook_was_not_what_it_was_shown_as() {
    let (words, bad) = said_after(&Ok(Trusted { told: 1, gone: 0 }));
    assert!(words.starts_with("Codex trusts it now") && words.contains("next session") && !bad, "{words}");
    let (words, bad) = said_after(&Ok(Trusted { told: 3, gone: 0 }));
    assert!(words.starts_with("Codex trusts 3 programs now") && !bad, "{words}");
    let (words, bad) = said_after(&Ok(Trusted { told: 0, gone: 1 }));
    assert!(words.contains("Codex was told nothing") && bad, "a hook that changed is no success: {words}");
    let (words, bad) = said_after(&Ok(Trusted { told: 1, gone: 1 }));
    assert!(words.contains("1 of them") && words.contains("1 changed") && bad, "{words}");
    let (words, bad) = said_after(&Err("is not valid TOML".to_string()));
    assert_eq!(words, "Codex was not told: is not valid TOML");
    assert!(bad);
}

#[test]
fn the_lines_that_say_the_next_session_say_the_one_word_of_the_window_for_a_session() {
    // The same English words, `from its next session`, are said by the card of the hooks and by the tip of a server's switch: the table has one word for a session, and both rows use it.
    let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
    for text in [
        "Codex trusts it now. A Codex that is open runs it from its next session",
        "Codex trusts {count} programs now. A Codex that is open runs them from its next session",
        "{agent} reads its servers when it starts, so this counts from its next session",
    ] {
        let said = crate::i18n::text(text);
        assert_ne!(said, text, "{text}: it has a row");
        assert!(said.contains("сесси") && !said.contains("сеанс"), "{said}");
    }
}

#[test]
fn the_line_that_says_how_many_changed_has_its_verb_in_the_form_of_that_number() {
    // One program that changed "was" left alone, and several "were".
    let _english = crate::testkit::i18n::forced::speak(crate::i18n::Lang::En);
    let (one, bad) = said_after(&Ok(Trusted { told: 2, gone: 1 }));
    assert!(one.contains("1 changed") && one.contains("was left alone") && bad, "{one}");
    let (two, _) = said_after(&Ok(Trusted { told: 2, gone: 2 }));
    assert!(two.contains("2 changed") && two.contains("were left alone"), "{two}");
    // In Russian the verb has the form of the number: 1 изменилась, 2 изменились, 5 изменились, 11 изменились, 21 изменилась, 22 изменились.
    let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
    for (gone, verb) in [(1, "изменилась"), (2, "изменились"), (5, "изменились"), (11, "изменились"), (21, "изменилась"), (22, "изменились")] {
        let (said, _) = said_after(&Ok(Trusted { told: 2, gone }));
        assert!(said.contains(&format!("{gone} {verb} ")), "{said}");
    }
}
