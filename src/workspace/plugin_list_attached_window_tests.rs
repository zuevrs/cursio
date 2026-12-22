//! What goes along with the draft of a Thread, and the words selected in it, when the plugin of the list at the side goes while a rewrite of those words is out (`plugin_actions.rs`, `plugin_list.rs`,
//! `chat_ui/plugin_acts.rs`), in two windows that the same plugins serve: the file and the quote of a Terminal that the person attached, the words in the field and the selection in them, and the red note
//! that Cursio itself said stand through all of it, and the plugin is given the selected words and nothing else of the Thread. The plugin of the list and a second provider each offer a rewrite of the
//! selected words; the first window has the list at its side with the icons of two add-ons in its rows, the second holds the second provider's asking. The first test lets the plugin of the list go after the
//! words were selected, while the second provider's answer arrives in the other window and the person's Cancel and the late answer of the plugin that went arrive in the first: the window's own list is
//! drawn whole at once, nothing is said where nothing was out, and the answer that arrives makes its card, which a yes writes and one Undo takes back. The second test lets a Cancel come before the plugin
//! goes, and an answer come before it goes, and then gives the plugin back: no card is left on the screen to press, the answer that the old code gives late is nobody's, the plugin is asked afresh for its list
//! and for the rewrite, and the rewrite that the plugin that is back made can be said yes to and taken back. The windows are the ones of the neighbouring tests (`two_windows`): everything is inert, the half of
//! each is a stand-in that nothing serves, the plugins are plain summaries and what each would answer is put into the window's hands by the ticket or the token of the question. The files are the test's own.

use super::*;
use crate::cmdblocks::Part;
use crate::excerpt::{self, Capture, Record, Run};
use crate::plugin_host::actions::OnDraft;
use crate::plugin_proto::PluginDraftTransformSpec;
use std::ops::Range;

// The second provider going under a rewrite of the draft that has the same id and the same title as the rewrite of the plugin of the list.
#[path = "plugin_list_same_id_window_tests.rs"]
mod same_id;

/// The words `nobody` of `WORDS_ONE` and of `WORDS_TWO`: what is selected in both drafts when a rewrite is picked.
const SELECTED: Range<usize> = 6..12;

/// What the server lists: `providers`, where the plugin of the list and the second provider each have a rewrite of the draft in the menu of the field, for the words selected in it and for all of it.
fn rewriting(list: PluginStatus, second: PluginStatus) -> Vec<PluginSummary> {
    let mut plugins = providers(list, second);
    for plugin in plugins.iter_mut().filter(|plugin| plugin.id == "lister" || plugin.id == "b") {
        plugin.draft_transforms = vec![PluginDraftTransformSpec { id: "tidy".into(), title: format!("Tidy by {}", plugin.name), on: Vec::new() }];
    }
    plugins
}

/// What goes along with each of the two drafts: the paths of the file and of the quote, in the order of the row.
struct Along {
    one: Vec<String>,
    two: Vec<String>,
}

/// A file and a quote of a Terminal go along with the draft of the Thread `chat`, as a drop and the bar of a Terminal put them there. Their paths, in the order of the row.
fn put_along(cx: &mut TestAppContext, chat: &Entity<ChatView>, name: &str) -> Vec<String> {
    let path = crate::testkit::scratch::dir("plugin-attached").join(name);
    std::fs::write(&path, name).expect("a file in the test's own folder");
    cx.update(|cx| chat.update(cx, |chat, cx| chat.attach(std::slice::from_ref(&path), cx)));
    cx.run_until_parked();
    let run = Run { started: 11_000, digest: excerpt::digest("seq 1 2"), part: Part::Output, first: 1, lines: 1, command: Some("seq 1 2".to_string()), exit: Some(0), twin: false, serial: None, cwd: None, output: None };
    let capture = Capture::new(&format!("words quoted for {name}"), Record { pane: 7, run: Some(run), project: Some("/projects/demo".to_string()), at: 11_000 }).expect("words to quote");
    assert!(cx.update(|cx| chat.update(cx, |chat, cx| chat.add_excerpt(&capture, cx))), "the quote is a chip");
    let along = attached_of(cx, chat);
    assert_eq!(along.len(), 2, "the file and the quote go along: {along:?}");
    along
}

/// What goes along with the draft of the Thread `chat` now, as the paths say.
fn attached_of(cx: &mut TestAppContext, chat: &Entity<ChatView>) -> Vec<String> {
    cx.update(|cx| chat.read(cx).attached())
}

/// The words `range` of the draft of the Thread `chat` are selected.
fn select_words(cx: &mut TestAppContext, chat: &Entity<ChatView>, range: Range<usize>) {
    cx.update(|cx| chat.update(cx, |chat, cx| chat.composer.update(cx, |input, cx| input.set_selected_range(range, cx))));
}

/// The words of the field of the Thread `chat` and the words that are selected in them.
fn field_words(cx: &mut TestAppContext, chat: &Entity<ChatView>) -> (String, String) {
    cx.update(|cx| {
        let input = chat.read(cx).composer.read(cx);
        let text = input.value().to_string();
        let selected = text.get(input.selected_range()).unwrap_or_default().to_string();
        (text, selected)
    })
}

/// The field of a draft that stands as `ready` made it: the words that nobody sent, with `nobody` selected.
fn field_of(words: &str) -> (String, String) {
    (words.to_string(), "nobody".to_string())
}

/// The plugins that have a rewrite in the menu of the words selected in the draft of `workspace` now, in the order of the menu.
fn rewrites_by(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<String> {
    cx.update(|cx| workspace.read(cx).act_lines_for(ActWhat::Draft(OnDraft::Selection)).into_iter().map(|line| line.offer.provider.plugin).collect())
}

/// How many times the Thread in `pane` says that a plugin was put away (`plugin_acts_follow`).
fn put_away(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> usize {
    notes(cx, workspace, pane).iter().filter(|note| **note == Stale::Plugin.words()).count()
}

/// The line of plugin `who` as the menu of the words selected in the draft holds it now: a menu that is opened keeps it for later.
fn rewrite_line_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>, who: &str) -> ActLine {
    let lines = cx.update(|cx| workspace.read(cx).act_lines_for(ActWhat::Draft(OnDraft::Selection)));
    lines.into_iter().find(|line| line.offer.provider.plugin == who).expect("the plugin's rewrite is offered for the selected words")
}

/// The person picks `line` of plugin `who` in the menu of the field of the Thread in `pane`, for the words that are selected in the draft: the window looks at the line once more, and where it is still the
/// plugin's its code is called under a ticket. What each call was given is returned with its ticket: none where the window refused.
fn pick_rewrite_line(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, who: &str, line: &ActLine, inbox: &Receiver<Order>) -> Vec<(u64, serde_json::Value)> {
    let chat = chat_of(cx, workspace, pane);
    cx.update(|cx| chat.update(cx, |chat, cx| chat.plugin_act_pick_draft(line, cx)));
    cx.run_until_parked();
    inbox
        .try_iter()
        .filter_map(|order| match order {
            Order::Act { plugin, function, ticket, argument } => {
                assert_eq!((plugin.as_str(), function.as_str()), (who, "transform_tidy"), "only the plugin of the line is called, for its rewrite");
                Some((ticket, argument))
            }
            _ => None,
        })
        .collect()
}

/// The rewrite of plugin `who` is picked in a menu that is opened now, and the plugin's code is called once: its ticket, and what it was given.
fn pick_rewrite(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, who: &str, inbox: &Receiver<Order>) -> (u64, serde_json::Value) {
    let line = rewrite_line_of(cx, workspace, who);
    let mut called = pick_rewrite_line(cx, workspace, pane, who, &line, inbox);
    assert_eq!(called.len(), 1, "the code of {who} is called once, under a ticket: {} calls", called.len());
    called.remove(0)
}

/// A button of the card over the field of the window, pressed as a hand does it.
fn press_card(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    click(cx, handle, "chat-plugin-act-", name);
    cx.run_until_parked();
    frames(cx, handle);
}

/// Both windows list the rewrites that the plugin of the list and the second provider have, a file and a quote go along with each draft, and the words `nobody` are selected in each. What the windows asked
/// while they were made is let go of, so that a question that is asked after this is one that the test caused.
fn ready(cx: &mut TestAppContext, pair: &Pair) -> Along {
    stands(cx, &pair.one, rewriting(PluginStatus::Running, PluginStatus::Running), None);
    plugins_stand(cx, pair.handle_two, &pair.elsewhere, rewriting(PluginStatus::Running, PluginStatus::Running));
    let along = Along { one: put_along(cx, &pair.chat_one, "one.txt"), two: put_along(cx, &pair.chat_two, "two.txt") };
    select_words(cx, &pair.chat_one, SELECTED);
    select_words(cx, &pair.chat_two, SELECTED);
    assert_eq!(field_words(cx, &pair.chat_one), field_of(WORDS_ONE), "the words are selected in the first draft");
    assert_eq!(field_words(cx, &pair.chat_two), field_of(WORDS_TWO), "and in the second");
    assert_eq!(rewrites_by(cx, &pair.first), ["b", "lister"], "both plugins have a rewrite in the menu of the first window");
    assert_eq!(rewrites_by(cx, &pair.elsewhere), ["b", "lister"], "and in the menu of the second");
    assert_eq!(icons(cx, pair.handle_one), expected_icons(&pair.order, &["b", "c"]), "the list has the icons of both add-ons in its rows");
    asked_since(&pair.inbox_one);
    asked_since(&pair.inbox_two);
    along
}

/// What the person put along with the drafts and what Cursio said in red are as they were in both windows, whatever happened to the plugins and the lines.
fn all_stand(cx: &mut TestAppContext, pair: &Pair, along: &Along, when: &str) {
    assert_eq!(attached_of(cx, &pair.chat_one), along.one, "{when}: the file and the quote of the first window still go along");
    assert_eq!(attached_of(cx, &pair.chat_two), along.two, "{when}: and those of the second");
    assert_eq!(warnings(cx, &pair.first, ALPHA), [WARNING], "{when}: Cursio's own note stands in the first window");
    assert_eq!(warnings(cx, &pair.elsewhere, LEFT), [WARNING], "{when}: and in the second");
}

/// The plugin of the list loses its code: the first window hears it from its half, the second from the server.
fn the_provider_goes(cx: &mut TestAppContext, pair: &Pair) {
    stands(cx, &pair.one, rewriting(PluginStatus::Running, PluginStatus::Running), Some(stopped()));
    plugins_stand(cx, pair.handle_two, &pair.elsewhere, rewriting(stopped(), PluginStatus::Running));
}

/// The plugin of the list runs again, as both windows hear it.
fn the_provider_is_back(cx: &mut TestAppContext, pair: &Pair) {
    stands(cx, &pair.one, rewriting(PluginStatus::Running, PluginStatus::Running), None);
    plugins_stand(cx, pair.handle_two, &pair.elsewhere, rewriting(PluginStatus::Running, PluginStatus::Running));
}

/// The first window asks the plugin that is back afresh for its list, under a token of its own (not `old`), and draws the window's own rows until the plugin answers; its answer brings the list back, with the
/// icons of both add-ons. The token of the question.
fn the_list_is_asked_afresh_and_comes_back(cx: &mut TestAppContext, pair: &Pair, old: Option<u64>) -> u64 {
    let (fresh, told) = only(questions(&pair.inbox_one));
    assert!(old != Some(fresh), "the question to the plugin that is back is a new one");
    windows_list_alone(cx, pair.handle_one, "while the plugin that is back has not answered");
    answer(cx, &pair.one, fresh, &told);
    assert_eq!(plugin_order(cx, pair.handle_one), pair.order, "its own answer brings its list back");
    assert_eq!(icons(cx, pair.handle_one), expected_icons(&pair.order, &["b", "c"]), "with the icons of both add-ons in each row");
    assert_eq!(rewrites_by(cx, &pair.first), ["b", "lister"], "both plugins have their rewrite in the menu again");
    fresh
}

/// The plugin of the list goes after words were selected in the draft, while the answer of the second provider arrives in the other window and the person's Cancel and the late answer of the plugin that went
/// reach the first. In the first window the asking is put away with one quiet line, the window's own list is drawn whole with no icon in it, and the files, the quote, the words, the selection and the red
/// note stand; in the second nothing is said, the second provider's answer makes its card, a yes writes it over the selected words only, and one Undo takes it back.
#[gpui_kit::test]
fn a_list_provider_that_goes_after_words_were_selected_in_the_draft_leaves_the_files_the_quote_and_the_notes_while_the_other_providers_answer_arrives(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("plugin-attached-goes");
    let pair = two_windows(cx);
    let along = ready(cx, &pair);

    // Each window picks a rewrite of the selected words: the plugin of the list in the first, the second provider in the second. Each plugin is given those words and nothing else of the Thread.
    let (asked_one, given_one) = pick_rewrite(cx, &pair.first, ALPHA, "lister", &pair.inbox_one);
    let (asked_two, given_two) = pick_rewrite(cx, &pair.elsewhere, LEFT, "b", &pair.inbox_two);
    assert_ne!(asked_one, asked_two, "every asking has a ticket of its own");
    assert!(waits(&standing(cx, &pair.chat_one)) && waits(&standing(cx, &pair.chat_two)), "both windows wait: {:?} {:?}", standing(cx, &pair.chat_one), standing(cx, &pair.chat_two));
    for (given, paths) in [(&given_one, &along.one), (&given_two, &along.two)] {
        assert_eq!((given["text"].as_str(), given["on"].as_str(), given["transform"].as_str()), (Some("nobody"), Some("selection"), Some("tidy")), "the plugin is given the selected words: {given}");
        assert!(given["anchors"].as_array().is_some_and(Vec::is_empty), "and no mark of a chip, for there is none among them: {given}");
        for kept_back in paths.iter().map(String::as_str).chain(["sent,", "window", "quoted", WARNING]) {
            assert!(!given.to_string().contains(kept_back), "the plugin is given nothing else of the Thread, not {kept_back:?}: {given}");
        }
    }

    // The plugin of the list goes after the selection. The first window drops the asking at once with one quiet line and draws its own list; what the plugin that went had out is nobody's, and the
    // second window, where it had nothing out, says nothing and still waits for the second provider.
    the_provider_goes(cx, &pair);
    assert!(standing(cx, &pair.chat_one).is_empty(), "the asking of the plugin that went was put away: {:?}", standing(cx, &pair.chat_one));
    assert_eq!(put_away(cx, &pair.first, ALPHA), 1, "one quiet line says so: {:?}", notes(cx, &pair.first, ALPHA));
    assert!(waits(&standing(cx, &pair.chat_two)), "what the second provider has out is as it was: {:?}", standing(cx, &pair.chat_two));
    assert_eq!(put_away(cx, &pair.elsewhere, LEFT), 0, "nothing is said where the plugin that went had nothing out: {:?}", notes(cx, &pair.elsewhere, LEFT));
    windows_list_alone(cx, pair.handle_one, "the frame after the plugin of the list went");
    assert!(icons(cx, pair.handle_one).is_empty(), "the window's own rows carry no icon of anybody's, though both add-ons run");
    assert_eq!(rewrites_by(cx, &pair.first), ["b"], "only the second provider has its rewrite in the menu of the first window");
    assert_eq!(rewrites_by(cx, &pair.elsewhere), ["b"], "and in the menu of the second");
    assert_eq!(field_words(cx, &pair.chat_one), field_of(WORDS_ONE), "the words and the selection in the first draft are as they were");
    assert_eq!(field_words(cx, &pair.chat_two), field_of(WORDS_TWO), "and in the second");
    all_stand(cx, &pair, &along, "after the plugin of the list went");
    assert_eq!(asked_since(&pair.inbox_one) + asked_since(&pair.inbox_two), 0, "the going of the plugin of the list asks nothing of anybody");

    // The second provider's answer arrives in the second window, and in the first the person's Cancel and the answer of the plugin that went come after it went: the first finds nothing to cancel and
    // the second makes no card, and none is on the screen to press.
    answer_act(cx, pair.handle_two, &pair.elsewhere, asked_two, "NOBODY");
    assert!(card_stands(&standing(cx, &pair.chat_two)), "the answer of the second provider makes its card: {:?}", standing(cx, &pair.chat_two));
    assert!(!cancel(cx, pair.handle_one, &pair.chat_one), "Cancel finds no asking in the first window");
    answer_act(cx, pair.handle_one, &pair.first, asked_one, "NOBODY");
    assert!(standing(cx, &pair.chat_one).is_empty(), "the late answer of the plugin that went makes no card: {:?}", standing(cx, &pair.chat_one));
    assert!(names(cx, pair.handle_one, "chat-plugin-act-").is_empty(), "and nothing of it is on the screen of the first window: {:?}", names(cx, pair.handle_one, "chat-plugin-act-"));
    assert_eq!(put_away(cx, &pair.first, ALPHA), 1, "and it says nothing more");
    assert_eq!(field_words(cx, &pair.chat_one), field_of(WORDS_ONE), "the first draft is as it was");
    assert_eq!(field_words(cx, &pair.chat_two), field_of(WORDS_TWO), "so is the second, under its card");
    all_stand(cx, &pair, &along, "with the answer of the second provider on its card");

    // A yes on the card writes the words over the selected ones and over no other; the files and the quote are not touched, and one Undo gives the draft back as it was.
    press_card(cx, pair.handle_two, "chat-plugin-act-go");
    assert_eq!(field_words(cx, &pair.chat_two).0, "words NOBODY sent, second window", "the yes wrote the words over the selected ones");
    assert_eq!(standing(cx, &pair.chat_two), ["plugin act changed: plugin=Add-on b undo=yes"], "one rewrite can be taken back, and it is the second provider's");
    assert_eq!(field_words(cx, &pair.chat_one), field_of(WORDS_ONE), "the first draft was not part of it");
    all_stand(cx, &pair, &along, "after the yes");
    press_card(cx, pair.handle_two, "chat-plugin-act-undo");
    assert_eq!(field_words(cx, &pair.chat_two), field_of(WORDS_TWO), "one Undo gave the draft and the selection back");
    assert!(standing(cx, &pair.chat_two).is_empty(), "and nothing more can be taken back: {:?}", standing(cx, &pair.chat_two));
    all_stand(cx, &pair, &along, "after the Undo");
    assert_eq!(asked_since(&pair.inbox_one) + asked_since(&pair.inbox_two), 0, "no plugin was asked for anything that the person did not pick");
    windows_list_alone(cx, pair.handle_one, "at the end, with the plugin of the list still gone");
}

/// A Cancel comes before the plugin of the list goes, and then an answer comes before it goes. The first time nothing is out when it goes, so nothing is said and the answer that comes late is nobody's; the
/// plugin that is back is asked afresh for its list, and for the rewrite under a ticket of its own, and what the old code answers late is nobody's even where an asking waits. The second time the plugin goes under
/// a card that stands: it is put away with one quiet line, no button of it is left on the screen, and a line of a menu that stood open is refused. The third time the plugin is back for good: its answer makes a
/// card, a yes writes it over the selected words and one Undo takes it back. The window's own list is drawn whole every time the plugin is gone, and what goes along with the draft, what is selected in it and
/// Cursio's red note stand all the way.
#[gpui_kit::test]
fn a_cancel_or_an_answer_that_races_the_going_of_the_list_provider_leaves_no_card_and_the_list_and_the_rewrite_come_back_with_the_plugin(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("plugin-attached-races");
    let pair = two_windows(cx);
    let along = ready(cx, &pair);

    // The person gives the asking up, and the plugin goes after that: nothing is out, so nothing is put away and nothing is said; the answer that comes late is nobody's.
    let (first_ticket, _) = pick_rewrite(cx, &pair.first, ALPHA, "lister", &pair.inbox_one);
    assert!(waits(&standing(cx, &pair.chat_one)), "the first window waits: {:?}", standing(cx, &pair.chat_one));
    assert!(cancel(cx, pair.handle_one, &pair.chat_one), "the asking was given up");
    the_provider_goes(cx, &pair);
    assert!(standing(cx, &pair.chat_one).is_empty(), "nothing stands in the first window: {:?}", standing(cx, &pair.chat_one));
    assert_eq!(put_away(cx, &pair.first, ALPHA), 0, "nothing is said of a plugin that had nothing out: {:?}", notes(cx, &pair.first, ALPHA));
    windows_list_alone(cx, pair.handle_one, "the first time the plugin of the list went");
    assert!(icons(cx, pair.handle_one).is_empty(), "no icon stands in the window's own rows");
    answer_act(cx, pair.handle_one, &pair.first, first_ticket, "NOBODY");
    assert!(standing(cx, &pair.chat_one).is_empty(), "an answer after the Cancel makes no card: {:?}", standing(cx, &pair.chat_one));
    assert!(!cancel(cx, pair.handle_one, &pair.chat_one), "and Cancel finds nothing");
    assert_eq!(put_away(cx, &pair.first, ALPHA), 0, "and says nothing");
    assert_eq!(field_words(cx, &pair.chat_one), field_of(WORDS_ONE), "the words and the selection are as they were");
    all_stand(cx, &pair, &along, "after the Cancel and the going of the plugin");

    // The plugin is back: its list is asked afresh. The rewrite is asked again under a ticket of its own, and the old code's answer, which comes late, is not taken for the asking that waits.
    the_provider_is_back(cx, &pair);
    let token = the_list_is_asked_afresh_and_comes_back(cx, &pair, None);
    let (second_ticket, _) = pick_rewrite(cx, &pair.first, ALPHA, "lister", &pair.inbox_one);
    assert_ne!(second_ticket, first_ticket, "every asking has a ticket of its own");
    answer_act(cx, pair.handle_one, &pair.first, first_ticket, "OLD CODE");
    assert!(waits(&standing(cx, &pair.chat_one)), "the old answer was not taken for the asking that waits now: {:?}", standing(cx, &pair.chat_one));
    answer_act(cx, pair.handle_one, &pair.first, second_ticket, "NOBODY");
    assert!(card_stands(&standing(cx, &pair.chat_one)), "the answer of the plugin that is back makes its card: {:?}", standing(cx, &pair.chat_one));
    let buttons = names(cx, pair.handle_one, "chat-plugin-act-");
    assert!(buttons.iter().any(|name| name == "chat-plugin-act-go") && buttons.iter().any(|name| name == "chat-plugin-act-cancel"), "the card is on the screen: {buttons:?}");

    // The plugin goes under the card: the card is put away with one quiet line, and no button of it is left to press, so no yes can reach words that nobody stands for. A menu that stood open holds the line
    // of the plugin still, and a pick in it is refused.
    let old_line = rewrite_line_of(cx, &pair.first, "lister");
    the_provider_goes(cx, &pair);
    assert!(standing(cx, &pair.chat_one).is_empty(), "the card of the plugin that went was taken down: {:?}", standing(cx, &pair.chat_one));
    assert_eq!(put_away(cx, &pair.first, ALPHA), 1, "one quiet line says so: {:?}", notes(cx, &pair.first, ALPHA));
    assert!(names(cx, pair.handle_one, "chat-plugin-act-").is_empty(), "no button of the card is on the screen: {:?}", names(cx, pair.handle_one, "chat-plugin-act-"));
    windows_list_alone(cx, pair.handle_one, "the second time the plugin of the list went");
    assert!(icons(cx, pair.handle_one).is_empty(), "no icon stands in the window's own rows");
    assert!(!cancel(cx, pair.handle_one, &pair.chat_one), "Cancel finds no card");
    assert_eq!(field_words(cx, &pair.chat_one), field_of(WORDS_ONE), "the words and the selection are as they were");
    all_stand(cx, &pair, &along, "after the plugin went under its card");
    let refused = pick_rewrite_line(cx, &pair.first, ALPHA, "lister", &old_line, &pair.inbox_one);
    assert!(refused.is_empty(), "the code of the plugin that went is not called for a line of a menu that stood open: {} calls", refused.len());
    assert!(standing(cx, &pair.chat_one).is_empty(), "and nothing waits for it: {:?}", standing(cx, &pair.chat_one));

    // The plugin is back for good: the list is asked afresh and comes back, the rewrite is asked, the answer is said yes to, and the one Undo gives the draft back.
    the_provider_is_back(cx, &pair);
    the_list_is_asked_afresh_and_comes_back(cx, &pair, Some(token));
    let (third_ticket, _) = pick_rewrite(cx, &pair.first, ALPHA, "lister", &pair.inbox_one);
    assert!(third_ticket != first_ticket && third_ticket != second_ticket, "every asking has a ticket of its own");
    answer_act(cx, pair.handle_one, &pair.first, second_ticket, "OLD CODE");
    assert!(waits(&standing(cx, &pair.chat_one)), "what the code answered before it went is nobody's: {:?}", standing(cx, &pair.chat_one));
    answer_act(cx, pair.handle_one, &pair.first, third_ticket, "NOBODY");
    assert!(card_stands(&standing(cx, &pair.chat_one)), "{:?}", standing(cx, &pair.chat_one));
    press_card(cx, pair.handle_one, "chat-plugin-act-go");
    assert_eq!(field_words(cx, &pair.chat_one).0, "words NOBODY sent, first window", "the yes wrote the words over the selected ones");
    assert_eq!(standing(cx, &pair.chat_one), ["plugin act changed: plugin=Lister undo=yes"], "one rewrite can be taken back, and it is the one of the plugin that is back");
    all_stand(cx, &pair, &along, "after the yes");
    press_card(cx, pair.handle_one, "chat-plugin-act-undo");
    assert_eq!(field_words(cx, &pair.chat_one), field_of(WORDS_ONE), "one Undo gave the draft and the selection back");
    assert!(standing(cx, &pair.chat_one).is_empty(), "and nothing more can be taken back: {:?}", standing(cx, &pair.chat_one));
    all_stand(cx, &pair, &along, "after the Undo");
    assert_eq!(plugin_order(cx, pair.handle_one), pair.order, "the plugin's list is what is drawn at the end");
    assert_eq!(asked_since(&pair.inbox_two), 0, "the second window asked nobody for anything that the person did not pick");
}
