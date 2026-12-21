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

use super::*;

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
