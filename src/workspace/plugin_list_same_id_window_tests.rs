//! Two providers that each have a rewrite of the draft under one and the same id and one and the same title (`plugin_actions.rs`, `plugin_list.rs`, `chat_ui/plugin_acts.rs`), in two windows that the same
//! plugins serve, while the second provider goes. The plugin of the list and the second provider are told apart only by the plugin that each line belongs to: both name the function `transform_tidy`, both say
//! `Tidy`, and the menu of the field adds the plugin's name to a line only while two of them share a title. The first test lets the second provider go while its rewrite is asked in one window, and again while its
//! preview stands there, with the preview of the plugin of the list standing in the other window all the while. The asking and the preview that went are put away and nothing else is; the answer that comes late, a
//! Cancel and a line of a menu that stood open find nobody; a press on the line of the plugin that went is refused and is not taken for the line of the same name of the plugin that stays, whose own press asks that plugin
//! alone; the words and the selection in the field are as they were; and when the second provider is back it is asked afresh, its preview can be given up, and the preview of the plugin of the list can be said yes
//! to and taken back with one Undo. The second test lets the second provider go after a yes wrote its rewrite: one Undo still gives the words and the selection back, and the plugin of the list is then asked for its
//! rewrite of the same name while the second provider comes back, and is said yes to and taken back as it would be anywhere. The third test has both providers in ONE Thread: the person asks the plugin of the list
//! for its rewrite of the same name where the second provider's preview, and then its asking, stands, which puts that away, and the second provider goes: the asking that stands is the plugin of the list's, and the
//! answer that the second provider gives late for what was put away is nobody's. The windows, the half of each and the plugins are the ones of `two_windows`: everything is inert and synthetic, and what each plugin
//! would answer is put into the window's hands by the ticket of the question.
//!
//! The last four tests give the two plugins one NAME as well, so that nothing a person reads tells their lines apart, and REPLACE a plugin with one of its twin's kind instead of letting it go. Two add-ons that say the
//! very same words and run the very same command have their line in the menu of a row, which is made once and stays open while the plugins go on; the add-on is taken away and one with the same name and line takes its
//! place, or the plugin of the list is, and the line that is picked in the menu that stood open asks nobody, while a line that still stands asks its own plugin alone. Two providers with the very same rewrite and name
//! have their line in the menu of the field: the provider is replaced, and then the plugin of the list is, while a line, a press and an answer of the one that went reach nobody, each line that stands calls its own plugin
//! alone, and the words, the selection, the files and the quote of the draft are there to go back to, with a yes and one Undo.

use super::*;
use crate::plugin_proto::{PLACE_PANE_MENU, PlaceChip};

/// What the server lists: `providers`, where the plugin of the list and the second provider each have a rewrite of the draft with the very same id and the very same title.
fn alike(list: PluginStatus, second: PluginStatus) -> Vec<PluginSummary> {
    let mut plugins = providers(list, second);
    for plugin in plugins.iter_mut().filter(|plugin| plugin.id == "lister" || plugin.id == "b") {
        plugin.draft_transforms = vec![PluginDraftTransformSpec { id: "tidy".into(), title: "Tidy".into(), on: Vec::new() }];
    }
    plugins
}

/// The second provider runs, or loses its code, as both windows hear it: the first from its half, the second from the server. The plugin of the list runs all the while.
fn the_second_provider(cx: &mut TestAppContext, pair: &Pair, runs: bool) {
    let status = || if runs { PluginStatus::Running } else { stopped() };
    stands(cx, &pair.one, alike(PluginStatus::Running, status()), None);
    plugins_stand(cx, pair.handle_two, &pair.elsewhere, alike(PluginStatus::Running, status()));
}

/// Both windows are as `ready` makes them, and the rewrite of each provider is listed under the same id and the same title. What the windows asked on the way is let go of, so that a question that is asked after
/// this is one that the test caused.
fn ready_alike(cx: &mut TestAppContext, pair: &Pair) -> Along {
    let along = ready(cx, pair);
    the_second_provider(cx, pair, true);
    assert_eq!(rewrites_by(cx, &pair.first), ["b", "lister"], "both providers have a rewrite in the menu of the first window");
    assert_eq!(rewrites_by(cx, &pair.elsewhere), ["b", "lister"], "and in the menu of the second");
    asked_since(&pair.inbox_one);
    asked_since(&pair.inbox_two);
    along
}

/// The plugin and the words of each line in the menu of the words selected in the draft of `workspace` now, in the order of the menu.
fn rewrite_labels(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<(String, String)> {
    cx.update(|cx| workspace.read(cx).act_lines_for(ActWhat::Draft(OnDraft::Selection)).into_iter().map(|line| (line.offer.provider.plugin, line.label)).collect())
}

/// The person presses the line `tidy` of plugin `who` in the menu of the field of the Thread in `pane`, for the words that are selected, as a script does (the menu of the field is the system's). The window looks
/// for the line among those that are offered now. The tickets of the calls that were made to plugin code are returned: none where the window found no such line.
fn press_rewrite(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, who: &str, inbox: &Receiver<Order>) -> Vec<u64> {
    let chat = chat_of(cx, workspace, pane);
    cx.update(|cx| chat.update(cx, |chat, cx| chat.press_draft_transform(who, "tidy", true, cx)));
    cx.run_until_parked();
    inbox
        .try_iter()
        .filter_map(|order| match order {
            Order::Act { plugin, function, ticket, .. } => {
                assert_eq!((plugin.as_str(), function.as_str()), (who, "transform_tidy"), "only the plugin of the line is called, for its rewrite");
                Some(ticket)
            }
            _ => None,
        })
        .collect()
}

/// What `plugin_act_describe` says of a Thread that waits for the rewrite `tidy` of `plugin` under `ticket`.
fn waiting(plugin: &str, ticket: u64) -> String {
    format!("plugin act waiting: plugin={plugin} line=tidy ticket={ticket}")
}

/// Whether the Thread holds the preview of the rewrite `tidy` of `plugin` and nothing else.
fn holds_preview_of(state: &[String], plugin: &str) -> bool {
    card_stands(state) && state[0].starts_with(&format!("plugin act card: plugin={plugin} line=tidy "))
}

/// Whether the card over the field of the window has its two ways, the Cancel and the yes, on the screen.
fn preview_is_on_the_screen(cx: &mut TestAppContext, handle: AnyWindowHandle) -> bool {
    let buttons = names(cx, handle, "chat-plugin-act-");
    buttons.iter().any(|name| name == "chat-plugin-act-go") && buttons.iter().any(|name| name == "chat-plugin-act-cancel")
}

/// The second provider goes while its asking is out in the second window, and again while its preview stands there, with the preview of the plugin of the list standing in the first window all the while. The
/// plugin of the list has the same rewrite id and the same title. Each time only what the plugin that went had out is put away, with one quiet line; a late answer, a Cancel, a line of a menu that stood open and
/// a press on the line that is gone find nobody, and are not taken for the line of the plugin that stays, whose own press is asked for its own sake and given up with a Cancel. The words, the selection, the files, the
/// quote and the red note stand, the preview of the plugin of the list is as it was and is said yes to and taken back at the end, and the second provider is asked afresh and answers afresh when it is back.
#[gpui_kit::test]
fn a_second_provider_with_the_same_rewrite_id_that_goes_under_its_asking_and_its_preview_takes_only_its_own_and_is_asked_afresh_when_it_is_back(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("plugin-alike-goes");
    let pair = two_windows(cx);
    let along = ready_alike(cx, &pair);
    let both = rewrite_labels(cx, &pair.first);
    assert_eq!(both.iter().map(|(plugin, _)| plugin.as_str()).collect::<Vec<_>>(), ["b", "lister"], "both providers have a rewrite called `tidy`: {both:?}");
    assert!(both[0].1.contains("Add-on b") && both[1].1.contains("Lister"), "the menu tells the two lines of one title apart by the name of the plugin: {both:?}");

    // The plugin of the list made a preview of the selected words in the first window, and the second provider is at work on its own rewrite of the same name in the second. A menu that was opened before keeps the
    // line of the second provider.
    let (asked_one, _) = pick_rewrite(cx, &pair.first, ALPHA, "lister", &pair.inbox_one);
    answer_act(cx, pair.handle_one, &pair.first, asked_one, "NOBODY");
    let card_one = standing(cx, &pair.chat_one);
    assert!(holds_preview_of(&card_one, "lister"), "the answer of the plugin of the list makes its card in the first window: {card_one:?}");
    let (asked_two, given_two) = pick_rewrite(cx, &pair.elsewhere, LEFT, "b", &pair.inbox_two);
    assert_ne!(asked_one, asked_two, "every asking has a ticket of its own");
    assert_eq!(given_two["text"].as_str(), Some("nobody"), "the second provider is given the selected words: {given_two}");
    assert_eq!(standing(cx, &pair.chat_two), [waiting("b", asked_two)], "the second window waits for the second provider");
    let old_line = rewrite_line_of(cx, &pair.elsewhere, "b");

    // The second provider loses its code under its asking. The asking is put away with one quiet line; the preview of the plugin of the list, which has the same id and the same title, stands as it was with its
    // buttons on the screen, and nothing is said in its window. Only the line of the plugin that stays is left in the menus, with the title alone, and the list and the icons of the other add-on stand.
    the_second_provider(cx, &pair, false);
    assert!(standing(cx, &pair.chat_two).is_empty(), "the asking of the provider that went was put away: {:?}", standing(cx, &pair.chat_two));
    assert_eq!(put_away(cx, &pair.elsewhere, LEFT), 1, "one quiet line says so: {:?}", notes(cx, &pair.elsewhere, LEFT));
    assert_eq!(standing(cx, &pair.chat_one), card_one, "the preview of the plugin of the list stands as it was, though its rewrite has the same name");
    assert_eq!(put_away(cx, &pair.first, ALPHA), 0, "nothing is said where the plugin that went had nothing out: {:?}", notes(cx, &pair.first, ALPHA));
    assert!(preview_is_on_the_screen(cx, pair.handle_one), "and the buttons of that preview are on the screen of the first window");
    assert_eq!(rewrites_by(cx, &pair.first), ["lister"], "only the plugin of the list has its rewrite in the menu of the first window");
    assert_eq!(rewrites_by(cx, &pair.elsewhere), ["lister"], "and in the menu of the second");
    let alone = rewrite_labels(cx, &pair.elsewhere);
    assert_eq!(alone.iter().map(|(_, label)| label.as_str()).collect::<Vec<_>>(), ["Tidy"], "with no other plugin under that title the line carries the title alone");
    assert_eq!(plugin_order(cx, pair.handle_one), pair.order, "the plugin's list is still what is drawn at the side of the first window");
    assert_eq!(icons(cx, pair.handle_one), expected_icons(&pair.order, &["c"]), "the icons of the second provider are gone from every row and the other add-on's are where they were");
    assert_eq!(field_words(cx, &pair.chat_one), field_of(WORDS_ONE), "the words and the selection in the first draft are as they were");
    assert_eq!(field_words(cx, &pair.chat_two), field_of(WORDS_TWO), "and in the second");
    all_stand(cx, &pair, &along, "after the second provider went under its asking");
    assert_eq!(asked_since(&pair.inbox_one) + asked_since(&pair.inbox_two), 0, "the going of a provider asks nothing of anybody");

    // What the second provider made comes late and the person's Cancel comes after it went: nobody holds anything for them, nothing of them is on the screen of the second window, and the ticket of the plugin that
    // went is none of the preview in the first.
    answer_act(cx, pair.handle_two, &pair.elsewhere, asked_two, "NOBODY");
    assert!(standing(cx, &pair.chat_two).is_empty(), "the late answer makes no card: {:?}", standing(cx, &pair.chat_two));
    assert!(!cancel(cx, pair.handle_two, &pair.chat_two), "Cancel finds nothing to give up in the second window");
    assert!(names(cx, pair.handle_two, "chat-plugin-act-").is_empty(), "and nothing of it is on the screen of the second window: {:?}", names(cx, pair.handle_two, "chat-plugin-act-"));
    assert_eq!(put_away(cx, &pair.elsewhere, LEFT), 1, "and it says nothing more");
    assert_eq!(standing(cx, &pair.chat_one), card_one, "the preview in the first window is as it was");
    assert_eq!(field_words(cx, &pair.chat_two), field_of(WORDS_TWO), "the words and the selection in the second draft are as they were");

    // The line of the second provider, in a menu that stood open, is picked after it went, and so is a press on it: neither calls the code of the plugin that went, and neither is taken for the line of the same
    // name of the plugin of the list. A press on the line that stays calls that plugin alone, and its asking is given up with a Cancel.
    let refused = pick_rewrite_line(cx, &pair.elsewhere, LEFT, "b", &old_line, &pair.inbox_two);
    assert!(refused.is_empty(), "the code of the plugin that went is not called for a line of a menu that stood open: {} calls", refused.len());
    assert!(standing(cx, &pair.chat_two).is_empty(), "and nothing waits for it: {:?}", standing(cx, &pair.chat_two));
    let pressed = press_rewrite(cx, &pair.elsewhere, LEFT, "b", &pair.inbox_two);
    assert!(pressed.is_empty(), "a press on the line of the plugin that went finds no such line: {} calls", pressed.len());
    assert!(standing(cx, &pair.chat_two).is_empty(), "and nothing waits for it either: {:?}", standing(cx, &pair.chat_two));
    let pressed = press_rewrite(cx, &pair.elsewhere, LEFT, "lister", &pair.inbox_two);
    assert_eq!(pressed.len(), 1, "the plugin of the list is called once, for its own line: {} calls", pressed.len());
    assert_eq!(standing(cx, &pair.chat_two), [waiting("lister", pressed[0])], "and it is that plugin that the second window waits for");
    assert!(cancel(cx, pair.handle_two, &pair.chat_two), "the asking is given up");
    assert!(standing(cx, &pair.chat_two).is_empty(), "nothing stands in the second window: {:?}", standing(cx, &pair.chat_two));
    assert_eq!(field_words(cx, &pair.chat_two), field_of(WORDS_TWO), "the words and the selection are as they were after the Cancel");
    assert_eq!(standing(cx, &pair.chat_one), card_one, "the preview in the first window is as it was");
    all_stand(cx, &pair, &along, "after the Cancel");

    // The second provider is back: its rewrite is in both menus again, told from the other by its name, and its icons are in the rows. The preview in the first window stands through the return. It is asked
    // afresh under a ticket of its own, the answer of the code that went is nobody's even where an asking waits, and its own answer makes its preview, which writes nothing until a yes.
    the_second_provider(cx, &pair, true);
    assert_eq!(rewrites_by(cx, &pair.first), ["b", "lister"], "both providers have their rewrite in the menu of the first window again");
    assert_eq!(rewrites_by(cx, &pair.elsewhere), ["b", "lister"], "and in the menu of the second");
    let back = rewrite_labels(cx, &pair.elsewhere);
    assert!(back[0].1.contains("Add-on b") && back[1].1.contains("Lister"), "the lines of one title are told apart by the name of the plugin again: {back:?}");
    assert_eq!(icons(cx, pair.handle_one), expected_icons(&pair.order, &["b", "c"]), "the icons of the second provider are back in every row");
    assert_eq!(standing(cx, &pair.chat_one), card_one, "the preview in the first window stands through the return");
    let (fresh, _) = pick_rewrite(cx, &pair.elsewhere, LEFT, "b", &pair.inbox_two);
    assert_ne!(fresh, asked_two, "every asking has a ticket of its own");
    answer_act(cx, pair.handle_two, &pair.elsewhere, asked_two, "OLD CODE");
    assert_eq!(standing(cx, &pair.chat_two), [waiting("b", fresh)], "what the code before it went answers late is not taken for the asking that waits now");
    answer_act(cx, pair.handle_two, &pair.elsewhere, fresh, "NOBODY");
    let preview = standing(cx, &pair.chat_two);
    assert!(holds_preview_of(&preview, "b"), "the answer of the second provider makes its preview: {preview:?}");
    assert!(preview_is_on_the_screen(cx, pair.handle_two), "and it is on the screen of the second window");
    assert_eq!(field_words(cx, &pair.chat_two), field_of(WORDS_TWO), "nothing is written before a yes, and the words are still selected");

    // The second provider goes again, now under its preview: the preview is taken down, no button of it is left to press, Cancel finds nothing, and the words and the selection are as they were.
    the_second_provider(cx, &pair, false);
    assert!(standing(cx, &pair.chat_two).is_empty(), "the preview of the provider that went was taken down: {:?}", standing(cx, &pair.chat_two));
    assert!(put_away(cx, &pair.elsewhere, LEFT) >= 1, "and the Thread says so: {:?}", notes(cx, &pair.elsewhere, LEFT));
    assert!(names(cx, pair.handle_two, "chat-plugin-act-").is_empty(), "no button of the preview is on the screen: {:?}", names(cx, pair.handle_two, "chat-plugin-act-"));
    assert!(!cancel(cx, pair.handle_two, &pair.chat_two), "Cancel finds no preview");
    assert_eq!(field_words(cx, &pair.chat_two), field_of(WORDS_TWO), "the words and the selection are as they were");
    assert_eq!(standing(cx, &pair.chat_one), card_one, "the preview in the first window is as it was");
    all_stand(cx, &pair, &along, "after the second provider went under its preview");

    // The second provider is back for good and is asked once more: its preview is given up with the Cancel on the card, and nothing was written, so nothing is left to take back.
    the_second_provider(cx, &pair, true);
    let (third, _) = pick_rewrite(cx, &pair.elsewhere, LEFT, "b", &pair.inbox_two);
    assert!(third != asked_two && third != fresh, "every asking has a ticket of its own");
    answer_act(cx, pair.handle_two, &pair.elsewhere, third, "NOBODY");
    assert!(holds_preview_of(&standing(cx, &pair.chat_two), "b"), "the answer makes its preview again: {:?}", standing(cx, &pair.chat_two));
    press_card(cx, pair.handle_two, "chat-plugin-act-cancel");
    assert!(standing(cx, &pair.chat_two).is_empty(), "the preview was given up and there is nothing to take back: {:?}", standing(cx, &pair.chat_two));
    assert_eq!(field_words(cx, &pair.chat_two), field_of(WORDS_TWO), "the words and the selection are as they were");

    // The preview of the plugin of the list stood through all of it: a yes writes it over the selected words of the first draft and of no other, and one Undo gives the draft and the selection back.
    assert_eq!(standing(cx, &pair.chat_one), card_one, "the preview in the first window is as it was");
    press_card(cx, pair.handle_one, "chat-plugin-act-go");
    assert_eq!(field_words(cx, &pair.chat_one).0, "words NOBODY sent, first window", "the yes wrote the words over the selected ones");
    assert_eq!(standing(cx, &pair.chat_one), ["plugin act changed: plugin=Lister undo=yes"], "one rewrite can be taken back, and it is the one of the plugin of the list");
    assert_eq!(field_words(cx, &pair.chat_two), field_of(WORDS_TWO), "the second draft was not part of it");
    all_stand(cx, &pair, &along, "after the yes");
    press_card(cx, pair.handle_one, "chat-plugin-act-undo");
    assert_eq!(field_words(cx, &pair.chat_one), field_of(WORDS_ONE), "one Undo gave the draft and the selection back");
    assert!(standing(cx, &pair.chat_one).is_empty(), "and nothing more can be taken back: {:?}", standing(cx, &pair.chat_one));
    all_stand(cx, &pair, &along, "after the Undo");
}

/// The second provider goes after a yes wrote its rewrite over the selected words of the second window, while the preview of the plugin of the list, whose rewrite has the same id and the same title, stands in the
/// first. Nothing of the plugin that went is out, so nothing is put away and nothing is said, the words stay as they were written, and one Undo still gives the words and the selection back. The plugin of the list is
/// then asked for its rewrite of the same name in the second window, the second provider comes back while it works and is none of its asking, and its answer is said yes to and taken back as it would be anywhere.
#[gpui_kit::test]
fn a_second_provider_with_the_same_rewrite_id_that_goes_after_its_yes_leaves_the_way_back_and_the_other_provider_is_asked_in_its_place(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("plugin-alike-written");
    let pair = two_windows(cx);
    let along = ready_alike(cx, &pair);

    // The plugin of the list has a preview standing in the first window. The second provider's rewrite of the same name is asked, answered and said yes to in the second.
    let (asked_one, _) = pick_rewrite(cx, &pair.first, ALPHA, "lister", &pair.inbox_one);
    answer_act(cx, pair.handle_one, &pair.first, asked_one, "NOBODY");
    let card_one = standing(cx, &pair.chat_one);
    assert!(holds_preview_of(&card_one, "lister"), "the answer of the plugin of the list makes its card in the first window: {card_one:?}");
    let (asked_two, _) = pick_rewrite(cx, &pair.elsewhere, LEFT, "b", &pair.inbox_two);
    answer_act(cx, pair.handle_two, &pair.elsewhere, asked_two, "NOBODY");
    assert!(holds_preview_of(&standing(cx, &pair.chat_two), "b"), "the answer of the second provider makes its card: {:?}", standing(cx, &pair.chat_two));
    press_card(cx, pair.handle_two, "chat-plugin-act-go");
    assert_eq!(field_words(cx, &pair.chat_two).0, "words NOBODY sent, second window", "the yes wrote the words over the selected ones");
    let written = standing(cx, &pair.chat_two);
    assert_eq!(written, ["plugin act changed: plugin=Add-on b undo=yes"], "one rewrite can be taken back, and it is the second provider's");

    // The second provider goes after its yes: the way back stays, nothing is put away and nothing is said, and the preview of the plugin of the list is as it was.
    the_second_provider(cx, &pair, false);
    assert_eq!(standing(cx, &pair.chat_two), written, "the way back stays, though the plugin that wrote the words is gone");
    assert_eq!(put_away(cx, &pair.elsewhere, LEFT), 0, "nothing is said of a plugin that had nothing out: {:?}", notes(cx, &pair.elsewhere, LEFT));
    assert_eq!(field_words(cx, &pair.chat_two).0, "words NOBODY sent, second window", "the words that were written stay in the field");
    assert_eq!(standing(cx, &pair.chat_one), card_one, "the preview of the plugin of the list stands as it was");
    assert_eq!(rewrites_by(cx, &pair.elsewhere), ["lister"], "only the plugin that stays has its rewrite in the menu of the second window");
    all_stand(cx, &pair, &along, "after the second provider went");

    // One Undo gives the draft and the selection back, though the plugin that wrote the words is gone.
    press_card(cx, pair.handle_two, "chat-plugin-act-undo");
    assert_eq!(field_words(cx, &pair.chat_two), field_of(WORDS_TWO), "one Undo gave the draft and the selection back");
    assert!(standing(cx, &pair.chat_two).is_empty(), "and nothing more can be taken back: {:?}", standing(cx, &pair.chat_two));
    all_stand(cx, &pair, &along, "after the Undo");

    // The plugin that stays is asked for its rewrite of the same name in the second window, and the second provider comes back while it works: the return is none of that asking. The answer makes its preview,
    // a yes writes it over the selected words, and one Undo takes it back.
    let (ticket, _) = pick_rewrite(cx, &pair.elsewhere, LEFT, "lister", &pair.inbox_two);
    the_second_provider(cx, &pair, true);
    assert_eq!(standing(cx, &pair.chat_two), [waiting("lister", ticket)], "the return of the second provider leaves the asking of the plugin of the list as it was");
    answer_act(cx, pair.handle_two, &pair.elsewhere, ticket, "NOBODY");
    assert!(holds_preview_of(&standing(cx, &pair.chat_two), "lister"), "its answer makes its preview: {:?}", standing(cx, &pair.chat_two));
    press_card(cx, pair.handle_two, "chat-plugin-act-go");
    assert_eq!(field_words(cx, &pair.chat_two).0, "words NOBODY sent, second window", "the yes wrote the words over the selected ones");
    assert_eq!(standing(cx, &pair.chat_two), ["plugin act changed: plugin=Lister undo=yes"], "one rewrite can be taken back, and it is the one of the plugin of the list");
    press_card(cx, pair.handle_two, "chat-plugin-act-undo");
    assert_eq!(field_words(cx, &pair.chat_two), field_of(WORDS_TWO), "one Undo gave the draft and the selection back");
    assert_eq!(standing(cx, &pair.chat_one), card_one, "the preview in the first window stood through all of it");
    all_stand(cx, &pair, &along, "at the end");
}

/// The person asks the plugin of the list for its rewrite of the same name in the one Thread where the second provider's preview stands, and again where its asking waits: the newer asking puts the older away,
/// and the second provider goes. Both providers have the same id and the same title, so what stands is told from what went only by its plugin: the asking of the plugin of the list stays and nothing is said,
/// the answer that the second provider gives late for what was put away is nobody's, and the answer of the plugin of the list makes its preview, which a yes writes over the selected words and one Undo takes back.
#[gpui_kit::test]
fn a_second_provider_with_the_same_rewrite_id_that_goes_after_the_other_took_its_place_in_one_thread_leaves_the_asking_that_stands(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("plugin-alike-replaced");
    let pair = two_windows(cx);
    let along = ready_alike(cx, &pair);

    // The second provider's preview stands in the second window, and the plugin of the list is asked in the same Thread: the preview is put away and the new asking is all that stands.
    let (asked_b, _) = pick_rewrite(cx, &pair.elsewhere, LEFT, "b", &pair.inbox_two);
    answer_act(cx, pair.handle_two, &pair.elsewhere, asked_b, "NOBODY");
    assert!(holds_preview_of(&standing(cx, &pair.chat_two), "b"), "the answer of the second provider makes its preview: {:?}", standing(cx, &pair.chat_two));
    let (asked_l, _) = pick_rewrite(cx, &pair.elsewhere, LEFT, "lister", &pair.inbox_two);
    assert_ne!(asked_l, asked_b, "every asking has a ticket of its own");
    assert_eq!(standing(cx, &pair.chat_two), [waiting("lister", asked_l)], "the new asking put the preview of the other plugin away");

    // The second provider goes: the asking of the plugin of the list stands and nothing is said, and the answer that the second provider gives late for the preview that was put away is nobody's.
    the_second_provider(cx, &pair, false);
    assert_eq!(standing(cx, &pair.chat_two), [waiting("lister", asked_l)], "the asking of the plugin of the list stands, though the plugin that went has the same rewrite id");
    assert_eq!(put_away(cx, &pair.elsewhere, LEFT), 0, "nothing is said of a plugin that had nothing out: {:?}", notes(cx, &pair.elsewhere, LEFT));
    answer_act(cx, pair.handle_two, &pair.elsewhere, asked_b, "NOBODY");
    assert_eq!(standing(cx, &pair.chat_two), [waiting("lister", asked_l)], "a late answer for what was put away is not taken for the asking that waits");
    assert_eq!(field_words(cx, &pair.chat_two), field_of(WORDS_TWO), "the words and the selection are as they were");

    // The plugin of the list answers: its preview stands, a yes writes it over the selected words and one Undo gives the draft and the selection back.
    answer_act(cx, pair.handle_two, &pair.elsewhere, asked_l, "NOBODY");
    assert!(holds_preview_of(&standing(cx, &pair.chat_two), "lister"), "the answer of the plugin of the list makes its preview: {:?}", standing(cx, &pair.chat_two));
    press_card(cx, pair.handle_two, "chat-plugin-act-go");
    assert_eq!(field_words(cx, &pair.chat_two).0, "words NOBODY sent, second window", "the yes wrote the words over the selected ones");
    assert_eq!(standing(cx, &pair.chat_two), ["plugin act changed: plugin=Lister undo=yes"], "one rewrite can be taken back, and it is the one of the plugin of the list");
    press_card(cx, pair.handle_two, "chat-plugin-act-undo");
    assert_eq!(field_words(cx, &pair.chat_two), field_of(WORDS_TWO), "one Undo gave the draft and the selection back");
    assert!(standing(cx, &pair.chat_two).is_empty(), "and nothing more can be taken back: {:?}", standing(cx, &pair.chat_two));

    // The second provider is back and its asking is replaced by the plugin of the list's before it goes again: the asking that stands is the newer one, a Cancel gives it up, and the answer that the second
    // provider gives late is nobody's. Nothing was put away in all of it, so nothing was said.
    the_second_provider(cx, &pair, true);
    let (asked_b2, _) = pick_rewrite(cx, &pair.elsewhere, LEFT, "b", &pair.inbox_two);
    let (asked_l2, _) = pick_rewrite(cx, &pair.elsewhere, LEFT, "lister", &pair.inbox_two);
    assert_eq!(standing(cx, &pair.chat_two), [waiting("lister", asked_l2)], "the newer asking replaced the asking of the second provider");
    the_second_provider(cx, &pair, false);
    assert_eq!(standing(cx, &pair.chat_two), [waiting("lister", asked_l2)], "the asking of the plugin of the list stands through the going of the second provider");
    assert!(cancel(cx, pair.handle_two, &pair.chat_two), "the asking is given up");
    answer_act(cx, pair.handle_two, &pair.elsewhere, asked_b2, "NOBODY");
    assert!(standing(cx, &pair.chat_two).is_empty(), "nothing waits for the late answer: {:?}", standing(cx, &pair.chat_two));
    assert_eq!(put_away(cx, &pair.elsewhere, LEFT), 0, "nothing was put away in all of it: {:?}", notes(cx, &pair.elsewhere, LEFT));
    assert_eq!(field_words(cx, &pair.chat_two), field_of(WORDS_TWO), "the words and the selection are as they were");
    all_stand(cx, &pair, &along, "at the end");
}

/// The call of the second provider for its rewrite fails with the words of its code, while the preview of the plugin of the list, whose rewrite has the same id and the same title, stands in the first window:
/// one quiet line says that it failed, the window's hearing afterwards that the plugin does not run says nothing more, what the plugin that failed answers late is nobody's, and the preview of the plugin of the
/// list, the words, the selection and the other rewrite in the menus stand. The plugin that is back is asked afresh under a ticket of its own.
#[gpui_kit::test]
fn a_second_provider_with_the_same_rewrite_id_whose_call_fails_says_so_once_and_leaves_the_other_providers_preview(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("plugin-alike-failed");
    let pair = two_windows(cx);
    let along = ready_alike(cx, &pair);

    // The plugin of the list has a preview standing in the first window; the call of the second provider for its rewrite of the same name fails in the second.
    let (asked_one, _) = pick_rewrite(cx, &pair.first, ALPHA, "lister", &pair.inbox_one);
    answer_act(cx, pair.handle_one, &pair.first, asked_one, "NOBODY");
    let card_one = standing(cx, &pair.chat_one);
    assert!(holds_preview_of(&card_one, "lister"), "the answer of the plugin of the list makes its card in the first window: {card_one:?}");
    let (asked_two, _) = pick_rewrite(cx, &pair.elsewhere, LEFT, "b", &pair.inbox_two);
    let before = notes(cx, &pair.elsewhere, LEFT).len();
    fail_act(cx, pair.handle_two, &pair.elsewhere, asked_two, "its code stopped");
    assert!(standing(cx, &pair.chat_two).is_empty(), "the call that failed is no asking any more: {:?}", standing(cx, &pair.chat_two));
    assert_eq!(notes(cx, &pair.elsewhere, LEFT).len(), before + 1, "one quiet line says that it failed");
    assert_eq!(standing(cx, &pair.chat_one), card_one, "the preview of the plugin of the list is as it was");

    // The window hears that the plugin does not run: nothing is put away, so nothing is said again, and only the plugin that stays has its rewrite in the menus. What the plugin that failed answers late is nobody's.
    the_second_provider(cx, &pair, false);
    assert_eq!(notes(cx, &pair.elsewhere, LEFT).len(), before + 1, "and the window's hearing that the plugin does not run says nothing more");
    assert_eq!(put_away(cx, &pair.elsewhere, LEFT), 0, "nothing was put away: {:?}", notes(cx, &pair.elsewhere, LEFT));
    assert_eq!(rewrites_by(cx, &pair.first), ["lister"], "only the plugin of the list has its rewrite in the menu of the first window");
    assert_eq!(rewrites_by(cx, &pair.elsewhere), ["lister"], "and in the menu of the second");
    answer_act(cx, pair.handle_two, &pair.elsewhere, asked_two, "NOBODY");
    assert!(standing(cx, &pair.chat_two).is_empty(), "a late answer makes no card: {:?}", standing(cx, &pair.chat_two));
    assert_eq!(notes(cx, &pair.elsewhere, LEFT).len(), before + 1, "and says nothing");
    assert_eq!(standing(cx, &pair.chat_one), card_one, "the preview of the plugin of the list is as it was");
    assert_eq!(field_words(cx, &pair.chat_one), field_of(WORDS_ONE), "the words and the selection in the first draft are as they were");
    assert_eq!(field_words(cx, &pair.chat_two), field_of(WORDS_TWO), "and in the second");
    all_stand(cx, &pair, &along, "after the failed call and the going of the plugin");

    // The plugin is back: its rewrite is asked afresh under a ticket of its own, and its answer makes its preview.
    the_second_provider(cx, &pair, true);
    let (fresh, _) = pick_rewrite(cx, &pair.elsewhere, LEFT, "b", &pair.inbox_two);
    assert_ne!(fresh, asked_two, "every asking has a ticket of its own");
    answer_act(cx, pair.handle_two, &pair.elsewhere, fresh, "NOBODY");
    assert!(holds_preview_of(&standing(cx, &pair.chat_two), "b"), "the answer of the plugin that is back makes its preview: {:?}", standing(cx, &pair.chat_two));
    assert_eq!(standing(cx, &pair.chat_one), card_one, "the preview in the first window stands through all of it");
    all_stand(cx, &pair, &along, "at the end");
}

/// The server lists `plugins`: the first window hears it from its half and the second from the server.
fn the_plugins_are(cx: &mut TestAppContext, pair: &Pair, plugins: Vec<PluginSummary>) {
    stands(cx, &pair.one, plugins.clone(), None);
    plugins_stand(cx, pair.handle_two, &pair.elsewhere, plugins);
}

/// What `alike` lists, with `owner` for the id of the plugin of the list and `second` for the id of the second provider, which calls itself by the name that the plugin of the list has: the two lines of the menu of the field
/// say the very same words, and only the plugin that each belongs to tells them apart.
fn the_same_in_name(owner: &str, second: &str) -> Vec<PluginSummary> {
    let mut plugins = alike(PluginStatus::Running, PluginStatus::Running);
    plugins[0].id = owner.to_string();
    plugins[1].id = second.to_string();
    plugins[1].name = plugins[0].name.clone();
    plugins
}

/// The plugin of the list, `owner`, and the add-ons `ids`, which call themselves by one name and put the very same line in the menu of a row (the same words and the same command): as the server lists them, as the file of the
/// first window puts them into the lists and as they filled the place of the menu. Both windows hear the list.
fn the_add_ons_say_the_same(cx: &mut TestAppContext, pair: &Pair, owner: &str, ids: &[&str]) {
    let mut plugins = vec![PluginSummary { id: owner.to_string(), ..alike(PluginStatus::Running, PluginStatus::Running).remove(0) }];
    plugins.extend(ids.iter().map(|id| PluginSummary { name: "Same".into(), ..add_on(id, PluginStatus::Running) }));
    the_plugins_are(cx, pair, plugins);
    let line = PlaceChip { text: "Do it".into(), command: Some("run".into()), ..PlaceChip::default() };
    cx.update_window(pair.handle_one, |_, _, cx| {
        pair.first.update(cx, |ws, cx| {
            for id in ids {
                ws.config.plugin.entry(id.to_string()).or_default().settings.insert(crate::plugin_host::sidebar_list::ADD_ON_KEY.to_string(), serde_json::json!(true));
                ws.plugin_place(id.to_string(), PLACE_PANE_MENU.to_string(), Some(line.clone()), cx);
            }
        })
    })
    .expect("the window is open");
    frames(cx, pair.handle_one);
}

/// The menu of the row of the tab at `tab` is opened in the first window, as a right click on the row opens it: it is made once, over the lines that the add-ons put there at that moment, and stays as it is while the plugins go on.
fn open_row_menu(cx: &mut TestAppContext, pair: &Pair, tab: usize) {
    cx.update_window(pair.handle_one, |_, window, cx| {
        pair.first.update(cx, |ws, cx| {
            let id = ws.tabs[tab].id;
            ws.open_tab_menu(id, gpui_kit::point(gpui_kit::px(40.0), gpui_kit::px(120.0)), window, cx);
        })
    })
    .expect("the window is open");
    frames(cx, pair.handle_one);
}

/// What the window asked of plugins a moment ago, as (plugin, command), and whether the menu of a row is open in it.
fn asked_and_menu(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> (Vec<(String, String)>, bool) {
    workspace.read_with(cx, |ws, _| (ws.plugin_state.asked_lately(), ws.sidebar.menu.is_some()))
}

/// The plugin, the command and the words of each line that the add-ons put in the menu of a row, as the window would make the menu now.
fn row_lines(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<(String, String, String)> {
    cx.update(|cx| workspace.read(cx).plugin_list_slots(cx).menu_lines().into_iter().map(|line| (line.plugin, line.command, line.words)).collect())
}

/// The menu of a row is opened over the lines of two add-ons that call themselves by one name and say the very same words and run the very same command, and it stays open while `b` is taken away and `b2`, which has the same
/// name and the very same line, takes its place. The line of `b` is picked in the menu that was opened before: nobody is asked, not `b`, which is gone, nor `c`, whose line is the same, nor `b2`; the menu goes, and the words, the
/// selection, the files and the quote of the draft are as they were. A menu that is opened afresh has the lines that stand, and each asks its own add-on alone; a line that still stands is asked for even in a menu that is older
/// than the change.
#[gpui_kit::test]
fn a_line_of_a_row_menu_that_stood_open_asks_nobody_after_its_add_on_was_replaced_by_one_with_the_same_name_and_line(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("plugin-alike-row-menu");
    let pair = two_windows(cx);
    let along = ready_alike(cx, &pair);
    let handle = pair.handle_one;

    // `b` and `c` call themselves by one name and put the very same line in the menu of a row: the lines are told apart by the plugin that each belongs to, and by nothing that they say.
    the_add_ons_say_the_same(cx, &pair, "lister", &["b", "c"]);
    let lines = row_lines(cx, &pair.first);
    assert_eq!(lines.iter().map(|(plugin, command, _)| (plugin.as_str(), command.as_str())).collect::<Vec<_>>(), [("b", "run"), ("c", "run")], "each add-on has its line in the menu of a row: {lines:?}");
    assert_eq!(lines[0].2, lines[1].2, "and the two lines say the very same words: {lines:?}");

    // The menu is opened over those two lines. While it stands open `b` is taken away and `b2`, with the same name and the very same line, is listed in its place, and the list is drawn again.
    open_row_menu(cx, &pair, 1);
    assert_eq!(names(cx, handle, "tab-menu-add-on-"), ["tab-menu-add-on-b", "tab-menu-add-on-c"], "the menu has the line of each add-on");
    the_add_ons_say_the_same(cx, &pair, "lister", &["b2", "c"]);
    let now = row_lines(cx, &pair.first);
    assert_eq!(
        now.iter().map(|(plugin, _, words)| (plugin.as_str(), words.as_str())).collect::<Vec<_>>(),
        [("b2", lines[0].2.as_str()), ("c", lines[0].2.as_str())],
        "the replacement and the add-on that stayed have the very same line now: {now:?}"
    );
    let (asked, open) = asked_and_menu(cx, &pair.first);
    assert!(asked.is_empty() && open, "nothing was asked, and the menu that was opened before stands open: {asked:?} {open}");
    assert_eq!(names(cx, handle, "tab-menu-add-on-"), ["tab-menu-add-on-b", "tab-menu-add-on-c"], "and it shows the lines that it was opened over");

    // The line of `b` is picked in the menu that was opened before. Nobody is asked: not `b`, which is gone, nor `c`, whose line says the same words and runs the same command, nor `b2`, which took its place. The menu goes,
    // and the draft with its selection, its file and its quote are as they were.
    click(cx, handle, "tab-menu-", "tab-menu-add-on-b");
    let (asked, open) = asked_and_menu(cx, &pair.first);
    assert!(asked.is_empty(), "nobody was asked for the line of the add-on that was taken away: {asked:?}");
    assert!(!open, "the menu goes, as it does for any line");
    assert_eq!(field_words(cx, &pair.chat_one), field_of(WORDS_ONE), "the words and the selection in the draft are as they were");
    all_stand(cx, &pair, &along, "after the line of the add-on that was taken away");

    // A menu that is opened afresh has the lines that stand, and the line of the replacement asks the replacement alone, though the line of the other add-on says the same.
    open_row_menu(cx, &pair, 1);
    assert_eq!(names(cx, handle, "tab-menu-add-on-"), ["tab-menu-add-on-b2", "tab-menu-add-on-c"], "the menu has the line of the replacement and the line of the add-on that stayed");
    click(cx, handle, "tab-menu-", "tab-menu-add-on-b2");
    let (asked, open) = asked_and_menu(cx, &pair.first);
    assert_eq!(asked, [("b2".to_string(), "run".to_string())], "the replacement was asked for its command, and nobody else was");
    assert!(!open, "the menu goes");

    // A line that still stands is asked for even in a menu that is older than the change: the menu is opened over `b2` and `c`, `b2` is taken away as well, and the line of `c` asks `c` alone.
    open_row_menu(cx, &pair, 1);
    the_add_ons_say_the_same(cx, &pair, "lister", &["c"]);
    let (before, _) = asked_and_menu(cx, &pair.first);
    click(cx, handle, "tab-menu-", "tab-menu-add-on-c");
    let (asked, open) = asked_and_menu(cx, &pair.first);
    assert_eq!(asked[before.len()..], [("c".to_string(), "run".to_string())], "the add-on that stayed was asked for its own command, and nobody else was: {asked:?}");
    assert!(!open, "the menu goes");
    assert_eq!(field_words(cx, &pair.chat_one), field_of(WORDS_ONE), "the words and the selection in the draft are as they were");
    all_stand(cx, &pair, &along, "at the end");
}

/// The plugin of the list is replaced by `lister2`, with the same name, the same list and the same rewrite, while the menu of a row stands open over the lines of two add-ons that say the very same words and run the very same
/// command. The window draws its own list at once, which no add-on has a place in, and a line that is picked in the menu that stood open asks nobody, though both add-ons run and the file still puts them into the lists; the menu
/// goes, and the words, the selection, the files and the quote of the draft are as they were. A menu that is opened afresh has no line of an add-on.
#[gpui_kit::test]
fn a_line_of_a_row_menu_that_stood_open_asks_nobody_after_the_plugin_of_the_list_was_replaced_by_one_with_the_same_name(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("plugin-alike-row-owner");
    let pair = two_windows(cx);
    let along = ready_alike(cx, &pair);
    let handle = pair.handle_one;
    the_add_ons_say_the_same(cx, &pair, "lister", &["b", "c"]);
    assert_eq!(row_lines(cx, &pair.first).len(), 2, "both add-ons have their line in the menu of a row");
    open_row_menu(cx, &pair, 1);
    assert_eq!(names(cx, handle, "tab-menu-add-on-"), ["tab-menu-add-on-b", "tab-menu-add-on-c"], "the menu has the line of each add-on");

    // The plugin of the list is taken away and `lister2` is listed in its place. Both add-ons run on, but the list that left them room is not the one that is chosen: the window draws its own rows, which have none.
    the_add_ons_say_the_same(cx, &pair, "lister2", &["b", "c"]);
    windows_list_alone(cx, handle, "after the plugin of the list was replaced");
    assert!(row_lines(cx, &pair.first).is_empty(), "no add-on has a place in the window's own rows: {:?}", row_lines(cx, &pair.first));
    let (asked, open) = asked_and_menu(cx, &pair.first);
    assert!(asked.is_empty() && open, "nothing was asked, and the menu that was opened before stands open: {asked:?} {open}");
    assert_eq!(names(cx, handle, "tab-menu-add-on-"), ["tab-menu-add-on-b", "tab-menu-add-on-c"], "and it shows the lines that it was opened over");

    // A line is picked in that menu: nobody is asked, neither add-on, though both run and say the very same. The menu goes and the draft is there to go back to.
    click(cx, handle, "tab-menu-", "tab-menu-add-on-c");
    let (asked, open) = asked_and_menu(cx, &pair.first);
    assert!(asked.is_empty(), "nobody was asked for a line that the window's own rows do not have: {asked:?}");
    assert!(!open, "the menu goes, as it does for any line");
    assert_eq!(field_words(cx, &pair.chat_one), field_of(WORDS_ONE), "the words and the selection in the draft are as they were");
    all_stand(cx, &pair, &along, "after the line was picked");

    // A menu that is opened afresh has no line of an add-on.
    open_row_menu(cx, &pair, 1);
    assert!(names(cx, handle, "tab-menu-add-on-").is_empty(), "no line of an add-on is in the menu of a row of the window's own list: {:?}", names(cx, handle, "tab-menu-add-on-"));
}

/// The second provider is taken away and `b2`, which has the same name, the same rewrite id and the same title, is listed in its place, with the preview of the plugin of the list, whose line says the very same words, standing
/// in the first window and the asking of the second provider out in the second. Only what the plugin that went had out is put away, with one quiet line. A line of the menu that stood open and a press on the line, both of the plugin
/// that went, call nobody and make nothing, and neither is taken for the line of the replacement or of the plugin of the list; each line that stands calls its own plugin alone, what the plugin that went answers late is nobody's,
/// and the answer of the replacement makes its preview, which a yes writes and one Undo takes back. The replacement is then written again as other code under its asking, which puts away only its own asking, and the
/// preview of the plugin of the list is said yes to and taken back at the end.
#[gpui_kit::test]
fn a_provider_replaced_by_one_with_the_same_name_title_and_rewrite_id_is_asked_by_no_line_of_the_one_that_went(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("plugin-alike-replacement");
    let pair = two_windows(cx);
    let along = ready_alike(cx, &pair);

    // Both providers call themselves by one name: the two lines of the menu of the field say the very same words, and only the plugin that each belongs to tells them apart.
    the_plugins_are(cx, &pair, the_same_in_name("lister", "b"));
    let both = rewrite_labels(cx, &pair.elsewhere);
    assert_eq!(both.iter().map(|(plugin, _)| plugin.as_str()).collect::<Vec<_>>(), ["b", "lister"], "both providers have a rewrite called `tidy`: {both:?}");
    assert_eq!(both[0].1, both[1].1, "and the two lines say the very same words: {both:?}");

    // The plugin of the list made a preview in the first window, and the second provider is at work on its rewrite in the second. The menu of the second window that was opened before holds the lines of both.
    let (asked_one, _) = pick_rewrite(cx, &pair.first, ALPHA, "lister", &pair.inbox_one);
    answer_act(cx, pair.handle_one, &pair.first, asked_one, "NOBODY");
    let card_one = standing(cx, &pair.chat_one);
    assert!(holds_preview_of(&card_one, "lister"), "the answer of the plugin of the list makes its card in the first window: {card_one:?}");
    let (asked_two, _) = pick_rewrite(cx, &pair.elsewhere, LEFT, "b", &pair.inbox_two);
    assert_eq!(standing(cx, &pair.chat_two), [waiting("b", asked_two)], "the second window waits for the second provider");
    let old_b = rewrite_line_of(cx, &pair.elsewhere, "b");
    let old_lister = rewrite_line_of(cx, &pair.elsewhere, "lister");

    // The second provider is taken away and `b2` is listed in its place, in both windows. Only the asking of the plugin that went is put away, with one quiet line; the replacement has none, and the preview of the plugin of the
    // list, which says the same, stands as it was with its buttons on the screen. The list at the side is drawn again with the icons of the add-on that stayed.
    the_plugins_are(cx, &pair, the_same_in_name("lister", "b2"));
    assert!(standing(cx, &pair.chat_two).is_empty(), "the asking of the plugin that went was put away, and the replacement has none: {:?}", standing(cx, &pair.chat_two));
    assert_eq!(put_away(cx, &pair.elsewhere, LEFT), 1, "one quiet line says so: {:?}", notes(cx, &pair.elsewhere, LEFT));
    assert_eq!(standing(cx, &pair.chat_one), card_one, "the preview of the plugin of the list stands as it was, though the replacement has the same name and the same rewrite");
    assert_eq!(put_away(cx, &pair.first, ALPHA), 0, "nothing is said where the plugin that went had nothing out: {:?}", notes(cx, &pair.first, ALPHA));
    assert!(preview_is_on_the_screen(cx, pair.handle_one), "and the buttons of that preview are on the screen of the first window");
    assert_eq!(rewrites_by(cx, &pair.first), ["b2", "lister"], "the replacement and the plugin of the list have their rewrite in the menu of the first window");
    assert_eq!(rewrites_by(cx, &pair.elsewhere), ["b2", "lister"], "and in the menu of the second");
    let now = rewrite_labels(cx, &pair.elsewhere);
    assert_eq!(now.iter().map(|(_, label)| label.as_str()).collect::<Vec<_>>(), both.iter().map(|(_, label)| label.as_str()).collect::<Vec<_>>(), "the two lines read as the two did before: {now:?}");
    assert_eq!(plugin_order(cx, pair.handle_one), pair.order, "the plugin's list is still what is drawn at the side of the first window");
    assert_eq!(icons(cx, pair.handle_one), expected_icons(&pair.order, &["c"]), "the icons of the add-on that went are gone from every row and the other add-on's are where they were");
    assert_eq!(field_words(cx, &pair.chat_one), field_of(WORDS_ONE), "the words and the selection in the first draft are as they were");
    assert_eq!(field_words(cx, &pair.chat_two), field_of(WORDS_TWO), "and in the second");
    all_stand(cx, &pair, &along, "after the second provider was replaced");
    assert_eq!(asked_since(&pair.inbox_one) + asked_since(&pair.inbox_two), 0, "the replacement of a provider asks nobody for anything");

    // A line of the menu that stood open is picked after the plugin went, and so is a press on that line: neither calls any plugin, and neither is taken for the line of the replacement or of the plugin of the list, whose words
    // are the very same.
    let refused = pick_rewrite_line(cx, &pair.elsewhere, LEFT, "b", &old_b, &pair.inbox_two);
    assert!(refused.is_empty(), "no plugin's code is called for the line of the plugin that went: {} calls", refused.len());
    assert!(standing(cx, &pair.chat_two).is_empty(), "and nothing waits for it: {:?}", standing(cx, &pair.chat_two));
    let pressed = press_rewrite(cx, &pair.elsewhere, LEFT, "b", &pair.inbox_two);
    assert!(pressed.is_empty(), "a press on the line of the plugin that went finds no such line: {} calls", pressed.len());
    assert!(standing(cx, &pair.chat_two).is_empty(), "and nothing waits for it either: {:?}", standing(cx, &pair.chat_two));
    assert_eq!(field_words(cx, &pair.chat_two), field_of(WORDS_TWO), "the words and the selection are as they were");

    // The line of the plugin of the list in that same menu still stands, so it is asked for, and only that plugin. A Cancel gives the asking up.
    let called = pick_rewrite_line(cx, &pair.elsewhere, LEFT, "lister", &old_lister, &pair.inbox_two);
    assert_eq!(called.len(), 1, "the plugin of the list is called once, for its own line: {} calls", called.len());
    assert_eq!(standing(cx, &pair.chat_two), [waiting("lister", called[0].0)], "and it is that plugin that the second window waits for");
    assert!(cancel(cx, pair.handle_two, &pair.chat_two), "the asking is given up");
    assert!(standing(cx, &pair.chat_two).is_empty(), "nothing stands in the second window: {:?}", standing(cx, &pair.chat_two));

    // A press on the line of the replacement calls the replacement alone. What the plugin that went answers late is not taken for that asking; the answer of the replacement makes its preview, which a yes writes over the selected
    // words and one Undo takes back.
    let pressed = press_rewrite(cx, &pair.elsewhere, LEFT, "b2", &pair.inbox_two);
    assert_eq!(pressed.len(), 1, "the replacement is called once, for its own line: {} calls", pressed.len());
    assert_eq!(standing(cx, &pair.chat_two), [waiting("b2", pressed[0])], "and it is the replacement that the second window waits for");
    answer_act(cx, pair.handle_two, &pair.elsewhere, asked_two, "OLD CODE");
    assert_eq!(standing(cx, &pair.chat_two), [waiting("b2", pressed[0])], "what the plugin that went answers late is not taken for the asking that waits");
    answer_act(cx, pair.handle_two, &pair.elsewhere, pressed[0], "NOBODY");
    let preview = standing(cx, &pair.chat_two);
    assert!(holds_preview_of(&preview, "b2"), "the answer of the replacement makes its preview: {preview:?}");
    assert!(preview_is_on_the_screen(cx, pair.handle_two), "and it is on the screen of the second window");
    assert_eq!(field_words(cx, &pair.chat_two), field_of(WORDS_TWO), "nothing is written before a yes, and the words are still selected");
    press_card(cx, pair.handle_two, "chat-plugin-act-go");
    assert_eq!(field_words(cx, &pair.chat_two).0, "words NOBODY sent, second window", "the yes wrote the words over the selected ones");
    press_card(cx, pair.handle_two, "chat-plugin-act-undo");
    assert_eq!(field_words(cx, &pair.chat_two), field_of(WORDS_TWO), "one Undo gave the draft and the selection back");
    assert!(standing(cx, &pair.chat_two).is_empty(), "and nothing more can be taken back: {:?}", standing(cx, &pair.chat_two));
    all_stand(cx, &pair, &along, "after the rewrite of the replacement was taken back");

    // The replacement is written again as other code (its pin says so) while its asking waits in the second window: only that asking is put away, though the preview of the plugin of the list, whose rewrite has the same id and
    // the same title, stands in the first.
    let (asked_b2, _) = pick_rewrite(cx, &pair.elsewhere, LEFT, "b2", &pair.inbox_two);
    let mut written = the_same_in_name("lister", "b2");
    written[1].pin = Some("manifest-1:code-2".into());
    the_plugins_are(cx, &pair, written);
    assert!(standing(cx, &pair.chat_two).is_empty(), "the asking of the plugin that was written again was put away: {:?}", standing(cx, &pair.chat_two));
    assert!(put_away(cx, &pair.elsewhere, LEFT) >= 1, "and the Thread says so: {:?}", notes(cx, &pair.elsewhere, LEFT));
    assert_eq!(standing(cx, &pair.chat_one), card_one, "the preview of the plugin of the list stands as it was");
    answer_act(cx, pair.handle_two, &pair.elsewhere, asked_b2, "NOBODY");
    assert!(standing(cx, &pair.chat_two).is_empty(), "the answer of the code before it was written again makes no card: {:?}", standing(cx, &pair.chat_two));
    assert_eq!(field_words(cx, &pair.chat_two), field_of(WORDS_TWO), "the words and the selection are as they were");
    all_stand(cx, &pair, &along, "after the replacement was written again");

    // The preview of the plugin of the list stood through all of it: a yes writes it over the selected words of the first draft and of no other, and one Undo gives the draft and the selection back.
    assert_eq!(standing(cx, &pair.chat_one), card_one, "the preview in the first window is as it was");
    press_card(cx, pair.handle_one, "chat-plugin-act-go");
    assert_eq!(field_words(cx, &pair.chat_one).0, "words NOBODY sent, first window", "the yes wrote the words over the selected ones");
    press_card(cx, pair.handle_one, "chat-plugin-act-undo");
    assert_eq!(field_words(cx, &pair.chat_one), field_of(WORDS_ONE), "one Undo gave the draft and the selection back");
    assert_eq!(field_words(cx, &pair.chat_two), field_of(WORDS_TWO), "and the second draft was not part of it");
    all_stand(cx, &pair, &along, "at the end");
}

/// The plugin of the list is taken away and `lister2`, which has the same name, the same list and the same rewrite id and title, is listed in its place, with the preview of the plugin of the list standing in the first window and
/// the asking of the second provider, whose rewrite says the very same words, out in the second. Only the preview of the plugin that went is taken down, with one quiet line, and the window draws its own list; the asking of the second
/// provider is not touched. A line of the menu that stood open and a press on it call nobody; the line of `lister2` calls `lister2` alone, and the person is back at the draft: its words, its selection, its files and its quote stand, a
/// yes writes the rewrite of `lister2` over the selected words and one Undo gives them back. The second provider's answer makes its preview as it would anywhere.
#[gpui_kit::test]
fn a_plugin_of_the_list_replaced_by_one_with_the_same_name_title_and_rewrite_id_is_asked_by_no_line_of_the_one_that_went(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("plugin-alike-owner");
    let pair = two_windows(cx);
    let along = ready_alike(cx, &pair);
    the_plugins_are(cx, &pair, the_same_in_name("lister", "b"));

    // The plugin of the list made a preview in the first window, and the second provider is at work on its rewrite, which says the very same words, in the second. A menu that was opened before holds the line of the plugin of the list.
    let (asked_one, _) = pick_rewrite(cx, &pair.first, ALPHA, "lister", &pair.inbox_one);
    answer_act(cx, pair.handle_one, &pair.first, asked_one, "NOBODY");
    assert!(holds_preview_of(&standing(cx, &pair.chat_one), "lister"), "the answer of the plugin of the list makes its card in the first window: {:?}", standing(cx, &pair.chat_one));
    let (asked_two, _) = pick_rewrite(cx, &pair.elsewhere, LEFT, "b", &pair.inbox_two);
    assert_eq!(standing(cx, &pair.chat_two), [waiting("b", asked_two)], "the second window waits for the second provider");
    let old_lister = rewrite_line_of(cx, &pair.first, "lister");

    // The plugin of the list is taken away and `lister2` is listed in its place: the preview that stood is taken down with a quiet line and no button of it is left to press, the window draws its own list, and the asking of the second
    // provider, and the second window, are as they were.
    the_plugins_are(cx, &pair, the_same_in_name("lister2", "b"));
    assert!(standing(cx, &pair.chat_one).is_empty(), "the preview of the plugin that went was taken down: {:?}", standing(cx, &pair.chat_one));
    assert!(put_away(cx, &pair.first, ALPHA) >= 1, "and the Thread says so: {:?}", notes(cx, &pair.first, ALPHA));
    assert!(names(cx, pair.handle_one, "chat-plugin-act-").is_empty(), "no button of the preview is on the screen: {:?}", names(cx, pair.handle_one, "chat-plugin-act-"));
    assert!(!cancel(cx, pair.handle_one, &pair.chat_one), "Cancel finds no preview");
    windows_list_alone(cx, pair.handle_one, "after the plugin of the list was replaced");
    assert!(icons(cx, pair.handle_one).is_empty(), "the window's own rows carry no icon of anybody's, though both add-ons run");
    assert_eq!(standing(cx, &pair.chat_two), [waiting("b", asked_two)], "the asking of the second provider stands, though its rewrite says the very same words");
    assert_eq!(put_away(cx, &pair.elsewhere, LEFT), 0, "nothing is said where the plugin that went had nothing out: {:?}", notes(cx, &pair.elsewhere, LEFT));
    assert_eq!(rewrites_by(cx, &pair.first), ["b", "lister2"], "the second provider and the replacement have their rewrite in the menu of the first window");
    let labels = rewrite_labels(cx, &pair.first);
    assert_eq!(labels[0].1, labels[1].1, "and the two lines say the very same words: {labels:?}");
    assert_eq!(field_words(cx, &pair.chat_one), field_of(WORDS_ONE), "the words and the selection in the first draft are as they were");
    all_stand(cx, &pair, &along, "after the plugin of the list was replaced");
    assert_eq!(asked_since(&pair.inbox_one) + asked_since(&pair.inbox_two), 0, "the replacement of the plugin of the list asks nobody for anything");

    // The line of the plugin that went is picked in the menu that stood open, and so is a press on it: neither calls any plugin, and neither is taken for the line of `lister2`, whose words are the very same.
    let refused = pick_rewrite_line(cx, &pair.first, ALPHA, "lister", &old_lister, &pair.inbox_one);
    assert!(refused.is_empty(), "no plugin's code is called for the line of the plugin that went: {} calls", refused.len());
    let pressed = press_rewrite(cx, &pair.first, ALPHA, "lister", &pair.inbox_one);
    assert!(pressed.is_empty(), "a press on the line of the plugin that went finds no such line: {} calls", pressed.len());
    assert!(standing(cx, &pair.chat_one).is_empty(), "and nothing waits for either: {:?}", standing(cx, &pair.chat_one));
    assert_eq!(field_words(cx, &pair.chat_one), field_of(WORDS_ONE), "the words and the selection are as they were");

    // The line of `lister2` calls `lister2` alone. Its answer makes its preview, a yes writes it over the selected words and nothing else, and one Undo gives the draft back as the person left it.
    let pressed = press_rewrite(cx, &pair.first, ALPHA, "lister2", &pair.inbox_one);
    assert_eq!(pressed.len(), 1, "`lister2` is called once, for its own line: {} calls", pressed.len());
    assert_eq!(standing(cx, &pair.chat_one), [waiting("lister2", pressed[0])], "and it is that plugin that the first window waits for");
    answer_act(cx, pair.handle_one, &pair.first, pressed[0], "NOBODY");
    let preview = standing(cx, &pair.chat_one);
    assert!(holds_preview_of(&preview, "lister2"), "the answer of `lister2` makes its preview: {preview:?}");
    assert!(preview_is_on_the_screen(cx, pair.handle_one), "and it is on the screen of the first window");
    assert_eq!(field_words(cx, &pair.chat_one), field_of(WORDS_ONE), "nothing is written before a yes, and the words are still selected");
    press_card(cx, pair.handle_one, "chat-plugin-act-go");
    assert_eq!(field_words(cx, &pair.chat_one).0, "words NOBODY sent, first window", "the yes wrote the words over the selected ones");
    assert_eq!(field_words(cx, &pair.chat_two), field_of(WORDS_TWO), "the second draft was not part of it");
    all_stand(cx, &pair, &along, "after the yes");
    press_card(cx, pair.handle_one, "chat-plugin-act-undo");
    assert_eq!(field_words(cx, &pair.chat_one), field_of(WORDS_ONE), "one Undo gave the draft and the selection back");
    assert!(standing(cx, &pair.chat_one).is_empty(), "and nothing more can be taken back: {:?}", standing(cx, &pair.chat_one));

    // The asking of the second provider stood through all of it: its answer makes its preview, a yes writes it over the selected words of the second draft, and one Undo gives the draft back.
    answer_act(cx, pair.handle_two, &pair.elsewhere, asked_two, "NOBODY");
    assert!(holds_preview_of(&standing(cx, &pair.chat_two), "b"), "the answer of the second provider makes its preview: {:?}", standing(cx, &pair.chat_two));
    press_card(cx, pair.handle_two, "chat-plugin-act-go");
    assert_eq!(field_words(cx, &pair.chat_two).0, "words NOBODY sent, second window", "the yes wrote the words over the selected ones");
    press_card(cx, pair.handle_two, "chat-plugin-act-undo");
    assert_eq!(field_words(cx, &pair.chat_two), field_of(WORDS_TWO), "one Undo gave the draft and the selection back");
    assert_eq!(field_words(cx, &pair.chat_one), field_of(WORDS_ONE), "and the first draft was not part of it");
    all_stand(cx, &pair, &along, "at the end");
}
