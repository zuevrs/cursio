//! The greys of the words as one number, for the tests that compare two inks (the thing of a row against its verb, the Files chip against the Thread's quiet words): where an ink stands on the scale of its
//! look, as a person sees it over the pane. The numbers of the ladder itself are not pinned: a look is free to change them.

use super::*;

/// Where an ink stands on the scale of its look, as a person sees it laid over `pane`: sRGB's own number of its grey, counted from black in a dark look and from white in a light one, so that a bigger
/// number is always a louder ink.
pub(crate) fn level(ink: Hsla, pane: Hsla, dark: bool) -> f32 {
    let rgb = over(ink, pane).to_rgb();
    let luma = 255.0 * (0.2126 * rgb.r + 0.7152 * rgb.g + 0.0722 * rgb.b);
    if dark { luma } else { 255.0 - luma }
}

/// The aim of the quiet words on the Glass (the owner's A1023 and A1024): over the pane of Cursio Dark on a typical desktop they stand at 0.70 of the main words' number, give or take 0.06. Cursor's own, as
/// the owner's screenshot reads it (the red channel of the top two per cent): 160 to 166 against an answer at 219, that is 0.73 to 0.76. The Files chip's test reads the edges.
pub(crate) const DIM_AIM: (f32, f32) = (0.64, 0.76);
