//! A bitmap whose sides are more than a number of bytes can be is no picture and no crash: `Bitmap::to_bmp` multiplies the sides, four and the length of a row, and each product is
//! checked. The readers keep what they make within `MAX_EDGE` and `MAX_PIXELS`; this holds where a bitmap is made some other way.

use super::*;

#[test]
fn a_bitmap_whose_size_is_more_than_a_number_can_hold_is_no_picture_and_is_no_crash() {
    for (width, height) in [(u32::MAX, u32::MAX), (1 << 31, 1 << 31), (u32::MAX, 1), (1, u32::MAX), (1 << 30, 4), (0x4000_0001, 0x4000_0001), (1 << 16, 1 << 16)] {
        let bitmap = Bitmap { width, height, bgrx: Vec::new() };
        assert_eq!(bitmap.to_bmp(), None, "{width} x {height}");
    }
}
