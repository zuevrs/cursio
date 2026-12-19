//! The row `Import theme` takes a theme file of VS Code (`.json` or `.jsonc`) as a theme to be looked at first: its colours are handed to the window (`SettingsEvent::ReviewLook`) and nothing is
//! written, picked or worn from the page. A file that is no theme says why on the page and hands nothing over, and an answer of the file panel for a press that is no longer the last is not read
//! (`import_asked`): only the file that the last press asked for is.

use super::cursor_rows::into_view;
use super::*;
use crate::theme::custom::OwnList;

/// A theme as the marketplace has them: a comment, a comma before a bracket, and keys that a look has no place for.
const MOONLIT: &str = r##"
// A dark theme of the VS Code kind.
{
    "name": "Moonlit",
    "type": "dark",
    "colors": {
        "editor.background": "#1f1f1f",
        "editor.foreground": "#cccccc",
        "textLink.foreground": "#4daafc",
        "terminal.ansiRed": "#f14c4c",
        "activityBar.background": "#181818",
    },
    "tokenColors": [ { "scope": "comment", "settings": { "foreground": "#6a9955" } } ],
}
"##;

/// A Ghostty theme with the sixteen colours of the palette and the three of the text.
fn ghostty() -> String {
    let mut text = String::new();
    for at in 0..16 {
        text.push_str(&format!("palette = {at}=#{:02x}{:02x}{:02x}\n", 16 + at * 12, 32 + at * 9, 48 + at * 6));
    }
    text.push_str("background = #2e3440\nforeground = #d8dee9\ncursor-color = #d8dee9\n");
    text
}

/// A folder of looks of this test's own, empty, that the window reads and writes in place of the Mac's, and a folder beside it for the files that a person has.
fn folders(name: &str) -> (std::path::PathBuf, std::path::PathBuf, OwnList) {
    let files = crate::testkit::import::tests_folder(name);
    let looks = files.join("looks");
    std::fs::create_dir_all(&looks).unwrap();
    let own = OwnList::begin();
    assert!(own.reload(&looks).is_empty(), "an empty folder has no mistake");
    (files, looks, own)
}

/// What the window was handed to look at: the name of the look and how many of the twenty-one colours the file gave.
type Reviewed = Rc<RefCell<Vec<(String, usize)>>>;

fn listen_for_reviews(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (Reviewed, gpui_kit::Subscription) {
    let handed = Reviewed::default();
    let heard = handed.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &SettingsEvent, _| {
            if let SettingsEvent::ReviewLook(reading) = event {
                heard.borrow_mut().push((reading.look.name.clone(), reading.report.taken.len()));
            }
        })
    });
    (handed, listening)
}

fn choose(cx: &mut TestAppContext, view: &Entity<SettingsView>, path: &std::path::Path) {
    cx.update(|cx| view.update(cx, |view, cx| view.theme_file_chosen(path, cx)));
}

#[gpui_kit::test]
fn a_theme_of_vs_code_is_handed_over_to_be_looked_at_and_nothing_is_written_or_picked(cx: &mut TestAppContext) {
    let (files, looks, _own) = folders("theme-import-vscode");
    let (_guard, _handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let (handed, _reviewing) = listen_for_reviews(cx, &view);
    let path = files.join("moonlit.jsonc");
    std::fs::write(&path, MOONLIT).unwrap();
    choose(cx, &view, &path);
    assert_eq!(*handed.borrow(), [("Moonlit".to_string(), 4)], "the window is handed the look and what the file gave: a background, a text colour, a link and a red of the palette");
    assert!(picked.borrow().is_empty(), "nothing is picked: the look is only looked at");
    assert_eq!(std::fs::read_dir(&looks).unwrap().count(), 0, "and nothing is written until it is saved in the sheet");
    assert!(schemes::find("imported-vscode-moonlit").is_none(), "the list of looks does not have it");
    assert!(!said(cx, &view).contains("problem:"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn a_file_of_vs_code_that_has_no_colours_or_is_cut_short_says_why_and_hands_nothing_over(cx: &mut TestAppContext) {
    let (files, looks, _own) = folders("theme-import-vscode-refused");
    let (_guard, _handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (handed, _reviewing) = listen_for_reviews(cx, &view);
    for (name, text) in [("plain.json", "{ \"name\": \"Plain\", \"colors\": {} }"), ("cut.jsonc", "{ \"name\": \"Cut\", \"colors\": { \"editor.background\": \"#101010\"")] {
        let path = files.join(name);
        std::fs::write(&path, text).unwrap();
        choose(cx, &view, &path);
        let line = said(cx, &view);
        assert!(line.contains("problem: ") && line.contains(name), "the page says there is a problem and names the file {name}: {line}");
    }
    assert!(handed.borrow().is_empty(), "nothing is handed over: {:?}", handed.borrow());
    assert_eq!(std::fs::read_dir(&looks).unwrap().count(), 0, "and nothing is written");
}

/// The sister of what a Ghostty file does after a refused one (`a_file_that_is_no_theme_says_why_on_the_page_and_a_good_one_after_it_takes_the_line_away`): a theme that is handed over to be
/// looked at is a good file too, and the line that said why the one before it was refused is not left standing over it.
#[gpui_kit::test]
fn a_theme_of_vs_code_that_is_handed_over_takes_away_the_line_of_a_file_that_was_refused_before(cx: &mut TestAppContext) {
    let (files, _looks, _own) = folders("theme-import-vscode-recovery");
    let (_guard, _handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (handed, _reviewing) = listen_for_reviews(cx, &view);
    let plain = files.join("plain.json");
    std::fs::write(&plain, "{ \"name\": \"Plain\", \"colors\": {} }").unwrap();
    choose(cx, &view, &plain);
    assert!(said(cx, &view).contains("problem: "), "the file that is no theme is said on the page: {}", said(cx, &view));
    let moonlit = files.join("moonlit.jsonc");
    std::fs::write(&moonlit, MOONLIT).unwrap();
    choose(cx, &view, &moonlit);
    assert_eq!(*handed.borrow(), [("Moonlit".to_string(), 4)], "the next file is read and handed over");
    assert!(!said(cx, &view).contains("problem:"), "and the line of the file before it is gone: {}", said(cx, &view));
}

#[gpui_kit::test]
fn a_ghostty_file_is_still_kept_and_picked_at_once_and_not_looked_at_first(cx: &mut TestAppContext) {
    let (files, looks, _own) = folders("theme-import-ghostty-still");
    let (_guard, _handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let (handed, _reviewing) = listen_for_reviews(cx, &view);
    let path = files.join("Nord");
    std::fs::write(&path, ghostty()).unwrap();
    choose(cx, &view, &path);
    assert_eq!(*picked.borrow(), [Pick::Theme(ThemeChoice::Scheme("imported-ghostty-nord"))]);
    assert!(looks.join("imported-ghostty-nord.toml").is_file());
    assert!(handed.borrow().is_empty(), "a Ghostty or iTerm theme is not a review");
}

#[gpui_kit::test]
fn an_answer_of_the_file_panel_for_an_earlier_press_is_not_read_and_the_last_press_is(cx: &mut TestAppContext) {
    let (files, looks, _own) = folders("theme-import-stale");
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    into_view(cx, handle, &view, "import-theme");
    // The button is pressed twice: the first panel is asked for again before it answers.
    click(cx, handle, "import-theme");
    click(cx, handle, "import-theme");
    let (stale, fresh) = (files.join("Stale"), files.join("Fresh"));
    std::fs::write(&stale, ghostty()).unwrap();
    std::fs::write(&fresh, ghostty()).unwrap();
    cx.simulate_path_prompt_response(|_| Some(vec![stale.clone()]));
    cx.run_until_parked();
    assert!(picked.borrow().is_empty(), "the answer of the first panel comes after the second was asked for and is not taken up: {:?}", picked.borrow());
    assert!(!looks.join("imported-ghostty-stale.toml").exists(), "and its file was not read");
    cx.simulate_path_prompt_response(|_| Some(vec![fresh.clone()]));
    cx.run_until_parked();
    assert_eq!(*picked.borrow(), [Pick::Theme(ThemeChoice::Scheme("imported-ghostty-fresh"))], "the answer for the last press is");
}
