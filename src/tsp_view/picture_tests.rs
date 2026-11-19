//! The `image` node of a plugin's document (b2696): the size it is drawn at, and which files a window draws. A picture is a kind that the hello does not claim (omp has none), a node of it
//! is drawn only in a plugin's document and only from the host's own folder of checked pictures, and a picture that is not drawn leaves its words.

use super::*;

#[test]
fn an_image_node_is_a_shape_of_its_own_and_the_hello_does_not_claim_it() {
    assert_eq!(shape("image"), Shape::Image);
    assert!(!tsp::KINDS.contains(&"image"), "no program of a pane is told that this window draws pictures of nodes: omp's blobs are not read");
}

#[test]
fn a_picture_is_drawn_at_the_size_the_node_says_or_at_its_own_brought_down_to_a_side_of_two_hundred_and_forty() {
    // The size of the picture itself, when it is small.
    assert_eq!(fit_box(16, 8, None, None), (16.0, 8.0));
    assert_eq!(fit_box(240, 120, None, None), (240.0, 120.0));
    // Brought down on its longer side, in its own shape.
    assert_eq!(fit_box(480, 240, None, None), (240.0, 120.0));
    assert_eq!(fit_box(240, 480, None, None), (120.0, 240.0));
    assert_eq!(fit_box(2048, 2048, None, None), (240.0, 240.0));
    // A width or a height alone keeps the shape; both are as said.
    assert_eq!(fit_box(100, 50, Some(60.0), None), (60.0, 30.0));
    assert_eq!(fit_box(100, 50, None, Some(20.0)), (40.0, 20.0));
    assert_eq!(fit_box(100, 50, Some(60.0), Some(60.0)), (60.0, 60.0));
}

#[test]
fn a_size_that_is_no_size_or_is_enormous_is_held_to_what_a_pane_can_have() {
    let most = PICTURE_SIDE_MOST;
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.0, -5.0] {
        assert_eq!(fit_box(10, 10, Some(bad), None), (10.0, 10.0), "{bad}: as if it was not said");
        assert_eq!(fit_box(10, 10, None, Some(bad)), (10.0, 10.0), "{bad}: as if it was not said");
    }
    assert_eq!(fit_box(10, 10, Some(1.0e9), None), (most, most), "no side is more than the most");
    assert_eq!(fit_box(10, 10, Some(1.0e9), Some(1.0e9)), (most, most));
    assert_eq!(fit_box(1, 1000, Some(0.001), None), (1.0, most), "and none is less than a point");
    // A picture whose size was not told is one pixel, never a division by nothing.
    let (w, h) = fit_box(0, 0, Some(30.0), None);
    assert!(w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0);
}

#[test]
fn only_a_plugins_document_draws_a_file_and_only_one_of_the_hosts_own_folder() {
    let kept = crate::plugin_proto::picture::kept_dir().join("plugin-3-ab.png");
    let kept = kept.to_string_lossy().into_owned();
    assert_eq!(drawable(Some(&kept), true), Some(kept.as_str()));
    assert_eq!(drawable(Some(&kept), false), None, "a program in a pane draws none of them");
    for path in ["/etc/hosts", "/Users/someone/Pictures/a.png", "relative.png", "", "../plugin-pictures/x.png"] {
        assert_eq!(drawable(Some(path), true), None, "{path:?}");
    }
    assert_eq!(drawable(None, true), None);
}
