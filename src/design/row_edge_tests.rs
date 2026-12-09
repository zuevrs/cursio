//! The edge a row of pills stands at (`RowEdge`): the bar at the foot is the bar along the top turned over, so the row is ONE drawing and the edge says only which way what it draws casts. These are the
//! rules of the turn and nothing of a size, a colour or a gap: the fall of each layer is reversed at the foot, the order and the number of the layers are kept, and a capsule drawn for the foot is the
//! capsule drawn for the top in everything but that fall.

use super::*;
use gpui_kit::StyleRefinement;

fn themes() -> Vec<(&'static str, Theme)> {
    schemes::all().iter().map(|scheme| (scheme.name, Theme::from_scheme(scheme))).collect()
}

/// What a part was told, to read it back.
fn told(mut part: Div) -> StyleRefinement {
    part.style().clone()
}

/// Layers with a fall that differs from one to the next, and one that falls up and one that does not fall: a turn that lost a layer, mixed their order or turned only some of them over would show.
fn layers() -> Vec<BoxShadow> {
    vec![cast(1.0, 3.0, 0.30), cast(10.0, 28.0, 0.44), cast(0.0, 4.0, 0.12), cast(-2.0, 5.0, 0.20)]
}

#[test]
fn along_the_top_a_row_casts_what_it_was_given_and_at_the_foot_the_fall_is_turned_over() {
    for shadow in layers() {
        assert_eq!(RowEdge::Top.cast(shadow.clone()), shadow, "along the top nothing is turned");
        assert_eq!(RowEdge::Foot.cast(shadow.clone()).offset.y, -shadow.offset.y, "at the foot the fall is the other way");
    }
}

#[test]
fn the_foot_moves_nothing_of_a_shadow_but_its_fall() {
    for shadow in layers() {
        let foot = RowEdge::Foot.cast(shadow.clone());
        assert_eq!(
            (foot.color, foot.blur_radius, foot.spread_radius, foot.inset, foot.offset.x),
            (shadow.color, shadow.blur_radius, shadow.spread_radius, shadow.inset, shadow.offset.x),
            "the colour, the blur, the spread and the side of the shadow are the row's own at either edge"
        );
    }
}

#[test]
fn the_layers_keep_their_number_and_their_order_at_either_edge() {
    let given = layers();
    assert_eq!(RowEdge::Top.cast_all(given.clone()), given, "along the top the layers are as they were given");
    let foot = RowEdge::Foot.cast_all(given.clone());
    assert_eq!(foot.len(), given.len(), "no layer is lost or added at the foot");
    for (at, (turned, was)) in foot.iter().zip(&given).enumerate() {
        assert_eq!((turned.blur_radius, turned.color), (was.blur_radius, was.color), "layer {at} is in its place");
        assert_eq!(turned.offset.y, -was.offset.y, "layer {at} falls the other way");
    }
}

#[test]
fn a_row_turned_over_twice_casts_as_it_did() {
    for shadow in layers() {
        assert_eq!(RowEdge::Foot.cast(RowEdge::Foot.cast(shadow.clone())), shadow);
    }
}

#[test]
fn a_bar_is_at_the_foot_edge_only_where_it_stands_at_the_foot() {
    assert_eq!(RowEdge::of(false), RowEdge::Top);
    assert_eq!(RowEdge::of(true), RowEdge::Foot);
}

#[test]
fn a_capsule_is_one_drawing_at_both_edges_and_only_its_shadow_falls_the_other_way() {
    for (name, theme) in themes() {
        let (top, foot) = (told(div().plate_at(&theme, RowEdge::Top)), told(div().plate_at(&theme, RowEdge::Foot)));
        let (top_shadow, foot_shadow) = (top.box_shadow.clone().unwrap_or_default(), foot.box_shadow.clone().unwrap_or_default());
        assert!(!top_shadow.is_empty(), "{name}: a capsule casts a shadow");
        assert_eq!(foot_shadow, RowEdge::Foot.cast_all(top_shadow), "{name}: the foot's capsule casts the top's shadow turned over");
        let without = |style: StyleRefinement| format!("{:?}", StyleRefinement { box_shadow: None, ..style });
        assert_eq!(without(top), without(foot), "{name}: the fill, the rim and the shape of the capsule are the same at both edges");
        assert_eq!(told(div().plate(&theme)).box_shadow, told(div().plate_at(&theme, RowEdge::Top)).box_shadow, "{name}: a plate with no edge named stands along the top");
    }
}

#[test]
fn the_pill_of_a_chosen_tab_is_one_drawing_at_both_edges_and_only_its_lift_falls_the_other_way() {
    for (name, theme) in themes() {
        let (top, foot) = (told(div().picked_pill_at(&theme, RowEdge::Top)), told(div().picked_pill_at(&theme, RowEdge::Foot)));
        let (top_shadow, foot_shadow) = (top.box_shadow.clone().unwrap_or_default(), foot.box_shadow.clone().unwrap_or_default());
        assert_eq!(foot_shadow, RowEdge::Foot.cast_all(top_shadow), "{name}: the chosen tab at the foot is lifted toward the panes, the way the top's is");
        let without = |style: StyleRefinement| format!("{:?}", StyleRefinement { box_shadow: None, ..style });
        assert_eq!(without(top), without(foot), "{name}: the fill and the shape of the pill are the same at both edges");
        assert_eq!(told(div().picked_pill(&theme)).box_shadow, told(div().picked_pill_at(&theme, RowEdge::Top)).box_shadow, "{name}: a pill with no edge named stands along the top");
    }
}
