//! How the cards say No at a permission ask (`VendorSpec::refusal`, `refusal.rs`): the first word of the offer that each agent that was seen draw
//! one calls its No, the pick of the ONE offer that is a No on the screens those agents really draw (the texts of `menu`'s own tests, kept from
//! real runs), and what is refused whole: an agent that was never seen draw a No, a screen with none, a screen with two.

use super::refusal::{self, NO_REFUSAL, Refusal};
use super::{VendorId, by_key};
use crate::control::chosen_by;
use crate::menu::{self, Menu, PICKED, Press};
use crate::waiting::{offer_allows, offer_refuses};

/// Claude Code 2.1.289 asking to run a command: four offers, and the third is a Yes (`switch to auto mode`), so its No is the fourth.
const CLAUDE_FOUR: &str = "\
 Bash command
 Tip: auto mode handles these prompts for you — choose \"switch to auto mode\" below
 Write hi to perm-test2.txt
 echo hi > /tmp/work/perm-test2.txt
 Do you want to proceed?
 ❯ 1. Yes
   2. Yes, and always allow access to /tmp/work from this project
   3. Yes, and switch to auto mode · auto mode handles these prompts for you
   4. No

 Esc to cancel · Tab to amend
";

/// Claude Code before it had the fourth offer (and what the other tests of this binary draw): three offers, the No last, worded with a comma.
const CLAUDE_THREE: &str = "\
 Bash command

   cargo test --release
   Run the unit tests

 Do you want to proceed?
 ❯ 1. Yes
   2. Yes, and don't ask again for: cargo test:*
   3. No, and tell Claude what to do differently (esc)

 Esc to cancel
";

/// Codex 0.160.1 asking to run a command outside its sandbox.
const CODEX: &str = "\
  Would you like to run the following command?

  Reason: Do you approve running this exact command outside the read-only sandbox?

  $ echo hi > approval-test.txt

› 1. Yes, proceed (y)
  2. Yes, and don't ask again for commands that start with `echo hi > approval-test.txt` (p)
  3. No, and tell Codex what to do differently (esc)

  Press enter to confirm or esc to cancel
";

/// omp 18.6.1 asking to run a command: no numbers, the cursor on Approve, the keys below.
const OMP: &str = "\
 Run the shell command: echo cursio-asks

\u{256d}\u{2500} Allow tool: bash \u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{256e}
\u{2502}                                                  \u{2502}
\u{2502} Command: echo cursio-asks                        \u{2502}
\u{2502}                                                  \u{2502}
\u{2502}  \u{f054} Approve                                     \u{2502}
\u{2502}    Deny                                          \u{2502}
\u{2502}                                                  \u{2502}
\u{2502} \u{2191}/\u{2193} navigate  \u{f0311} select  \u{f12b7} cancel               \u{2502}
\u{2502}                                                  \u{2502}
\u{2570}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{256f}
";

/// OpenCode 1.2.20 asking to run a command: the answers are buttons side by side, and which one is picked is only the colour of its background.
const OPENCODE: &str = "
  \u{2503}
  \u{2503}  \u{25b3} Permission required
  \u{2503}    # Runs the command
  \u{2503}
  \u{2503}  $ echo cursio-asks
  \u{2503}
  \u{2503}
  \u{2503}   Allow once   Allow always   Reject                       ctrl+f fullscreen  \u{21c6} select  enter confirm
  \u{2503}
";

/// `screen` as `snapshot::text_marked` gives it when `label` is the button that is painted as the picked one.
fn picked(screen: &str, label: &str) -> String {
    let at = screen.rfind(label).expect("a button");
    format!("{}{}{label}{}{}", &screen[..at], PICKED.0, PICKED.1, &screen[at + label.len()..])
}

fn menu_of(screen: &str) -> Menu {
    menu::find(screen).unwrap_or_else(|| panic!("a menu on\n{screen}"))
}

fn words_of(id: VendorId) -> &'static [&'static str] {
    id.spec().refusal().words()
}

/// The names of the keys, as `cursio keys` says them.
fn named(presses: &[Press]) -> Vec<String> {
    presses
        .iter()
        .map(|press| match press {
            Press::Up => "up",
            Press::Down => "down",
            Press::Left => "left",
            Press::Right => "right",
            Press::Enter => "enter",
            Press::Escape => "esc",
            Press::Text(_) => panic!("a text is no key of these menus"),
        })
        .map(String::from)
        .collect()
}

#[test]
fn the_screens_of_these_tests_are_read_as_the_menus_they_are_meant_to_be() {
    for (screen, options, cursor) in [(CLAUDE_FOUR, 4, 0), (CLAUDE_THREE, 3, 0), (CODEX, 3, 0), (OMP, 2, 0), (&picked(OPENCODE, "Allow once")[..], 3, 0)] {
        let menu = menu_of(screen);
        assert_eq!((menu.options.len(), menu.cursor), (options, Some(cursor)), "{menu:?}");
    }
}

#[test]
fn the_agents_that_were_seen_draw_a_no_have_its_first_word_and_the_others_say_nothing() {
    // The words are the ones the screens above show: a real capture of each of these four.
    assert_eq!(words_of(VendorId::Claude), ["No"]);
    assert_eq!(words_of(VendorId::Codex), ["No"]);
    assert_eq!(words_of(VendorId::Omp), ["Deny"]);
    assert_eq!(words_of(VendorId::OpenCode), ["Reject"]);
    // No real screen of the others' permission ask is kept (Cursor Agent's has no list the window can read, pi asks nothing, dsh, Gemini and
    // Grok were never seen ask, and no screen of Hermes Agent was ever looked at), so a plugin's No at one of them is refused whole rather than pressed by a guess.
    for id in [VendorId::Pi, VendorId::Cursor, VendorId::Gemini, VendorId::Grok, VendorId::Dsh, VendorId::Hermes] {
        assert_eq!(id.spec().refusal(), NO_REFUSAL, "{id:?}");
        assert!(!id.spec().refusal().is_known(), "{id:?}");
    }
}

#[test]
fn a_word_of_a_card_is_a_refusal_and_never_a_word_that_allows() {
    for id in VendorId::ALL {
        for word in words_of(id) {
            assert!(offer_refuses(word) && !offer_allows(word), "{id:?}: {word} must refuse and never allow");
            assert_eq!(word.split_whitespace().count(), 1, "{id:?}: {word} is the FIRST word of an offer, one word");
        }
    }
}

#[test]
fn on_the_screen_each_agent_draws_the_pick_is_the_one_offer_that_says_no() {
    let opencode = picked(OPENCODE, "Allow once");
    // (the agent, its screen, the place of its No, the keys that choose it from the cursor).
    let cases: [(VendorId, &str, usize, &[Press]); 5] = [
        (VendorId::Claude, CLAUDE_FOUR, 3, &[Press::Down, Press::Down, Press::Down, Press::Enter]),
        (VendorId::Claude, CLAUDE_THREE, 2, &[Press::Down, Press::Down, Press::Enter]),
        (VendorId::Codex, CODEX, 2, &[Press::Down, Press::Down, Press::Enter]),
        (VendorId::Omp, OMP, 1, &[Press::Down, Press::Enter]),
        (VendorId::OpenCode, &opencode, 2, &[Press::Right, Press::Right, Press::Enter]),
    ];
    for (id, screen, at, keys) in cases {
        let menu = menu_of(screen);
        let refusal = id.spec().refusal();
        assert_eq!(refusal.pick(&menu.options), Some(at), "{id:?}: {:?}", menu.options);
        assert!(offer_refuses(&menu.options[at]) && !offer_allows(&menu.options[at]), "{id:?}: {}", menu.options[at]);
        assert_eq!(menu::answer(&menu, at), keys, "{id:?}");
        // The keys land on that offer and on no other, as the answer guard reads them.
        assert_eq!(chosen_by(&menu, &named(keys)), Some(at), "{id:?}");
    }
}

#[test]
fn a_number_would_be_a_yes_on_one_of_the_screens_and_a_no_on_the_other_so_the_card_gives_a_word() {
    // The third offer is the No of three agents' screens and `Yes, and switch to auto mode` on Claude Code 2.1.289's: a typed `3` is a Yes there.
    let four = menu_of(CLAUDE_FOUR);
    assert!(offer_allows(&four.options[2]), "{}", four.options[2]);
    assert_eq!(chosen_by(&four, &named(&[Press::Down, Press::Down, Press::Enter])), Some(2));
    assert_eq!(VendorId::Claude.spec().refusal().pick(&four.options), Some(3), "the word finds the No where the screen has it");
    let three = menu_of(CLAUDE_THREE);
    assert!(offer_refuses(&three.options[2]), "{}", three.options[2]);
    assert_eq!(VendorId::Claude.spec().refusal().pick(&three.options), Some(2));
}

#[test]
fn a_card_that_says_nothing_a_screen_with_no_no_and_a_screen_with_two_pick_nothing() {
    let claude = VendorId::Claude.spec().refusal();
    // A card that says nothing picks nothing, on a screen that has a plain `No`.
    assert_eq!(NO_REFUSAL.pick(&["Yes", "No"]), None);
    // A screen with no offer that begins with the word, or none that is a refusal.
    assert_eq!(claude.pick(&["Yes", "Yes, and don't ask again"]), None);
    assert_eq!(claude.pick::<&str>(&[]), None);
    assert_eq!(Refusal::of(&["Run"]).pick(&["Run it", "Skip"]), None, "a word of a card that is not a refusal is never chosen");
    // Two offers that say No do not say which one a plugin means: the user is asked.
    assert_eq!(claude.pick(&["Yes", "No", "No, and don't ask again"]), None);
    assert_eq!(claude.pick(&["No, and tell Claude what to do differently (esc)", "No"]), None);
}

#[test]
fn the_word_is_a_whole_word_at_the_start_of_the_offer_in_either_case() {
    let claude = VendorId::Claude.spec().refusal();
    assert_eq!(claude.pick(&["Yes", "NO (n)"]), Some(1));
    assert_eq!(claude.pick(&["Yes", "  no"]), Some(1));
    assert_eq!(claude.pick(&["Yes", "No, and tell Claude what to do differently"]), Some(1));
    // `Not now`, `Normal` and `Nothing` begin with the letters and are not the word; a word that is not at the start is not it either.
    assert_eq!(claude.pick(&["Yes", "Not now"]), None);
    assert_eq!(claude.pick(&["Normal", "Nothing to say"]), None);
    assert_eq!(claude.pick(&["Yes", "Say no"]), None);
    // What is not a word at all, and text that is cut inside a letter, is no panic.
    for odd in ["", " ", "N", "Nö", "日本語", "\u{1f600}", "No\u{301}"] {
        let _ = claude.pick(&[odd]);
    }
    assert_eq!(claude.pick(&["Nö"]), None);
}

#[test]
fn the_program_is_looked_up_first_and_the_agents_own_word_after_it() {
    let claude = VendorId::Claude.spec().refusal();
    let codex = VendorId::Codex.spec().refusal();
    assert_eq!(refusal::of(Some("claude"), None), claude);
    assert_eq!(refusal::of(Some("claude --permission-mode plan"), None), claude, "the first word of the line is the program");
    assert_eq!(refusal::of(Some("omp"), None).words(), ["Deny"]);
    assert_eq!(refusal::of(Some("opencode"), None).words(), ["Reject"]);
    // A program that is not the agent's name (a script, `node`) is looked up by the word its hooks gave.
    assert_eq!(refusal::of(Some("node"), Some("codex")), codex);
    assert_eq!(refusal::of(None, Some("claude")), claude);
    // What is in front of the terminal now wins over the word that was said before.
    assert_eq!(refusal::of(Some("codex"), Some("claude")), codex);
    // No card, no word.
    for (process, agent) in [(Some("zsh"), None), (None, None), (Some(""), Some("")), (Some("python3"), Some("some other agent")), (Some("cursor-agent"), None)] {
        assert_eq!(refusal::of(process, agent), NO_REFUSAL, "{process:?} {agent:?}");
    }
    assert_eq!(by_key("claude").map(|id| id.spec().refusal()), Some(claude));
}
