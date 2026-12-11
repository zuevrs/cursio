//! Settings, Terminal, `Font`: the family of the panes is ONE select of the monospace families the Mac lists, where a chip stood for each of them. The family that is set is ticked in its
//! list, the list is drawn only while it is open, and a choice of a row of it picks that family and nothing else.

use super::keyboard_page::touch;
use super::*;

#[gpui_kit::test]
fn the_families_are_the_rows_of_one_select_and_a_choice_of_a_row_picks_that_family(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Terminal, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let shut = drawn(cx, handle);
    assert!(shut.has("select-font-family"), "the family is a select: {:?}", shut.0.keys().filter(|name| name.contains("font")).collect::<Vec<_>>());
    assert!(!shut.0.keys().any(|name| name.starts_with("font-family-")), "the families are the rows of its list, and a list that is shut draws none");
    touch(cx, handle, &view, "select-font-family");
    let open = drawn(cx, handle);
    let set = format!("font-family-{}", crate::probe::slug(&Config::default().font.family, String::new));
    assert!(open.has(&set) && open.has("select-font-family-tick"), "the family that is set is a row of the list, and it is the one that is ticked");
    // A choice of another family: that family is the pick, and the file it writes sets the font of the panes to it.
    let other = open
        .0
        .iter()
        .filter(|(name, _)| name.starts_with("font-family-") && !name.ends_with("-lead") && **name != set)
        .min_by(|first, second| first.1.y.total_cmp(&second.1.y))
        .map(|(name, _)| name.clone())
        .expect("the list holds a family besides the one that is set");
    click(cx, handle, &other);
    let Some(Pick::FontFamily(family)) = picked.borrow().last().cloned() else { panic!("a press on {other} picks a family, and picked {:?}", picked.borrow().last()) };
    assert_eq!(format!("font-family-{}", crate::probe::slug(&family, String::new)), other, "the row is called by the family it picks");
    let written = crate::config_edit::apply("", &Pick::FontFamily(family.clone()).changes()).unwrap();
    assert_eq!(Config::parse(&written).unwrap().font.family, family, "{written}");
    assert_eq!(picked.borrow().len(), 1, "one pick for the choice: {:?}", picked.borrow());
}
