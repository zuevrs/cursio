//! The lead of each page of the settings and the numbers of the head and the labels (`design51`, his A835): every page in the list has one sentence,
//! it is short and plain and unlike the others, a page that opened its body with a line of its own does not say it twice, the search finds a page
//! by a word of its lead, and the table of `rhythm` holds what was measured: what moved is near his, what was kept is beyond the band, and three rows
//! of the card still fit in the lowest window.

use super::*;
// The module of this file is called `page_leads` too, and `use super::*` brings it in over the page's own: the page's module is named in full.
use crate::settings_ui::{calm, page_leads};

/// What the pages whose body opens with a line of their own say, and the page that says it.
fn own_lines() -> [(Page, &'static str); 5] {
    [
        (Page::Agents, catalogue_page::rows::SENTENCE),
        (Page::Tools, tools_page::WHAT_IT_IS),
        (Page::Subscriptions, subscriptions_page::WHAT_IT_IS),
        (Page::Plugins, plugins_page::LEAD),
        (Page::Projects, roots::what_it_is()),
    ]
}

#[test]
fn every_page_in_the_list_has_one_lead_that_is_a_short_plain_sentence_unlike_the_others() {
    let mut seen: Vec<&str> = Vec::new();
    for page in Page::listed_pages() {
        let lead = page_leads::lead_of(page);
        assert!(!lead.is_empty(), "{} has no lead", page.title());
        let letters = lead.chars().count();
        assert!(letters <= page_leads::MOST, "{}: {letters} letters, the most is {}: {lead}", page.title(), page_leads::MOST);
        // The head has ONE line for it (`calm::PURPOSE_WORDS_MOST`): a lead of more than ten words is a paragraph.
        assert!(calm::words_of(lead) <= calm::PURPOSE_WORDS_MOST, "{}: {} words, the most is {}: {lead}", page.title(), calm::words_of(lead), calm::PURPOSE_WORDS_MOST);
        assert!(lead.ends_with('.') && !lead.ends_with(".."), "{}: a sentence ends with its full stop: {lead}", page.title());
        assert!(!lead.contains(". "), "{}: one sentence and not two: {lead}", page.title());
        assert!(lead.chars().next().is_some_and(char::is_uppercase), "{}: a sentence begins with a capital: {lead}", page.title());
        assert!(!seen.contains(&lead), "{}: another page has the same lead: {lead}", page.title());
        seen.push(lead);
    }
    // MENDED to the new fact (b2609): the Diagnostics page is a row more, with its lead.
    // Mended to the NEW fact (b2608): `macOS permissions` is a page of the list on a Mac, so it was fifteen and is sixteen.
    // And with both pages together (the batch that brought them): the list is seventeen on a Mac, the fifteen of before, the page of Diagnostics and the page of macOS permissions.
    // Mended to the new fact (b2703): the page of the places that a plugin may fill is a page of the list, so it was seventeen and is eighteen.
    // Mended to the new fact (b2756): the Accounts page is a page of the list, so it was eighteen and is nineteen.
    // Mended to the new fact (the calm Accounts page): the plans are drawn on the page of the accounts and have no row, so it was nineteen and is eighteen.
    // Mended to the new fact (the calm list, counted again): of the 21 pages, Customize is a sheet, the plans have no row (they are on Accounts) and the page of a PC's set-up is not listed on a Mac,
    // so the list is eighteen and not nineteen (`Updates` is one of them, with its lead).
    assert_eq!(seen.len(), 18, "the list has eighteen pages, each with its lead");
}

#[test]
fn the_customize_sheet_has_no_lead_because_it_is_no_page_of_the_list_and_its_body_opens_with_a_line_of_its_own() {
    assert!(!Page::Customize.listed());
    assert_eq!(page_leads::lead_of(Page::Customize), "");
    assert_eq!(page_leads::after_lead(Page::Customize, "What your agents can use, in one place."), "What your agents can use, in one place.");
}

#[test]
fn a_page_that_opens_with_a_sentence_of_its_own_says_it_once_either_as_the_lead_or_in_a_shorter_one_and_the_rest_after_it() {
    // MENDED to the NEW fact (the calm shape, a lead is at most ten words on one line): Agents, Tools, Cursio plugins and Projects have a first sentence that short, and it is their lead as it was; the
    // first sentence of Usage and limits is too long, so the head says a short one of its own and the page's line goes on from the sentence that it replaces.
    for (page, own) in own_lines() {
        let lead = page_leads::lead_of(page);
        let rest = page_leads::after_lead(page, own);
        if own.starts_with(lead) {
            assert_eq!(format!("{lead} {rest}").trim_end(), own, "{}: the lead and what follows it are the line, no word lost and none said twice", page.title());
        } else {
            let first = own.split_once(". ").map_or(own, |(first, _)| first);
            assert!(!first.is_empty() && calm::words_of(first) > calm::PURPOSE_WORDS_MOST, "{}: a page says a lead of its own only where its first sentence is too long for one: {first}", page.title());
            assert!(own.ends_with(rest), "{}: what follows is the end of the line", page.title());
        }
        assert!(!rest.starts_with(' '), "{}: what follows the lead starts at its first word", page.title());
    }
    // A line that was one sentence is nothing once the head has said its lead; the others keep their second part.
    assert_eq!(page_leads::after_lead(Page::Agents, catalogue_page::rows::SENTENCE), "");
    assert!(page_leads::after_lead(Page::Plugins, plugins_page::LEAD).starts_with("Plugins of your agents"));
}

#[test]
fn a_word_of_a_lead_finds_its_page_by_the_sentence_and_a_page_that_has_a_row_for_the_word_is_not_told_twice() {
    for page in Page::listed_pages() {
        let lead = page_leads::lead_of(page);
        for word in lead.split(|c: char| !c.is_alphanumeric()).filter(|word| word.chars().count() >= 4) {
            let found = page_leads::found_by_lead(word, |_| false);
            assert!(
                found.iter().any(|hit| hit.page == page && hit.title == page.title() && hit.detail == lead),
                "{word:?} is a word of the lead of {} and does not find it: {:?}",
                page.title(),
                found.iter().map(|hit| hit.page.name()).collect::<Vec<_>>()
            );
        }
    }
    // A page that a row of its own was found on is not told a second time, and what no lead says finds nothing.
    assert!(page_leads::found_by_lead("colours", |page| page == Page::Appearance).iter().all(|hit| hit.page != Page::Appearance));
    assert!(page_leads::found_by_lead("zzzzqqxx", |_| false).is_empty());
}

#[test]
fn what_moved_to_his_is_near_his_and_what_was_kept_is_beyond_the_band_and_what_stays_is_within_it() {
    use rhythm::*;
    let near = |ours: f32, his: f32| (ours - his).abs() <= 0.05 * his;
    // Moved: the lead and the label, each against the measure (`measure.txt`: his number at our type), and the rooms with the 4 that the line
    // of the label keeps over its tall letters and under its baseline (read on our own picture by the same measure).
    assert!(near(LEAD_SIZE, 13.0), "the lead's size: {LEAD_SIZE}");
    assert!(near(LEAD_LINE, 23.6), "the lead's pitch: {LEAD_LINE}");
    assert!(near(LABEL_SIZE, 10.9), "the label's size: {LABEL_SIZE}");
    assert!(near(ROOM_OVER_LABEL + 4.0, 40.7), "the room over a label: {ROOM_OVER_LABEL}");
    // The room under a label is the step of the 4-point scale that is nearest to his 13.8 (8 and the 4 under the baseline: 12), within the band a number may move by.
    assert!((LABEL_TO_CARD + 4.0 - 13.8).abs() <= BAND * 13.8, "the room under a label: {LABEL_TO_CARD}");
    // Kept, beyond the band: moving one would lay a row out again.
    for one in KEPT {
        let far = (one.his - one.ours).abs() / one.ours;
        assert!(far > BAND, "{}: his {} against ours {} is {:.0} per cent: inside the band, so it moves to his", one.what, one.his, one.ours, far * 100.0);
        assert!(!one.why.is_empty(), "{}: a number that stays says why", one.what);
    }
    // Staying, within the band: the difference is less than the step between two sizes of the window's own ladder.
    for one in SAME {
        let far = (one.his - one.ours).abs() / one.ours;
        assert!(far <= BAND, "{}: his {} against ours {} is {:.0} per cent: outside the band", one.what, one.his, one.ours, far * 100.0);
    }
}

#[test]
fn three_rows_of_the_card_still_fit_the_card_at_560_points_with_the_lead_or_without_it() {
    for width in [560.0, 640.0, 700.0, 759.0, 760.0, 820.0, 1000.0, 1320.0] {
        for height in [560.0, 600.0, 700.0, 836.0] {
            let shape = card_shape(width, height);
            let head = if shape.lead { rhythm::head_with_lead(shape.head, rhythm::LEAD_LINES) } else { shape.head };
            let strip = if shape.narrow { rhythm::NARROW_STRIP } else { 0.0 };
            let room = rhythm::page_room(shape.card, strip, head);
            assert!(room >= rhythm::THREE_ROWS, "{width} x {height}: the page has {room} under its head and three rows want {}", rhythm::THREE_ROWS);
        }
    }
    // Where the card is wide the lowest ordinary window keeps its lead; where it is narrow and low the three rows win; the compact card has none.
    assert!(card_shape(1000.0, rhythm::LOWEST).lead, "a wide window 560 high has room for the lead and the three rows");
    assert!(!card_shape(560.0, rhythm::LOWEST).lead, "a narrow window 560 high gives the lead up for its rows");
    assert!(card_shape(700.0, 760.0).lead, "the narrow picture of General keeps its lead");
    assert!(!card_shape(700.0, 480.0).lead, "the compact card has no lead");
    // The head with no lead is what it always was.
    assert_eq!((card_shape(1000.0, 836.0).head, card_shape(700.0, 480.0).head), (56.0, 40.0));
    assert_eq!(rhythm::TITLE_ROW + 2.0 * 14.0, 56.0, "the title row and the room over and under it are the head of old");
}
