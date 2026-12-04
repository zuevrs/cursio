//! The words of the page `Set up this PC` (`pc_setup_page.rs`, b2449): every saying of the model has a sentence in English and one in Russian with its holes filled, and the buttons are known by
//! names that are one for each and do not follow the language. What the page draws is `window_tests/pc_setup_page.rs`.

use super::*;
use crate::i18n::Lang;
use crate::pc_setup::Kind;

/// One of every saying of the model, with something in each hole.
fn every_saying() -> Vec<Say> {
    let mut all = vec![
        Say::CursioAt { path: r"C:\x\cursio.cmd".into(), launcher: true },
        Say::CursioAt { path: r"C:\x\cursio.exe".into(), launcher: false },
        Say::CursioUnknown,
        Say::SshdAbsent,
        Say::SshdStopped,
        Say::SshdNotAutomatic(Start::Disabled),
        Say::SshdNotAutomatic(Start::Manual),
        Say::SshdRuns,
        Say::SshdUnknown,
        Say::PortAnswers("SSH-2.0-OpenSSH_for_Windows_9.5".into()),
        Say::PortNotSsh,
        Say::PortSilent,
        Say::PortUnknown,
        Say::NetworkPrivate("Home".into()),
        Say::NetworkDomain("corp.example".into()),
        Say::NetworkPublic("Cafe".into()),
        Say::NetworkPublicOpen("Cafe".into()),
        Say::NoNetwork,
        Say::NetworkUnknown,
        Say::RuleOpen,
        Say::RuleUnknown,
        Say::RuleAbsent,
        Say::RuleOff,
        Say::RuleNotFor(Kind::Private),
        Say::RuleNotFor(Kind::Domain),
        Say::KeyPlace { path: r"C:\ProgramData\ssh\administrators_authorized_keys".into(), shared: true },
        Say::KeyPlace { path: r"C:\Users\a\.ssh\authorized_keys".into(), shared: false },
        Say::KeyMissing,
        Say::KeyEmpty,
        Say::KeyThere,
        Say::KeyUnknown,
        Say::AccessClosed { inferred: false },
        Say::AccessClosed { inferred: true },
        Say::AccessOpen(vec![Who::Everyone, Who::Users, Who::AuthenticatedUsers, Who::Other, Who::Users]),
        Say::AccessOpen(Vec::new()),
        Say::AccessUnknown,
    ];
    all.extend([0, 1, 2, 5, 11, 21].map(Say::KeyHolds));
    all
}

fn cyrillic(text: &str) -> bool {
    text.chars().any(|letter| ('\u{430}'..='\u{44f}').contains(&letter))
}

#[test]
fn every_saying_is_a_sentence_with_its_holes_filled_and_the_places_and_names_it_carries_are_in_it_or_under_it() {
    for say in every_saying() {
        let (words, under) = line_words(&say);
        assert!(!words.is_empty() && !words.contains('{') && !words.contains('}'), "{}: {words:?}", say.code());
        if let Some(under) = under {
            assert!(!under.is_empty() && !under.contains('{'), "{}: {under:?}", say.code());
        }
    }
    let (words, under) = line_words(&Say::CursioAt { path: r"C:\x\cursio.cmd".into(), launcher: true });
    assert_eq!(under.as_deref(), Some(r"C:\x\cursio.cmd"), "the place is the second line and is written as it is: {words}");
    assert!(line_words(&Say::PortAnswers("SSH-2.0-X".into())).0.contains("SSH-2.0-X"));
    assert!(line_words(&Say::NetworkPublic("Cafe".into())).0.contains("Cafe"));
    assert!(line_words(&Say::KeyHolds(3)).0.contains('3') && line_words(&Say::KeyHolds(1)).0.contains('1'));
    assert_eq!(line_words(&Say::AccessOpen(vec![Who::Users, Who::Everyone, Who::Users])).1.as_deref(), Some("Users, Everyone"), "who can open the file, each once, in the order found");
}

#[test]
fn every_saying_and_every_word_of_the_page_has_its_russian_row_with_nothing_of_the_english_left_in_it() {
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    for say in every_saying() {
        let (words, under) = line_words(&say);
        assert!(cyrillic(&words) && !words.contains('{'), "{} has no Russian row: {words:?}", say.code());
        if let Some(under) = under.filter(|under| !under.contains('\\')) {
            assert!(cyrillic(&under), "{}: {under:?}", say.code());
        }
    }
    for which in Which::ALL {
        let (title, about, _) = step_words(which);
        assert!(cyrillic(title) && cyrillic(about), "step {}: {title:?} / {about:?}", which.name());
    }
    for state in [State::Looking, State::Ready, State::Todo, State::Unsure, State::Waits] {
        assert!(cyrillic(state_word(state)), "{state:?}");
    }
    for words in [INTRO, THIS_PC, LOOKING_AT_PC, ALL_READY, NOT_SURE, PASTE, HOST_CAPTION, ADDRESS_CAPTION, COMMAND_CAPTION, WAITING_FOR_LOOK] {
        assert!(cyrillic(tr!(words)), "{words:?}");
    }
    assert!(cyrillic(&tr_n!(1, "{n} step needs something from you", "{n} steps need something from you")));
    assert!(cyrillic(&tr_n!(3, "{n} step needs something from you", "{n} steps need something from you")));
    assert!(cyrillic(&tr_f!("Put the line that `cat ~/.ssh/id_ed25519.pub` prints on the Mac where {word} stands, before you press Enter.", word = "X")));
}

#[test]
fn a_button_is_known_by_one_name_for_each_and_the_names_do_not_follow_the_language() {
    let all = [
        Copied::Commands(Which::Cursio),
        Copied::Commands(Which::OpenSsh),
        Copied::Commands(Which::Key),
        Copied::Commands(Which::Mac),
        Copied::Typed(Typing::Host, false),
        Copied::Typed(Typing::Host, true),
        Copied::Typed(Typing::Command, false),
    ];
    let mut names: Vec<String> = all.iter().map(|copied| copied.probe()).collect();
    let english = names.clone();
    {
        let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
        names = all.iter().map(|copied| copied.probe()).collect();
    }
    assert_eq!(names, english);
    names.sort();
    names.dedup();
    assert_eq!(names.len(), all.len());
    assert!(names.iter().all(|name| name.starts_with("pc-setup-copy-") && name.is_ascii()));
}
