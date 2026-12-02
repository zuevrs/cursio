//! What each card says its agent's own screen takes for the things that Settings reaches too (`own_screen`): every word is spelled as a screen spells it, is a door in the Thread as
//! well (but the few that have none yet), and a line that signs out begins with the agent's own program.

use super::own_screen::{NOTHING_KNOWN, SignOut, Way};
use super::{VendorId, customize::Kind};

#[test]
fn every_word_that_settings_opens_on_a_screen_is_spelled_as_a_screen_spells_it() {
    for id in VendorId::ALL {
        let own = id.spec().own_screen;
        let mut words = own.words();
        words.extend([own.servers, own.plugins, own.rules, own.hooks, own.allowed].into_iter().filter_map(|way| match way {
            Way::Thread(word) => Some(word),
            _ => None,
        }));
        for word in words {
            let name = word.strip_prefix('/').unwrap_or_else(|| panic!("{}: `{word}` has no slash", id.spec().display_name));
            assert!(!name.is_empty() && name.chars().all(|ch| ch.is_ascii_lowercase() || ch == '-'), "{}: `{word}` is not a command word", id.spec().display_name);
        }
    }
}

/// Words that an agent's screen has and that a Thread of it names no door for yet: typed there they go to the agent as plain words (Grok's card lists no command of its screen on purpose, and the
/// cards of Antigravity and Gemini CLI have not been read for these). The list only gets shorter: a word that is given its door is taken out of it.
#[cfg(feature = "gui")]
const NO_DOOR_YET: [(VendorId, &str); 4] = [(VendorId::Antigravity, "/plugin"), (VendorId::Gemini, "/memory"), (VendorId::Gemini, "/policies"), (VendorId::Grok, "/mcps")];

// The Thread is the window's: a build with no window has no door to look for.
#[cfg(feature = "gui")]
#[test]
fn every_word_that_settings_opens_on_a_screen_is_a_door_in_the_thread_too_but_the_four_that_have_none_yet() {
    for id in VendorId::ALL {
        for word in id.spec().own_screen.words() {
            let door = crate::chat_offer::is_screen_word(id, word.trim_start_matches('/'));
            let owed = NO_DOOR_YET.contains(&(id, word));
            assert!(
                door != owed,
                "{} takes {word} on its screen; a Thread of it {} a door for it{}",
                id.spec().display_name,
                if door { "names" } else { "names no" },
                if door { ": take it out of NO_DOOR_YET" } else { ": add its name to the `screen_only` of the card or to NO_DOOR_YET" }
            );
        }
    }
}

#[test]
fn a_line_that_signs_out_begins_with_the_agents_own_program() {
    for id in VendorId::ALL {
        let card = id.spec();
        if let SignOut::Acp { line } | SignOut::Line(line) = card.own_screen.sign_out {
            assert_eq!(line.split(' ').next(), Some(card.tui_binary), "{}: `{line}` is not a line of its own program", card.display_name);
        }
    }
}

#[test]
fn only_the_kinds_that_have_a_word_on_a_screen_have_a_way() {
    for id in VendorId::ALL {
        let own = id.spec().own_screen;
        for kind in [Kind::Skills, Kind::Commands, Kind::Subagents] {
            assert_eq!(own.manages(kind), Way::Unknown, "{}: {} are files that Cursio gives and takes back itself", id.spec().display_name, kind.title());
        }
        assert_eq!(own.manages(Kind::Servers), own.servers);
        assert_eq!(own.manages(Kind::Plugins), own.plugins);
        assert_eq!(own.manages(Kind::Rules), own.rules);
        assert_eq!(own.manages(Kind::Hooks), own.hooks);
    }
}

#[test]
fn an_agent_whose_adapter_runs_a_word_has_no_link_for_it() {
    // Claude Code, Codex and omp take `/mcp` as words in a Thread: Settings opens nothing for them, and the other six that Customize reads have a screen word for it.
    let words = |id: VendorId| id.spec().own_screen.servers;
    for id in [VendorId::Claude, VendorId::Codex, VendorId::Omp] {
        assert_eq!(words(id), Way::Thread("/mcp"), "{}", id.spec().display_name);
        assert_eq!(words(id).on_screen(), None);
    }
    for id in [VendorId::Cursor, VendorId::OpenCode, VendorId::Antigravity, VendorId::Devin, VendorId::Gemini, VendorId::Grok] {
        assert!(words(id).on_screen().is_some(), "{} has a word for its servers on its screen", id.spec().display_name);
    }
    // Claude Code's adapter answers `/plugin` itself, so it has no link for its plugins either.
    assert_eq!(VendorId::Claude.spec().own_screen.plugins.on_screen(), None);
}

#[test]
fn a_card_that_nothing_was_read_for_offers_nothing() {
    for id in [VendorId::Droid, VendorId::Hermes, VendorId::Dsh] {
        assert_eq!(id.spec().own_screen, NOTHING_KNOWN, "{}", id.spec().display_name);
        assert!(id.spec().own_screen.words().is_empty());
    }
}
