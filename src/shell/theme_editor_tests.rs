//! The sheet that edits a colour scheme, as the shell holds it (`build185_rex_theme_editor`, e1): Settings, Appearance asks for it and stays open beside it; the
//! window in front wears every colour that is typed whole and nothing else; Revert and closing put the window back in the look it wore and write nothing;
//! a look of the person's own is changed where it stands and a built-in one is copied. The shell is GPUI's test platform over a session that is closed.

use super::*;
use crate::config::{Config, State, ThemeChoice};
use crate::session::{Held, Session};
use crate::settings_ui::SettingsEvent;
use crate::theme::custom::edit::{TRYING_ID, Well};
use crate::theme::schemes;
use crate::theme_editor_ui::ThemeEditorView;
use alacritty_terminal::vte::ansi::Rgb;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};

struct Opened {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    shell: Entity<Shell>,
}

/// The window's shell, which starts in this look.
fn opened(cx: &mut TestAppContext, look: &'static crate::theme::Scheme) -> Opened {
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            cx.new(|cx| Shell::new(look, Config::default(), session, State::default(), true, window, cx))
        })
        .expect("a window")
    });
    Opened { _guard: guard, handle, shell }
}

fn nord() -> &'static crate::theme::Scheme {
    schemes::find("nord").expect("Nord is built in")
}

fn ask(cx: &mut TestAppContext, o: &Opened, what: impl FnOnce(&mut Shell, &mut Window, &mut Context<Shell>)) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| what(shell, window, cx))).expect("the window is open");
}

/// What the window in front wears: the id of its look and the colour of its panes.
fn worn(cx: &mut TestAppContext, o: &Opened) -> (&'static str, Rgb) {
    o.shell.read_with(cx, |shell, cx| {
        let theme = shell.local().read(cx).theme;
        (theme.scheme, theme.term.bg)
    })
}

fn the_sheet(cx: &mut TestAppContext, o: &Opened) -> Option<Entity<ThemeEditorView>> {
    o.shell.read_with(cx, |shell, _| shell.theme_editor.as_ref().map(|open| open.view.clone()))
}

fn typed(cx: &mut TestAppContext, o: &Opened, well: Well, text: &str) {
    let sheet = the_sheet(cx, o).expect("the sheet is open");
    o.handle.update(cx, |_, window, cx| sheet.update(cx, |sheet, cx| sheet.type_in(well, text, window, cx))).expect("the window is open");
}

fn said(cx: &mut TestAppContext, o: &Opened) -> String {
    o.shell.read_with(cx, |shell, cx| shell.describe_theme_editor(cx))
}

fn rgb(r: u8, g: u8, b: u8) -> Rgb {
    Rgb { r, g, b }
}

#[gpui_kit::test]
fn the_sheet_opens_on_the_look_in_use_and_the_window_is_not_changed_by_asking_for_it(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    let before = worn(cx, &o);
    assert_eq!(before.0, "nord");
    ask(cx, &o, |shell, window, cx| shell.open_theme_editor(false, window, cx));
    assert!(the_sheet(cx, &o).is_some());
    assert_eq!(worn(cx, &o), before, "the window wears what it wore");
    let said = said(cx, &o);
    assert!(said.contains("theme editor: open"), "{said}");
    // A built-in look is not changed where it stands: the sheet is a copy of it, with a name of its own.
    assert!(said.contains("mode: new"), "{said}");
    assert!(said.contains("name: My Nord"), "{said}");
    assert!(said.contains("changed: no"), "{said}");
    ask(cx, &o, |shell, window, cx| shell.open_theme_editor(true, window, cx));
    assert!(the_sheet(cx, &o).is_some(), "asked again, it is still the one sheet");
}

#[gpui_kit::test]
fn a_colour_typed_whole_is_worn_by_the_window_and_half_of_one_is_not(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    ask(cx, &o, |shell, window, cx| shell.open_theme_editor(false, window, cx));
    typed(cx, &o, Well::Background, "#102030");
    assert_eq!(worn(cx, &o), (TRYING_ID, rgb(0x10, 0x20, 0x30)), "the window wears the colour as it is typed, and is not any look of the list");
    typed(cx, &o, Well::Background, "#10203");
    assert_eq!(worn(cx, &o).1, rgb(0x10, 0x20, 0x30), "half a colour keeps the whole one before it");
    let said = said(cx, &o);
    assert!(said.contains("says: Write it as #rrggbb, six digits"), "and the sheet says why: {said}");
    typed(cx, &o, Well::Background, "#405060");
    assert_eq!(worn(cx, &o).1, rgb(0x40, 0x50, 0x60));
}

#[gpui_kit::test]
fn revert_puts_back_what_the_sheet_began_with_and_closing_puts_the_look_back_and_keeps_nothing(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    let before = worn(cx, &o);
    ask(cx, &o, |shell, window, cx| shell.open_theme_editor(false, window, cx));
    typed(cx, &o, Well::Background, "#102030");
    typed(cx, &o, Well::Accent, "#ff8040");
    assert_ne!(worn(cx, &o), before);
    let sheet = the_sheet(cx, &o).expect("the sheet is open");
    o.handle.update(cx, |_, window, cx| sheet.update(cx, |sheet, cx| sheet.press_revert(window, cx))).expect("the window is open");
    assert_eq!(worn(cx, &o).1, before.1, "Revert puts the window's colours back");
    assert!(said(cx, &o).contains("changed: no"));
    typed(cx, &o, Well::Background, "#102030");
    assert_ne!(worn(cx, &o).1, before.1);
    ask(cx, &o, |shell, window, cx| shell.close_theme_editor(window, cx));
    assert!(the_sheet(cx, &o).is_none(), "the sheet is gone");
    assert_eq!(worn(cx, &o), before, "the window is in the look it wore");
    let kept = o.shell.read_with(cx, |shell, cx| shell.local().read(cx).kept_look().id);
    assert_eq!(kept, "nord", "and what a save of the settings would write is the look it was");
}

#[gpui_kit::test]
fn the_sheet_is_put_away_by_the_close_it_sends_and_a_second_close_is_nothing(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    let before = worn(cx, &o);
    ask(cx, &o, |shell, window, cx| shell.open_theme_editor(true, window, cx));
    typed(cx, &o, Well::Text, "#ffffff");
    let sheet = the_sheet(cx, &o).expect("the sheet is open");
    o.handle.update(cx, |_, _, cx| sheet.update(cx, |_, cx| cx.emit(crate::theme_editor_ui::ThemeEditorEvent::Close))).expect("the window is open");
    assert!(the_sheet(cx, &o).is_none());
    assert_eq!(worn(cx, &o), before);
    ask(cx, &o, |shell, window, cx| shell.close_theme_editor(window, cx));
    assert_eq!(worn(cx, &o), before, "closed again, nothing moves");
}

// Changed with A1148c (the settings are a window of their own): the sheet is over the first window, which is the preview, and the settings window beside it has no need to go, so
// the old line "the settings are put away to let the window be seen" is now "the settings stay open".
#[gpui_kit::test]
fn settings_ask_for_the_sheet_and_stay_open_beside_it(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    ask(cx, &o, |shell, window, cx| shell.open_settings(window, cx));
    let settings = o.shell.read_with(cx, |shell, _| shell.settings_view()).expect("the settings are open");
    cx.update(|cx| settings.update(cx, |_, cx| cx.emit(SettingsEvent::EditLook { new: true })));
    assert!(o.shell.read_with(cx, |shell, _| shell.settings_view().is_some()), "the settings window stays open: the preview is the first window");
    assert!(said(cx, &o).contains("mode: new"));
}

#[gpui_kit::test]
fn a_look_the_pointer_is_on_in_the_settings_is_not_worn_while_the_sheet_previews_colours(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    ask(cx, &o, |shell, window, cx| shell.open_settings(window, cx));
    let settings = o.shell.read_with(cx, |shell, _| shell.settings_view()).expect("the settings are open");
    cx.update(|cx| settings.update(cx, |_, cx| cx.emit(SettingsEvent::EditLook { new: true })));
    let editing = worn(cx, &o);
    cx.update(|cx| settings.update(cx, |_, cx| cx.emit(SettingsEvent::TryLook(Some(ThemeChoice::Light)))));
    assert_eq!(worn(cx, &o), editing, "the window's colours are the sheet's while it is open");
    cx.update(|cx| settings.update(cx, |_, cx| cx.emit(SettingsEvent::TryLook(None))));
    assert_eq!(worn(cx, &o), editing, "and the pointer leaving the looks does not put them back from under it");
}

#[gpui_kit::test]
fn a_new_look_asked_from_the_strip_of_a_mode_starts_a_copy_of_cursios_own_look_of_that_mode_whatever_the_window_wears(cx: &mut TestAppContext) {
    // The window wears a dark look, and `+ New` of the Light strip is pressed: the copy is the light one, not a copy of what is worn.
    let o = opened(cx, nord());
    for mode in [crate::theme::Appearance::Light, crate::theme::Appearance::Dark] {
        ask(cx, &o, |shell, window, cx| shell.open_settings(window, cx));
        let settings = o.shell.read_with(cx, |shell, _| shell.settings_view()).expect("the settings are open");
        cx.update(|cx| settings.update(cx, |_, cx| cx.emit(SettingsEvent::NewLook(mode))));
        assert!(o.shell.read_with(cx, |shell, _| shell.settings_view().is_some()), "the settings window stays open: the preview is the first window");
        let said_new = said(cx, &o);
        let own = schemes::default_for(mode);
        assert!(said_new.contains("mode: new") && said_new.contains(&format!("name: My {}", own.name)), "{said_new}");
        ask(cx, &o, |shell, window, cx| shell.close_theme_editor(window, cx));
    }
}

#[gpui_kit::test]
fn a_look_of_the_persons_own_is_changed_where_it_stands(cx: &mut TestAppContext) {
    let dir = std::env::temp_dir().join(format!("cursio-theme-editor-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a folder");
    std::fs::write(dir.join("mine-test.toml"), "name = \"Mine Test\"\nextends = \"nord\"\naccent = \"#ff8040\"\n").expect("a file of a look");
    let own = crate::theme::custom::OwnList::begin();
    assert!(own.reload(&dir).is_empty(), "the file is a look");
    let mine = schemes::find("mine-test").expect("the look of the file");
    let o = opened(cx, mine);
    ask(cx, &o, |shell, window, cx| shell.open_theme_editor(false, window, cx));
    let said_in_place = said(cx, &o);
    assert!(said_in_place.contains("mode: edit"), "{said_in_place}");
    assert!(said_in_place.contains("name: Mine Test"), "{said_in_place}");
    assert!(said_in_place.contains("accent: #ff8040"), "{said_in_place}");
    ask(cx, &o, |shell, window, cx| shell.close_theme_editor(window, cx));
    // `New scheme` is a copy of it, whoever's it is.
    ask(cx, &o, |shell, window, cx| shell.open_theme_editor(true, window, cx));
    let said_new = said(cx, &o);
    assert!(said_new.contains("mode: new") && said_new.contains("name: My Mine Test"), "{said_new}");
    drop(o);
    drop(own);
    std::fs::remove_dir_all(&dir).ok();
}

#[gpui_kit::test]
fn a_pair_that_is_hard_to_read_is_told_and_worn_all_the_same(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    ask(cx, &o, |shell, window, cx| shell.open_theme_editor(false, window, cx));
    assert!(said(cx, &o).contains("hard to read: no"), "a look of the list says nothing: {}", said(cx, &o));
    // Nord's own background typed as the text: the words would be gone into the panes. It is told under the text's row, in words, and it is not
    // refused: the window wears it, and the sheet's one line says that some text is hard to read.
    typed(cx, &o, Well::Text, "#2e3440");
    let words = said(cx, &o);
    assert!(words.contains("hard to read: yes"), "{words}");
    assert!(words.contains("worry: Text is hard to read on this background"), "{words}");
    let (look, fg) = o.shell.read_with(cx, |shell, cx| {
        let theme = shell.local().read(cx).theme;
        (theme.scheme, theme.term.fg)
    });
    assert_eq!((look, fg), (TRYING_ID, rgb(0x2e, 0x34, 0x40)), "a hard pair is worn, never refused");
    // A readable colour in its place takes the words away again.
    typed(cx, &o, Well::Text, "#eceff4");
    let words = said(cx, &o);
    assert!(words.contains("hard to read: no") && !words.contains("worry:"), "{words}");
}

/// A theme of VS Code as the marketplace has them: a comment, a comma before a bracket, and keys that a look has no place for.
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
}
"##;

fn moonlit() -> crate::import::vscode::Reading {
    crate::import::vscode::read(MOONLIT, "moonlit").expect("a theme that reads")
}

#[gpui_kit::test]
fn a_theme_of_vs_code_is_worn_by_the_window_while_its_sheet_is_open_and_closing_it_puts_the_look_back(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    let before = worn(cx, &o);
    ask(cx, &o, |shell, window, cx| shell.open_theme_review(moonlit(), window, cx));
    assert!(the_sheet(cx, &o).is_some(), "the sheet is open over the window");
    assert_eq!(worn(cx, &o), (TRYING_ID, rgb(0x1f, 0x1f, 0x1f)), "the window wears the colours of the file before anything is kept");
    let words = said(cx, &o);
    assert!(words.contains("name: Moonlit") && words.contains("review: Colors read from the file: 4 of 21"), "{words}");
    // Not accepted: the sheet is put away, and the window is in the look it wore, which a save of the settings would still write.
    ask(cx, &o, |shell, window, cx| shell.close_theme_editor(window, cx));
    assert!(the_sheet(cx, &o).is_none());
    assert_eq!(worn(cx, &o), before, "the window is in the look it wore");
    let kept = o.shell.read_with(cx, |shell, cx| shell.local().read(cx).kept_look().id);
    assert_eq!(kept, "nord");
}

#[gpui_kit::test]
fn a_theme_of_vs_code_that_the_palette_read_is_shown_in_the_same_sheet_and_closing_it_keeps_nothing(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    let before = worn(cx, &o);
    assert!(the_sheet(cx, &o).is_none());
    // The window tells the shell, as `Import theme file...` of the palette does when it is given a theme of VS Code.
    cx.update(|cx| {
        let local = o.shell.read(cx).local();
        local.update(cx, |_, cx| cx.emit(WorkspaceEvent::ReviewLook(Box::new(moonlit()))));
    });
    assert!(the_sheet(cx, &o).is_some(), "the sheet is open over the window");
    assert_eq!(worn(cx, &o), (TRYING_ID, rgb(0x1f, 0x1f, 0x1f)), "the window wears the colours of the file before anything is kept");
    ask(cx, &o, |shell, window, cx| shell.close_theme_editor(window, cx));
    assert!(the_sheet(cx, &o).is_none(), "the sheet is put away");
    assert_eq!(worn(cx, &o), before, "and the window is in the look it wore");
    let kept = o.shell.read_with(cx, |shell, cx| shell.local().read(cx).kept_look().id);
    assert_eq!(kept, "nord", "with nothing kept");
}

#[gpui_kit::test]
fn a_theme_of_vs_code_does_not_take_the_place_of_a_sheet_that_is_open_and_the_settings_say_why(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    ask(cx, &o, |shell, window, cx| shell.open_settings(window, cx));
    ask(cx, &o, |shell, window, cx| shell.open_theme_editor(false, window, cx));
    typed(cx, &o, Well::Background, "#102030");
    let sheet = the_sheet(cx, &o).expect("the sheet is open");
    ask(cx, &o, |shell, window, cx| shell.open_theme_review(moonlit(), window, cx));
    assert_eq!(the_sheet(cx, &o).map(|open| open.entity_id()), Some(sheet.entity_id()), "the sheet that was open is the one still");
    assert!(said(cx, &o).contains("background: #102030"), "what was typed in it is still there: {}", said(cx, &o));
    assert_eq!(worn(cx, &o).1, rgb(0x10, 0x20, 0x30));
    let settings = o.shell.read_with(cx, |shell, _| shell.settings_view()).expect("the settings are open");
    let line = cx.update(|cx| settings.read(cx).describe(cx));
    assert!(line.contains("problem: Close the scheme editor to import a theme"), "the page says why nothing came of it: {line}");
}

#[gpui_kit::test]
fn the_system_turning_while_the_sheet_is_open_leaves_its_colours_on_the_window_and_is_taken_up_when_it_closes(cx: &mut TestAppContext) {
    use crate::theme::Appearance;
    // A window that follows the system and wears Cursio's own light look, as a Mac in the light does.
    let o = opened(cx, schemes::default_for(Appearance::Light));
    ask(cx, &o, |shell, window, cx| shell.open_theme_editor(true, window, cx));
    typed(cx, &o, Well::Background, "#d0e8ff");
    assert_eq!(worn(cx, &o), (TRYING_ID, rgb(0xd0, 0xe8, 0xff)));
    ask(cx, &o, |shell, window, cx| shell.system_look_is(Appearance::Dark, window, cx));
    assert_eq!(worn(cx, &o), (TRYING_ID, rgb(0xd0, 0xe8, 0xff)), "the colours are the sheet's while it is open: the system turning does not take them from under it");
    ask(cx, &o, |shell, window, cx| shell.close_theme_editor(window, cx));
    assert_eq!(worn(cx, &o).0, schemes::default_for(Appearance::Dark).id, "and the window is on the side that the system is on when the sheet is put away");
}

#[gpui_kit::test]
fn the_settings_taken_up_again_while_the_sheet_previews_colours_leave_the_colours_on_the_window(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    ask(cx, &o, |shell, window, cx| shell.open_theme_editor(false, window, cx));
    typed(cx, &o, Well::Background, "#102030");
    assert_eq!(worn(cx, &o), (TRYING_ID, rgb(0x10, 0x20, 0x30)));
    // Another window, or a hand, wrote a word of the file that dresses the window again, and the file is taken up while the sheet is open.
    let config = Config { text_contrast: crate::config::TextContrast::Higher, ..Config::default() };
    ask(cx, &o, |shell, window, cx| shell.apply_config(config, window, cx));
    assert_eq!(worn(cx, &o), (TRYING_ID, rgb(0x10, 0x20, 0x30)), "the colours are the sheet's: the file taken up does not put Cursio's own look in their place");
    // The next colour typed is worn as ever, and closing puts back the look that was worn, which a save of the settings would still write.
    typed(cx, &o, Well::Accent, "#ff8040");
    assert_eq!(worn(cx, &o), (TRYING_ID, rgb(0x10, 0x20, 0x30)));
    ask(cx, &o, |shell, window, cx| shell.close_theme_editor(window, cx));
    assert_eq!(worn(cx, &o).0, "nord", "the look that was worn is back");
    let kept = o.shell.read_with(cx, |shell, cx| shell.local().read(cx).kept_look().id);
    assert_eq!(kept, "nord");
}

/// The control of the one above: with no sheet open the same file taken up dresses the look that is worn, as it always did.
#[gpui_kit::test]
fn the_settings_taken_up_again_with_no_sheet_open_dress_the_look_that_is_worn(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    let config = Config { text_contrast: crate::config::TextContrast::Higher, ..Config::default() };
    ask(cx, &o, |shell, window, cx| shell.apply_config(config, window, cx));
    assert_eq!(worn(cx, &o), ("nord", nord().term.bg));
}

/// A theme of VS Code is brought in and looked at, a second look is pointed at in the settings beside the sheet, the file is taken up by another window, and the save is cancelled:
/// the window wears the colours of the file all along, and the look it wore is back at the end, as is the look that a save of the settings would write.
#[gpui_kit::test]
fn a_theme_of_vs_code_under_review_keeps_the_window_over_a_second_look_and_a_file_taken_up_and_a_cancelled_save_puts_the_look_back(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    let before = worn(cx, &o);
    ask(cx, &o, |shell, window, cx| shell.open_settings(window, cx));
    let settings = o.shell.read_with(cx, |shell, _| shell.settings_view()).expect("the settings are open");
    ask(cx, &o, |shell, window, cx| shell.open_theme_review(moonlit(), window, cx));
    let reviewing = (TRYING_ID, rgb(0x1f, 0x1f, 0x1f));
    assert_eq!(worn(cx, &o), reviewing, "the window wears the colours that the file gave");
    cx.update(|cx| settings.update(cx, |_, cx| cx.emit(SettingsEvent::TryLook(Some(ThemeChoice::Light)))));
    assert_eq!(worn(cx, &o), reviewing, "a second look that the pointer is on is not worn while the sheet is");
    let config = Config { text_contrast: crate::config::TextContrast::Higher, ..Config::default() };
    ask(cx, &o, |shell, window, cx| shell.apply_config(config, window, cx));
    assert_eq!(worn(cx, &o), reviewing, "nor does the file taken up put Cursio's own look in their place");
    cx.update(|cx| settings.update(cx, |_, cx| cx.emit(SettingsEvent::TryLook(None))));
    assert_eq!(worn(cx, &o), reviewing, "and the pointer leaving the looks does not put the first look back from under the sheet");
    ask(cx, &o, |shell, window, cx| shell.close_theme_editor(window, cx));
    assert!(the_sheet(cx, &o).is_none());
    assert_eq!(worn(cx, &o).0, before.0, "the save is cancelled: the window is in the look it wore");
    let kept = o.shell.read_with(cx, |shell, cx| shell.local().read(cx).kept_look().id);
    assert_eq!(kept, "nord", "which a save of the settings would still write");
}

/// A computer is reached as the shell does it (`far_tabs_tests`): its chip and its slot stand as they do while ssh is asked, and its connection, a session that is closed, comes in as
/// it does when ssh answers.
fn reach(cx: &mut TestAppContext, o: &Opened, name: &str) {
    let session = Session::connect(false).expect("test session");
    session.close();
    let held = Held::new(session);
    o.handle
        .update(cx, |_, window, cx| {
            o.shell.update(cx, |shell, cx| {
                shell.machines.update(cx, |machines, cx| {
                    machines.push(Chip { name: name.to_string().into(), host: Some(format!("{name}.example.org").into()), status: Status::Connecting, attention: 0 }, cx);
                });
                shell.list.push(Machine { name: name.to_string(), spec: None, slot: Slot::Connecting { _task: Task::ready(()) } });
                shell.connected(name, Ok(held), window, cx);
            });
        })
        .expect("the window is open");
    cx.run_until_parked();
}

/// What the window of the computer at `ix` of the list wears.
fn worn_at(cx: &mut TestAppContext, o: &Opened, ix: usize) -> &'static str {
    o.shell.read_with(cx, |shell, cx| match &shell.list[ix].slot {
        Slot::Ready { workspace, .. } => workspace.read(cx).theme.scheme,
        _ => panic!("computer {ix} is not open"),
    })
}

#[gpui_kit::test]
fn a_computer_that_is_reached_while_the_settings_try_a_look_is_made_in_the_look_that_is_kept(cx: &mut TestAppContext) {
    let light = schemes::default_for(crate::theme::Appearance::Light).id;
    let o = opened(cx, nord());
    ask(cx, &o, |shell, window, cx| shell.open_settings(window, cx));
    let settings = o.shell.read_with(cx, |shell, _| shell.settings_view()).expect("the settings are open");
    cx.update(|cx| settings.update(cx, |_, cx| cx.emit(SettingsEvent::TryLook(Some(ThemeChoice::Light)))));
    assert_eq!(worn(cx, &o).0, light, "the window of this computer wears the look that is tried");
    reach(cx, &o, "far-one");
    assert_eq!(worn_at(cx, &o, 1), "nord", "the computer that comes in while a look is tried is made in the look that is kept, not in one that it has no way back from");
    cx.update(|cx| settings.update(cx, |_, cx| cx.emit(SettingsEvent::TryLook(None))));
    assert_eq!(worn(cx, &o).0, "nord", "the pointer leaves the looks: this window is back in the look it wore");
    assert_eq!(worn_at(cx, &o, 1), "nord", "and the new one is where it was made");
}

/// The control of the one above: a computer that is reached with nothing tried is made in the look that is worn, as it always was.
#[gpui_kit::test]
fn a_computer_that_is_reached_with_nothing_tried_is_made_in_the_look_that_is_worn(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    reach(cx, &o, "far-one");
    assert_eq!(worn_at(cx, &o, 1), "nord");
}

#[gpui_kit::test]
fn a_look_that_the_settings_were_trying_when_the_sheet_opened_is_put_back_on_every_computer(cx: &mut TestAppContext) {
    let light = schemes::default_for(crate::theme::Appearance::Light).id;
    let o = opened(cx, nord());
    reach(cx, &o, "far-one");
    ask(cx, &o, |shell, window, cx| shell.open_settings(window, cx));
    let settings = o.shell.read_with(cx, |shell, _| shell.settings_view()).expect("the settings are open");
    // The keys of the settings try a look on every computer, and a key does not leave the looks as a pointer does: the look stays on until Escape.
    cx.update(|cx| settings.update(cx, |_, cx| cx.emit(SettingsEvent::TryLook(Some(ThemeChoice::Light)))));
    assert_eq!((worn(cx, &o).0, worn_at(cx, &o, 1)), (light, light), "every computer wears the look that is tried");
    cx.update(|cx| settings.update(cx, |_, cx| cx.emit(SettingsEvent::EditLook { new: true })));
    assert!(the_sheet(cx, &o).is_some());
    assert_eq!((worn(cx, &o).0, worn_at(cx, &o, 1)), ("nord", "nord"), "the sheet opens on the look the window keeps, and what was only tried is put back on every computer");
    // Escape in the settings, said while the sheet is open, is not heard by the windows (the colours of the sheet are not taken from under it), and nothing is left to put back.
    cx.update(|cx| settings.update(cx, |_, cx| cx.emit(SettingsEvent::TryLook(None))));
    ask(cx, &o, |shell, window, cx| shell.close_theme_editor(window, cx));
    assert_eq!((worn(cx, &o).0, worn_at(cx, &o, 1)), ("nord", "nord"), "no computer is left in a look that nobody chose");
}

/// What the open settings are drawn in: the id of the look.
fn settings_wear(cx: &mut TestAppContext, o: &Opened) -> &'static str {
    o.shell.read_with(cx, |shell, cx| shell.settings_view().expect("the settings are open").read(cx).wears())
}

/// What the open settings are told by a pointer or a key: they are on this look (`Some`), or on none.
fn settings_point(cx: &mut TestAppContext, o: &Opened, look: Option<ThemeChoice>) {
    let settings = o.shell.read_with(cx, |shell, _| shell.settings_view()).expect("the settings are open");
    cx.update(|cx| settings.update(cx, |_, cx| cx.emit(SettingsEvent::TryLook(look))));
}

/// A file is taken up while the sheet is open, and the sheet is put away without a save: the settings are not left in colours that were only tried.
#[gpui_kit::test]
fn the_settings_are_not_left_in_the_colours_of_the_sheet_when_a_file_is_taken_up_while_it_is_open_and_it_is_put_away(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    ask(cx, &o, |shell, window, cx| shell.open_settings(window, cx));
    ask(cx, &o, |shell, window, cx| shell.open_theme_editor(false, window, cx));
    typed(cx, &o, Well::Background, "#102030");
    // Another window, or a hand, wrote a word of the file while the sheet is open: the file is taken up.
    let config = Config { text_contrast: crate::config::TextContrast::Higher, ..Config::default() };
    ask(cx, &o, |shell, window, cx| shell.apply_config(config, window, cx));
    typed(cx, &o, Well::Background, "#304050");
    ask(cx, &o, |shell, window, cx| shell.close_theme_editor(window, cx));
    assert_eq!(worn(cx, &o).0, "nord", "the save is cancelled: the window is back in the look it wore");
    assert_eq!(settings_wear(cx, &o), "nord", "and the settings are not left in colours that were only tried");
}

/// The window that wears the colours of the sheet is the one that is put back, whichever colours of the sheet it was given.
#[gpui_kit::test]
fn the_settings_that_wear_the_colours_of_the_sheet_are_put_back_in_the_look_when_it_is_put_away(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    ask(cx, &o, |shell, window, cx| shell.open_settings(window, cx));
    ask(cx, &o, |shell, window, cx| shell.open_theme_editor(false, window, cx));
    typed(cx, &o, Well::Background, "#102030");
    let tried = o.shell.read_with(cx, |shell, cx| shell.local().read(cx).theme);
    let settings = o.shell.read_with(cx, |shell, _| shell.settings_view()).expect("the settings are open");
    cx.update(|cx| settings.update(cx, |settings, cx| settings.set_theme(tried, cx)));
    assert_eq!(settings_wear(cx, &o), TRYING_ID, "the settings were dressed in the colours of the sheet");
    typed(cx, &o, Well::Background, "#304050");
    ask(cx, &o, |shell, window, cx| shell.close_theme_editor(window, cx));
    assert_eq!(settings_wear(cx, &o), "nord", "and they are in the look that the window is back in, though the sheet's colours moved after they were given");
}

/// A window that wears another look than the colours of the sheet was dressed by something else, which a sheet that is put away does not know about: it is left as it is.
#[gpui_kit::test]
fn the_settings_that_wear_another_look_than_the_colours_of_the_sheet_are_left_as_they_are_when_it_is_put_away(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    ask(cx, &o, |shell, window, cx| shell.open_settings(window, cx));
    let at_rest = o.shell.read_with(cx, |shell, cx| shell.local().read(cx).theme);
    ask(cx, &o, |shell, window, cx| shell.open_theme_editor(false, window, cx));
    typed(cx, &o, Well::Background, "#102030");
    let settings = o.shell.read_with(cx, |shell, _| shell.settings_view()).expect("the settings are open");
    let another = crate::theme::Theme { scheme: "dracula", ..at_rest };
    cx.update(|cx| settings.update(cx, |settings, cx| settings.set_theme(another, cx)));
    ask(cx, &o, |shell, window, cx| shell.close_theme_editor(window, cx));
    assert_eq!(worn(cx, &o).0, "nord", "the window is back in the look it wore");
    assert_eq!(settings_wear(cx, &o), "dracula", "the settings that wore another look are not put in the window's from under it");
}

/// The control of the two above, with no sheet: a look that the pointer is on stays on the window and on the settings when the file is taken up, and goes back when the pointer leaves.
#[gpui_kit::test]
fn a_look_that_the_settings_are_on_stays_on_when_the_file_is_taken_up_and_goes_back_when_they_leave(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    ask(cx, &o, |shell, window, cx| shell.open_settings(window, cx));
    settings_point(cx, &o, Some(ThemeChoice::from_word("dracula")));
    assert_eq!((worn(cx, &o).0, settings_wear(cx, &o)), ("dracula", "dracula"));
    let config = Config { text_contrast: crate::config::TextContrast::Higher, ..Config::default() };
    ask(cx, &o, |shell, window, cx| shell.apply_config(config, window, cx));
    assert_eq!((worn(cx, &o).0, settings_wear(cx, &o)), ("dracula", "dracula"), "the file taken up does not end a look that the pointer is on");
    settings_point(cx, &o, None);
    assert_eq!((worn(cx, &o).0, settings_wear(cx, &o)), ("nord", "nord"), "and the pointer leaving puts back the look that was worn");
}

/// A frame is drawn, so that the window has the tree of what is on it: the place that the keyboard goes back to is looked for there.
fn draw(cx: &mut TestAppContext, o: &Opened) {
    cx.run_until_parked();
    cx.update_window(o.handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// Where the keyboard is.
fn focus_of(cx: &mut TestAppContext, o: &Opened) -> Option<gpui_kit::FocusHandle> {
    o.handle.update(cx, |_, window, cx| window.focused(cx)).expect("the window is open")
}

/// Mended to the new fact: this test took the window's own handle (`shell.focus`) for the place of a question and passed because a handle contains itself, while that handle is drawn only for a
/// machine that is not up, so a window that shows a Thread never holds anything under it and the keyboard never went back to a question. The place that a sheet gives the keyboard back to is
/// the card that asks, said by the Thread (`ask_keeps_place`); a place that is no card of a Thread is the pane's own.
#[gpui_kit::test]
fn closing_the_sheet_does_not_give_the_keyboard_to_the_window_s_own_handle(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    draw(cx, &o);
    let there = o.shell.read_with(cx, |shell, _| shell.focus.clone());
    o.handle.update(cx, |_, window, cx| window.focus(&there, cx)).expect("the window is open");
    draw(cx, &o);
    ask(cx, &o, |shell, window, cx| shell.open_theme_editor(false, window, cx));
    draw(cx, &o);
    assert_ne!(focus_of(cx, &o), Some(there.clone()), "the sheet has the keyboard while it is open");
    ask(cx, &o, |shell, window, cx| shell.close_theme_editor(window, cx));
    assert_ne!(focus_of(cx, &o), Some(there), "the window's own handle is no place for it: the pane that had it gets it");
}

#[gpui_kit::test]
fn closing_the_sheet_does_not_give_the_keyboard_to_a_place_that_the_window_no_longer_holds(cx: &mut TestAppContext) {
    let o = opened(cx, nord());
    draw(cx, &o);
    // A place that nothing in the window's tree holds: where the keyboard was when the sheet was opened, and is no more.
    let gone = cx.update(|cx| cx.focus_handle());
    o.handle.update(cx, |_, window, cx| window.focus(&gone, cx)).expect("the window is open");
    ask(cx, &o, |shell, window, cx| shell.open_theme_editor(false, window, cx));
    draw(cx, &o);
    ask(cx, &o, |shell, window, cx| shell.close_theme_editor(window, cx));
    assert_ne!(focus_of(cx, &o), Some(gone), "the keyboard is not given back to a place that is not in the window");
}
