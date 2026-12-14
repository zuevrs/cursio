//! Which release channel the person follows (`channel`), and the one page that is asked for what a way brings (`agents::reach_on`): the settings of an agent are read for ONE key and nothing else of
//! them is kept, a file that says nothing says nothing, and a way that nothing limits asks nothing. The stand-in that is asked is a closure of the test's own: no network, no program, and no
//! settings of a person are read.

use super::agents::{Reach, reach_on};
use super::channel::{follows, named_in};
use super::way::Came;
use crate::testkit::scratch::Scratch;
use crate::vendors::update_feed::Feed;
use crate::vendors::{VendorId, VendorSpec, by_key};
use std::cell::RefCell;
use std::path::Path;

fn spec_of(key: &str) -> &'static VendorSpec {
    by_key(key).expect("a card").spec()
}

#[test]
fn only_a_short_plain_word_of_the_one_key_is_taken_from_a_text_of_settings() {
    for (text, want) in [
        (r#"{"autoUpdatesChannel":"stable"}"#, Some("stable")),
        (r#"{"autoUpdatesChannel":"Stable"}"#, Some("stable")),
        (r#"{"autoUpdatesChannel":" stable "}"#, Some("stable")),
        (r#"{"autoUpdatesChannel":"latest","env":{"A_KEY":"a-secret"}}"#, Some("latest")),
        ("\u{feff}{\"autoUpdatesChannel\":\"stable\"}", Some("stable")),
        (r#"{"autoUpdatesChannel":""}"#, None),
        (r#"{"autoUpdatesChannel":"sta ble"}"#, None),
        (r#"{"autoUpdatesChannel":"stable2"}"#, None),
        (r#"{"autoUpdatesChannel":"abcdefghijklmnopqrstuvwxyzabcdef"}"#, None),
        (r#"{"autoUpdatesChannel":3}"#, None),
        (r#"{"autoUpdatesChannel":["stable"]}"#, None),
        (r#"{"autoUpdatesChannel":null}"#, None),
        (r#"{"nested":{"autoUpdatesChannel":"stable"}}"#, None),
        (r#"{"AUTOUPDATESCHANNEL":"stable"}"#, None),
        (r#"["autoUpdatesChannel","stable"]"#, None),
        ("not json", None),
        ("", None),
    ] {
        assert_eq!(named_in(text, "autoUpdatesChannel").as_deref(), want, "{text}");
    }
}

#[test]
fn a_file_that_is_not_there_or_is_too_big_or_names_another_channel_follows_nothing() {
    let scratch = Scratch::new("channel-follows");
    let dir = scratch.create().to_path_buf();
    let channel = spec_of("claude").update_channel().expect("Claude Code's card names a channel");
    assert!(!follows(&dir, &channel), "no file");
    std::fs::write(dir.join(channel.file), format!(r#"{{"{}":"{}"}}"#, channel.key, channel.word)).unwrap();
    assert!(follows(&dir, &channel));
    std::fs::write(dir.join(channel.file), format!(r#"{{"{}":"latest"}}"#, channel.key)).unwrap();
    assert!(!follows(&dir, &channel), "the other channel");
    std::fs::write(dir.join(channel.file), "{}").unwrap();
    assert!(!follows(&dir, &channel), "no such key");
    let mut big = format!(r#"{{"{}":"{}","pad":""#, channel.key, channel.word);
    big.push_str(&"x".repeat(1100 * 1024));
    big.push_str("\"}");
    std::fs::write(dir.join(channel.file), big).unwrap();
    assert!(!follows(&dir, &channel), "a file past the bound is not read");
    std::fs::remove_file(dir.join(channel.file)).unwrap();
    std::fs::create_dir(dir.join(channel.file)).unwrap();
    assert!(!follows(&dir, &channel), "a folder where the file should be says nothing");
}

/// What `reach_on` asks for, in the order it asked, and what it said, when the stand-in page answers `said`.
fn asked(spec: &VendorSpec, came: Came, folder: &Path, said: Option<&str>) -> (Reach, Vec<Feed>) {
    let pages = RefCell::new(Vec::new());
    let reach = reach_on(spec, came, folder, |feed| {
        pages.borrow_mut().push(feed);
        said.map(str::to_string)
    });
    (reach, pages.into_inner())
}

#[test]
fn a_copy_of_npm_asks_the_page_of_its_package_where_the_feed_is_another_place_and_nothing_where_it_is_that_page() {
    let nowhere = Path::new("/nonexistent/agent-home");
    // Codex's feed is its GitHub release, which comes before its package: the package's page says what npm brings.
    let (reach, pages) = asked(spec_of("codex"), Came::Npm, nowhere, Some("0.177.4"));
    assert_eq!((reach, pages), (Reach::Is("0.177.4".into()), vec![Feed::Npm("@openai/codex")]));
    // The page said nothing this time.
    let (reach, pages) = asked(spec_of("codex"), Came::Npm, nowhere, None);
    assert_eq!((reach, pages.len()), (Reach::Unsaid, 1));
    // Gemini's feed is its package: the feed is the page, and nothing more is asked.
    assert_eq!(asked(spec_of("gemini"), Came::Npm, nowhere, Some("0.73.0")), (Reach::Open, Vec::new()));
    // A card that has no npm way has no package to ask for.
    assert_eq!(asked(spec_of("omp"), Came::Npm, nowhere, Some("1.0.0")), (Reach::Open, Vec::new()));
    // OpenCode's feed is a GitHub release and its package is another page.
    let (reach, pages) = asked(spec_of("opencode"), Came::Npm, nowhere, Some("1.19.6"));
    assert_eq!((reach, pages), (Reach::Is("1.19.6".into()), vec![Feed::Npm("opencode-ai")]));
}

#[test]
fn a_copy_of_homebrew_asks_nothing_and_so_does_a_copy_of_the_agents_own_installer_that_follows_no_channel() {
    let scratch = Scratch::new("reach-open");
    let dir = scratch.create().to_path_buf();
    for vendor in VendorId::ALL {
        assert_eq!(asked(vendor.spec(), Came::Homebrew, &dir, Some("9.9.9")), (Reach::Open, Vec::new()), "{} by Homebrew", vendor.spec().key);
        if vendor != VendorId::Claude {
            assert_eq!(asked(vendor.spec(), Came::Own, &dir, Some("9.9.9")), (Reach::Open, Vec::new()), "{} by its own installer", vendor.spec().key);
        }
    }
    // Claude Code on no channel of its choice, or on the one that is the feed's: nothing is asked.
    let claude = spec_of("claude");
    let channel = claude.update_channel().expect("a channel");
    assert_eq!(asked(claude, Came::Own, &dir, Some("2.1.0")), (Reach::Open, Vec::new()), "no settings");
    std::fs::write(dir.join(channel.file), format!(r#"{{"{}":"latest"}}"#, channel.key)).unwrap();
    assert_eq!(asked(claude, Came::Own, &dir, Some("2.1.0")), (Reach::Open, Vec::new()), "the channel of the feed");
}

#[test]
fn a_copy_of_claude_code_on_the_stable_channel_asks_the_page_of_that_channel_and_one_not_on_it_does_not() {
    let scratch = Scratch::new("reach-stable");
    let dir = scratch.create().to_path_buf();
    let claude = spec_of("claude");
    let channel = claude.update_channel().expect("a channel");
    std::fs::write(dir.join(channel.file), format!(r#"{{"{}":"{}","model":"opus"}}"#, channel.key, channel.word)).unwrap();
    let (reach, pages) = asked(claude, Came::Own, &dir, Some("2.1.332"));
    assert_eq!((reach, pages), (Reach::Is("2.1.332".into()), vec![Feed::Text(channel.newest)]));
    let (reach, pages) = asked(claude, Came::Own, &dir, None);
    assert_eq!((reach, pages.len()), (Reach::Unsaid, 1), "a page that said nothing says so, and what was known before stands");
    // A copy that came by npm follows the package and not the channel's file: the package is asked for, and the channel's page is not.
    let (_, pages) = asked(claude, Came::Npm, &dir, Some("2.1.332"));
    assert_eq!(pages, vec![Feed::Npm("@anthropic-ai/claude-code")]);
    // The channel's page is the one of the same address family as the feed's: it is asked the way the feed is.
    assert!(channel.newest.starts_with("https://") && !channel.newest.contains(' '), "{}", channel.newest);
}
