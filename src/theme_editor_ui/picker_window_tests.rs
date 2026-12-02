//! The picker of a colour in the sheet (b3356): a swatch that is pressed opens a plane and two bars under its row, a press or a pull on them makes the colour of the
//! point under the pointer, and a swatch of the terminal carried onto another changes places with it. The pointer is moved with the button down, as a hand does it,
//! so what is tried is the kit's own drag. What colour a point makes is the business of `theme/custom/pick.rs` (its tests); here is what the window does with it, and
//! the colours are read from what the sheet says of itself, as a script reads them.

use super::window_tests::{Sheet, ask, draw, heard, nord, press, says, sheet_over};
use super::*;
use alacritty_terminal::vte::ansi::Rgb;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{InputEvent as _, TestAppContext};

pub(super) const PLANE: &str = "theme-editor-picker-plane";
const LIGHTNESS: &str = "theme-editor-picker-lightness";
const CHROMA: &str = "theme-editor-picker-chroma";

/// The window made tall, so that the body of the sheet shows the picker whole wherever it stands.
pub(super) fn roomy(cx: &mut TestAppContext, sheet: &Sheet) {
    cx.update_window(sheet.handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(900.0), px(1300.0)));
        window.bounds_changed(cx);
    })
    .expect("the window is open");
    draw(cx, sheet);
}

fn at(x: f32, y: f32) -> gpui_kit::Point<gpui_kit::Pixels> {
    gpui_kit::point(px(x), px(y))
}

fn down(cx: &mut TestAppContext, sheet: &Sheet, (x, y): (f32, f32)) {
    cx.update_window(sheet.handle, |_, window, cx| {
        let event = gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position: at(x, y), modifiers: Default::default(), click_count: 1, first_mouse: false };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The pointer goes to the place, with the button down.
fn glide(cx: &mut TestAppContext, sheet: &Sheet, (x, y): (f32, f32)) {
    cx.update_window(sheet.handle, |_, window, cx| {
        let event = gpui_kit::MouseMoveEvent { position: at(x, y), pressed_button: Some(gpui_kit::MouseButton::Left), modifiers: Default::default() };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The pointer goes to the place, with no button down.
fn wander(cx: &mut TestAppContext, sheet: &Sheet, (x, y): (f32, f32)) {
    cx.update_window(sheet.handle, |_, window, cx| {
        let event = gpui_kit::MouseMoveEvent { position: at(x, y), pressed_button: None, modifiers: Default::default() };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The button is let go where the pointer is.
fn release(cx: &mut TestAppContext, sheet: &Sheet, (x, y): (f32, f32)) {
    cx.update_window(sheet.handle, |_, window, cx| {
        let event = gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position: at(x, y), modifiers: Default::default(), click_count: 1 };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// A press and a let-go at one place.
pub(super) fn tap(cx: &mut TestAppContext, sheet: &Sheet, place: (f32, f32)) {
    down(cx, sheet, place);
    release(cx, sheet, place);
}

/// The place, in the points of the window, that is `fx` of the way across the named part as it was drawn and `fy` of the way down it.
pub(super) fn place(name: &str, fx: f32, fy: f32) -> (f32, f32) {
    let (x, y, width, height, ..) = probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is drawn"));
    (x + fx * width, y + fy * height)
}

/// The colour that the sheet says a colour wears, as a script reads it from the dump: `accent` for a well, `ansi green` for a colour of the terminal.
fn colour(cx: &mut TestAppContext, sheet: &Sheet, name: &str) -> Rgb {
    let said = says(cx, sheet);
    let line = said.lines().find_map(|line| line.strip_prefix(format!("  {name}: ").as_str())).unwrap_or_else(|| panic!("{name} is in\n{said}"));
    let worn = line.split("(worn ").nth(1).and_then(|rest| rest.strip_suffix(')')).unwrap_or_else(|| panic!("{line} says what it wears"));
    edit::read_hex(worn).unwrap_or_else(|| panic!("{worn} is a colour"))
}

/// How light a colour is, near enough to tell a lighter from a darker one.
fn brightness(colour: Rgb) -> f32 {
    0.2126 * f32::from(colour.r) + 0.7152 * f32::from(colour.g) + 0.0722 * f32::from(colour.b)
}

/// A sheet over Nord, tall, with the swatch of this colour pressed.
fn picking(cx: &mut TestAppContext, swatch: &str) -> Sheet {
    let sheet = sheet_over(cx, nord(), false);
    roomy(cx, &sheet);
    press(cx, &sheet, swatch);
    draw(cx, &sheet);
    sheet
}

#[gpui_kit::test]
fn a_swatch_that_is_pressed_opens_the_picker_under_its_row_and_pressed_again_puts_it_away(cx: &mut TestAppContext) {
    let sheet = sheet_over(cx, nord(), false);
    roomy(cx, &sheet);
    assert!(probe::drawn_of(PLANE).is_none(), "no colour is picked, so there is no picker");
    press(cx, &sheet, "theme-editor-accent-swatch");
    draw(cx, &sheet);
    let drawn = |name: &str| probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is drawn"));
    let (plane, lightness, chroma) = (drawn(PLANE), drawn(LIGHTNESS), drawn(CHROMA));
    let (row, next) = (drawn("theme-editor-accent-hex"), drawn("theme-editor-cursor-hex"));
    assert!(plane.1 > row.1 && plane.1 + plane.3 <= next.1, "the plane is under the row of the accent and over the row of the cursor: {plane:?}, {row:?}, {next:?}");
    assert!(lightness.0 >= plane.0 + plane.2 && chroma.0 >= plane.0 + plane.2, "the bars are beside the plane: {lightness:?}, {chroma:?}");
    assert!(lightness.1 < chroma.1, "Lightness is over Chroma");
    assert!(says(cx, &sheet).contains("picked: accent"), "{}", says(cx, &sheet));
    // Another colour takes the picker: there is one at a time.
    press(cx, &sheet, "theme-editor-text-swatch");
    draw(cx, &sheet);
    assert!(drawn(PLANE).1 < plane.1, "the picker went up to the row of the text");
    // A colour of the terminal has it under its own field.
    press(cx, &sheet, "theme-editor-ansi-red");
    draw(cx, &sheet);
    assert!(drawn(PLANE).1 > drawn("theme-editor-ansi-hex").1, "it is under the field of the colour of the terminal");
    // Pressed again, it is put away.
    press(cx, &sheet, "theme-editor-ansi-red");
    draw(cx, &sheet);
    assert!([PLANE, LIGHTNESS, CHROMA].iter().all(|name| probe::drawn_of(name).is_none()), "the picker went with the colour");
}

#[gpui_kit::test]
fn a_press_on_the_plane_makes_a_colour_of_the_point_and_the_field_says_it_and_the_window_is_asked_to_wear_it(cx: &mut TestAppContext) {
    let sheet = picking(cx, "theme-editor-accent-swatch");
    let (start, text) = (colour(cx, &sheet, "accent"), colour(cx, &sheet, "text"));
    let before = heard(&sheet).len();
    tap(cx, &sheet, place(PLANE, 0.82, 0.35));
    let made = colour(cx, &sheet, "accent");
    assert_ne!(made, start, "the colour of the point is not the colour that was there");
    let (said, hex) = (says(cx, &sheet), edit::hex(made));
    assert!(said.contains(&format!("  accent: {hex} (worn {hex})")), "the field says what was picked: {said}");
    assert!(said.contains("changed: yes"), "{said}");
    assert!(heard(&sheet)[before..].iter().any(|each| each == "preview"), "the window is asked to wear it: {:?}", heard(&sheet));
    assert_eq!(colour(cx, &sheet, "text"), text, "the other colours are as they were");
    // Another place makes another colour, and the first place again makes the first colour again: a place has the one colour.
    tap(cx, &sheet, place(PLANE, 0.2, 0.7));
    let other = colour(cx, &sheet, "accent");
    assert_ne!(other, made, "another place, another colour");
    tap(cx, &sheet, place(PLANE, 0.82, 0.35));
    assert_eq!(colour(cx, &sheet, "accent"), made, "a place has one colour");
}

#[gpui_kit::test]
fn a_pull_across_the_plane_follows_the_pointer_and_a_pointer_that_goes_on_after_the_button_is_let_go_changes_nothing(cx: &mut TestAppContext) {
    let sheet = picking(cx, "theme-editor-accent-swatch");
    let (first, middle, last) = (place(PLANE, 0.3, 0.3), place(PLANE, 0.45, 0.4), place(PLANE, 0.68, 0.62));
    down(cx, &sheet, first);
    // The pull begins a little way from where it was pressed, and goes on.
    glide(cx, &sheet, (first.0 + 6.0, first.1 + 6.0));
    glide(cx, &sheet, middle);
    let on_the_way = colour(cx, &sheet, "accent");
    glide(cx, &sheet, last);
    release(cx, &sheet, last);
    let made = colour(cx, &sheet, "accent");
    assert_ne!(made, on_the_way, "the colour went on with the pointer");
    // What the pull left is what a press at the place where it ended makes, and what it was on the way is what a press there makes.
    tap(cx, &sheet, middle);
    assert_eq!(colour(cx, &sheet, "accent"), on_the_way, "the colour on the way was the pointer's");
    tap(cx, &sheet, last);
    assert_eq!(colour(cx, &sheet, "accent"), made, "the colour that the pull left was the pointer's");
    // The button is up: the pointer has nothing to say.
    wander(cx, &sheet, place(PLANE, 0.1, 0.9));
    assert_eq!(colour(cx, &sheet, "accent"), made, "the button is up: the pointer has nothing to say");
}

#[gpui_kit::test]
fn each_bar_changes_its_own_of_the_colour_and_a_grey_keeps_the_hue_it_had_and_a_typed_colour_is_read_as_it_is(cx: &mut TestAppContext) {
    let sheet = picking(cx, "theme-editor-accent-swatch");
    let began = colour(cx, &sheet, "accent");
    assert!(began.r < began.g && began.r < began.b, "the premise: Nord's accent is a blue-green, with the least of red: {began:?}");
    tap(cx, &sheet, place(LIGHTNESS, 0.95, 0.5));
    assert!(brightness(colour(cx, &sheet, "accent")) > brightness(began), "the right of the bar is lighter than the colour was");
    tap(cx, &sheet, place(LIGHTNESS, 0.05, 0.5));
    assert!(brightness(colour(cx, &sheet, "accent")) < brightness(began), "the left of the bar is darker");
    // No chroma at all is a grey; some again is the colour of the hue it had.
    tap(cx, &sheet, place(LIGHTNESS, 0.6, 0.5));
    tap(cx, &sheet, place(CHROMA, 0.0, 0.5));
    let grey = colour(cx, &sheet, "accent");
    assert!(grey.r.abs_diff(grey.g) <= 1 && grey.g.abs_diff(grey.b) <= 1, "{grey:?}");
    tap(cx, &sheet, place(CHROMA, 0.4, 0.5));
    let again = colour(cx, &sheet, "accent");
    assert!(again.r < again.g && again.r < again.b, "{again:?} is blue-green again, as {began:?} was");
    // A colour that is typed in its field is the picker's as it is, and the bars go on from it.
    ask(cx, &sheet, |view, window, cx| view.type_in(Well::Accent, "#ff0000", window, cx));
    draw(cx, &sheet);
    tap(cx, &sheet, place(LIGHTNESS, 0.5, 0.5));
    let pulled = colour(cx, &sheet, "accent");
    assert!(pulled.r > pulled.g && pulled.r > pulled.b, "still red in hue: {pulled:?}");
}

#[gpui_kit::test]
fn a_colour_of_the_terminal_is_picked_the_same_way_with_the_field_under_the_rows_saying_it_and_the_others_staying(cx: &mut TestAppContext) {
    let sheet = picking(cx, "theme-editor-ansi-green");
    let began = colour(cx, &sheet, "ansi green");
    tap(cx, &sheet, place(PLANE, 0.2, 0.7));
    let made = colour(cx, &sheet, "ansi green");
    assert_ne!(made, began, "the colour of the point is not the colour that was there");
    let (said, hex) = (says(cx, &sheet), edit::hex(made));
    assert!(said.contains(&format!("  ansi green: {hex} (worn {hex})")), "the field under the rows says what was picked: {said}");
    assert!(said.contains("picked: green"), "{said}");
    for (number, word) in [(1, "ansi red"), (12, "ansi bright_blue")] {
        assert_eq!(colour(cx, &sheet, word), nord().term.ansi[number], "{word} is as it was");
    }
    assert_eq!(colour(cx, &sheet, "accent"), edit::Tokens::of(nord()).get(Well::Accent), "the colours of the look are as they were");
}

#[gpui_kit::test]
fn the_lightness_bar_on_the_background_turns_a_dark_look_light_and_back_and_the_sheet_says_so(cx: &mut TestAppContext) {
    let sheet = picking(cx, "theme-editor-background-swatch");
    assert!(says(cx, &sheet).contains("family: dark"), "Nord is a dark look: {}", says(cx, &sheet));
    let before = heard(&sheet).len();
    tap(cx, &sheet, place(LIGHTNESS, 0.95, 0.5));
    assert!(says(cx, &sheet).contains("family: light"), "{}", says(cx, &sheet));
    assert!(heard(&sheet)[before..].iter().any(|each| each == "preview"), "{:?}", heard(&sheet));
    tap(cx, &sheet, place(LIGHTNESS, 0.05, 0.5));
    assert!(says(cx, &sheet).contains("family: dark"), "{}", says(cx, &sheet));
}

#[gpui_kit::test]
fn a_swatch_of_the_terminal_carried_onto_another_changes_places_with_it_and_revert_puts_them_back(cx: &mut TestAppContext) {
    let sheet = sheet_over(cx, nord(), false);
    roomy(cx, &sheet);
    let (red, blue) = (nord().term.ansi[1], nord().term.ansi[12]);
    assert_ne!(red, blue, "the premise: two colours to change places");
    let from = probe::centre("theme-editor-ansi-red").expect("red is drawn");
    let onto = probe::centre("theme-editor-ansi-bright_blue").expect("bright blue is drawn");
    let before = heard(&sheet).len();
    down(cx, &sheet, from);
    glide(cx, &sheet, (from.0 + 6.0, from.1 + 6.0));
    glide(cx, &sheet, (from.0 + 8.0, from.1 + 8.0));
    glide(cx, &sheet, onto);
    assert!(probe::drawn_of("theme-editor-ansi-ghost").is_some(), "the colour that is carried follows the pointer");
    release(cx, &sheet, onto);
    assert_eq!(colour(cx, &sheet, "ansi red"), blue, "red has what bright blue had");
    assert_eq!(colour(cx, &sheet, "ansi bright_blue"), red, "bright blue has what red had");
    assert_eq!(colour(cx, &sheet, "ansi green"), nord().term.ansi[2], "the others are as they were");
    assert!(says(cx, &sheet).contains("changed: yes"));
    assert!(heard(&sheet)[before..].iter().any(|each| each == "preview"), "the window is asked to wear it: {:?}", heard(&sheet));
    draw(cx, &sheet);
    assert!(probe::drawn_of("theme-editor-ansi-ghost").is_none(), "nothing is carried now");
    press(cx, &sheet, "theme-editor-revert");
    assert_eq!((colour(cx, &sheet, "ansi red"), colour(cx, &sheet, "ansi bright_blue")), (red, blue), "Revert puts them back");
}

#[gpui_kit::test]
fn a_swatch_carried_and_let_go_where_it_was_taken_changes_nothing(cx: &mut TestAppContext) {
    let sheet = sheet_over(cx, nord(), false);
    roomy(cx, &sheet);
    let from = probe::centre("theme-editor-ansi-green").expect("green is drawn");
    down(cx, &sheet, from);
    glide(cx, &sheet, (from.0 + 6.0, from.1 + 6.0));
    glide(cx, &sheet, from);
    release(cx, &sheet, from);
    assert_eq!(colour(cx, &sheet, "ansi green"), nord().term.ansi[2]);
    assert!(says(cx, &sheet).contains("changed: no"), "{}", says(cx, &sheet));
}
