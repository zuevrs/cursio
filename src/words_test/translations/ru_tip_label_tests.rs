//! The label of a tooltip is one line of what a card keeps of a line (`TIP_LINE_CHARS`), and a card cuts what is longer at a word, with a `…`. A Russian row for a label that fits in English is often the
//! longer one, and was cut in the middle of what it says (`Нажмите ещё раз, чтобы отбросить…`, where `for good` was the point). This reads the code for the labels that it gives a control as its
//! tooltip and the table for the rows of them, and pins no word of the window: a row is as long as it needs to be, up to the line.

use super::*;
use crate::widgets::TIP_LINE_CHARS;

/// The calls that give a control its tooltip, by the name of the function that takes the label first.
const CALLS: [&str; 3] = ["tip(", "tip_for_icon(", "tip_hint("];

/// The texts that `source` gives as the label of a tooltip: a text written out in `tr!` as the first thing given to one of `CALLS`. A label that is made when it is drawn (`tr_f!`), one that a name
/// holds and a text with an escape in it are not here, and neither is the line under a label.
fn labels_of(source: &str) -> Vec<String> {
    let mut found = Vec::new();
    for call in CALLS {
        for (at, _) in source.match_indices(call) {
            // A function whose name only ends like the call (`gap_tip(`) is another one.
            if source[..at].chars().next_back().is_some_and(|before| before.is_alphanumeric() || before == '_') {
                continue;
            }
            let Some(opened) = source[at + call.len()..].trim_start().strip_prefix("tr!(\"") else { continue };
            let Some(end) = opened.find('"') else { continue };
            if !opened[..end].contains('\\') {
                found.push(opened[..end].to_string());
            }
        }
    }
    found
}

/// The labels of `labels` that fit a line in English and whose row in `table` does not: `(English, Russian)`, each label once.
fn cut_in_russian(table: &str, labels: &[String]) -> Vec<(String, String)> {
    let mut said: BTreeMap<String, String> = BTreeMap::new();
    for (_, row) in i18n::rows(table) {
        if let Row::Words { key, words } = row {
            said.insert(i18n::unescape(key), i18n::unescape(words));
        }
    }
    let once: BTreeSet<&String> = labels.iter().collect();
    once.into_iter()
        .filter_map(|english| {
            let russian = said.get(english)?;
            (english.chars().count() <= TIP_LINE_CHARS && russian.chars().count() > TIP_LINE_CHARS).then(|| (english.clone(), russian.clone()))
        })
        .collect()
}

#[test]
fn a_label_that_fits_a_line_in_english_and_not_in_russian_is_found_and_the_others_are_not() {
    let source = r#"
        .tooltip(widgets::tip(tr!("Close the tab"), None, None, theme))
        .tip(tr!("Say it all at once in a short line"), None)
        widgets::tip(
            tr!("Say it twice"),
            None, None, theme)
        gap_tip(tr!("Not a tooltip"))
        .tip_hint(tr!("A label with a hint"), Some(tr!("The hint is not a label")))
        .tip(tr!("These words are too many for the one line of a card"), None)
        .tip(tr_f!("Made {at}", at = 1))
        .tip(label)
    "#;
    let mut labels = labels_of(source);
    labels.sort();
    assert_eq!(
        labels,
        [
            "A label with a hint",
            "Close the tab",
            "Say it all at once in a short line",
            "Say it twice",
            "These words are too many for the one line of a card"
        ],
        "the first text of a call, over a line break too; no name that only ends like a call, no hint, no text made at the moment"
    );
    let table = "Close the tab\tЗакрыть вкладку\n\
        Say it all at once in a short line\tСказать всё сразу одной короткой строкой и ещё немного\n\
        Say it twice\tСкажите дважды\n\
        These words are too many for the one line of a card\tСлишком много слов для одной строки карточки, и русские длиннее\n";
    labels.push("A label with no row here".into());
    labels.push("Say it all at once in a short line".into());
    let found: Vec<String> = cut_in_russian(table, &labels).into_iter().map(|(english, _)| english).collect();
    assert_eq!(
        found,
        ["Say it all at once in a short line"],
        "a label that fits in English and is longer in Russian, once however often it is asked for; one that is cut in English too, or has no row, is not this rule's"
    );
}

#[test]
fn every_label_of_a_tooltip_that_fits_a_line_in_english_fits_it_in_russian_too() {
    let labels: Vec<String> = crate::testkit::sources::by_path()
        .iter()
        .filter(|(rel, _)| !is_test_file(rel) && !rel.ends_with("_test.rs"))
        .flat_map(|(_, text)| labels_of(text))
        .collect();
    assert!(labels.len() > 50, "the labels of the tooltips were read ({} of them)", labels.len());
    let cut = cut_in_russian(RU, &labels);
    assert!(
        cut.is_empty(),
        "A control's tooltip says its label on one line of {TIP_LINE_CHARS} letters, and a card cuts what is longer at a word with a `…`: these Russian rows are longer than that where the English text is not, so the \
         card shows them torn (give the row a shorter word that means the same):\n{}",
        cut.iter().map(|(english, russian)| format!("{english}\n   {russian} ({} letters)", russian.chars().count())).collect::<Vec<_>>().join("\n")
    );
}
