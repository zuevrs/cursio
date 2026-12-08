//! The pages of values that a command of the palette opens (b3519, `setting_lists.rs`): the weight of the terminal's text, the volume of the sounds, the place of the notices and the bold and
//! italic faces. Each page lists the values of one setting with the one in use lit, and a pick hands on what the control of that setting on its Settings page writes. Nothing here pins a word of
//! the window: the rows are found by the command's own title and the values are told apart by the pick each makes.

use super::palette_scene_tests::{find_command, list_is_open, open, palette_says, press, type_words};
use super::setting_lists::{sentence_of, values_of};
use super::*;
use crate::config::{BoldItalic, NoticePosition, PutAwayAt, QuickEdge, SoundVolume, StrokeWeight};
use crate::palette::Command;
use gpui_kit::TestAppContext;

// Mended to the new fact (his b4163): six lists, with `Set update channel...` and `Set update automation...` after the four.
// Mended to the new fact (b4149): seven, the corner of the strip of the put-away windows (`Move put-away windows...`) after them.
// Mended to the new fact (the Quick Terminal): eight, the edge it is pinned to (`Pin Quick Terminal to...`) after them.
// Mended to the new fact (b5133): nine, the shape of the cursor (`Change cursor style`) after them.
// Mended to the new fact (b5130): eleven, the strength and the opacity of the line round the pane in front after them (`Change Terminal font family...` is a list of the fonts found at the moment it is asked, which `values_of` does not have).
// Mended to the new fact (b5144): twelve, the three fills of the band round the cells of a pane (`Change padding fill...`) after them.
// Mended to the new fact: eighteen, the six rows of Settings that were a door, a press that went round the choices, or had no command at all (`Change option key behavior`, `Change quick terminal display`,
// `Change cursor trail style...`, `Change animation style...`, `Change scrollbar...`, `Change display language...`) after them.
const LISTS: [Command; 18] = [
    Command::ChangeFontWeight,
    Command::ChangeSoundVolume,
    Command::ChangeNoticePosition,
    Command::ChangeFontStyle,
    Command::SetUpdateChannel,
    Command::SetUpdateAutomation,
    Command::MovePutAwayWindows,
    Command::PinQuickTerminalTo,
    Command::ChangeCursorStyle,
    Command::ChangeActivePaneHighlightStrength,
    Command::ChangeActivePaneHighlightOpacity,
    Command::ChangePaddingFill,
    Command::ChangeOptionKeyBehavior,
    Command::ChangeQuickTerminalDisplay,
    Command::ChangeCursorTrailStyle,
    Command::ChangeAnimationStyle,
    Command::ChangeScrollbar,
    Command::ChangeLanguage,
];

#[test]
fn each_list_has_one_value_in_use_and_each_pick_is_written_and_read_back_as_that_value() {
    for command in LISTS {
        let values = values_of(command, &Config::default()).expect("a list");
        assert!(values.len() >= 2, "{command:?}");
        assert_eq!(values.iter().filter(|value| value.on).count(), 1, "one value is in use: {command:?}");
        for value in &values {
            // The pick of a value, given to a file that says nothing, makes the settings say that value: the one in use is the one picked.
            let text = crate::config_edit::apply("", &value.pick.changes()).unwrap();
            let config = Config::parse(&text).unwrap();
            let again = values_of(command, &config).unwrap();
            let in_use: Vec<&Pick> = again.iter().filter(|each| each.on).map(|each| &each.pick).collect();
            assert_eq!(in_use, [&value.pick], "{command:?} after {:?}", value.pick);
        }
    }
}

// MENDED to the new fact (his A1163d, "the same thing twice"): the list of the weight is the three words of `Stroke weight` and has no row for a number of the file's own; the older `weight`, `thicken` and
// `thin` of a file light the word that they come to, as the row of the page does.
#[test]
fn a_weight_that_the_file_gives_a_number_of_its_own_lights_the_word_it_comes_to() {
    for (text, lit_word) in [
        ("[font]\nweight = 350\n", StrokeWeight::Thinner),
        ("[font]\nweight = 500\n", StrokeWeight::Thicker),
        ("[font]\nthicken = \"strong\"\n", StrokeWeight::Thicker),
        ("[font]\nthin = \"light\"\n", StrokeWeight::Thinner),
        ("[font]\nstroke_weight = \"thicker\"\nthin = \"light\"\n", StrokeWeight::Thicker),
        ("", StrokeWeight::Normal),
    ] {
        let values = values_of(Command::ChangeFontWeight, &Config::parse(text).unwrap()).unwrap();
        assert_eq!(values.len(), 3, "the three words, and no row for a number: {text:?}");
        let on: Vec<&Pick> = values.iter().filter(|value| value.on).map(|value| &value.pick).collect();
        assert_eq!(on, [&Pick::StrokeWeight(lit_word)], "{text:?}");
    }
}

#[test]
fn only_the_commands_of_the_table_open_a_list_of_values_and_each_has_its_page() {
    for command in Command::ALL {
        let has = values_of(*command, &Config::default()).is_some();
        assert_eq!(has, command.values_page().is_some(), "{command:?}: the page and the values agree");
        assert_eq!(has, LISTS.contains(command), "{command:?}");
        if has {
            assert!(command.opens_a_list(), "{command:?} opens a list, so its row ends in a chevron");
        }
    }
}

#[test]
fn each_channel_of_the_update_channel_list_says_a_sentence_of_its_own_under_its_name_from_the_row_of_settings() {
    let channels = values_of(Command::SetUpdateChannel, &Config::default()).expect("a list");
    let mut said = Vec::new();
    for value in &channels {
        let Pick::UpdateChannel(channel) = value.pick else { panic!("a channel: {:?}", value.pick) };
        let sentence = sentence_of(&value.pick).expect("a channel says what it is");
        assert!(!sentence.trim().is_empty(), "{channel:?}");
        assert_eq!(sentence, crate::settings_ui::update_channel_sentence(channel), "the page and the row of Settings share their words: {channel:?}");
        said.push(sentence);
    }
    let first = said[0];
    assert!(said.iter().skip(1).all(|sentence| *sentence != first), "the channels are told apart by what they say: {said:?}");
}

/// The row that the keys are on, as the script reads it.
fn lit(said: &str) -> String {
    said.lines().find(|line| line.starts_with("  > ")).unwrap_or_else(|| panic!("a row is lit: {said}")).to_string()
}

#[gpui_kit::test]
fn the_font_weight_list_lights_the_weight_in_use_and_a_pick_hands_on_what_the_page_writes(cx: &mut TestAppContext) {
    // MENDED to the new fact (his A1163d): the older `weight = "light"` of this file is the word Thinner, which is what is lit.
    let o = open(cx, "[font]\nweight = \"light\"\n");
    find_command(cx, &o, Command::ChangeFontWeight);
    press(cx, &o, "enter");
    let said = palette_says(cx, &o);
    assert!(said.starts_with("palette: values"), "the page of the values: {said}");
    assert!(said.contains("3 results"), "{said}");
    assert!(lit(&said).contains("StrokeWeight(Thinner), in use"), "the weight in use is the one that is lit: {said}");
    press(cx, &o, "down");
    assert!(lit(&palette_says(cx, &o)).contains("StrokeWeight(Normal)"));
    press(cx, &o, "enter");
    assert_eq!(*o.heard.borrow(), [Pick::StrokeWeight(StrokeWeight::Normal)]);
    assert!(!list_is_open(cx, &o), "the page is gone");
}

#[gpui_kit::test]
fn the_words_of_a_value_find_it_and_escape_leaves_the_page_without_a_pick(cx: &mut TestAppContext) {
    let o = open(cx, "");
    find_command(cx, &o, Command::ChangeFontWeight);
    press(cx, &o, "enter");
    type_words(cx, &o, "medium");
    let said = palette_says(cx, &o);
    assert!(said.contains("1 result\n"), "{said}");
    assert!(lit(&said).contains("StrokeWeight(Thicker)"), "{said}");
    press(cx, &o, "enter");
    assert_eq!(*o.heard.borrow(), [Pick::StrokeWeight(StrokeWeight::Thicker)]);
    o.heard.borrow_mut().clear();
    find_command(cx, &o, Command::ChangeFontWeight);
    press(cx, &o, "enter");
    press(cx, &o, "escape");
    // Mended to the new fact: a page that was opened from the list goes back to the list on Esc (`PaletteEvent::Back`), and a second Esc leaves the search.
    assert!(palette_says(cx, &o).starts_with("palette: everything"), "Esc goes back to the list that opened it: {}", palette_says(cx, &o));
    assert!(o.heard.borrow().is_empty(), "and picks nothing: {:?}", o.heard.borrow());
    press(cx, &o, "escape");
    assert!(!list_is_open(cx, &o), "a second Esc leaves");
}

#[gpui_kit::test]
fn the_sound_volume_list_lights_the_volume_in_use_and_a_pick_hands_on_what_the_page_writes(cx: &mut TestAppContext) {
    let o = open(cx, "[notifications]\nsound_volume = \"loud\"\n");
    find_command(cx, &o, Command::ChangeSoundVolume);
    press(cx, &o, "enter");
    let said = palette_says(cx, &o);
    assert!(said.starts_with("palette: values"), "{said}");
    assert!(lit(&said).contains("SoundVolume(Loud), in use"), "{said}");
    press(cx, &o, "up");
    press(cx, &o, "enter");
    assert_eq!(*o.heard.borrow(), [Pick::SoundVolume(SoundVolume::Normal)]);
    assert!(!list_is_open(cx, &o));
}

/// The six places of `NoticePosition`, in the order of the page of Settings. The number of a place is a `match` with no wildcard, so a place that is added to the enum fails to compile here
/// until it is given its number, and the list is held to those numbers: it cannot be short of one.
fn every_place() -> Vec<NoticePosition> {
    let places = vec![
        NoticePosition::TopLeft,
        NoticePosition::TopCenter,
        NoticePosition::TopRight,
        NoticePosition::BottomLeft,
        NoticePosition::BottomCenter,
        NoticePosition::BottomRight,
    ];
    let number = |place: NoticePosition| match place {
        NoticePosition::TopLeft => 0,
        NoticePosition::TopCenter => 1,
        NoticePosition::TopRight => 2,
        NoticePosition::BottomLeft => 3,
        NoticePosition::BottomCenter => 4,
        NoticePosition::BottomRight => 5,
    };
    assert_eq!(places.iter().copied().map(number).collect::<Vec<_>>(), (0..6).collect::<Vec<_>>(), "every place, once, in the order of the page");
    places
}

#[gpui_kit::test]
fn the_lists_of_the_notice_place_the_font_style_and_the_put_away_corner_have_every_value_of_their_enum_and_a_pick_hands_on_the_value_picked(cx: &mut TestAppContext) {
    // The file says a value that is neither the first nor the last of its list, so that the tick is not on a row only because the list starts there, and a key can reach a row from it.
    // MENDED to the new fact (his A1163d, "the same thing twice"): the list of the faces has the three words of the row `Bold and italic` (the font's own, drawn by hand, regular only), and the file says the
    // middle one; a file that says bold only, or italic only, lights none of the three.
    let file = "put_away_at = \"top_right\"\n[notifications]\nposition = \"top_right\"\n[font]\nbold_italic = \"drawn\"\n[quick_terminal]\nedge = \"left\"\n";
    let o = open(cx, file);
    let places: Vec<Pick> = every_place().into_iter().map(Pick::NoticePosition).collect();
    let styles: Vec<Pick> = [BoldItalic::Both, BoldItalic::Drawn, BoldItalic::Neither].into_iter().map(Pick::FontBoldItalic).collect();
    let corners: Vec<Pick> = [PutAwayAt::BottomLeft, PutAwayAt::TopLeft, PutAwayAt::TopRight, PutAwayAt::BottomRight].into_iter().map(Pick::PutAwayAt).collect();
    let edges: Vec<Pick> = QuickEdge::ALL.into_iter().map(Pick::QuickEdge).collect();
    // The command, every pick its enum has, the pick that the file says is in use, the key that goes from it to the next row to be picked, and the pick of that row.
    let cases = [
        (Command::ChangeNoticePosition, places, Pick::NoticePosition(NoticePosition::TopRight), "up", Pick::NoticePosition(NoticePosition::TopCenter)),
        (Command::ChangeFontStyle, styles, Pick::FontBoldItalic(BoldItalic::Drawn), "down", Pick::FontBoldItalic(BoldItalic::Neither)),
        (Command::MovePutAwayWindows, corners, Pick::PutAwayAt(PutAwayAt::TopRight), "up", Pick::PutAwayAt(PutAwayAt::TopLeft)),
        // The edge that the Quick Terminal is pinned to: the file says the left, the middle one of the five, and a step up is the top.
        (Command::PinQuickTerminalTo, edges, Pick::QuickEdge(QuickEdge::Left), "up", Pick::QuickEdge(QuickEdge::Top)),
    ];
    for (command, every, in_use, key, chosen) in cases {
        find_command(cx, &o, command);
        press(cx, &o, "enter");
        let said = palette_says(cx, &o);
        assert!(said.starts_with("palette: values"), "{command:?} opens the page of its values: {said}");
        assert!(said.contains(&format!("{} results", every.len())), "{command:?}: one row for each value of the enum: {said}");
        for pick in &every {
            assert_eq!(said.matches(&format!("[{pick:?}")).count(), 1, "{command:?} lists {pick:?} once: {said}");
        }
        assert!(lit(&said).contains(&format!("[{in_use:?}, in use]")), "{command:?}: the value that the file says is the one that is lit: {said}");
        press(cx, &o, key);
        press(cx, &o, "enter");
        assert!(!list_is_open(cx, &o), "{command:?}: the page is gone");
        assert_eq!(o.heard.borrow().last(), Some(&chosen), "{command:?}: the pick hands on the value that was picked");
    }
    assert_eq!(o.heard.borrow().len(), 4, "one pick for each page, and nothing else is handed on");
    // What those picks write is read back as the values that were picked.
    let written = |pick: &Pick| Config::parse(&crate::config_edit::apply(file, &pick.changes()).unwrap()).unwrap();
    assert_eq!(written(&Pick::NoticePosition(NoticePosition::TopCenter)).notifications.position, NoticePosition::TopCenter);
    assert_eq!(written(&Pick::FontBoldItalic(BoldItalic::Neither)).font.bold_italic, BoldItalic::Neither);
    assert_eq!(written(&Pick::PutAwayAt(PutAwayAt::TopLeft)).put_away_at, PutAwayAt::TopLeft);
    assert_eq!(written(&Pick::QuickEdge(QuickEdge::Top)).quick_terminal.edge, QuickEdge::Top);
}
